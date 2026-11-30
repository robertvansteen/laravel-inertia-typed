use serde::de::DeserializeOwned;
use ts_rs::TS;

/// A form's input, as a handler receives it through `Valid<T>`.
///
/// Derive it with `#[derive(TS, FormInput)]` next to `#[laravel::input]`. Validation errors
/// arrive keyed by field name, so the generated errors type is
/// `Partial<Record<keyof Input, string>>`, which only holds while the struct renames nothing.
/// The derive rejects serde renames for that reason.
pub trait FormInput: DeserializeOwned + TS + 'static {}
