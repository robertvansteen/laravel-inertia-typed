//! The demo application: a users directory rendered with typed Inertia pages.

pub mod http;
pub mod models;
pub mod testing;

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// The application, configured for every entry point: the server, the console and tests.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                #[cfg(feature = "runtime-check")]
                web.append(laravel_inertia_typed::runtime_check::RuntimeCheck);
                web.append(laravel_inertia_typed::middleware(
                    http::middleware::HandleInertiaRequests,
                ));
            });
        })
        .with_routing(|routing, _| {
            routing.web(http::routes::web);
        })
        .with_commands(|commands, _| {
            commands.add::<laravel_inertia_typed::GenerateTypes>();
        })
}
