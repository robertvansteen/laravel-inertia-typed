//! The props of every page, one struct per page component.

use laravel_inertia_typed::{Deferred, InertiaPage};
use serde::Serialize;
use ts_rs::TS;

use crate::models::User;

#[derive(Serialize, TS, InertiaPage)]
#[cfg_attr(feature = "runtime-check", derive(schemars::JsonSchema))]
#[page("Users/Show")]
pub struct UsersShow {
    pub user: User,
}

#[derive(Serialize, TS, InertiaPage)]
#[cfg_attr(feature = "runtime-check", derive(schemars::JsonSchema))]
#[page("Users/Create")]
pub struct UsersCreate {}

/// Directory statistics, slow to compute, so the index loads them after it renders.
#[derive(Serialize, TS)]
#[cfg_attr(feature = "runtime-check", derive(schemars::JsonSchema))]
pub struct Stats {
    pub total: usize,
    pub domains: Vec<String>,
}

#[derive(Serialize, TS, InertiaPage)]
#[cfg_attr(feature = "runtime-check", derive(schemars::JsonSchema))]
#[page("Users/Index")]
pub struct UsersIndex {
    pub users: Vec<User>,
    #[page(deferred)]
    #[serde(skip_serializing, default)]
    pub stats: Deferred<Stats>,
}
