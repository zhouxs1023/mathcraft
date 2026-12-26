//! Conservative `BEM` package surface.
//!
//! Boundary-element methods need mesh discretization and boundary integral assembly the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `BEM` package.
pub const COMMANDS: &[&str] = &[
    "BEM",
    "BoundaryElementMatrix",
    "BoundaryCondition",
    "SolveBEM",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
