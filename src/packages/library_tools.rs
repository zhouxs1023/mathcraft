//! Conservative `LibraryTools` package surface.
//!
//! Library archive management carries filesystem and persistence semantics the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `LibraryTools` package.
pub const COMMANDS: &[&str] = &[
    "LibraryTools",
    "SaveLibrary",
    "ReadLibrary",
    "Save",
    "Read",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
