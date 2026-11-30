use laravel::routing::Router;

use super::handlers::users;

pub fn web(route: &mut Router) {
    route.get("/users/{user}", users::show);
}
