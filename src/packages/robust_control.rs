//! Conservative `RobustControl` package surface.
//!
//! H-infinity synthesis and structured singular value (mu) analysis need
//! uncertain system models the calculator does not model, so registered calls
//! stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `RobustControl` package.
pub const COMMANDS: &[&str] = &["HInfinity", "MuAnalysis"];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
