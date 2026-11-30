use ts_rs::{Config, TS};

/// The TypeScript shape of a handler's `Params<T>`, which `routes.ts` joins with the route's
/// URI placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamsShape {
    /// One value, such as `Params<u64>`, for a route with one placeholder.
    Single(Param),
    /// A tuple, such as `Params<(u64, Option<u8>)>`, matched to the placeholders in order, domain
    /// placeholders first.
    Tuple(Vec<Param>),
    /// A struct whose fields name the placeholders.
    Struct(Vec<(&'static str, Param)>),
}

/// One route parameter's TypeScript type, and whether the request may leave it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    /// The TypeScript type, such as `number`.
    pub ts: String,
    /// Whether the parameter is an `Option`, which needs an optional `{name?}` placeholder.
    pub optional: bool,
}

/// A type that `Params<T>` may parse and `#[typed_route]` can describe in TypeScript.
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be typed as route parameters",
    label = "unsupported `Params` type",
    note = "use a scalar (an integer, `String`, `bool` or `char`), an `Option` of one, a tuple of those, or a struct with `#[derive(Deserialize, TS, RouteParams)]`",
    note = "for a newtype of your own, implement `laravel_inertia_typed::RouteScalar` for it"
)]
pub trait RouteParams {
    /// The parameters' shape.
    fn shape(cfg: &Config) -> ParamsShape;
}

/// One route parameter: a [`RouteScalar`] or an `Option` of one.
#[diagnostic::on_unimplemented(
    message = "`{Self}` can't be typed as one route parameter",
    note = "a route parameter is a scalar (an integer, `String`, `bool` or `char`) or an `Option` of one"
)]
pub trait RouteParam {
    /// The parameter's type.
    fn param(cfg: &Config) -> Param;
}

/// A value that fills one URI placeholder. Implement it for newtypes that deserialize from one
/// path segment, such as an ID wrapper.
pub trait RouteScalar: TS {}

macro_rules! scalars {
    ($($t:ty),*) => { $(impl RouteScalar for $t {})* };
}

scalars!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, String, bool, char
);

impl<T: RouteScalar> RouteParam for T {
    fn param(cfg: &Config) -> Param {
        Param {
            ts: T::inline(cfg),
            optional: false,
        }
    }
}

impl<T: RouteScalar> RouteParam for Option<T> {
    fn param(cfg: &Config) -> Param {
        Param {
            ts: T::inline(cfg),
            optional: true,
        }
    }
}

impl<T: RouteParam> RouteParams for T {
    fn shape(cfg: &Config) -> ParamsShape {
        ParamsShape::Single(T::param(cfg))
    }
}

macro_rules! tuples {
    ($(($($t:ident),+)),*) => {
        $(
            impl<$($t: RouteParam),+> RouteParams for ($($t,)+) {
                fn shape(cfg: &Config) -> ParamsShape {
                    ParamsShape::Tuple(vec![$($t::param(cfg)),+])
                }
            }
        )*
    };
}

tuples!(
    (A),
    (A, B),
    (A, B, C),
    (A, B, C, D),
    (A, B, C, D, E),
    (A, B, C, D, E, F)
);
