//! Maple's `psqrt` and `proot` polynomial roots.
//!
//! Both commands answer with a polynomial when the input is an exact power,
//! and with a marker name when it is not:
//!
//! ```text
//! psqrt(x^2+2*x*y+y^2)              -> x+y
//! psqrt(9*x^2+12*x*y+4*y^2)         -> 3*x+2*y
//! psqrt(x^2-y^2)                    -> _NOSQRT
//! proot(x^3+3*x^2+3*x+1, 3)         -> x+1
//! proot(81*x^4+108*x^3+54*x^2+12*x+1, 4) -> 3*x+1
//! proot(x+y, 3)                     -> _NOROOT
//! ```
//!
//! [`SparsePoly::nth_root`] does the work over the rationals. A non-polynomial
//! input is reported with the same marker rather than left unevaluated.

use crate::symbolic::expand;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::poly::SparsePoly;
use crate::symbolic::value::Value;

/// Dispatches `psqrt(p)` and `proot(p, n)`.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match (name, children) {
        ("psqrt", [argument]) => Some(psqrt(argument)),
        ("proot", [argument, exponent]) => Some(proot(argument, exponent)),
        _ => None,
    }
}

fn psqrt(argument: &Term) -> Term {
    let Some(poly) = polynomial(argument) else {
        return marker("_NOSQRT");
    };
    match poly.nth_root(2) {
        Some(root) => format_root(root.to_term()),
        None => marker("_NOSQRT"),
    }
}

fn proot(argument: &Term, exponent: &Term) -> Term {
    let Some(n) = exponent_value(exponent) else {
        return marker("_NOROOT");
    };
    let Some(poly) = polynomial(argument) else {
        return marker("_NOROOT");
    };
    match poly.nth_root(n) {
        Some(root) => format_root(root.to_term()),
        None => marker("_NOROOT"),
    }
}

/// The positive integer `n` of `proot(p, n)`.
fn exponent_value(term: &Term) -> Option<u32> {
    let Value::Exact(value) = collapse(term).ok().flatten()? else {
        return None;
    };
    if value.den != 1 || value.num < 1 {
        return None;
    }
    u32::try_from(value.num).ok().filter(|n| *n <= 1024)
}

/// Reads the argument as a rational-coefficient polynomial. An expanded sum
/// carries a printer marker; unwrap it so the polynomial parser sees the sum.
fn polynomial(term: &Term) -> Option<SparsePoly> {
    let term = expand::expanded(term).unwrap_or(term);
    SparsePoly::from_term(term)
}

/// Gives the answer Maple's expansion order (`3*x+2*y`, not `2*y+3*x`).
fn format_root(term: Term) -> Term {
    if matches!(term, Term::Num(_)) {
        term
    } else {
        expand::expand(&term)
    }
}

fn marker(name: &str) -> Term {
    Term::Var(name.to_owned())
}
