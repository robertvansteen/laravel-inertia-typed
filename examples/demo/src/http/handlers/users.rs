use laravel::http::Redirect;
use laravel::routing::Params;
use laravel::validation::Valid;
use laravel_inertia_typed::{TypedPage, flash, page};

use crate::http::forms::CreateUser;
use crate::http::pages::{UsersCreate, UsersShow};
use crate::http::shared::Toast;
use crate::models::User;

pub async fn show(Params(id): Params<u64>) -> laravel::Result<TypedPage<UsersShow>> {
    let user = User::find(id).ok_or_else(|| laravel::abort(404))?;
    Ok(page(UsersShow { user }))
}

pub async fn create() -> TypedPage<UsersCreate> {
    page(UsersCreate {})
}

pub async fn store(Valid(input): Valid<CreateUser>) -> laravel::Result<Redirect> {
    flash(Toast { toast: format!("Created {}.", input.name) })?;
    Ok(Redirect::to("/users/1"))
}
