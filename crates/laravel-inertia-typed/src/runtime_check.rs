//! A development check that every Inertia page the server sends matches its props type.
//!
//! The compile-time types cover props built from a registered struct. They don't cover props
//! added around it: `Inertia::share` in a handler, `TypedPage::configure` adding a prop, a raw
//! render behind `#[allow]`, or another middleware's shared props. This middleware catches those
//! by validating each Inertia JSON response against the JSON Schema of the page's registered
//! props type and of the shared props type, and panics on a mismatch so the failing test or
//! request names it.
//!
//! What it checks, for a page whose type derives `schemars::JsonSchema`:
//!
//! - every prop is declared by the page or the shared props type, except the framework's own
//!   `errors` and `head`;
//! - every declared prop's value matches its schema;
//! - every required prop is present, except on partial reloads, which send a subset by design.
//!
//! Pages whose type doesn't derive `JsonSchema` are skipped. First visits, which carry the page
//! inside HTML, are skipped too; Inertia visits and tests send `X-Inertia` and get JSON.
//!
//! It runs in debug builds only: in release builds `handle` passes the response through
//! untouched and the validator isn't compiled.

use laravel::http::{Middleware, Next, Request, Response};

/// Validates outgoing Inertia pages against their props types. Append it to the `web` group
/// before the Inertia middleware, so it wraps it and sees the finished page.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuntimeCheck;

impl Middleware for RuntimeCheck {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        #[cfg(debug_assertions)]
        {
            let partial = request.header("x-inertia-partial-component").is_some();
            let response = next.run(request).await;
            checked::check(response, partial).await
        }
        #[cfg(not(debug_assertions))]
        {
            Ok(next.run(request).await)
        }
    }
}

#[cfg(debug_assertions)]
mod checked {
    use laravel::axum::body::{Body, to_bytes};
    use laravel::http::Response;
    use serde_json::{Map, Value};

    use super::validate::validate;
    use crate::registry::{self, Kind};

    /// Props the framework adds to every page, which no props type declares.
    const FRAMEWORK_PROPS: &[&str] = &["errors", "head"];

    pub(super) async fn check(response: Response, partial: bool) -> laravel::Result<Response> {
        let (parts, body) = response.into_http().into_parts();
        let inertia = parts
            .headers
            .get("x-inertia")
            .is_some_and(|value| value == "true");
        let json = parts
            .headers
            .get(laravel::axum::http::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("application/json"));
        if !(inertia && json) {
            return Ok(Response::from_http(
                laravel::axum::http::Response::from_parts(parts, body),
            ));
        }

        let bytes = to_bytes(body, usize::MAX).await?;
        if let Ok(page) = serde_json::from_slice::<Value>(&bytes)
            && let Some(component) = page.get("component").and_then(Value::as_str)
            && let Some(props) = page.get("props").and_then(Value::as_object)
            && let Err(problems) = check_page(component, props, partial)
        {
            panic!(
                "the `{component}` page doesn't match its Rust props type:\n  - {}",
                problems.join("\n  - ")
            );
        }
        Ok(Response::from_http(
            laravel::axum::http::Response::from_parts(parts, Body::from(bytes)),
        ))
    }

    /// The schema of the registered type of `kind`, if it has one.
    fn schema(kind: impl Fn(Kind) -> bool) -> Option<Value> {
        registry::types()
            .into_iter()
            .find(|entry| kind(entry.kind))
            .and_then(|entry| (entry.schema)())
            .map(|f| f())
    }

    pub(super) fn check_page(
        component: &str,
        props: &Map<String, Value>,
        partial: bool,
    ) -> Result<(), Vec<String>> {
        let Some(page) = schema(|kind| matches!(kind, Kind::Page(name) if name == component))
        else {
            return Ok(());
        };
        let shared = schema(|kind| kind == Kind::Shared);
        let mut problems = Vec::new();

        for (key, value) in props {
            if FRAMEWORK_PROPS.contains(&key.as_str()) {
                continue;
            }
            let declared = [Some(&page), shared.as_ref()]
                .into_iter()
                .flatten()
                .find_map(|root| {
                    root.get("properties")
                        .and_then(|p| p.get(key))
                        .map(|schema| (root, schema))
                });
            match declared {
                Some((root, schema)) => validate(schema, value, root, key, &mut problems),
                None => problems.push(format!(
                    "`{key}` isn't declared by the page's props type or the shared props type"
                )),
            }
        }

        if !partial {
            for root in [Some(&page), shared.as_ref()].into_iter().flatten() {
                for key in root
                    .get("required")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if let Some(key) = key.as_str()
                        && !props.contains_key(key)
                    {
                        problems.push(format!("`{key}` is required but missing"));
                    }
                }
            }
        }

        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems)
        }
    }
}

/// A validator for the subset of JSON Schema that `schemars` emits for serde types: `type`,
/// `enum`, `const`, `properties`, `required`, `additionalProperties`, `items`, `prefixItems`,
/// `anyOf`, `oneOf`, `allOf`, `minimum`, `maximum` and local `$ref`s. Other keywords are
/// ignored, so an unsupported keyword can't make the check panic on a valid page.
#[cfg(debug_assertions)]
mod validate {
    use serde_json::Value;

    pub(super) fn validate(
        schema: &Value,
        value: &Value,
        root: &Value,
        path: &str,
        problems: &mut Vec<String>,
    ) {
        let schema = match schema {
            Value::Bool(true) => return,
            Value::Bool(false) => {
                problems.push(format!("`{path}` isn't allowed"));
                return;
            }
            Value::Object(schema) => schema,
            _ => return,
        };

        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            match resolve(root, reference) {
                Some(target) => validate(target, value, root, path, problems),
                None => problems.push(format!(
                    "`{path}`: the schema reference `{reference}` doesn't resolve"
                )),
            }
        }

