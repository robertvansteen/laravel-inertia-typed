//! Whether a registered type has a JSON Schema, decided per type without requiring one.
//!
//! The derives call `(&&Probe::<T>::new()).schema()` on their own, concrete type. When `T`
//! implements `schemars::JsonSchema` and the `runtime-check` feature is on, method resolution
//! picks [`ViaJsonSchema`], whose receiver matches first; otherwise it falls back to
//! [`ViaFallback`], which has no schema. A type opts in to the runtime check by deriving
//! `JsonSchema`, and a type that doesn't still compiles.

use std::marker::PhantomData;

use serde_json::Value;

/// A schema function, or `None`.
pub type SchemaFn = Option<fn() -> Value>;

#[doc(hidden)]
pub struct Probe<T>(PhantomData<fn() -> T>);

impl<T> Probe<T> {
    #[doc(hidden)]
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T> Default for Probe<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[doc(hidden)]
pub trait ViaJsonSchema {
    fn schema(&self) -> SchemaFn;
}

#[doc(hidden)]
pub trait ViaFallback {
    fn schema(&self) -> SchemaFn;
}

impl<T> ViaFallback for Probe<T> {
    fn schema(&self) -> SchemaFn {
        None
    }
}

#[cfg(feature = "runtime-check")]
impl<T: schemars::JsonSchema> ViaJsonSchema for &Probe<T> {
    fn schema(&self) -> SchemaFn {
        Some(|| schemars::schema_for!(T).to_value())
    }
}

#[cfg(feature = "runtime-check")]
mod later {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator};

    use crate::page::{Deferred, Lazy};

    macro_rules! forward {
        ($name:ident) => {
            /// The field's schema is `T`'s; whether the key is required comes from its serde attributes.
            impl<T: JsonSchema> JsonSchema for $name<T> {
                fn inline_schema() -> bool {
                    T::inline_schema()
                }

                fn schema_name() -> Cow<'static, str> {
                    T::schema_name()
                }

                fn schema_id() -> Cow<'static, str> {
                    T::schema_id()
                }

                fn json_schema(generator: &mut SchemaGenerator) -> Schema {
                    T::json_schema(generator)
                }
            }
        };
    }

    forward!(Deferred);
    forward!(Lazy);
}
