# laravel-inertia-typed

Typed Inertia pages for [`laravel-rust`](https://crates.io/crates/laravel-rust) 0.1.0. Rust structs are the single source of truth for page props, shared props, flash data, form inputs and route parameters; TypeScript types and route helpers are generated from them, and CI fails when the two drift.

A page's props are a struct:

```rust
#[derive(Serialize, TS, InertiaPage)]
#[page("Users/Show")]
pub struct UsersShow {
    pub user: User,
}

#[typed_route]
pub async fn show(Params(id): Params<u64>) -> laravel::Result<TypedPage<UsersShow>> {
    let user = User::find(id).ok_or_else(|| laravel::abort(404))?;
    Ok(page(UsersShow { user }))
}
```

`cargo run -- types:generate` writes this to `resources/js/types/generated/`:

```ts
// pages.ts
export type UsersShow = { user: User, };
export type Pages = { 'Users/Show': UsersShow, /* … */ };
export type PageProps<K extends PageName> = Pages[K] & SharedPageProps;

// routes.ts
export const users = {
    /** `GET /users/{user}`, rendering `Users/Show` */
    show: (params: { user: number }): Route<'get'> => ({ url: `/users/${seg(params.user)}`, method: 'get' }),
    /** `POST /users`, validating `CreateUser` */
    store: (): Route<'post', CreateUser> => ({ url: '/users', method: 'post' }),
} as const;
```

and the page compiles against it:

```tsx
export default function Show({ user }: PageProps<'Users/Show'>) {
    return <h1>{user.name}</h1>;
}
```

Rename `User::email` in Rust and `tsc` fails on every page that reads `user.email`. `scripts/negative.sh` proves that case and the others below.

## Layout

| Path | What it is |
| --- | --- |
| `crates/laravel-inertia-typed` | The library: traits, `page()`, the registry, the generator, the `types:generate` command and the optional runtime check |
| `crates/laravel-inertia-typed-macros` | `#[derive(InertiaPage, SharedProps, FlashData, FormInput, RouteParams)]` and `#[typed_route]` |
| `examples/demo` | An `app` crate with a show page, a deferred prop, a validated form, flash and shared props, and a React + Vite + TS frontend |
| `fixtures/clippy-denied` | Code `clippy.toml` must reject; not a workspace member |
| `scripts/ci.sh`, `scripts/negative.sh` | Every CI check, and one deliberately broken change per check |

## Setup

Needs rustup (the toolchain is pinned to 1.100.1 in `rust-toolchain.toml`) and Node 24. `rust-toolchain.toml` only applies through rustup's `cargo` proxy, so put `~/.cargo/bin` before any other `cargo` on `PATH`; `scripts/ci.sh` refuses to run otherwise.

```sh
cd examples/demo
cp .env.example .env
cargo run -- key:generate        # without APP_KEY every web request is a 500
npm install
npm run dev                      # Vite, in one terminal
cargo run                        # the server on http://127.0.0.1:8000/users, in another
```

In an application of your own:

1. Depend on `laravel-inertia-typed`, `ts-rs = "12"` and `serde`.
2. Register the command: `.with_commands(|commands, _| { commands.add::<laravel_inertia_typed::GenerateTypes>(); })`.
3. Replace `laravel::inertia::middleware(..)` with `laravel_inertia_typed::middleware(..)` over a `TypedMiddleware`, whose `share` returns your `SharedProps` struct.
4. Copy `clippy.toml` to the workspace root and `eslint.config.js` next to `package.json`.
5. Import `resources/js/types/generated/shared.ts` once (the demo's `app.tsx` does), so its module augmentation types Inertia's own hooks too.

## How each piece is typed

**Pages.** `#[derive(Serialize, TS, InertiaPage)]` plus `#[page("Component/Name")]`. `page(props)` returns `TypedPage<P>`, which keeps `P` in the handler's signature so `#[typed_route]` can record the page. It becomes an Inertia `Page` when returned. `pages.check.ts` imports every page file and checks `Component satisfies PageComponent<'Name'>`, so a missing file or a component that expects props the Rust type doesn't send fails `tsc`.

**Shared props and flash.** `#[derive(SharedProps)]` on one struct, returned from `TypedMiddleware::share`. `#[derive(FlashData)]` on any number; `flash(Toast { .. })` or `page(..).flash(..)` sends one. `shared.ts` augments `@inertiajs/core`'s `InertiaConfig` with the shared props, the flash type (`Partial` of every flash struct merged, since a request flashes only some keys) and string errors.

**Forms.** `#[laravel::input]` plus `#[derive(TS, FormInput)]`. A `#[typed_route]` handler that takes `Valid<CreateUser>` gives its helper the body type `Route<'post', CreateUser>`, and the generated `useForm(users.store(), { name: '', email: '' })` checks the data against `CreateUser`, types `form.errors` as `Partial<Record<keyof CreateUser, string>>` and removes the raw `post(url)`-style methods so the form can only submit to its route.

**Routes.** `#[typed_route]` records the handler's `Params<T>`, `Valid<T>` input and `TypedPage<P>` return. `types:generate` finds each handler's routes with `RouteTable::handled_by`, which matches by type, and names the helper from the handler path in the form `route:list --json` prints (`app::http::handlers::users::show` → `users.show`; the `app::http::handlers::` prefix is dropped). `Params` may be a scalar, an `Option` of one, a tuple of those, or a `#[derive(RouteParams)]` struct; generation checks each against the URI's placeholders and fails on a mismatch, such as a non-`Option` value for `{month?}`. Unsupported shapes (`Params<Vec<u64>>`, `Json<T>` bodies, `Option<Params<T>>`, a non-async or generic handler, an untyped `Page` return) are compile errors that say what to use instead.

### Key case

TypeScript keys are the Rust field names, unchanged: `app_name`, not `appName`. The derives reject `#[serde(rename)]`, `#[serde(rename_all)]` and `#[serde(alias)]` at compile time, because validation errors are always keyed by the Rust field name; a renamed field would type its value under one key and its error under another.

### Deferred and lazy props

`Prop` doesn't implement `Serialize`, so a struct can't hold `inertia::defer(..)`. A deferred prop is a marker field instead:

```rust
#[derive(Serialize, TS, InertiaPage)]
#[page("Users/Index")]
pub struct UsersIndex {
    pub users: Vec<User>,
    #[page(deferred)]
    #[serde(skip_serializing, default)]
    pub stats: Deferred<Stats>,
}

page(UsersIndex { users, stats: Deferred::default() })
    .defer(UsersIndex::STATS, || async { Stats::compute().await })
```

- serde leaves the field out, and ts-rs turns `skip_serializing` + `default` into an optional key: `stats?: Stats`.
- The derive generates `UsersIndex::STATS: Key<UsersIndex, Deferred<Stats>>`. Passing another page's key, or a callback that returns anything but `Stats`, doesn't compile.
- `.defer` converts the struct with `into_props()` and `insert`s the deferred `Prop` under the key.
- A declared key the handler never supplies fails the render with a `500` that names it, rather than leaving the client waiting forever.
- `#[page(lazy)]` with `Lazy<T>` and `#[serde(skip_serializing)]` (no `default`) is the same for `inertia::lazy`, with a required key, since the first visit always has it. `try_defer` and `defer_in(group, ..)` cover fallible and grouped deferrals.

### Integers

ts-rs maps `u64`/`i64` to `bigint` by default; the generator maps them to `number`, because `serde_json` writes them as JSON numbers. Values beyond 2^53 lose precision in the browser, exactly as they would untyped.

## Enforcement

| Mechanism | Catches | Negative test (`scripts/negative.sh`) |
| --- | --- | --- |
| `clippy.toml` `disallowed-methods`/`disallowed-macros` | `laravel::inertia::render`, `Inertia::render`, `inertia::Inertia::render`, `Inertia::share`, `Page::with`, `Router::inertia`, `props!` | Runs Clippy on `fixtures/clippy-denied`; all seven fire |
| `tsc` over the generated types | A renamed Rust field | Renames `User::email`, regenerates, expects `Property 'email' does not exist on type 'User'` |
| `pages.check.ts` | A page component whose props don't match, or a missing page file | Gives `Users/Show` a `{ name }` prop; deletes `Users/Create.tsx` |
| Registry test (`examples/demo/tests/types.rs`) | Registered pages without a `.tsx`, and `.tsx` pages without a registered type | Deletes `Users/Create.tsx` |
| Freshness test, `types:generate --check`, `git diff --exit-code` | Generated files older than the Rust | Adds a field without regenerating |
| ESLint `no-restricted-imports` | `usePage`, `useForm`, `router`, `Link` from `@inertiajs/react` (named or `* as`), `router` from `@inertiajs/core` | Imports `usePage` from `@inertiajs/react` |
| Compile errors (`tests/ui`, trybuild) | Bad derives and handler shapes | 11 cases with their expected messages |
| Runtime check (feature `runtime-check`) | Props added around the struct at runtime | `tests/runtime_check.rs`: a mistyped and an undeclared prop panic |

Every Clippy path is the `laravel::…` re-export; each was verified to fire, so the defining crates' paths weren't needed.

### Runtime check

With the `runtime-check` feature, `RuntimeCheck` (appended to the `web` group before the Inertia middleware) validates every Inertia JSON response against a `schemars` schema of the page's props type and the shared props type, and panics on a mismatch:

```
the `Items/Index` page doesn't match its Rust props type:
  - `items` should be array, not the string "not a list"
```

Types opt in by deriving `schemars::JsonSchema` (the demo does it with `cfg_attr` on the feature). The derives detect that per type with autoref specialization, so types without it still compile and are skipped. Partial reloads skip the required-keys check. In release builds `handle` passes responses through and the validator isn't compiled (the release demo binary has no `runtime_check::validate` or `::checked` symbols). It is a laravel `Middleware` rather than a raw Tower layer, because that is how the framework composes group middleware; laravel builds it on Tower. Its validator covers the JSON Schema subset schemars emits and ignores other keywords, so it can't fail a valid page.

## Escape hatches

Each is visible in review:

- `#[allow(clippy::disallowed_methods)]` (or `_macros`) around a raw render, `Page::with` or `Inertia::share`. The library does this once, in `TypedPage::into_page`.
- `TypedPage::configure(|page| ..)` for headers and history flags; adding a prop there still needs the `#[allow]` above.
- `// eslint-disable-next-line no-restricted-imports` to use Inertia's untyped hooks. The generated `react.ts` is the one sanctioned user, and ESLint ignores the generated directory.
- Hand-built responses (`Json`, redirects, strings) are untouched; only Inertia pages are typed.
- A handler without `#[typed_route]` still works; `types:generate` warns that it has no helper.
- `Sometimes<T>` can't implement `TS` (orphan rule): type the field with `#[ts(as = "Option<String>", optional)]`, which generates `nickname?: string`.

## What laravel-rust 0.1.0 limited

- **`Prop` isn't `Serialize`.** Hence the `Deferred<T>`/`Lazy<T>` marker fields and the key constants.
- **No application base path.** `Application` doesn't expose its root, so `types:generate` writes relative to the current directory (where the framework also resolves `resources/views`); `--root` overrides it.
- **A shared `head` prop.** Every page also receives `head: string[]` from the framework, which the task's facts didn't list; `shared.ts` declares it as optional framework props with `errors`.
- **Validation errors depend on `Accept`.** A request that prefers JSON gets a `422` JSON body instead of a redirect with `errors`. Inertia sends `Accept: text/html, application/xhtml+xml`, but the test client's `.json(..)` sets `Accept: application/json`, so form tests set the header after the body.
- **Error keys for nested input.** Nested structs and lists report dotted keys (`items.1.name`), which `Partial<Record<keyof T, string>>` doesn't cover.
- **`Router::inertia` routes have no handler,** so they can't carry types or a route helper; Clippy denies them.
- **Free functions only.** `#[typed_route]` can't name an associated function the way `route:list` does.
- **Inertia's own `Page` type** has an index signature of `unknown`, so the generated `usePage` casts to exact props.

Smallest upstream changes that would remove workarounds:

1. A typed deferred prop in `inertia-laravel-rust`, such as `impl<T: Serialize> Serialize for` a `Deferred<T>` that the props resolver recognises, would make the marker fields and runtime-inserted keys unnecessary.
2. `Application::base_path()` returning the root the framework resolves `resources/` against.
3. Route metadata (`Route::meta(key, value)` surfaced in `RouteInfo`), so typed routes could be read from the route table instead of a parallel registry.

## Dependencies

| Crate | Why |
| --- | --- |
| `laravel-rust =0.1.0` | The framework; pinned exactly, as its internal crates are |
| `ts-rs 12` (`serde-json-impl`) | Rust → TypeScript, with serde compatibility. No blocker turned up, so `specta` wasn't needed |
| `inventory 0.3` | Registration without a central list; `laravel-rust` already depends on it |
| `serde`, `serde_json` | Props are serde values, and the generator and runtime check read JSON |
| `schemars 1` (optional, `runtime-check`) | The JSON Schema for the runtime check |
| `syn 2`, `quote`, `proc-macro2` | The macros. `syn 2` is already in the dependency tree, so it adds no build |
| `trybuild`, `tokio` (dev) | Compile-error tests; async integration tests |

Frontend (demo): React 19, `@inertiajs/react` 3.11, Vite 8 with `laravel-vite-plugin` (writes the `public/hot` file the framework reads), ESLint 10 with `typescript-eslint`. TypeScript is pinned to 6.0.3 because `typescript-eslint` 8.74 supports `<6.1`.

## CI

`scripts/ci.sh` runs rustfmt, Clippy with warnings denied (with and without all features), the tests (and the library's runtime-check tests), a release build, `types:generate` followed by `git diff --exit-code`, `tsc --noEmit`, ESLint, then `scripts/negative.sh`. `.github/workflows/ci.yml` runs it on every push and pull request.
