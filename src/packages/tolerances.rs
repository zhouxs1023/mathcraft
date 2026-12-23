//! Conservative `Tolerances` package surface.
//!
//! Numerical tolerance arithmetic carries precision-tracking semantics the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Tolerances` package.
pub const COMMANDS: &[&str] = &[
    "Tolerances",
    "Tolerance",
    "PlusTolerance",
    "TimesTolerance",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}