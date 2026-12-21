//! Conservative `XMLTools` package surface.
//!
//! XML calls are registered as package exports but are not parsed or built by
//! the text calculator, so they stay unevaluated instead of guessing a tree.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `XMLTools` package.
pub const COMMANDS: &[&str] = &[];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
