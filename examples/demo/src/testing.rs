//! The application that `#[laravel::test]` boots.

use laravel::Application;
use laravel::config::Env;
use laravel::crypt::{Cipher, Encrypter};

/// A test application: in-memory sessions and a fresh key, so tests need no `.env`.
pub fn create() -> Application {
    crate::configure()
        .replace_env(Env::default())
        .with_config(|config, _| {
            config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
            config.session.driver = laravel::config::session::Driver::Memory;
        })
        .create()
}
