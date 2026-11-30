//! Derives and the `#[typed_route]` attribute for `laravel-inertia-typed`.
//!
//! Every macro here does two jobs: it implements a marker trait, and it submits an entry to the
//! registry so `types:generate` can find the type without a hand-written list. The derives also
//! reject serde renames, because the generated TypeScript keeps Rust field names as keys and
//! validation errors are always keyed by the Rust field name.

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{
    Attribute, Data, DeriveInput, Error, Fields, FnArg, GenericArgument, ItemFn, LitStr,
    PathArguments, ReturnType, Type, parse_macro_input,
};

/// Derives `InertiaPage` for a page's props struct, named with `#[page("Users/Show")]`.
///
/// Fields marked `#[page(deferred)]` or `#[page(lazy)]` get a key constant named after the field
/// in upper case, such as `Dashboard::STATS`, for `TypedPage::defer` and `TypedPage::lazy`.
#[proc_macro_derive(InertiaPage, attributes(page))]
pub fn derive_inertia_page(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_page(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Derives `SharedProps` for the props shared with every page.
#[proc_macro_derive(SharedProps)]
pub fn derive_shared_props(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_marker(&input, "SharedProps", quote!(Shared))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Derives `FlashData` for data flashed to the next page.
#[proc_macro_derive(FlashData)]
pub fn derive_flash_data(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_marker(&input, "FlashData", quote!(Flash))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Derives `FormInput` for a struct that `#[laravel::input]` declares.
#[proc_macro_derive(FormInput)]
pub fn derive_form_input(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_marker(&input, "FormInput", quote!(Form))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Derives `RouteParams` for a struct whose fields name a route's placeholders.
#[proc_macro_derive(RouteParams)]
pub fn derive_route_params(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_route_params(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Records a handler's `Params<T>`, `Valid<T>` input and `TypedPage<P>` return type, keyed by
/// the handler path that `route:list` prints, so `types:generate` can write its route helper.
///
/// The handler must be a free `async fn` without generics.
#[proc_macro_attribute]
pub fn typed_route(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return Error::new(
            TokenStream2::from(attr).span(),
            "#[typed_route] takes no arguments",
        )
        .into_compile_error()
        .into();
    }
    let item = parse_macro_input!(item as ItemFn);
    expand_route(item)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn named_fields<'a>(input: &'a DeriveInput, derive: &str) -> syn::Result<&'a syn::FieldsNamed> {
    if !input.generics.params.is_empty() {
        return Err(Error::new(
            input.generics.span(),
            format!(
                "`{derive}` registers one concrete type, so it can't be derived for a generic type"
            ),
        ));
    }
    match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => Ok(fields),
            _ => Err(Error::new(
                input.ident.span(),
                format!(
                    "`{derive}` needs a struct with named fields, because it serializes to a JSON object"
                ),
            )),
        },
        _ => Err(Error::new(
            input.ident.span(),
            format!(
                "`{derive}` needs a struct with named fields, because it serializes to a JSON object"
            ),
        )),
    }
}

/// Rejects serde renames on the container and its fields.
fn reject_renames(input: &DeriveInput, fields: &syn::FieldsNamed) -> syn::Result<()> {
    let check = |attrs: &[Attribute], forbidden: &[&str]| -> syn::Result<()> {
        for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
            attr.parse_nested_meta(|meta| {
                if let Some(name) = forbidden.iter().find(|name| meta.path.is_ident(name)) {
                    return Err(meta.error(format!(
                        "`#[serde({name})]` isn't allowed: TypeScript keys and validation error keys are the Rust field names, unchanged"
                    )));
                }
                skip_meta(&meta)
            })?;
        }
        Ok(())
    };
    check(&input.attrs, &["rename", "rename_all", "rename_all_fields"])?;
    for field in &fields.named {
        check(&field.attrs, &["rename", "alias"])?;
    }
    Ok(())
}

/// Consumes a nested meta's value, `= expr` or `(...)`, so parsing can move to the next one.
fn skip_meta(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(syn::Token![=]) {
        meta.value()?.parse::<syn::Expr>()?;
    } else if meta.input.peek(syn::token::Paren) {
        let content;
        syn::parenthesized!(content in meta.input);
        content.parse::<TokenStream2>()?;
    }
    Ok(())
}

/// Which serde flags a field carries, among those deferred and lazy fields need.
#[derive(Default)]
struct SerdeFlags {
    skip_serializing: bool,
    default: bool,
}

fn serde_flags(attrs: &[Attribute]) -> syn::Result<SerdeFlags> {
    let mut flags = SerdeFlags::default();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("skip_serializing") {
                flags.skip_serializing = true;
            } else if meta.path.is_ident("default") {
                flags.default = true;
            }
            skip_meta(&meta)
        })?;
    }
    Ok(flags)
}

