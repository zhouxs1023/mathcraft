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
pub mod special_fn;
pub mod statistics;
pub mod value;

pub use expand::{expand, expanded};
pub use pipeline::{EvalError, Term, evaluate};
pub use render::{format_value, render};
pub use special_fn::{
    appell_f1, chebyshev_t, chebyshev_u, dirac, elliptic_e, elliptic_e_incomplete, elliptic_f,
    elliptic_k, elliptic_pi, erfi, fresnel_c, fresnel_s, gegenbauer_c, heaviside, hermite_h,
    hypergeom, jacobi_am, jacobi_cn, jacobi_p, jacobi_sn, jacobi_theta1, jacobi_theta2,
    jacobi_theta3, jacobi_theta4, laguerre_l, lambert_w, legendre_p, legendre_q, lerch_phi,
    ln_gamma, pochhammer,
};
pub use statistics::{
    Binomial, Exponential, Normal, Poisson, RandomVariable, UniformDist, cdf, histogram, mean,
    median, mode, pdf, quantile, random_variable, sample, standard_deviation, variance,
};
pub mod plot;
pub mod sequence;
pub mod control_flow;
pub mod packages;
pub use packages::{Matrix, Vector, Gradient, ODE, PDE, Group, Combinatorics, NumberTheory, Graph, Polynomial, StringTools, ListTools, AdvancedPlot, Financial, Unit, Image, Array, CurveFit, Slode, PartialOrder, PolyhedralSet, PhysicsObject, LinearOpt, NonlinearOpt};
pub use control_flow::{IfBranch, ForLoop, WhileLoop, Procedure, Return, Break, Next, type_check, whattype, eval_expr, evalf_expr, evalc_expr, print_expr, lprint_expr, error_raise};
pub use sequence::{nops, op, seq, map, select, remove, add, zip, sort, member, subs};
pub use plot::{
    Animate, ImplicitPlot, ListPlot, Plot2D, Plot3D, PointPlot, SpaceCurve, animate, implicitplot,
    listplot, plot, plot3d, pointplot, spacecurve,
};
pub use value::{Rat, Value};
