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
//! | [`evalhf`] | hardware-float support queries |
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

pub mod absolute_factor;
pub mod assumptions;
pub mod berlekamp;
pub mod bigfloat;
pub mod builtins;
pub mod calculus;
pub mod chrem;
pub mod collect;
pub mod combine;
pub mod convert;
pub mod diff;
pub mod evalhf;
pub mod expand;
pub mod fsolve;
pub mod extrema;
pub mod factor;
pub mod factors;
pub mod gcd;
pub mod help;
pub mod identity;
pub mod int;
pub mod interface;
pub mod inttrans;
pub mod legendre;
pub mod linear_algebra;
pub mod modp1;
pub mod modp2;
pub mod curve_fitting;
pub mod normal;
pub mod numapprox;
pub mod numerical;
pub mod odetools;
pub mod optimization;
pub mod orthopoly;
pub mod pipeline;
pub mod poly;
pub mod groebner;
pub mod random;
mod poly_gcd;
mod poly_root;
mod realroot;
mod roots;
pub mod root_finding;
pub mod regular_chains;
pub mod render;
pub mod simplify;
pub mod simplify_options;
pub mod source;
pub mod special_fn;
pub mod statistics;
pub mod trig;
pub mod types;
pub mod userproc;
pub mod value;
pub mod vector_calculus;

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
pub mod control_flow;
pub mod data_structures;
pub mod plot;
pub mod plotcmd;
pub mod sequence;
pub use control_flow::{
    Break, ForLoop, IfBranch, Next, Procedure, Return, WhileLoop, error_raise, eval_expr,
    evalc_expr, evalf_expr, lprint_expr, print_expr, type_check, whattype,
};
pub use plot::{
    Animate, ImplicitPlot, ListPlot, Plot2D, Plot3D, PointPlot, SpaceCurve, animate, implicitplot,
    listplot, plot, plot3d, pointplot, spacecurve,
};
pub use sequence::{add, map, member, nops, op, remove, select, seq, sort, subs, zip};
pub use value::{Rat, Value};
