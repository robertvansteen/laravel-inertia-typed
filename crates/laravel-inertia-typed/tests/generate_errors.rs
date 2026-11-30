//! Generation refuses route helpers that would build wrong URLs and types that would collide,
//! and lists every problem at once.

mod support;

use laravel::routing::Router;
use laravel_inertia_typed::generate::{Options, generate};
use laravel_inertia_typed::{InertiaPage, RouteParams, SharedProps};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, TS, InertiaPage)]
#[page("Same")]
pub struct First {}

#[derive(Serialize, TS, InertiaPage)]
#[page("Same")]
pub struct Second {}

#[derive(Serialize, TS, SharedProps)]
pub struct SharedOne {}

#[derive(Serialize, TS, SharedProps)]
pub struct SharedTwo {}

#[derive(Deserialize, TS, RouteParams)]
pub struct Named {
    pub slug: String,
}

pub mod handlers {
    use laravel::routing::Params;
    use laravel_inertia_typed::typed_route;

    use crate::Named;

    #[typed_route]
    pub async fn one_for_two(Params(id): Params<u64>) -> String {
        id.to_string()
    }

    #[typed_route]
    pub async fn short_tuple(Params((a,)): Params<(u64,)>) -> String {
        a.to_string()
    }

    #[typed_route]
    pub async fn wrong_field(Params(named): Params<Named>) -> String {
        named.slug
    }

    #[typed_route]
    pub async fn required_for_optional(Params(id): Params<u64>) -> String {
        id.to_string()
    }

    #[typed_route]
    pub async fn anything() -> &'static str {
        "any"
    }
}

fn routes(route: &mut Router) {
    route.get("/a/{x}/{y}", handlers::one_for_two);
    route.get("/b/{x}/{y}", handlers::short_tuple);
    route.get("/c/{id}", handlers::wrong_field);
    route.get("/d/{id?}", handlers::required_for_optional);
    route.any("/e", handlers::anything);
}

#[tokio::test]
async fn every_problem_is_reported() {
    let app = support::app(routes);
    let options = Options {
        handler_prefix: "generate_errors::handlers::".to_owned(),
        ..Options::default()
    };
    let error = generate(app.routes(), &options).expect_err("generation fails");
    let report = error.to_string();

    for expected in [
        "one_for_two: `Params` holds one value, but the route has 2 placeholders",
        "short_tuple: `Params` is a tuple of 1, but the route has 2 placeholders",
        "wrong_field: the `Params` field `slug` has no `{slug}` placeholder",
        "required_for_optional: `{id?}` is optional, so its `Params` value must be an `Option`",
        "anything answers `any`, which Inertia can't visit with",
        "both declare the page `Same`",
        "both derive `SharedProps`, but an application shares one type",
    ] {
        assert!(
            report.contains(expected),
            "missing {expected:?} in:\n{report}"
        );
    }
}
