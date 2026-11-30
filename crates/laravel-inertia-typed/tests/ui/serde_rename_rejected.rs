use laravel_inertia_typed::InertiaPage;
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, InertiaPage)]
#[page("A")]
#[serde(rename_all = "camelCase")]
struct A {
    user_name: String,
}

fn main() {}
