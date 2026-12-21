//! Conservative `Export` package surface.
//!
//! The text calculator does not write files, so export requests stay inert
//! rather than guessing at a destination or format.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Export` package.
pub const COMMANDS: &[&str] = &["Export"];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
