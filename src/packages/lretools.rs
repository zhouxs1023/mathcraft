//! Conservative `LREtools` package surface.
//!
//! Hypergeometric recurrence certificates, operator conversion and recurrence
//! guessing require dedicated recurrence/operator data structures the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `LREtools` package.
pub const COMMANDS: &[&str] = &[
    "IsHypergeometricSolution",
    "HypergeometricSolution",
    "Order",
    "RecurrenceToOperator",
    "OperatorToRecurrence",
    "GuessRecurrence",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
