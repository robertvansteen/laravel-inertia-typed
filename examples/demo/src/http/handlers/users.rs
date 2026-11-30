use laravel::inertia::{self, Page, props};
use laravel::routing::Params;

pub async fn show(Params(user): Params<u64>) -> Page {
    inertia::render("Users/Show", props! { id => user, name => "Taylor" })
}
