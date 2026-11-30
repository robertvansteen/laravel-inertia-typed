use laravel_inertia_typed::{Deferred, InertiaPage, TypedPage, page};
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, InertiaPage)]
#[page("A")]
struct A {
    #[page(deferred)]
    #[serde(skip_serializing, default)]
    stats: Deferred<u32>,
}

#[derive(Serialize, TS, InertiaPage)]
#[page("B")]
struct B {
    #[page(deferred)]
    #[serde(skip_serializing, default)]
    stats: Deferred<u32>,
}

fn render() -> TypedPage<A> {
    page(A { stats: Deferred::default() }).defer(B::STATS, || async { 1 })
}

fn main() {}
