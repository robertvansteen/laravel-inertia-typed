use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Component, Path};

use super::declarations::Declarations;
use super::{HEADER, Options};
use crate::registry::{self, Kind};

/// Names the generated files declare themselves; a Rust type may not take one.
const RESERVED: &[&str] = &[
    "Pages",
    "PageName",
    "PageProps",
    "SharedProps",
    "SharedPageProps",
    "FrameworkProps",
    "Flash",
    "Errors",
    "FormErrors",
    "Route",
    "RouteMethod",
    "PageComponent",
];

/// The registered types, declared, with the file that owns each one's declaration.
#[derive(Debug, Default)]
pub(super) struct Roots {
    pages: Vec<(&'static str, String)>,
    shared: Option<String>,
    flash: Vec<String>,
    forms: Vec<String>,
    owners: BTreeMap<String, &'static str>,
}

impl Roots {
    pub(super) fn declare(declarations: &mut Declarations, problems: &mut Vec<String>) -> Self {
        let mut roots = Self::default();
        let mut components: BTreeMap<&str, &str> = BTreeMap::new();

        for entry in registry::types() {
            let name = (entry.declare)(declarations);
            let file = match entry.kind {
                Kind::Page(component) => {
                    if let Some(other) = components.insert(component, (entry.rust)()) {
                        problems.push(format!(
                            "`{other}` and `{}` both declare the page `{component}`",
                            (entry.rust)()
                        ));
                    }
                    roots.pages.push((component, name.clone()));
                    "pages"
                }
                Kind::Shared => {
                    if let Some(other) = roots.shared.replace(name.clone()) {
                        problems.push(format!(
                            "`{other}` and `{name}` both derive `SharedProps`, but an application shares one type",
                        ));
                    }
                    "shared"
                }
                Kind::Flash => {
                    roots.flash.push(name.clone());
                    "shared"
                }
                Kind::Form => {
                    roots.forms.push(name.clone());
                    "forms"
                }
            };

            let shared_alias = entry.kind == Kind::Shared && name == "SharedProps";
            if RESERVED.contains(&name.as_str()) && !shared_alias {
                problems.push(format!(
                    "`{}` becomes the TypeScript type `{name}`, which the generated files declare themselves: rename it with `#[ts(rename = \"..\")]`",
                    (entry.rust)()
                ));
            }
            if let Some(owner) = roots.owners.insert(name.clone(), file)
                && owner != file
            {
                problems.push(format!(
                    "`{name}` is registered for both `{owner}.ts` and `{file}.ts`: give each role its own type"
                ));
            }
        }

        roots.pages.sort();
        roots
    }
}

/// Renders every file other than `routes.ts` and `react.ts`.
pub(super) fn render(
    declarations: &Declarations,
    roots: &Roots,
    options: &Options,
) -> BTreeMap<&'static str, String> {
    let owner = |name: &str| roots.owners.get(name).copied().unwrap_or("models");
    let mut files = BTreeMap::new();

    files.insert("models.ts", {
        let names: Vec<&str> = declarations
            .names()
            .filter(|name| owner(name) == "models")
            .collect();
        let mut out = module(declarations, "models", &names, &owner, &[]);
        if names.is_empty() {
            out.push_str("export {};\n");
        }
        out
    });

    files.insert("pages.ts", {
        let names: Vec<&str> = roots.pages.iter().map(|(_, name)| name.as_str()).collect();
        let mut out = module(
            declarations,
            "pages",
            &names,
            &owner,
            &[("shared", "SharedPageProps")],
        );
        out.push_str(
            "\n/** Every page component, by name, with its own props. */\nexport type Pages = {\n",
        );
        for (component, name) in &roots.pages {
            let _ = writeln!(out, "    '{component}': {name},");
        }
        out.push_str("};\n\nexport type PageName = keyof Pages;\n\n");
        out.push_str(
            "/** The props a page component receives: its own, then the shared props. */\n",
        );
        out.push_str("export type PageProps<K extends PageName> = Pages[K] & SharedPageProps;\n");
        out
    });

