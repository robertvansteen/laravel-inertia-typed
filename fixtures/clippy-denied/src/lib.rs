use laravel::inertia::{self, Inertia, Page, props};
use laravel::routing::Router;

pub async fn free_function() -> Page {
    inertia::render("Users/Show", ())
}

pub async fn method(inertia: Inertia) -> Page {
    inertia.render("Users/Show", ())
}

pub async fn props_macro() -> usize {
    props! { name => "Taylor" }.len()
}

pub fn handlerless(route: &mut Router) {
    route.inertia("/about", "About");
}

pub fn core_crate(inertia: &::inertia::Inertia) -> ::inertia::Response {
    inertia.render("Users/Show", ())
}

pub async fn shared(inertia: Inertia) -> Page {
    inertia.share("extra", 1);
    inertia::render("Users/Show", ()).with("more", 2)
}
