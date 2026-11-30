use laravel::http::Request;
use laravel::inertia::{self, Props, props};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    fn version(&self) -> Option<String> {
        Some("1".to_owned())
    }

    async fn share(&self, _request: &Request) -> laravel::Result<Props> {
        Ok(props! { app_name => laravel::config().app.name.clone() })
    }
}
