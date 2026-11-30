//! Generation over every `Params` shape, a form, a page with a nested model, and a module whose
//! name is a TypeScript keyword. The output is compared with the files in `tests/snapshots`;
//! run with `UPDATE_SNAPSHOTS=1` to rewrite them after an intended change.

mod support;

use std::path::Path;

use laravel::routing::Router;
use laravel_inertia_typed::generate::{Options, generate};
use laravel_inertia_typed::{FlashData, FormInput, InertiaPage, RouteParams, SharedProps};
use serde::{Deserialize, Serialize};

use ts_rs::TS;

#[derive(Serialize, TS)]
pub enum Role {
    Admin,
    Member,
}

/// Who wrote a post.
#[derive(Serialize, TS)]
pub struct Author {
    pub name: String,
    pub role: Role,
}

#[derive(Serialize, TS, InertiaPage)]
#[page("Posts/Show")]
pub struct PostsShow {
    pub title: String,
    pub author: Author,
    pub tags: Vec<String>,
    pub score: Option<i64>,
}

#[derive(Serialize, TS, SharedProps)]
pub struct AppShared {
    pub app_name: String,
}

#[derive(Serialize, TS, FlashData)]
pub struct Notice {
    pub notice: String,
}

#[laravel::input]
#[validate(anyone)]
#[derive(TS, FormInput)]
pub struct NewPost {
    pub title: String,
    pub body: Option<String>,
    // `Sometimes<T>` is a laravel type, so it can't implement `TS`; `as` and `optional` type it
    // as a key the form may leave out.
    #[ts(as = "Option<String>", optional)]
    pub nickname: laravel::validation::Sometimes<String>,
}

#[derive(Deserialize, TS, RouteParams)]
pub struct Archive {
    pub year: u16,
    pub month: Option<u8>,
}

pub mod handlers {
    pub mod posts {
        use laravel::routing::Params;
        use laravel::validation::Valid;
        use laravel_inertia_typed::{TypedPage, page, typed_route};

        use crate::{Author, NewPost, PostsShow, Role};

        #[typed_route]
        pub async fn show(
            Params((post, comment)): Params<(u64, u32)>,
        ) -> laravel::Result<TypedPage<PostsShow>> {
            let _ = (post, comment);
            Ok(page(PostsShow {
                title: "Hello".into(),
                author: Author {
                    name: "Taylor".into(),
                    role: Role::Admin,
                },
                tags: vec![],
                score: None,
            }))
        }

        #[typed_route]
        pub async fn store(Valid(input): Valid<NewPost>) -> &'static str {
            let _ = input;
            "stored"
        }
    }

    pub mod archive {
        use laravel::routing::Params;
        use laravel_inertia_typed::typed_route;

        use crate::Archive;

        #[typed_route]
        pub async fn month(Params(archive): Params<Archive>) -> String {
            format!("{}-{:?}", archive.year, archive.month)
        }

        #[typed_route]
        pub async fn page(Params(page): Params<Option<u32>>) -> String {
            format!("{page:?}")
        }
    }

    pub mod delete {
        use laravel::routing::Params;
        use laravel_inertia_typed::typed_route;

        #[typed_route]
        pub async fn file(Params(path): Params<String>) -> String {
            path
        }
    }

    use laravel_inertia_typed::typed_route;

    #[typed_route]
    pub async fn home() -> &'static str {
        "home"
    }
}

fn routes(route: &mut Router) {
    route.get("/", handlers::home);
    route.get("/posts/{post}/comments/{comment}", handlers::posts::show);
    route.post("/posts", handlers::posts::store);
    route.get("/archive/{year}/{month?}", handlers::archive::month);
    route.get("/pages/{page?}", handlers::archive::page);
    route.delete("/files/{*path}", handlers::delete::file);
}

fn options() -> Options {
    Options {
        handler_prefix: "generate::handlers::".to_owned(),
        ..Options::default()
    }
}

#[tokio::test]
async fn generates_every_file_as_the_snapshots_show() {
    let app = support::app(routes);
    let output = generate(app.routes(), &options()).unwrap_or_else(|error| panic!("{error}"));

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut mismatched = Vec::new();
    for (name, content) in &output.files {
        let path = dir.join(name);
        if update {
            std::fs::write(&path, content).expect("the snapshot is writable");
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
            mismatched.push(*name);
        }
    }
    assert!(
        mismatched.is_empty(),
        "these files differ from tests/snapshots: {mismatched:?}"
    );
}

#[tokio::test]
async fn generation_is_deterministic() {
    let app = support::app(routes);

    assert_eq!(
        generate(app.routes(), &options()),
        generate(app.routes(), &options())
    );
}
