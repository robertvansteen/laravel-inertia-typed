use std::any::{TypeId, type_name};
use std::collections::{BTreeMap, BTreeSet, HashSet};

use ts_rs::{Config, TS, TypeVisitor};

/// The TypeScript declarations reached from the registered types, by TypeScript name.
pub struct Declarations {
    cfg: Config,
    visited: HashSet<TypeId>,
    declared: BTreeMap<String, Declaration>,
    problems: Vec<String>,
}

impl std::fmt::Debug for Declarations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Declarations")
            .field("declared", &self.declared.keys())
            .finish_non_exhaustive()
    }
}

/// One `export type`, with the declarations it references directly.
#[derive(Debug)]
pub(crate) struct Declaration {
    pub(crate) rust: &'static str,
    pub(crate) text: String,
    pub(crate) references: BTreeSet<String>,
}

impl Declarations {
    pub(crate) fn new(cfg: Config) -> Self {
        Self {
            cfg,
            visited: HashSet::new(),
            declared: BTreeMap::new(),
            problems: Vec::new(),
        }
    }

    /// The `ts-rs` configuration.
    #[must_use]
    pub const fn config(&self) -> &Config {
        &self.cfg
    }

    /// Declares `T` and every type it reaches, returning `T`'s TypeScript name.
    pub fn declare<T: TS + 'static + ?Sized>(&mut self) -> String {
        Collect(self).visit::<T>();
        T::name(&self.cfg)
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Declaration> {
        self.declared.get(name)
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.declared.keys().map(String::as_str)
    }

    pub(crate) fn take_problems(&mut self) -> Vec<String> {
        std::mem::take(&mut self.problems)
    }

    fn add<T: TS + 'static + ?Sized>(&mut self) {
        let name = T::ident(&self.cfg);
        let rust = type_name::<T::WithoutGenerics>();

        if let Some(existing) = self.declared.get(&name) {
            if existing.rust != rust {
                self.problems.push(format!(
                    "`{}` and `{rust}` both become the TypeScript type `{name}`: rename one with `#[ts(rename = \"..\")]`",
                    existing.rust
                ));
            }
            return;
        }

        let mut text = T::docs().unwrap_or_default();
        text.push_str("export ");
        text.push_str(&T::decl(&self.cfg));

        let mut references = References {
            cfg: &self.cfg,
            names: BTreeSet::new(),
        };
        T::visit_dependencies(&mut references);
        let mut references = references.names;
        references.remove(&name);

        self.declared.insert(
            name,
            Declaration {
                rust,
                text,
                references,
            },
        );
    }
}

/// Walks every type reachable from a root and declares the ones `ts-rs` can declare.
struct Collect<'a>(&'a mut Declarations);

impl TypeVisitor for Collect<'_> {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if !self.0.visited.insert(TypeId::of::<T>()) {
            return;
        }
        if T::output_path().is_some() {
            self.0.add::<T>();
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

/// Collects the declarable types one declaration names directly. A wrapper such as `Vec<User>`
/// is looked through to its type arguments; a declarable type ends the walk, because its own
/// references belong to its declaration.
struct References<'a> {
    cfg: &'a Config,
    names: BTreeSet<String>,
}

impl TypeVisitor for References<'_> {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if T::output_path().is_some() {
            self.names.insert(T::ident(self.cfg));
        } else {
            T::visit_generics(self);
        }
    }
}
