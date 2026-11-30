use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use laravel::routing::{RouteInfo, RouteTable};

use super::declarations::Declarations;
use super::{HEADER, Options};
use crate::params::{Param, ParamsShape};
use crate::registry::{self, RouteEntry};

/// Methods Inertia can visit with.
const METHODS: &[&str] = &["get", "post", "put", "patch", "delete"];

/// Names `routes.ts` declares at the top level.
const TOP_LEVEL: &[&str] = &["Route", "RouteMethod", "seg", "rest", "opt"];

/// Words that can't name a top-level `const` in TypeScript.
const KEYWORDS: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "let",
    "static",
    "implements",
    "interface",
    "package",
    "private",
    "protected",
    "public",
    "await",
];

pub(super) fn generate(
    table: &RouteTable,
    options: &Options,
    declarations: &Declarations,
    problems: &mut Vec<String>,
    warnings: &mut Vec<String>,
) -> String {
    let typed = registry::routes();
    let found: Vec<Vec<RouteInfo>> = typed.iter().map(|entry| (entry.routes)(table)).collect();
    let typed_routes: BTreeSet<(&str, &[String])> = found
        .iter()
        .flatten()
        .map(|info| (info.uri.as_str(), info.methods.as_slice()))
        .collect();

    let crate_prefix = options
        .handler_prefix
        .split("::")
        .next()
        .map(|name| format!("{name}::"));
    for info in table.iter() {
        let application = crate_prefix
            .as_deref()
            .is_none_or(|prefix| info.handler.starts_with(prefix));
        if application && !typed_routes.contains(&(info.uri.as_str(), info.methods.as_slice())) {
            warnings.push(format!(
                "{} {} has no #[typed_route] handler ({}), so routes.ts has no helper for it",
                info.methods.join("|"),
                info.uri,
                info.handler
            ));
        }
    }

    let mut used = Used::default();
    let mut tree = Tree::default();
    let mut forms = BTreeSet::new();

    for (entry, infos) in typed.into_iter().zip(&found) {
        if infos.is_empty() {
            warnings.push(format!(
                "#[typed_route] {} ({}) isn't routed, so routes.ts has no helper for it",
                entry.handler, entry.location
            ));
            continue;
        }
        if infos[0].handler != entry.handler {
            warnings.push(format!(
                "route:list names {} `{}`, but #[typed_route] recorded `{}`; the helper is named from the latter",
                infos[0].uri, infos[0].handler, entry.handler
            ));
        }
        if infos.len() > 1 {
            warnings.push(format!(
                "{} handles {} routes; its helper uses the first, {}",
                entry.handler,
                infos.len(),
                infos[0].uri
            ));
        }
        let Some(helper) = helper(
            entry,
            &infos[0],
            declarations,
            &mut used,
            &mut forms,
            problems,
        ) else {
            continue;
        };
        let name = entry
            .handler
            .strip_prefix(options.handler_prefix.as_str())
            .unwrap_or_else(|| {
                entry
                    .handler
                    .split_once("::")
                    .map_or(entry.handler, |(_, rest)| rest)
            });
        let segments: Vec<&str> = name.split("::").collect();
        if let Err(problem) = tree.insert(&segments, helper) {
            problems.push(format!("{problem} (from {})", entry.handler));
        }
    }

    render(&tree, &used, &forms, problems)
}

/// Which runtime helpers the generated URLs call, so unused ones aren't emitted.
#[derive(Default)]
struct Used {
    seg: bool,
    rest: bool,
    opt: bool,
}

/// One route helper's TypeScript.
struct Helper {
    doc: String,
    code: String,
}

