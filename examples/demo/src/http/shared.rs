//! What every page receives besides its own props.

use laravel_inertia_typed::{FlashData, SharedProps};
use serde::Serialize;
use ts_rs::TS;

/// Props shared with every page.
#[derive(Serialize, TS, SharedProps)]
#[cfg_attr(feature = "runtime-check", derive(schemars::JsonSchema))]
pub struct Shared {
    pub app_name: String,
    pub users_count: usize,
}

/// A one-off notification for the next page.
#[derive(Serialize, TS, FlashData)]
#[cfg_attr(feature = "runtime-check", derive(schemars::JsonSchema))]
pub struct Toast {
    pub toast: String,
}
