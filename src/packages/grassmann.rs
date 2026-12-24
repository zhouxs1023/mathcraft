//! Conservative `Grassmann` package surface.
//!
//! Exterior and Clifford algebra carry graded commutation semantics the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Grassmann` package.
pub const COMMANDS: &[&str] = &[
    "Grassmann",
    "GrassmannAlgebra",
    "&wedge",
    "HodgeStar",
    "Grade",
    "Contract",
    "Clifford",
    "DualBasis",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
