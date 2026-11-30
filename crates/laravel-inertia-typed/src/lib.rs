//! Typed Inertia pages for `laravel-rust`, with TypeScript generated from the Rust types.
//!
//! Inertia's props are untyped JSON on both sides: a handler builds a map, a React page reads
//! whatever keys it expects, and a renamed field breaks the page at runtime. This crate makes
//! Rust structs the single source of truth and generates the TypeScript the frontend compiles
//! against, so the same rename fails `tsc` instead.
//!
//! # How the pieces fit
//!
//! - **Declare.** A page's props are a struct with `#[derive(Serialize, TS, InertiaPage)]` and
//!   `#[page("Users/Show")]`. Shared props, flash data, form inputs and route parameters have
//!   their own derives ([`SharedProps`], [`FlashData`], [`FormInput`], [`RouteParams`]), and
//!   handlers get `#[typed_route]`.
//! - **Register.** Each derive and `#[typed_route]` submits an entry to the [`registry`] with
//!   `inventory`, so nothing keeps a hand-written list.
//! - **Render.** Handlers return [`page`]`(props)`, a [`TypedPage<P>`] that keeps the props type
//!   in the signature. The raw `laravel::inertia::render` is denied by `clippy.toml`.
//! - **Generate.** `types:generate` ([`GenerateTypes`]) joins the registry with the
//!   application's route table and writes `pages.ts`, `shared.ts`, `forms.ts`, `models.ts`,
//!   `routes.ts`, `pages.check.ts` and the typed React wrappers in `react.ts`. See [`generate`].
//! - **Enforce.** CI regenerates and diffs, runs `tsc` over `pages.check.ts`, lints raw Inertia
//!   imports, and compares the registry with the page files on disk ([`check_pages`]).
//!
//! # Rules the design rests on
//!
//! - **Key case.** TypeScript keys are the Rust field names, unchanged (snake_case). The derives
//!   reject `#[serde(rename)]` and `#[serde(rename_all)]`, because validation errors are always
//!   keyed by the Rust field name and a rename would split the two.
//! - **Deferred and lazy props.** A `Serialize` struct can't hold a `Prop`, so a deferred prop is
//!   a [`Deferred<T>`] field marked `#[page(deferred)]` and `#[serde(skip_serializing, default)]`:
//!   serde leaves it out, `ts-rs` exports it as an optional key, and the handler supplies the
//!   value with [`TypedPage::defer`] and the generated key constant. A key the handler never
//!   supplies fails the render with a `500` naming it.
//! - **Integers.** `u64` and `i64` are TypeScript `number`, because `serde_json` writes them as
//!   JSON numbers. Values beyond 2^53 lose precision in the browser, as they would untyped.
//!
//! ```ignore
//! #[derive(Serialize, TS, InertiaPage)]
//! #[page("Dashboard")]
//! pub struct Dashboard {
//!     pub name: String,
//!     #[page(deferred)]
//!     #[serde(skip_serializing, default)]
//!     pub stats: Deferred<Stats>,
//! }
//!
//! #[typed_route]
//! pub async fn dashboard() -> TypedPage<Dashboard> {
//!     page(Dashboard { name: "Taylor".into(), stats: Deferred::default() })
//!         .defer(Dashboard::STATS, || async { Stats::compute().await })
//! }
//! ```
//!
//! Generates `export type Dashboard = { name: string, stats?: Stats, };` in `pages.ts`.

#![forbid(unsafe_code)]

mod command;
mod flash;
mod form;
pub mod generate;
mod page;
mod pages;
mod params;
pub mod registry;
#[cfg(feature = "runtime-check")]
pub mod runtime_check;
mod schema;
mod shared;

pub use laravel_inertia_typed_macros::{
    FlashData, FormInput, InertiaPage, RouteParams, SharedProps, typed_route,
};
pub use ts_rs::{self, TS};

pub use crate::command::GenerateTypes;
pub use crate::flash::{FlashData, flash};
pub use crate::form::FormInput;
pub use crate::page::{Deferred, InertiaPage, Key, Lazy, TypedPage, page};
pub use crate::pages::{PageFiles, check_pages};
pub use crate::params::{Param, ParamsShape, RouteParam, RouteParams, RouteScalar};
pub use crate::shared::{SharedProps, Typed, TypedMiddleware, middleware};

#[doc(hidden)]
pub mod __private {
    pub use inventory;

    pub use crate::generate::Declarations;
    pub use crate::registry::{Kind, RouteEntry, TypeEntry};
    pub use crate::schema::{Probe, SchemaFn, ViaFallback, ViaJsonSchema};

    /// Declares `T` for the registry.
    pub fn declare<T: ts_rs::TS + 'static>(declarations: &mut Declarations) -> String {
        declarations.declare::<T>()
    }

    /// `T`'s TypeScript name.
    pub fn ts_name<T: ts_rs::TS + 'static>(cfg: &ts_rs::Config) -> String {
        T::name(cfg)
    }

    /// The shape of `T` as route parameters.
    pub fn params<T: crate::RouteParams>(cfg: &ts_rs::Config) -> crate::ParamsShape {
        T::shape(cfg)
    }

    pub fn type_name<T: ?Sized>() -> &'static str {
        std::any::type_name::<T>()
    }
}