fn helper(
    entry: &RouteEntry,
    info: &RouteInfo,
    declarations: &Declarations,
    used: &mut Used,
    forms: &mut BTreeSet<String>,
    problems: &mut Vec<String>,
) -> Option<Helper> {
    let cfg = declarations.config();
    let Some(method) = info
        .methods
        .iter()
        .map(|method| method.to_ascii_lowercase())
        .find(|method| method != "head")
    else {
        problems.push(format!("{} has no method", info.uri));
        return None;
    };
    if !METHODS.contains(&method.as_str()) {
        problems.push(format!(
            "{} answers `{method}`, which Inertia can't visit with: use one of {}",
            entry.handler,
            METHODS.join(", ")
        ));
        return None;
    }

    let mut parts = Vec::new();
    if let Some(domain) = &info.domain {
        parts.push(Part::Text("//".to_owned()));
        parts.extend(parse(domain));
    }
    parts.extend(parse(&info.uri));
    let placeholders: Vec<&Placeholder> = parts
        .iter()
        .filter_map(|part| match part {
            Part::Param(placeholder) => Some(placeholder),
            Part::Text(_) => None,
        })
        .collect();

    let shape = entry.params.map(|shape| shape(cfg));
    let fields = match fields(entry.handler, shape.as_ref(), &placeholders) {
        Ok(fields) => fields,
        Err(problem) => {
            problems.push(problem);
            return None;
        }
    };

    let body = entry.input.map(|input| input(cfg));
    if let Some(body) = &body {
        forms.insert(body.clone());
    }

    let url = url(&parts, used);
    let arguments = if fields.is_empty() {
        String::new()
    } else {
        let fields: Vec<String> = fields
            .iter()
            .map(|(name, ts, optional)| {
                format!(
                    "{}{}: {ts}",
                    property(name),
                    if *optional { "?" } else { "" }
                )
            })
            .collect();
        format!("params: {{ {} }}", fields.join("; "))
    };
    let route_type = match &body {
        Some(body) => format!("Route<'{method}', {body}>"),
        None => format!("Route<'{method}'>"),
    };

    let mut doc = format!("`{} {}`", method.to_ascii_uppercase(), info.uri);
    if let Some(domain) = &info.domain {
        let _ = write!(doc, " on `{domain}`");
    }
    if let Some(page) = entry.page {
        let _ = write!(doc, ", rendering `{page}`");
    }
    if let Some(body) = &body {
        let _ = write!(doc, ", validating `{body}`");
    }

    Some(Helper {
        doc,
        code: format!("({arguments}): {route_type} => ({{ url: {url}, method: '{method}' }})"),
    })
}

/// The helper's parameter fields as `(name, type, optional)`, checked against the placeholders.
fn fields(
    handler: &str,
    shape: Option<&ParamsShape>,
    placeholders: &[&Placeholder],
) -> Result<Vec<(String, String, bool)>, String> {
    let untyped = |placeholder: &Placeholder| {
        let ts = if placeholder.wildcard {
            "string"
        } else {
            "string | number"
        };
        (
            placeholder.name.clone(),
            ts.to_owned(),
            placeholder.optional,
        )
    };
    let check = |placeholder: &Placeholder, param: &Param| {
        if placeholder.optional && !param.optional {
            Err(format!(
                "{handler}: `{{{}?}}` is optional, so its `Params` value must be an `Option`",
                placeholder.name
            ))
        } else {
            Ok((
                placeholder.name.clone(),
                param.ts.clone(),
                placeholder.optional,
            ))
        }
    };

    match shape {
        None => Ok(placeholders
            .iter()
            .map(|placeholder| untyped(placeholder))
            .collect()),
        Some(ParamsShape::Single(param)) => match placeholders {
            [placeholder] => Ok(vec![check(placeholder, param)?]),
            _ => Err(format!(
                "{handler}: `Params` holds one value, but the route has {} placeholders: use a tuple or a struct",
                placeholders.len()
            )),
        },
        Some(ParamsShape::Tuple(params)) => {
            if params.len() != placeholders.len() {
                return Err(format!(
                    "{handler}: `Params` is a tuple of {}, but the route has {} placeholders",
                    params.len(),
                    placeholders.len()
                ));
            }
            placeholders
                .iter()
                .zip(params)
                .map(|(placeholder, param)| check(placeholder, param))
                .collect()
        }
        Some(ParamsShape::Struct(params)) => {
            let names: BTreeSet<&str> = placeholders
                .iter()
                .map(|placeholder| placeholder.name.as_str())
                .collect();
            if let Some((field, _)) = params.iter().find(|(field, _)| !names.contains(field)) {
                return Err(format!(
                    "{handler}: the `Params` field `{field}` has no `{{{field}}}` placeholder"
                ));
            }
            placeholders
                .iter()
                .map(|placeholder| {
                    match params.iter().find(|(field, _)| *field == placeholder.name) {
                        Some((_, param)) => check(placeholder, param),
                        None => Ok(untyped(placeholder)),
                    }
                })
                .collect()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Param(Placeholder),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Placeholder {
    name: String,
    optional: bool,
    wildcard: bool,
}

/// Splits a URI or domain pattern into text and placeholders: `{name}`, `{name?}`, `{*name}` and
/// `{name:field}`, with `{{` and `}}` as literal braces.
fn parse(pattern: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' if chars.peek() == Some(&c) => {
                chars.next();
                text.push(c);
            }
            '{' => {
                let inner: String = chars.by_ref().take_while(|c| *c != '}').collect();
                let (inner, optional) = inner
                    .strip_suffix('?')
                    .map_or((inner.as_str(), false), |n| (n, true));
                let (inner, wildcard) = inner
                    .strip_prefix('*')
                    .map_or((inner, false), |n| (n, true));
                let name = inner.split_once(':').map_or(inner, |(name, _)| name);
                if !text.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut text)));
                }
                parts.push(Part::Param(Placeholder {
                    name: name.to_owned(),
                    optional,
                    wildcard,
                }));
            }
            _ => text.push(c),
        }
    }
    if !text.is_empty() {
        parts.push(Part::Text(text));
    }
    parts
}

