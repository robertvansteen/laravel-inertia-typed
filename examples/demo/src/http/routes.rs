use laravel::routing::Router;

use super::handlers::users;

pub fn web(route: &mut Router) {
    route.get("/users", users::index);
    route.get("/users/create", users::create);
    route.post("/users", users::store);
    route.get("/users/{user}", users::show);
}
