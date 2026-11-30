use std::fmt;
use std::future::Future;
use std::marker::PhantomData;

use laravel::inertia::{self, IntoProps, Page, Props};
use serde::Serialize;
use ts_rs::TS;

use crate::flash::FlashData;

/// A page component's props, declared as a Rust struct.
///
/// Derive it with `#[derive(Serialize, TS, InertiaPage)]` and name the component with
/// `#[page("Users/Show")]`. The derive registers the type, so `types:generate` emits its
/// TypeScript and the pages check knows the component exists.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a typed page",
    note = "add `#[derive(Serialize, TS, InertiaPage)]` and `#[page(\"Component/Name\")]` to it"
)]
pub trait InertiaPage: Serialize + TS + 'static {
    /// The component name, which is the page file's path under `resources/js/pages` without
    /// its extension.
    const COMPONENT: &'static str;

    /// The keys of `#[page(deferred)]` and `#[page(lazy)]` fields. The struct doesn't serialize
    /// them, so the handler must supply each one through [`TypedPage::defer`] or
    /// [`TypedPage::lazy`].
    #[doc(hidden)]
    const LATER_KEYS: &'static [&'static str] = &[];

    /// Reads the deferred and lazy marker fields, which serde skips, so they don't count as
    /// never read.
    #[doc(hidden)]
    fn __touch_later_fields(&self) {}
}

/// Renders a typed page. This is the only sanctioned way to return an Inertia page: the raw
/// `laravel::inertia::render` is denied by Clippy, because its props are untyped.
///
/// ```ignore
/// pub async fn show(Params(id): Params<u64>) -> TypedPage<UsersShow> {
///     page(UsersShow { id, name: "Taylor".into() })
/// }
/// ```
pub fn page<P: InertiaPage>(props: P) -> TypedPage<P> {
    TypedPage {
        props: props.into_props().map_err(|error| {
            format!(
                "the props of the `{}` page can't be serialized: {error}",
                P::COMPONENT
            )
        }),
        missing: P::LATER_KEYS.to_vec(),
        adjustments: Vec::new(),
        marker: PhantomData,
    }
}

/// A page render whose props are `P`, returned from a handler by [`page`].
///
/// It keeps `P` in the handler's return type, so `#[typed_route]` can record which page a route
/// renders. It becomes a [`Page`] when the handler returns it.
#[must_use = "a page render does nothing unless it is returned"]
pub struct TypedPage<P> {
    props: Result<Props, String>,
    missing: Vec<&'static str>,
    adjustments: Vec<Box<dyn FnOnce(Page) -> Page + Send>>,
    marker: PhantomData<fn() -> P>,
}

impl<P: InertiaPage> TypedPage<P> {
    /// Supplies a `#[page(deferred)]` prop. The client requests it after the page loads, so its
    /// TypeScript key is optional. The callback's output type must match the field's.
    pub fn defer<T, F, Fut>(self, key: Key<P, Deferred<T>>, callback: F) -> Self
    where
        T: Serialize + Send + 'static,
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        self.supply(key.name, inertia::defer(callback))
    }

    /// Supplies a `#[page(deferred)]` prop whose callback may fail. A failure fails the deferred
    /// request, as `inertia::try_lazy` does.
    pub fn try_defer<T, E, F, Fut>(self, key: Key<P, Deferred<T>>, callback: F) -> Self
    where
        T: Serialize + Send + 'static,
        E: Into<Box<dyn std::error::Error + Send + Sync>> + 'static,
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
    {
        self.supply(key.name, inertia::try_lazy(callback).deferred())
    }

    /// Supplies a `#[page(deferred)]` prop in a named group. Props in one group load in one
    /// request.
    pub fn defer_in<T, F, Fut>(self, group: &str, key: Key<P, Deferred<T>>, callback: F) -> Self
    where
        T: Serialize + Send + 'static,
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        self.supply(key.name, inertia::defer(callback).group(group))
    }

    /// Supplies a `#[page(lazy)]` prop. It is computed while the page renders and skipped on
    /// partial reloads that don't ask for it, but the first visit always has it, so its
    /// TypeScript key is required.
    pub fn lazy<T, F, Fut>(self, key: Key<P, Lazy<T>>, callback: F) -> Self
    where
        T: Serialize + Send + 'static,
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        self.supply(key.name, inertia::lazy(callback))
    }

    /// Flashes typed data with this page, in its `flash` field.
    pub fn flash<F: FlashData>(mut self, data: F) -> Self {
        match crate::flash::entries(&data) {
            Ok(entries) => self.adjustments.push(Box::new(move |mut page: Page| {
                for (key, value) in entries {
                    page = page.flash(key, value);
                }
                page
            })),
            Err(error) => self.props = Err(error),
        }
        self
    }

    /// Adjusts the rendered [`Page`], such as with `with_header` or `encrypt_history`. Adding
    /// props here bypasses the types; use [`TypedPage::defer`] or [`TypedPage::lazy`] instead.
    pub fn configure(mut self, adjust: impl FnOnce(Page) -> Page + Send + 'static) -> Self {
        self.adjustments.push(Box::new(adjust));
        self
    }

    fn supply(mut self, key: &'static str, prop: inertia::Prop) -> Self {
        self.missing.retain(|missing| *missing != key);
        if let Ok(props) = &mut self.props {
            props.insert(key, prop);
        }
        self
    }

    /// Converts the render into an untyped [`Page`].
    ///
    /// Props that fail here fail the request with a `500` when the page renders: a struct that
    /// doesn't serialize to an object, or a deferred or lazy key the handler never supplied.
    pub fn into_page(self) -> Page {
        let props = match self.props {
            Ok(mut props) => {
                for key in self.missing {
                    props.insert(
                        key,
                        failing(format!(
                            "the `{}` page declares `{key}` as deferred or lazy, but the handler never supplied it: call `.defer` or `.lazy` with its key",
                            P::COMPONENT
                        )),
                    );
                }
                props
            }
            Err(message) => Props::new().with("props", failing(message)),
        };

        #[allow(
            clippy::disallowed_methods,
            reason = "the typed wrapper is the sanctioned caller"
        )]
        let mut page = inertia::render(P::COMPONENT, props);
        for adjust in self.adjustments {
            page = adjust(page);
        }
        page
    }
}

