use std::future::Future;

use laravel::http::Request;
use laravel::inertia::{self, Config, IntoProps, Props, RootPage};
use laravel::view::Html;
use serde::Serialize;
use ts_rs::TS;

/// Props shared with every page, such as the application's name or the signed-in user.
/// Derive it with `#[derive(Serialize, TS, SharedProps)]`; an application has one.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a typed shared props type",
    note = "add `#[derive(Serialize, TS, SharedProps)]` to it"
)]
pub trait SharedProps: Serialize + TS + 'static {}

/// An Inertia middleware whose shared props are typed. Adapt it with [`middleware`] and append
/// it to the `web` group in place of `laravel::inertia::middleware`.
///
/// Every method other than [`share`](Self::share) mirrors `laravel::inertia::Middleware` and
/// keeps its default.
pub trait TypedMiddleware: Send + Sync + 'static {
    /// The shared props type.
    type Shared: SharedProps;

    /// The props shared with every page. It runs on every request through this middleware.
    fn share(
        &self,
        request: &Request,
    ) -> impl Future<Output = laravel::Result<Self::Shared>> + Send;

    /// See `laravel::inertia::Middleware::root_view`.
    ///
    /// # Errors
    ///
    /// Fails when the root view can't be rendered.
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        page.view("app").render()
    }

    /// See `laravel::inertia::Middleware::version`.
    fn version(&self) -> Option<String> {
        None
    }

    /// See `laravel::inertia::Middleware::configure`.
    fn configure(&self, config: Config) -> Config {
        config
    }

    /// See `laravel::inertia::Middleware::error_page`.
    fn error_page(&self) -> Option<&str> {
        None
    }
}

/// Adapts a [`TypedMiddleware`] into group middleware, as `laravel::inertia::middleware` adapts
/// an untyped one.
pub const fn middleware<M: TypedMiddleware>(middleware: M) -> inertia::Adapter<Typed<M>> {
    inertia::middleware(Typed(middleware))
}

/// A [`TypedMiddleware`] as a `laravel::inertia::Middleware`. Create one with [`middleware`].
#[derive(Debug)]
pub struct Typed<M>(M);

impl<M: TypedMiddleware> inertia::Middleware for Typed<M> {
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        self.0.root_view(page)
    }

    fn version(&self) -> Option<String> {
        self.0.version()
    }

    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let shared = self.0.share(request).await?;
        Ok(shared.into_props()?)
    }

    fn configure(&self, config: Config) -> Config {
        self.0.configure(config)
    }

    fn error_page(&self) -> Option<&str> {
        self.0.error_page()
    }
}

/// No shared props, for an application that shares nothing beyond the framework's own.
impl SharedProps for () {}
