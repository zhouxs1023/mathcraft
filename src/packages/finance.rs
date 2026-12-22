//! Conservative `Finance` package surface.
//!
//! Financial pricing and cash-flow routines depend on conventions (day count,
//! compounding, yield quoting) that the calculator does not model, so
//! registered calls stay inert instead of guessing a number.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Finance` package.
pub const COMMANDS: &[&str] = &[
    "PresentValue",
    "FutureValue",
    "Annuity",
    "Rate",
    "NPV",
    "IRR",
    "BondPrice",
    "BondYield",
    "BlackScholes",
    "Delta",
    "Gamma",
    "Vega",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
