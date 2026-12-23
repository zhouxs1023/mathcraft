//! Conservative `DifferentialOperators` package surface.
//!
//! Differential operator algebra carries non-commutative ring semantics the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `DifferentialOperators` package.
pub const COMMANDS: &[&str] = &[
    "DifferentialOperators",
    "DOperator",
    "OperatorMultiply",
    "FactorOperator",
    "FormalSolution",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}