//! Conservative `HopfAlgebras` package surface.
//!
//! Combinatorial Hopf algebras need coalgebraic structures the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `HopfAlgebras` package.
pub const COMMANDS: &[&str] = &[
    "HopfAlgebras",
    "Coproduct",
    "Antipode",
    "Product",
    "PrimitiveElements",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