/// The URL as a TypeScript expression. An optional placeholder that fills a whole segment takes
/// its leading `/` with it, so `/archive/{year}/{month?}` without a month is `/archive/2024`.
fn url(parts: &[Part], used: &mut Used) -> String {
    if let [Part::Text(text)] = parts {
        return quote(text);
    }
    let mut out = String::from("`");
    for (index, part) in parts.iter().enumerate() {
        match part {
            Part::Text(text) => {
                let next_optional =
                    matches!(parts.get(index + 1), Some(Part::Param(p)) if p.optional);
                let text = if next_optional {
                    text.strip_suffix('/').unwrap_or(text)
                } else {
                    text
                };
                out.push_str(
                    &text
                        .replace('\\', "\\\\")
                        .replace('`', "\\`")
                        .replace("${", "\\${"),
                );
            }
            Part::Param(placeholder) => {
                let access = access(&placeholder.name);
                if placeholder.optional {
                    used.opt = true;
                    let _ = write!(out, "${{opt(params{access})}}");
                } else if placeholder.wildcard {
                    used.rest = true;
                    let _ = write!(out, "${{rest(params{access})}}");
                } else {
                    used.seg = true;
                    let _ = write!(out, "${{seg(params{access})}}");
                }
            }
        }
    }
    out.push('`');
    out
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn access(name: &str) -> String {
    if is_identifier(name) {
        format!(".{name}")
    } else {
        format!("[{}]", quote(name))
    }
}

fn property(name: &str) -> String {
    if is_identifier(name) {
        name.to_owned()
    } else {
        quote(name)
    }
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// Route helpers grouped by handler module path: `users::show` becomes `users.show`.
#[derive(Default)]
struct Tree {
    children: BTreeMap<String, Node>,
}

enum Node {
    Helper(Helper),
    Group(Tree),
}

impl Tree {
    fn insert(&mut self, segments: &[&str], helper: Helper) -> Result<(), String> {
        match segments {
            [] => Err("a route helper needs a name".to_owned()),
            [name] => match self.children.entry((*name).to_owned()) {
                std::collections::btree_map::Entry::Vacant(vacant) => {
                    vacant.insert(Node::Helper(helper));
                    Ok(())
                }
                std::collections::btree_map::Entry::Occupied(_) => Err(format!(
                    "`{name}` names both a route helper and a module of route helpers"
                )),
            },
            [name, rest @ ..] => {
                let node = self
                    .children
                    .entry((*name).to_owned())
                    .or_insert_with(|| Node::Group(Tree::default()));
                match node {
                    Node::Group(tree) => tree.insert(rest, helper),
                    Node::Helper(_) => Err(format!(
                        "`{name}` names both a route helper and a module of route helpers"
                    )),
                }
            }
        }
    }
}

fn render(
    tree: &Tree,
    used: &Used,
    forms: &BTreeSet<String>,
    problems: &mut Vec<String>,
) -> String {
    let mut out = String::from(HEADER);
    if !forms.is_empty() {
        let forms: Vec<&str> = forms.iter().map(String::as_str).collect();
        let _ = writeln!(
            out,
            "\nimport type {{ {} }} from './forms';",
            forms.join(", ")
        );
    }
    out.push_str(
        "\nexport type RouteMethod = 'get' | 'post' | 'put' | 'patch' | 'delete';\n\n\
         /** A URL and method from a route helper. `Body` is the route's `Valid<T>` input. */\n\
         export type Route<M extends RouteMethod = RouteMethod, Body = undefined> = {\n    \
             readonly url: string;\n    \
             readonly method: M;\n    \
             /** Never set: it carries the body type to the typed wrappers. */\n    \
             readonly __body?: Body;\n\
         };\n",
    );
    if used.seg || used.opt {
        out.push_str("\nconst seg = (value: string | number | boolean): string => encodeURIComponent(String(value));\n");
    }
    if used.rest {
        out.push_str(
            "\nconst rest = (value: string): string => value.split('/').map(encodeURIComponent).join('/');\n",
        );
    }
    if used.opt {
        out.push_str(
            "\nconst opt = (value: string | number | boolean | null | undefined): string =>\n    \
             value === undefined || value === null ? '' : `/${seg(value)}`;\n",
        );
    }

    for (name, node) in &tree.children {
        let mut identifier = name.clone();
        if KEYWORDS.contains(&name.as_str()) {
            identifier.push('_');
        }
        if TOP_LEVEL.contains(&identifier.as_str()) {
            problems.push(format!(
                "the route helper `{name}` clashes with a name routes.ts declares"
            ));
            continue;
        }
        out.push('\n');
        match node {
            Node::Helper(helper) => {
                let _ = writeln!(
                    out,
                    "/** {} */\nexport const {identifier} = {};",
                    helper.doc, helper.code
                );
            }
            Node::Group(group) => {
                let _ = write!(out, "export const {identifier} = ");
                render_group(&mut out, group, 0);
                out.push_str(" as const;\n");
            }
        }
    }
    out
}

fn render_group(out: &mut String, tree: &Tree, depth: usize) {
    let indent = "    ".repeat(depth + 1);
    out.push_str("{\n");
    for (name, node) in &tree.children {
        match node {
            Node::Helper(helper) => {
                let _ = writeln!(
                    out,
                    "{indent}/** {} */\n{indent}{}: {},",
                    helper.doc,
                    property(name),
                    helper.code
                );
            }
            Node::Group(group) => {
                let _ = write!(out, "{indent}{}: ", property(name));
                render_group(out, group, depth + 1);
                out.push_str(",\n");
            }
        }
    }
    out.push_str(&"    ".repeat(depth));
    out.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_placeholders() {
        assert_eq!(
            parse("/archive/{year}/{month?}/{*rest}/{post:slug}/{{x}}"),
            vec![
                Part::Text("/archive/".into()),
                Part::Param(Placeholder {
                    name: "year".into(),
                    optional: false,
                    wildcard: false
                }),
                Part::Text("/".into()),
                Part::Param(Placeholder {
                    name: "month".into(),
                    optional: true,
                    wildcard: false
                }),
                Part::Text("/".into()),
                Part::Param(Placeholder {
                    name: "rest".into(),
                    optional: false,
                    wildcard: true
                }),
                Part::Text("/".into()),
                Part::Param(Placeholder {
                    name: "post".into(),
                    optional: false,
                    wildcard: false
                }),
                Part::Text("/{x}".into()),
            ]
        );
    }

    #[test]
    fn optional_segments_take_their_slash() {
        let mut used = Used::default();
        assert_eq!(
            url(&parse("/archive/{year}/{month?}"), &mut used),
            "`/archive/${seg(params.year)}${opt(params.month)}`"
        );
        assert!(used.seg && used.opt && !used.rest);
    }

    #[test]
    fn static_urls_are_plain_strings() {
        assert_eq!(url(&parse("/users"), &mut Used::default()), "'/users'");
    }
}
