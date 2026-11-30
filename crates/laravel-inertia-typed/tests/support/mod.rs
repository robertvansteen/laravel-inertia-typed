use laravel::Application;
use laravel::config::Env;
use laravel::crypt::{Cipher, Encrypter};
use laravel::routing::Router;

struct Handle;

impl laravel_inertia_typed::TypedMiddleware for Handle {
    type Shared = ();

    fn version(&self) -> Option<String> {
        Some("1".to_owned())
    }

    async fn share(&self, _request: &laravel::http::Request) -> laravel::Result<()> {
        Ok(())
    }
}

/// An application whose `web` group runs a typed Inertia middleware, with the given routes.
#[allow(dead_code, reason = "each test binary uses one of the two")]
pub fn app(routes: fn(&mut Router)) -> Application {
    build(routes, false)
}

/// [`app`], with the runtime check wrapping the Inertia middleware.
#[allow(dead_code, reason = "each test binary uses one of the two")]
pub fn checked_app(routes: fn(&mut Router)) -> Application {
    build(routes, true)
}

fn build(routes: fn(&mut Router), checked: bool) -> Application {
    Application::configure()
        .replace_env(Env::default())
        .with_config(|config, _| {
            config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
            config.session.driver = laravel::config::session::Driver::Memory;
        })
        .with_middleware(move |middleware, _| {
            middleware.web(move |web| {
                if checked {
                    #[cfg(feature = "runtime-check")]
                    web.append(laravel_inertia_typed::runtime_check::RuntimeCheck);
                }
                web.append(laravel_inertia_typed::middleware(Handle));
            });
        })
        .with_routing(move |routing, _| {
            routing.web(routes);
        })
        .create()
}
