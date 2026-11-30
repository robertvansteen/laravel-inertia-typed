//! Generates the TypeScript in `resources/js/types/generated/` from the registry.
//!
//! The registry holds root types (pages, shared props, flash data, form inputs) and typed
//! routes. Generation runs in three steps:
//!
//! 1. **Declare.** Each root type is declared with `ts-rs`, and so is every type it reaches, by
//!    walking `TS::visit_dependencies` and `TS::visit_generics`. A type that `ts-rs` can declare
//!    (a derived struct or enum) gets one `export type`; wrappers such as `Vec<T>` or `Option<T>`
//!    are inlined by `ts-rs` and are only walked through.
//! 2. **Place.** Every declaration is owned by exactly one file: pages in `pages.ts`, shared props
//!    and flash data in `shared.ts`, form inputs in `forms.ts`, and everything they reference in
//!    `models.ts`. Each file imports, by name, exactly the declarations it references from other
//!    files, so `noUnusedLocals` stays satisfied.
//! 3. **Join routes.** Each `#[typed_route]` handler is matched with its entries in the
//!    application's route table by handler path, the string `route:list` prints, which gives
//!    the URI and method. The handler's `Params<T>` shape is checked against the URI's
//!    placeholders, and a mismatch fails generation rather than producing a helper that builds
//!    wrong URLs.
//!
//! For example, `UsersShow { user: User }` with `#[page("Users/Show")]` puts
//! `export type UsersShow = { user: User, }` in `pages.ts`, `export type User = …` in
//! `models.ts`, and `import type { User } from './models';` at the top of `pages.ts`.
//!
//! Output is deterministic: entries are sorted by Rust path or component name, ts-rs output is
//! stable, and nothing embeds a timestamp. That is what lets CI diff the generated files.
//!
//! Key case: field names pass through unchanged, so TypeScript keys are the Rust snake_case
//! names. The derives reject serde renames, which keeps props, form inputs and the validation
//! error keys (always the Rust field name) in agreement.

mod declarations;
mod files;
mod routes;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use laravel::routing::RouteTable;

pub use self::declarations::Declarations;

/// Where generated files go and what they reference.
#[derive(Debug, Clone)]
pub struct Options {
    /// The directory the files are written to, relative to the application root.
    pub out_dir: PathBuf,
    /// The page components directory, relative to the application root.
    pub pages_dir: PathBuf,
    /// The handler path prefix that route helper names leave out. Handlers outside it keep their
    /// whole path, without the crate name.
    pub handler_prefix: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            out_dir: PathBuf::from("resources/js/types/generated"),
            pages_dir: PathBuf::from("resources/js/pages"),
            handler_prefix: "app::http::handlers::".to_owned(),
        }
    }
}

/// The generated files, by file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// File name to content, sorted by name.
    pub files: BTreeMap<&'static str, String>,
    /// Problems that didn't stop generation, such as routes without `#[typed_route]`.
    pub warnings: Vec<String>,
}

/// Why generation failed. Every problem found is listed, not just the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub Vec<String>);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TypeScript generation failed:")?;
        for problem in &self.0 {
            write!(f, "\n  - {problem}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

/// The `ts-rs` configuration every declaration uses. 64-bit integers are `number`, because
/// `serde_json` writes them as JSON numbers rather than the strings a `bigint` would need.
#[must_use]
pub fn ts_config() -> ts_rs::Config {
    ts_rs::Config::new().with_large_int("number")
}

/// Generates every file from the registry and the application's routes.
///
/// # Errors
///
/// Fails when two Rust types share a TypeScript name, an application registers more than one
/// shared props type, or a typed route's parameters don't fit its URI.
pub fn generate(routes: &RouteTable, options: &Options) -> Result<Output, Error> {
    let mut problems = Vec::new();
    let mut warnings = Vec::new();

    let mut declarations = Declarations::new(ts_config());
    let roots = files::Roots::declare(&mut declarations, &mut problems);
    let routes_ts = routes::generate(routes, options, &declarations, &mut problems, &mut warnings);
    problems.extend(declarations.take_problems());

    if !problems.is_empty() {
        problems.sort();
        problems.dedup();
        return Err(Error(problems));
    }

    let mut files = files::render(&declarations, &roots, options);
    files.insert("routes.ts", routes_ts);
    files.insert("react.ts", files::REACT.to_owned());

    Ok(Output { files, warnings })
}

/// Writes the output into `root.join(options.out_dir)`, replacing the directory's generated
/// files and removing `.ts` files that are no longer generated.
///
/// # Errors
///
/// Fails when the directory can't be created, read or written.
pub fn write(root: &Path, options: &Options, output: &Output) -> std::io::Result<()> {
    let dir = root.join(&options.out_dir);
    std::fs::create_dir_all(&dir)?;
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        let stale = path.extension().is_some_and(|extension| extension == "ts")
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| !output.files.contains_key(name));
        if stale {
            std::fs::remove_file(path)?;
        }
    }
    for (name, content) in &output.files {
        std::fs::write(dir.join(name), content)?;
    }
    Ok(())
}

/// The files whose content on disk differs from the output, or that are missing.
///
/// # Errors
///
/// Fails when a file exists but can't be read.
pub fn stale_files(
    root: &Path,
    options: &Options,
    output: &Output,
) -> std::io::Result<Vec<String>> {
    let dir = root.join(&options.out_dir);
    let mut stale = Vec::new();
    for (name, content) in &output.files {
        match std::fs::read_to_string(dir.join(name)) {
            Ok(existing) if existing == *content => {}
            Ok(_) => stale.push((*name).to_owned()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                stale.push((*name).to_owned())
            }
            Err(error) => return Err(error),
        }
    }
    Ok(stale)
}

pub(crate) const HEADER: &str = "// Generated by `types:generate` from the Rust types. Don't edit this file: change the Rust and regenerate.\n";
