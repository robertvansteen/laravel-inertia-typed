use laravel::http::Redirect;
use laravel::routing::Params;
use laravel::validation::Valid;
use laravel_inertia_typed::{Deferred, TypedPage, flash, page};

use crate::http::forms::CreateUser;
use crate::http::pages::{Stats, UsersCreate, UsersIndex, UsersShow};
use crate::http::shared::Toast;
use crate::models::User;

pub async fn index() -> TypedPage<UsersIndex> {
    page(UsersIndex { users: User::all(), stats: Deferred::default() }).defer(UsersIndex::STATS, || async {
        let users = User::all();
        let mut domains: Vec<String> =
            users.iter().filter_map(|user| user.email.split_once('@')).map(|(_, domain)| domain.to_owned()).collect();
        domains.sort();
        domains.dedup();
        Stats { total: users.len(), domains }
    })
}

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
