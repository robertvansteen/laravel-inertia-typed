//! The demo's records. A real application would load these from a database.

use serde::Serialize;
use ts_rs::TS;

/// A person in the directory.
#[derive(Debug, Clone, Serialize, TS)]
#[cfg_attr(feature = "runtime-check", derive(schemars::JsonSchema))]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
}

impl User {
    /// The demo's fixed directory.
    pub fn all() -> Vec<Self> {
        vec![
            Self {
                id: 1,
                name: "Taylor".into(),
                email: "taylor@example.com".into(),
            },
            Self {
                id: 2,
                name: "Abigail".into(),
                email: "abigail@example.com".into(),
            },
        ]
    }

    pub fn find(id: u64) -> Option<Self> {
        Self::all().into_iter().find(|user| user.id == id)
    }
}
