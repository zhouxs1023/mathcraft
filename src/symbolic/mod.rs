//! Maple-style calculator engine.
//!
//! These are the layers behind the `mathcraft-calc` binary, kept in the library so
//! they can be unit-tested and reused:
//!
//! | Module | Layer |
//! |--------|-------|
//! | [`source`] | Unicode folding, implicit multiplication, factorial, radicals |
//! | [`pipeline`] | text -> DAG -> [`Term`], plus the numeric [`collapse`] |
//! | [`value`] | exact rational arithmetic with a float fallback |
//! | [`builtins`] | the built-in function library |
//! | [`expand`] | distributing products over sums |
//! | [`simplify`] | like terms, common factors, powers |
//! | [`render`] | Maple-style formatting and precedence printing |
//!
//! ```no_run
//! use mathcraft::symbolic::pipeline::{evaluate, Term};
//! use mathcraft::symbolic::render::render;
//!
//! // Nothing is defined: `1/3` stays exact, `a+2a` simplifies to `3*a`.
//! let no_symbols = |_name: &str| Term::Var("x".to_owned());
//!
//! assert_eq!(render(&evaluate("1/3", no_symbols).expect("parses"), 10), "1/3");
//! assert_eq!(render(&evaluate("a+2a", no_symbols).expect("parses"), 10), "3*a");
//! ```

pub mod bigfloat;
pub mod builtins;
pub mod calculus;
pub mod collect;
pub mod combine;
pub mod convert;
pub mod diff;
pub mod expand;
pub mod factor;
pub mod identity;
pub mod int;
pub mod linear_algebra;
pub mod normal;
pub mod pipeline;
pub mod render;
pub mod simplify;
pub mod source;
pub mod statistics;
pub mod value;

pub use expand::{expand, expanded};
pub use pipeline::{EvalError, Term, evaluate};
pub use render::{format_value, render};
pub use statistics::{cdf, histogram, mean, median, mode, pdf, quantile, random_variable, sample, standard_deviation, variance, Binomial, Exponential, Normal, Poisson, RandomVariable, UniformDist};
pub use value::{Rat, Value};
