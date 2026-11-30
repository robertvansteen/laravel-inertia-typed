use laravel::http::Json;
use laravel_inertia_typed::typed_route;

#[typed_route]
pub async fn store(Json(body): Json<serde_json::Value>) -> String {
    body.to_string()
}

fn main() {}
