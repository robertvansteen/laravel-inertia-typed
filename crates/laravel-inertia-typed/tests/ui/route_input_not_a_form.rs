use laravel::validation::Valid;
use laravel_inertia_typed::typed_route;

#[laravel::input]
#[validate(anyone)]
#[derive(ts_rs::TS)]
pub struct Untyped {
    #[validate(required)]
    pub name: String,
}

#[typed_route]
pub async fn store(Valid(input): Valid<Untyped>) -> String {
    input.name
}

fn main() {}
