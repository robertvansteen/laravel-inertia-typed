use laravel::routing::Params;
use laravel_inertia_typed::typed_route;

#[typed_route]
pub async fn show(Params(ids): Params<Vec<u64>>) -> String {
    format!("{ids:?}")
}

fn main() {}
