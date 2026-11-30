//! Typed pages render the props their struct declares, and fail loudly when they can't.

mod support;

use laravel::routing::Router;
use laravel::testing::MakesHttpRequests;
use laravel_inertia_typed::{Deferred, InertiaPage, Lazy, TypedPage, page};
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, InertiaPage)]
#[page("Reports/Show")]
struct Report {
    title: String,
    #[page(deferred)]
    #[serde(skip_serializing, default)]
    rows: Deferred<Vec<u32>>,
    #[page(lazy)]
    #[serde(skip_serializing)]
    total: Lazy<u32>,
}

fn report() -> Report {
    Report {
        title: "Q3".into(),
        rows: Deferred::default(),
        total: Lazy::default(),
    }
}

async fn complete() -> TypedPage<Report> {
    page(report())
        .defer(Report::ROWS, || async { vec![1, 2] })
        .lazy(Report::TOTAL, || async { 3 })
}

async fn forgets_the_deferred_rows() -> TypedPage<Report> {
    page(report()).lazy(Report::TOTAL, || async { 3 })
}

fn routes(route: &mut Router) {
    route.get("/complete", complete);
    route.get("/incomplete", forgets_the_deferred_rows);
}

fn inertia(app: &laravel::Application, uri: &str) -> laravel::testing::TestRequest {
    app.get(uri)
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
}

#[tokio::test]
async fn a_page_sends_its_props_and_defers_the_deferred_ones() {
    let app = support::app(routes);
    let page = inertia(&app, "/complete")
        .await
        .assert_ok()
        .assert_inertia();

    page.component("Reports/Show")
        .equals("title", "Q3")
        .equals("total", 3)
        .missing("rows")
        .deferred("default", &["rows"]);
    page.load_deferred_props().await.equals("rows", [1, 2]);
}

#[tokio::test]
async fn a_deferred_key_the_handler_never_supplies_fails_the_render() {
    let app = support::app(routes);

    inertia(&app, "/incomplete").await.assert_status(500);
}

#[test]
fn the_derive_lists_the_keys_the_handler_supplies() {
    assert_eq!(Report::COMPONENT, "Reports/Show");
    assert_eq!(Report::LATER_KEYS, ["rows", "total"]);
    assert_eq!(Report::ROWS.name(), "rows");
}

#[test]
fn deferred_keys_are_optional_and_lazy_keys_required_in_typescript() {
    let cfg = laravel_inertia_typed::generate::ts_config();

    assert_eq!(
        Report::decl(&cfg),
        "type Report = { title: string, rows?: Array<number>, total: number, };"
    );
}