    files.insert("shared.ts", {
        let mut names: Vec<&str> = roots.shared.iter().map(String::as_str).collect();
        names.extend(roots.flash.iter().map(String::as_str));
        let mut out = module(declarations, "shared", &names, &owner, &[]);
        out.push('\n');
        match roots.shared.as_deref() {
            Some("SharedProps") => {}
            Some(shared) => {
                let _ = writeln!(out, "export type SharedProps = {shared};\n");
            }
            None => out.push_str("export type SharedProps = Record<never, never>;\n\n"),
        }
        out.push_str("/** Flashed data, in the page's `flash` field. A request flashes some keys, so each is optional. */\n");
        if roots.flash.is_empty() {
            out.push_str("export type Flash = Record<never, never>;\n\n");
        } else {
            let _ = writeln!(out, "export type Flash = Partial<{}>;\n", roots.flash.join(" & "));
        }
        out.push_str(
            "/** Validation errors, by field name: the first message for each field. */\n\
             export type Errors = Partial<Record<string, string>>;\n\n\
             /** Props the framework shares with every page. */\n\
             export type FrameworkProps = { errors: Errors; head?: string[] };\n\n\
             export type SharedPageProps = SharedProps & FrameworkProps;\n\n\
             declare module '@inertiajs/core' {\n    \
                 export interface InertiaConfig {\n        \
                     sharedPageProps: SharedPageProps;\n        \
                     flashDataType: Flash;\n        \
                     errorValueType: string;\n    \
                 }\n\
             }\n",
        );
        out
    });

    files.insert("forms.ts", {
        let names: Vec<&str> = roots.forms.iter().map(String::as_str).collect();
        let mut out = module(declarations, "forms", &names, &owner, &[]);
        out.push_str(
            "\n/** A form's validation errors: the first message for each field, keyed by the Rust field name. */\n\
             export type FormErrors<T> = Partial<Record<keyof T, string>>;\n",
        );
        out
    });

    files.insert("pages.check.ts", pages_check(roots, options));
    files
}

/// A file's header, imports and declarations. `extra` lists names the file references outside
/// its declarations, with the file that owns each.
fn module(
    declarations: &Declarations,
    file: &str,
    names: &[&str],
    owner: &dyn Fn(&str) -> &'static str,
    extra: &[(&'static str, &'static str)],
) -> String {
    let mut imports: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for name in names {
        if let Some(declaration) = declarations.get(name) {
            for reference in &declaration.references {
                let from = owner(reference);
                if from != file {
                    imports.entry(from).or_default().insert(reference.clone());
                }
            }
        }
    }
    for (from, name) in extra {
        imports.entry(from).or_default().insert((*name).to_owned());
    }

    let mut out = String::from(HEADER);
    if !imports.is_empty() {
        out.push('\n');
    }
    for (from, names) in &imports {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let _ = writeln!(
            out,
            "import type {{ {} }} from './{from}';",
            names.join(", ")
        );
    }
    for name in names {
        if let Some(declaration) = declarations.get(name) {
            out.push('\n');
            out.push_str(&declaration.text);
            out.push('\n');
        }
    }
    out
}

/// `pages.check.ts`: imports each page component and checks it against its props, so `tsc`
/// fails when a page file is missing or expects props the Rust type doesn't provide.
fn pages_check(roots: &Roots, options: &Options) -> String {
    let pages_dir = relative(&options.out_dir, &options.pages_dir);
    let mut out = String::from(HEADER);
    out.push_str("\nimport type { PageComponent } from './react';\n");
    let identifier = |component: &str| {
        let mut identifier = String::from("Page_");
        identifier.extend(
            component
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }),
        );
        identifier
    };
    for (component, _) in &roots.pages {
        let _ = writeln!(
            out,
            "import {} from '{pages_dir}/{component}';",
            identifier(component)
        );
    }
    out.push('\n');
    for (component, _) in &roots.pages {
        let _ = writeln!(
            out,
            "{} satisfies PageComponent<'{component}'>;",
            identifier(component)
        );
    }
    if roots.pages.is_empty() {
        out.push_str("export {};\n");
    }
    out
}

