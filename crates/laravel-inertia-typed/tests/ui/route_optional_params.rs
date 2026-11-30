use laravel::routing::Params;
use laravel_inertia_typed::typed_route;

#[typed_route]
pub async fn show(params: Option<Params<u64>>) -> String {
    format!("{params:?}")
}

fn main() {}
