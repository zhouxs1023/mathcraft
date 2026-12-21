//! Conservative `JSONTools` package surface.
//!
//! JSON calls are registered as package exports but are not decoded or encoded
//! by the text calculator, so they stay unevaluated instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `JSONTools` package.
pub const COMMANDS: &[&str] = &[];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
