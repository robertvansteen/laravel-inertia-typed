use std::path::PathBuf;

use laravel::Application;
use laravel::console::{Console, clap};

use crate::generate::{self, Options};

/// Generate the TypeScript types and route helpers from the Rust types.
///
/// Register it with `.with_commands(|commands, _| { commands.add::<GenerateTypes>(); })`.
#[derive(Debug, clap::Parser)]
#[command(name = "types:generate")]
pub struct GenerateTypes {
    /// Exit with an error, writing nothing, when a generated file on disk is stale.
    #[arg(long)]
    check: bool,
    /// The application root that the output directory is relative to. Defaults to the current
    /// directory, from which the framework also resolves `resources/views`.
    #[arg(long)]
    root: Option<PathBuf>,
}

#[laravel::console::command]
impl GenerateTypes {
    async fn handle(self, app: &Application, console: &mut Console) -> laravel::Result<()> {
        let options = Options::default();
        let root = match self.root {
            Some(root) => root,
            None => std::env::current_dir()?,
        };
        let output = generate::generate(app.routes(), &options)?;
        for warning in &output.warnings {
            console.warn(warning);
        }

        let dir = root.join(&options.out_dir);
        if self.check {
            let stale = generate::stale_files(&root, &options, &output)?;
            if !stale.is_empty() {
                return Err(laravel::Error::msg(format!(
                    "these generated files are stale in {}: {}; run `types:generate`",
                    dir.display(),
                    stale.join(", ")
                )));
            }
            console.success(format!(
                "The generated TypeScript in {} is up to date.",
                dir.display()
            ));
        } else {
            generate::write(&root, &options, &output)?;
            console.success(format!(
                "Generated {} files in {}.",
                output.files.len(),
                dir.display()
            ));
        }
        Ok(())
    }
}
