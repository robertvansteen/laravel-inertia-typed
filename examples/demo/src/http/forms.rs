//! The input of every form.

use laravel_inertia_typed::FormInput;
use ts_rs::TS;

/// A new user, from the create form.
#[laravel::input]
#[validate(anyone)]
#[derive(Debug, TS, FormInput)]
pub struct CreateUser {
    #[validate(required, max_length = 50)]
    pub name: String,
    #[validate(required, email)]
    pub email: String,
}
