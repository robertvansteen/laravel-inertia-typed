//! Every typed page, shared props type, flash type, form input and typed route in the binary.
//!
//! The derives and `#[typed_route]` each submit one entry with `inventory`, so registering a
//! type needs no list to maintain: linking the crate that declares it is enough.

use ts_rs::Config;

use crate::generate::Declarations;
use crate::params::ParamsShape;

/// What a registered type is for, which decides the file its TypeScript goes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The props of the page component it names.
    Page(&'static str),
    /// The props shared with every page.
    Shared,
    /// Data flashed to the next page.
    Flash,
    /// A form's input.
    Form,
}

/// A registered type.
#[derive(Debug)]
pub struct TypeEntry {
    /// What the type is for.
    pub kind: Kind,
    /// Declares the type and its dependencies, returning its TypeScript name.
    pub declare: fn(&mut Declarations) -> String,
    /// The Rust type's path.
    pub rust: fn() -> &'static str,
    /// The type's JSON Schema, when it derives `schemars::JsonSchema` and the `runtime-check`
    /// feature is on.
    pub schema: fn() -> crate::schema::SchemaFn,
    /// Where the type is declared, as `file:line`.
    pub location: &'static str,
}

/// A handler marked `#[typed_route]`.
#[derive(Debug)]
pub struct RouteEntry {
    /// The handler's path, in the form `route:list` prints it, such as
    /// `app::http::handlers::users::show`.
    pub handler: &'static str,
    /// The routes this handler handles, found by its type rather than its path.
    pub routes: fn(&laravel::routing::RouteTable) -> Vec<laravel::routing::RouteInfo>,
    /// The shape of the handler's `Params<T>`, if it takes one.
    pub params: Option<fn(&Config) -> ParamsShape>,
    /// The TypeScript name of the handler's `Valid<T>` input, if it takes one.
    pub input: Option<fn(&Config) -> String>,
    /// The component of the `TypedPage<P>` the handler returns, if it returns one.
    pub page: Option<&'static str>,
    /// Where the handler is declared, as `file:line`.
    pub location: &'static str,
}

inventory::collect!(TypeEntry);
inventory::collect!(RouteEntry);

/// The registered types, sorted by kind and then by Rust path, so output never depends on link
/// order.
pub fn types() -> Vec<&'static TypeEntry> {
    let mut types: Vec<_> = inventory::iter::<TypeEntry>.into_iter().collect();
    types.sort_by(|a, b| (a.kind, (a.rust)()).cmp(&(b.kind, (b.rust)())));
    types
}

/// The registered page components, sorted.
pub fn pages() -> Vec<&'static str> {
    let mut pages: Vec<_> = types()
        .into_iter()
        .filter_map(|entry| match entry.kind {
            Kind::Page(component) => Some(component),
            _ => None,
        })
        .collect();
    pages.sort_unstable();
    pages
}

/// The typed routes, sorted by handler path.
pub fn routes() -> Vec<&'static RouteEntry> {
    let mut routes: Vec<_> = inventory::iter::<RouteEntry>.into_iter().collect();
    routes.sort_by_key(|route| route.handler);
    routes
}