/// The path from `from` to `to`, both relative to the same root, with `/` separators.
fn relative(from: &Path, to: &Path) -> String {
    let from: Vec<Component<'_>> = from.components().collect();
    let to: Vec<Component<'_>> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> =
        std::iter::repeat_n("..".to_owned(), from.len() - common).collect();
    parts.extend(
        to[common..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    if parts.first().is_none_or(|first| first != "..") {
        parts.insert(0, ".".to_owned());
    }
    parts.join("/")
}

/// The typed React wrappers. Pages and forms import `usePage`, `useForm`, `router` and `Link`
/// from here rather than from `@inertiajs/react`, which ESLint denies elsewhere.
pub(super) const REACT: &str = r"// Generated by `types:generate` from the Rust types. Don't edit this file: change the Rust and regenerate.

/* eslint-disable no-restricted-imports -- the one module that wraps Inertia's untyped exports */
import type { FormDataType, Page, UseFormSubmitOptions, VisitOptions } from '@inertiajs/core';
import { Link as InertiaLink, router as inertiaRouter, useForm as inertiaUseForm, usePage as inertiaUsePage } from '@inertiajs/react';
import { createElement, type ComponentProps, type ComponentType } from 'react';

import type { PageName, PageProps } from './pages';
import type { SharedPageProps } from './shared';
import type { Route, RouteMethod } from './routes';

/** A page component for `K`: it must accept the props the Rust type sends. */
export type PageComponent<K extends PageName> = ComponentType<PageProps<K>>;

/** The page object with exactly the props `P`, without Inertia's catch-all index signature. */
export type TypedPageObject<P> = Omit<Page, 'props'> & { props: P };

/**
 * The current page as page `K`: its own props and the shared props, and nothing else. Without
 * `K`, as in a layout, only the shared props.
 */
export function usePage<K extends PageName = never>() {
    // The server sends exactly these props; Inertia's own type adds an index signature of `unknown`.
    return inertiaUsePage() as unknown as TypedPageObject<[K] extends [never] ? SharedPageProps : PageProps<K>>;
}

type RouteBody<R> = R extends Route<RouteMethod, infer Body> ? Body : never;

/**
 * A form bound to a generated route. Its data is the route's `Valid<T>` input, and `submit`
 * sends it to that route only; the raw `get`, `post`, `put`, `patch` and `delete` are removed.
 */
export function useForm<R extends Route<RouteMethod, object>>(route: R, data: RouteBody<R> & FormDataType<RouteBody<R>>) {
    const form = inertiaUseForm<RouteBody<R> & FormDataType<RouteBody<R>>>(data);
    const { get: _get, post: _post, put: _put, patch: _patch, delete: _delete, submit, ...rest } = form;
    void _get, _post, _put, _patch, _delete;
    return { ...rest, submit: (options?: UseFormSubmitOptions) => submit(route, options) };
}

type Options = Omit<VisitOptions, 'method' | 'data'>;

/** Inertia's router, accepting generated routes only. */
export const router = {
    /** Visits a route that takes no body. */
    visit(route: Route<RouteMethod, undefined>, options?: Options) {
        inertiaRouter.visit(route.url, { ...options, method: route.method });
    },
    /** Sends a route its typed body. */
    submit<B extends object>(route: Route<RouteMethod, B>, data: B & FormDataType<B>, options?: Options) {
        inertiaRouter.visit(route.url, { ...options, method: route.method, data });
    },
    reload: inertiaRouter.reload.bind(inertiaRouter),
};

type LinkProps = Omit<ComponentProps<typeof InertiaLink>, 'href' | 'method' | 'data'> & {
    href: Route<RouteMethod, undefined>;
};

/** Inertia's `Link`, accepting generated routes without a body only. */
export function Link({ href, ...props }: LinkProps) {
    return createElement(InertiaLink, { ...props, href: href.url, method: href.method });
}
";
