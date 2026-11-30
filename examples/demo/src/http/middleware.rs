use laravel::http::Request;
use laravel_inertia_typed::TypedMiddleware;

use super::shared::Shared;
use crate::models::User;

pub struct HandleInertiaRequests;

impl TypedMiddleware for HandleInertiaRequests {
    type Shared = Shared;

    fn version(&self) -> Option<String> {
        Some("1".to_owned())
    }

    async fn share(&self, _request: &Request) -> laravel::Result<Shared> {
        Ok(Shared {
            app_name: laravel::config().app.name.clone(),
            users_count: User::all().len(),
        })
    }
}
