use laravel::routing::Params;
use laravel_inertia_typed::{TypedPage, page};

use crate::http::pages::UsersShow;
use crate::models::User;

pub async fn show(Params(id): Params<u64>) -> laravel::Result<TypedPage<UsersShow>> {
    let user = User::find(id).ok_or_else(|| laravel::abort(404))?;
    Ok(page(UsersShow { user }))
}
