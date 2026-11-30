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
pub fn app(routes: fn(&mut Router)) -> Application {
    Application::configure()
        .replace_env(Env::default())
        .with_config(|config, _| {
            config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
            config.session.driver = laravel::config::session::Driver::Memory;
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(laravel_inertia_typed::middleware(Handle));
            });
        })
        .with_routing(move |routing, _| {
            routing.web(routes);
        })
        .create()
}
