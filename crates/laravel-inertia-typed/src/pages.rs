use std::collections::BTreeSet;
use std::path::Path;

/// How the registered pages and the page files on disk differ.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageFiles {
    /// Registered components without a page file, such as `Users/Show` without
    /// `Users/Show.tsx`.
    pub missing: Vec<String>,
    /// Page files without a registered component, by component name.
    pub unregistered: Vec<String>,
}

impl PageFiles {
    /// Whether every registered page has a file and every file a registered page.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.unregistered.is_empty()
    }
}

/// Compares the registered page components with the `.tsx` files under `pages_dir`, in both
/// directions. Files in a directory named `components` or starting with `_` aren't pages.
///
/// # Errors
///
/// Fails when `pages_dir` can't be read.
pub fn check_pages(pages_dir: &Path) -> std::io::Result<PageFiles> {
    let mut files = BTreeSet::new();
    walk(pages_dir, pages_dir, &mut files)?;
    let registered: BTreeSet<String> = crate::registry::pages()
        .into_iter()
        .map(str::to_owned)
        .collect();

    Ok(PageFiles {
        missing: registered.difference(&files).cloned().collect(),
        unregistered: files.difference(&registered).cloned().collect(),
    })
}

fn walk(root: &Path, dir: &Path, files: &mut BTreeSet<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if name.starts_with('_') || name == "components" {
            continue;
        }
        if path.is_dir() {
            walk(root, &path, files)?;
        } else if let (Some("tsx"), Ok(relative)) = (
            path.extension().and_then(|extension| extension.to_str()),
            path.strip_prefix(root),
        ) {
            let component: Vec<String> = relative
                .with_extension("")
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            files.insert(component.join("/"));
        }
    }
    Ok(())
}
