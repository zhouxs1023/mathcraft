//! Conservative `KnotTheory` package surface.
//!
//! Knot invariants need diagram and bracket calculations the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `KnotTheory` package.
pub const COMMANDS: &[&str] = &[
    "KnotTheory",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
