//! Conservative `ListTools` package surface.
//!
//! List manipulation utilities operate on Maple lists, which the text
//! calculator does not distinguish from generic sequences, so registered
//! calls stay inert instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `ListTools` package.
pub const COMMANDS: &[&str] = &[
    "ListTools",
    "Flatten",
    "Reverse",
    "Rotate",
    "Search",
    "SearchAll",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
