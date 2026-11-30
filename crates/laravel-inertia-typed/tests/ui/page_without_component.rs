use laravel_inertia_typed::InertiaPage;
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, InertiaPage)]
struct A {
    name: String,
}

fn main() {}
