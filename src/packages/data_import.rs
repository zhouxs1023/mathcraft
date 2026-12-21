//! Conservative `Import` package surface.
//!
//! The text calculator does not read files, so import requests stay inert
//! rather than guessing at file contents or encodings.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Import` package.
pub const COMMANDS: &[&str] = &["Import"];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
