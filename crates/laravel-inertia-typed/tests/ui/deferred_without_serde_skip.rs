use laravel_inertia_typed::{Deferred, InertiaPage};
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, InertiaPage)]
#[page("A")]
struct A {
    #[page(deferred)]
    stats: Deferred<u32>,
}

fn main() {}
