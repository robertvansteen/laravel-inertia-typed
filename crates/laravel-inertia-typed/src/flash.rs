use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

/// Data flashed to the next page, in its `flash` field rather than its props, so the browser's
/// history doesn't keep it. Derive it with `#[derive(Serialize, TS, FlashData)]`.
///
/// Each field becomes one flash key. The page's TypeScript flash type is every registered
/// flash struct merged, with each key optional, because a request flashes only some of them.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't typed flash data",
    note = "add `#[derive(Serialize, TS, FlashData)]` to it"
)]
pub trait FlashData: Serialize + TS + 'static {}

/// Flashes typed data to the next page, wrapping `laravel::inertia::flash`.
///
/// # Errors
///
/// Fails on routes without Inertia's middleware, as `laravel::inertia::flash` does, or when the
/// data doesn't serialize to a JSON object.
///
/// # Panics
///
/// Panics outside of the application, as `laravel::inertia::flash` does.
#[track_caller]
pub fn flash<F: FlashData>(data: F) -> laravel::Result<()> {
    for (key, value) in entries(&data).map_err(laravel::Error::msg)? {
        laravel::inertia::flash(key, value)?;
    }
    Ok(())
}

pub(crate) fn entries<F: FlashData>(data: &F) -> Result<serde_json::Map<String, Value>, String> {
    match serde_json::to_value(data) {
        Ok(Value::Object(entries)) => Ok(entries),
        Ok(other) => Err(format!(
            "flash data `{}` must serialize to a JSON object, not `{other}`",
            std::any::type_name::<F>()
        )),
        Err(error) => Err(format!(
            "flash data `{}` can't be serialized: {error}",
            std::any::type_name::<F>()
        )),
    }
}