        if let Some(types) = schema.get("type") {
            let allowed: Vec<&str> = match types {
                Value::String(single) => vec![single.as_str()],
                Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            if !allowed.is_empty() && !allowed.iter().any(|ty| is_type(value, ty)) {
                problems.push(format!(
                    "`{path}` should be {}, not {}",
                    allowed.join(" or "),
                    describe(value)
                ));
                return;
            }
        }

        if let Some(options) = schema.get("enum").and_then(Value::as_array)
            && !options.contains(value)
        {
            problems.push(format!(
                "`{path}` is {value}, which isn't one of {}",
                Value::Array(options.clone())
            ));
        }
        if let Some(expected) = schema.get("const")
            && expected != value
        {
            problems.push(format!("`{path}` should be {expected}, not {value}"));
        }

        if let Some(number) = value.as_f64() {
            if let Some(minimum) = schema.get("minimum").and_then(Value::as_f64)
                && number < minimum
            {
                problems.push(format!("`{path}` is {number}, below the minimum {minimum}"));
            }
            if let Some(maximum) = schema.get("maximum").and_then(Value::as_f64)
                && number > maximum
            {
                problems.push(format!("`{path}` is {number}, above the maximum {maximum}"));
            }
        }

        if let Value::Object(object) = value {
            let properties = schema.get("properties").and_then(Value::as_object);
            for (key, item) in object {
                let item_path = format!("{path}.{key}");
                match properties.and_then(|properties| properties.get(key)) {
                    Some(property) => validate(property, item, root, &item_path, problems),
                    None => {
                        if let Some(additional) = schema.get("additionalProperties") {
                            validate(additional, item, root, &item_path, problems);
                        }
                    }
                }
            }
            for key in schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(key) = key.as_str()
                    && !object.contains_key(key)
                {
                    problems.push(format!("`{path}.{key}` is required but missing"));
                }
            }
        }

        if let Value::Array(items) = value {
            let prefix = schema.get("prefixItems").and_then(Value::as_array);
            for (index, item) in items.iter().enumerate() {
                let item_path = format!("{path}[{index}]");
                match prefix.and_then(|prefix| prefix.get(index)) {
                    Some(item_schema) => validate(item_schema, item, root, &item_path, problems),
                    None => {
                        if let Some(item_schema) = schema.get("items") {
                            validate(item_schema, item, root, &item_path, problems);
                        }
                    }
                }
            }
        }

        let passes = |candidate: &Value| {
            let mut scratch = Vec::new();
            validate(candidate, value, root, path, &mut scratch);
            scratch.is_empty()
        };
        if let Some(all) = schema.get("allOf").and_then(Value::as_array) {
            for candidate in all {
                validate(candidate, value, root, path, problems);
            }
        }
        if let Some(any) = schema.get("anyOf").and_then(Value::as_array)
            && !any.iter().any(passes)
        {
            problems.push(format!(
                "`{path}` matches none of its allowed shapes: {value}"
            ));
        }
        if let Some(one) = schema.get("oneOf").and_then(Value::as_array)
            && one.iter().filter(|candidate| passes(candidate)).count() != 1
        {
            problems.push(format!(
                "`{path}` doesn't match exactly one of its allowed shapes: {value}"
            ));
        }
    }

    fn resolve<'a>(root: &'a Value, reference: &str) -> Option<&'a Value> {
        let pointer = reference.strip_prefix('#')?;
        root.pointer(pointer)
    }

    fn is_type(value: &Value, ty: &str) -> bool {
        match ty {
            "null" => value.is_null(),
            "boolean" => value.is_boolean(),
            "string" => value.is_string(),
            "array" => value.is_array(),
            "object" => value.is_object(),
            "number" => value.is_number(),
            "integer" => {
                value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|n| n.fract() == 0.0)
            }
            _ => true,
        }
    }

    fn describe(value: &Value) -> String {
        match value {
            Value::Null => "null".to_owned(),
            Value::Bool(_) => format!("the boolean {value}"),
            Value::Number(_) => format!("the number {value}"),
            Value::String(_) => format!("the string {value}"),
            Value::Array(_) => "an array".to_owned(),
            Value::Object(_) => "an object".to_owned(),
        }
    }

    #[cfg(test)]
    mod tests {
        use serde_json::json;

        use super::validate;

        fn problems(schema: serde_json::Value, value: serde_json::Value) -> Vec<String> {
            let mut problems = Vec::new();
            validate(&schema, &value, &schema, "prop", &mut problems);
            problems
        }

        #[test]
        fn checks_types_required_keys_and_references() {
            let schema = json!({
                "$defs": { "User": { "type": "object", "properties": { "id": { "type": "integer", "minimum": 0 } }, "required": ["id"] } },
                "type": "array",
                "items": { "$ref": "#/$defs/User" },
            });

            assert!(problems(schema.clone(), json!([{ "id": 1 }])).is_empty());
            assert_eq!(
                problems(schema.clone(), json!([{ "id": "1" }])),
                ["`prop[0].id` should be integer, not the string \"1\""]
            );
            assert_eq!(
                problems(schema, json!([{}])),
                ["`prop[0].id` is required but missing"]
            );
        }

        #[test]
        fn nullable_and_enum_values() {
            assert!(problems(json!({ "type": ["string", "null"] }), json!(null)).is_empty());
            assert_eq!(
                problems(json!({ "enum": ["Admin"] }), json!("Root")).len(),
                1
            );
            assert!(
                problems(
                    json!({ "anyOf": [{ "type": "string" }, { "type": "null" }] }),
                    json!(null)
                )
                .is_empty()
            );
        }
    }
}
