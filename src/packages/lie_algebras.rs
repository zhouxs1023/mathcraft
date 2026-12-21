//! Conservative `LieAlgebras` package surface.
//!
//! Lie-algebra constructions need structure-constant tables and representation
//! data the text calculator does not model, so registered calls stay inert
//! instead of guessing an answer.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `LieAlgebras` package.
pub const COMMANDS: &[&str] = &[];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
