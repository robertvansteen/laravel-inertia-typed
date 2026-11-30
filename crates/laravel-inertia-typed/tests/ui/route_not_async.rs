use laravel_inertia_typed::typed_route;

#[typed_route]
pub fn show() -> &'static str {
    "sync"
}

fn main() {}
