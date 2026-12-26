//! Conservative `OrthogonalPolynomials` package surface.
//!
//! A unified orthogonal-polynomial family interface needs three-term recurrence metadata the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `OrthogonalPolynomials` package.
pub const COMMANDS: &[&str] = &[
    "OrthogonalPolynomials",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