fn failing(message: String) -> inertia::Prop {
    inertia::try_lazy(move || async move { Err::<(), String>(message) })
}

impl<P: InertiaPage> laravel::http::IntoResponse for TypedPage<P> {
    fn into_response(self) -> laravel::http::Response {
        laravel::http::IntoResponse::into_response(self.into_page())
    }
}

impl<P> fmt::Debug for TypedPage<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypedPage")
            .field("page", &std::any::type_name::<P>())
            .field("missing", &self.missing)
            .finish_non_exhaustive()
    }
}

/// The key of a deferred or lazy field on page `P`, generated by the derive as an associated
/// constant named after the field in upper case, such as `Dashboard::STATS`. A key only fits the
/// page that declares it, and the callback must return the field's type.
pub struct Key<P, F> {
    name: &'static str,
    marker: PhantomData<fn() -> (P, F)>,
}

impl<P, F> Key<P, F> {
    #[doc(hidden)]
    #[must_use]
    pub const fn __new(name: &'static str) -> Self {
        Self {
            name,
            marker: PhantomData,
        }
    }

    /// The prop's key.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }
}

impl<P, F> Clone for Key<P, F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P, F> Copy for Key<P, F> {}

impl<P, F> fmt::Debug for Key<P, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Key").field(&self.name).finish()
    }
}

macro_rules! later {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        pub struct $name<T>(PhantomData<fn() -> T>);

        impl<T> Default for $name<T> {
            fn default() -> Self {
                Self(PhantomData)
            }
        }

        impl<T> Clone for $name<T> {
            fn clone(&self) -> Self {
                Self::default()
            }
        }

        impl<T> fmt::Debug for $name<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }

        /// The field's TypeScript type is `T`. Whether the key is optional comes from the serde
        /// attributes the derive requires on the field.
        impl<T: TS + 'static> TS for $name<T> {
            type WithoutGenerics = Self;
            type OptionInnerType = Self;

            fn name(cfg: &ts_rs::Config) -> String {
                T::name(cfg)
            }

            fn inline(cfg: &ts_rs::Config) -> String {
                T::inline(cfg)
            }

            fn visit_dependencies(v: &mut impl ts_rs::TypeVisitor)
            where
                Self: 'static,
            {
                T::visit_dependencies(v);
            }

            fn visit_generics(v: &mut impl ts_rs::TypeVisitor)
            where
                Self: 'static,
            {
                T::visit_generics(v);
                v.visit::<T>();
            }
        }
    };
}

later!(
    /// The type of a `#[page(deferred)]` field: a prop the client loads after the page renders.
    /// The field holds no value; the handler supplies it with [`TypedPage::defer`].
    Deferred
);

later!(
    /// The type of a `#[page(lazy)]` field: a prop computed while the page renders. The field holds
    /// no value; the handler supplies it with [`TypedPage::lazy`].
    Lazy
);
