//! The props of every page, one struct per page component.

use laravel_inertia_typed::InertiaPage;
use serde::Serialize;
use ts_rs::TS;

use crate::models::User;

#[derive(Serialize, TS, InertiaPage)]
#[page("Users/Show")]
pub struct UsersShow {
    pub user: User,
}

#[derive(Serialize, TS, InertiaPage)]
#[page("Users/Create")]
pub struct UsersCreate {}
