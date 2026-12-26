//! Conservative `IntegerRelations` package surface.
//!
//! Integer-relation detection and lattice reduction need dedicated exact algorithms the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `IntegerRelations` package.
pub const COMMANDS: &[&str] = &[
    "IntegerRelations",
    "LatticeReduce",
    "PSLQ",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