fn registration(ident: &syn::Ident, kind: &TokenStream2) -> TokenStream2 {
    quote! {
        ::laravel_inertia_typed::__private::inventory::submit! {
            ::laravel_inertia_typed::__private::TypeEntry {
                kind: ::laravel_inertia_typed::__private::Kind::#kind,
                declare: ::laravel_inertia_typed::__private::declare::<#ident>,
                rust: ::laravel_inertia_typed::__private::type_name::<#ident>,
                schema: {
                    fn schema() -> ::laravel_inertia_typed::__private::SchemaFn {
                        #[allow(unused_imports)]
                        use ::laravel_inertia_typed::__private::{ViaFallback as _, ViaJsonSchema as _};
                        (&&::laravel_inertia_typed::__private::Probe::<#ident>::new()).schema()
                    }
                    schema
                },
                location: ::core::concat!(::core::file!(), ":", ::core::line!()),
            }
        }
    }
}

fn expand_marker(
    input: &DeriveInput,
    derive: &str,
    kind: TokenStream2,
) -> syn::Result<TokenStream2> {
    let fields = named_fields(input, derive)?;
    reject_renames(input, fields)?;
    let ident = &input.ident;
    let trait_ident = format_ident!("{derive}");
    let registration = registration(ident, &kind);
    Ok(quote! {
        impl ::laravel_inertia_typed::#trait_ident for #ident {}
        #registration
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Later {
    Deferred,
    Lazy,
}

fn expand_page(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let fields = named_fields(input, "InertiaPage")?;
    reject_renames(input, fields)?;
    let ident = &input.ident;

    let mut component: Option<LitStr> = None;
    for attr in input
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("page"))
    {
        let lit: LitStr = attr.parse_args()?;
        validate_component(&lit)?;
        if component.replace(lit).is_some() {
            return Err(Error::new(attr.span(), "a page names one component"));
        }
    }
    let Some(component) = component else {
        return Err(Error::new(
            ident.span(),
            "name the page component with `#[page(\"Users/Show\")]`: the path of its file under `resources/js/pages`, without the extension",
        ));
    };

    let mut keys = Vec::new();
    let mut later_names = Vec::new();
    let mut later_fields = Vec::new();
    for field in &fields.named {
        let mut later = None;
        for attr in field
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident("page"))
        {
            attr.parse_nested_meta(|meta| {
                later = Some(if meta.path.is_ident("deferred") {
                    Later::Deferred
                } else if meta.path.is_ident("lazy") {
                    Later::Lazy
                } else {
                    return Err(meta.error("expected `#[page(deferred)]` or `#[page(lazy)]`"));
                });
                Ok(())
            })?;
        }

        let field_ident = field
            .ident
            .as_ref()
            .ok_or_else(|| Error::new(field.span(), "expected a named field"))?;
        let wrapper = last_segment(&field.ty).map(|segment| segment.ident.to_string());
        let expected = match later {
            Some(Later::Deferred) => "Deferred",
            Some(Later::Lazy) => "Lazy",
            None => {
                if let Some(wrapper @ ("Deferred" | "Lazy")) = wrapper.as_deref() {
                    return Err(Error::new(
                        field.ty.span(),
                        format!(
                            "mark this field `#[page({})]`",
                            wrapper.to_ascii_lowercase()
                        ),
                    ));
                }
                continue;
            }
        };
        if wrapper.as_deref() != Some(expected) {
            return Err(Error::new(
                field.ty.span(),
                format!(
                    "a `#[page({})]` field has the type `{expected}<T>`",
                    expected.to_ascii_lowercase()
                ),
            ));
        }

        let flags = serde_flags(&field.attrs)?;
        match later {
            Some(Later::Deferred) if !(flags.skip_serializing && flags.default) => {
                return Err(Error::new(
                    field_ident.span(),
                    "add `#[serde(skip_serializing, default)]`: serde leaves a deferred field out, and ts-rs exports it as an optional key",
                ));
            }
            Some(Later::Lazy) if !flags.skip_serializing || flags.default => {
                return Err(Error::new(
                    field_ident.span(),
                    "add `#[serde(skip_serializing)]`, without `default`: serde leaves a lazy field out, and ts-rs exports it as a required key",
                ));
            }
            _ => {}
        }

        let name = field_ident.to_string();
        let name = name.strip_prefix("r#").unwrap_or(&name).to_owned();
        let constant = format_ident!("{}", name.to_ascii_uppercase(), span = field_ident.span());
        let ty = &field.ty;
        let doc =
            format!("The key of the `{name}` prop, for `TypedPage::defer` or `TypedPage::lazy`.");
        keys.push(quote! {
            #[doc = #doc]
            pub const #constant: ::laravel_inertia_typed::Key<Self, #ty> = ::laravel_inertia_typed::Key::__new(#name);
        });
        later_names.push(name);
        later_fields.push(field_ident.clone());
    }

    let registration = registration(
        ident,
        &quote!(Page(<#ident as ::laravel_inertia_typed::InertiaPage>::COMPONENT)),
    );
    let keys = (!keys.is_empty()).then(|| quote!(impl #ident { #(#keys)* }));

    Ok(quote! {
        impl ::laravel_inertia_typed::InertiaPage for #ident {
            const COMPONENT: &'static str = #component;
            const LATER_KEYS: &'static [&'static str] = &[#(#later_names),*];

            fn __touch_later_fields(&self) {
                #(let _ = &self.#later_fields;)*
            }
        }
        #keys
        #registration
    })
}

fn validate_component(lit: &LitStr) -> syn::Result<()> {
    let value = lit.value();
    let valid = !value.is_empty()
        && value.split('/').all(|segment| {
            !segment.is_empty()
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        });
    if valid {
        Ok(())
    } else {
        Err(Error::new(
            lit.span(),
            "a page component is a path such as `Users/Show`: letters, digits, `_` and `-`, separated by `/`, without an extension",
        ))
    }
}

fn expand_route_params(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let fields = named_fields(input, "RouteParams")?;
    reject_renames(input, fields)?;
    let ident = &input.ident;
    let entries = fields.named.iter().map(|field| {
        let name = field
            .ident
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_default();
        let ty = &field.ty;
        quote_spanned! {ty.span()=>
            (#name, <#ty as ::laravel_inertia_typed::RouteParam>::param(cfg))
        }
    });
    Ok(quote! {
        impl ::laravel_inertia_typed::RouteParams for #ident {
            fn shape(cfg: &::laravel_inertia_typed::ts_rs::Config) -> ::laravel_inertia_typed::ParamsShape {
                ::laravel_inertia_typed::ParamsShape::Struct(::std::vec![#(#entries),*])
            }
        }
    })
}

fn last_segment(ty: &Type) -> Option<&syn::PathSegment> {
    match ty {
        Type::Path(path) if path.qself.is_none() => path.path.segments.last(),
        Type::Group(group) => last_segment(&group.elem),
        Type::Paren(paren) => last_segment(&paren.elem),
        _ => None,
    }
}

/// The single type argument of `Name<T>`, or an error naming the extractor.
fn single_argument(segment: &syn::PathSegment, span: Span) -> syn::Result<&Type> {
    if let PathArguments::AngleBracketed(arguments) = &segment.arguments
        && let [GenericArgument::Type(ty)] = arguments.args.iter().collect::<Vec<_>>().as_slice()
    {
        if matches!(ty, Type::Infer(_)) {
            return Err(Error::new(
                ty.span(),
                format!("#[typed_route] needs `{}<T>` spelled out", segment.ident),
            ));
        }
        return Ok(ty);
    }
    Err(Error::new(
        span,
        format!(
            "#[typed_route] can't read `{}` without one type argument",
            segment.ident
        ),
    ))
}

fn expand_route(item: ItemFn) -> syn::Result<TokenStream2> {
    let sig = &item.sig;
    if sig.asyncness.is_none() {
        return Err(Error::new(
            sig.fn_token.span(),
            "#[typed_route] needs an `async fn` handler",
        ));
    }
    if !sig.generics.params.is_empty() {
        return Err(Error::new(
            sig.generics.span(),
            "#[typed_route] can't record a generic handler",
        ));
    }

    let mut params: Option<&Type> = None;
    let mut input: Option<&Type> = None;
    for argument in &sig.inputs {
        let FnArg::Typed(argument) = argument else {
            return Err(Error::new(
                argument.span(),
                "#[typed_route] needs a free function: `route:list` names methods by their type, which the attribute can't see",
            ));
        };
        let ty = &*argument.ty;
        if let Type::ImplTrait(_) = ty {
            return Err(Error::new(
                ty.span(),
                "#[typed_route] can't read an `impl Trait` argument",
            ));
        }
        let Some(segment) = last_segment(ty) else {
            continue;
        };
        match segment.ident.to_string().as_str() {
            "Params" => {
                if params
                    .replace(single_argument(segment, ty.span())?)
                    .is_some()
                {
                    return Err(Error::new(ty.span(), "a handler takes one `Params<T>`"));
                }
            }
            "Valid" => {
                if input
                    .replace(single_argument(segment, ty.span())?)
                    .is_some()
                {
                    return Err(Error::new(ty.span(), "a handler takes one `Valid<T>`"));
                }
            }
            extractor @ ("Json" | "Form" | "ValidRequest") => {
                return Err(Error::new(
                    ty.span(),
                    format!(
                        "#[typed_route] types request bodies through `Valid<T>` only, not `{extractor}<T>`: use `Valid<T>` with a `FormInput`, or remove #[typed_route]"
                    ),
                ));
            }
            "Option" | "Result" => {
                if let Ok(inner) = single_argument(segment, ty.span())
                    && let Some(inner) = last_segment(inner)
                    && matches!(inner.ident.to_string().as_str(), "Params" | "Valid")
                {
                    return Err(Error::new(
                        ty.span(),
                        format!(
                            "#[typed_route] can't type an optional `{}`: take it directly",
                            inner.ident
                        ),
                    ));
                }
            }
            _ => {}
        }
    }

    let page = match &sig.output {
        ReturnType::Default => None,
        ReturnType::Type(_, ty) => page_type(ty)?,
    };

    let name = sig.ident.to_string();
    let ident = &sig.ident;
    let params = match params {
        Some(ty) => {
            quote_spanned!(ty.span()=> ::core::option::Option::Some(::laravel_inertia_typed::__private::params::<#ty>))
        }
        None => quote!(::core::option::Option::None),
    };
    let (input, input_check) = match input {
        Some(ty) => (
            quote_spanned!(ty.span()=> ::core::option::Option::Some(::laravel_inertia_typed::__private::ts_name::<#ty>)),
            quote_spanned! {ty.span()=>
                const _: fn() = || {
                    fn form_input<T: ::laravel_inertia_typed::FormInput>() {}
                    form_input::<#ty>();
                };
            },
        ),
        None => (quote!(::core::option::Option::None), quote!()),
    };
    let page = match page {
        Some(ty) => {
            quote_spanned!(ty.span()=> ::core::option::Option::Some(<#ty as ::laravel_inertia_typed::InertiaPage>::COMPONENT))
        }
        None => quote!(::core::option::Option::None),
    };

    let registration = quote! {
        #input_check
        ::laravel_inertia_typed::__private::inventory::submit! {
            ::laravel_inertia_typed::__private::RouteEntry {
                handler: ::core::concat!(::core::module_path!(), "::", #name),
                routes: |table| table.handled_by(#ident).cloned().collect(),
                params: #params,
                input: #input,
                page: #page,
                location: ::core::concat!(::core::file!(), ":", ::core::line!()),
            }
        }
    };
    // Next to the function, not inside it: a parameter binding may shadow the function's name.
    Ok(quote! {
        #item
        const _: () = { #registration };
    })
}

/// The `P` of a `TypedPage<P>` return type, directly or inside a `Result`. Returning the untyped
/// `Page` is an error, because the route's page would be unknown.
fn page_type(ty: &Type) -> syn::Result<Option<&Type>> {
    let Some(segment) = last_segment(ty) else {
        return Ok(None);
    };
    match segment.ident.to_string().as_str() {
        "TypedPage" => single_argument(segment, ty.span()).map(Some),
        "Page" => Err(Error::new(
            ty.span(),
            "a #[typed_route] handler returns `TypedPage<P>` from `page(..)`, so its page is typed",
        )),
        "Result" => match &segment.arguments {
            PathArguments::AngleBracketed(arguments) => match arguments.args.first() {
                Some(GenericArgument::Type(ok)) => page_type(ok),
                _ => Ok(None),
            },
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}
