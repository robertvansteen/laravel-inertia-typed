//! The runtime check passes pages that match their props type and panics on drift that the
//! compile-time types can't see.

mod support;

use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use laravel_inertia_typed::{Deferred, InertiaPage, TypedPage, page};
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, JsonSchema)]
struct Item {
    id: u32,
}

#[derive(Serialize, TS, JsonSchema, InertiaPage)]
#[page("Items/Index")]
struct ItemsIndex {
    items: Vec<Item>,
    #[page(deferred)]
    #[serde(skip_serializing, default)]
    total: Deferred<u32>,
}

fn items() -> TypedPage<ItemsIndex> {
    page(ItemsIndex {
        items: vec![Item { id: 1 }],
        total: Deferred::default(),
    })
    .defer(ItemsIndex::TOTAL, || async { 1 })
}

async fn matching() -> TypedPage<ItemsIndex> {
    items()
}

#[allow(clippy::disallowed_methods, reason = "the drift under test")]
async fn mistyped() -> TypedPage<ItemsIndex> {
    items().configure(|page| page.with("items", "not a list"))
}

#[allow(clippy::disallowed_methods, reason = "the drift under test")]
async fn undeclared() -> TypedPage<ItemsIndex> {
    items().configure(|page| page.with("extra", true))
}

fn routes(route: &mut Router) {
    route.get("/matching", matching);
    route.get("/mistyped", mistyped);
    route.get("/undeclared", undeclared);
}

fn inertia(app: &laravel::Application, uri: &str) -> laravel::testing::TestRequest {
    app.get(uri)
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
}

fn reported(response: &laravel::testing::TestResponse) -> String {
    response
        .error()
        .map(ToString::to_string)
        .unwrap_or_default()
}

#[tokio::test]
async fn a_matching_page_passes_including_its_deferred_reload() {
    let app = support::checked_app(routes);
    let page = inertia(&app, "/matching")
        .await
        .assert_ok()
        .assert_inertia();

    page.load_deferred_props().await.equals("total", 1);
}

#[tokio::test]
async fn a_mistyped_prop_panics() {
    let app = support::checked_app(routes);

    let response = inertia(&app, "/mistyped").await;

    response.assert_status(500);
    assert!(reported(&response).contains("`items` should be array, not the string \"not a list\""));
}

#[tokio::test]
async fn an_undeclared_prop_panics() {
    let app = support::checked_app(routes);

    let response = inertia(&app, "/undeclared").await;

    response.assert_status(500);
    assert!(reported(&response).contains("`extra` isn't declared by the page's props type"));
}

#[tokio::test]
async fn without_the_check_the_drift_goes_through() {
    let app = support::app(routes);

    inertia(&app, "/mistyped").await.assert_ok();
}
