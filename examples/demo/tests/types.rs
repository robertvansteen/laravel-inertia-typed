//! The generated TypeScript and the page files agree with the Rust types.

use std::path::Path;

use laravel::Application;
use laravel_inertia_typed::check_pages;
use laravel_inertia_typed::generate::{Options, generate, stale_files};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[laravel::test]
fn the_generated_typescript_is_fresh(app: Application) {
    let options = Options::default();
    let output = generate(app.routes(), &options).unwrap_or_else(|error| panic!("{error}"));
    let stale =
        stale_files(root(), &options, &output).expect("the generated directory is readable");

    assert!(
        stale.is_empty(),
        "stale generated files: {stale:?}; run `cargo run -- types:generate`"
    );
}

#[laravel::test]
fn every_page_has_a_file_and_every_file_a_page() {
    let pages =
        check_pages(&root().join("resources/js/pages")).expect("the pages directory is readable");

    assert!(
        pages.missing.is_empty(),
        "registered pages without a .tsx file: {:?}",
        pages.missing
    );
    assert!(
        pages.unregistered.is_empty(),
        "page files without a registered #[derive(InertiaPage)]: {:?}",
        pages.unregistered
    );
}
