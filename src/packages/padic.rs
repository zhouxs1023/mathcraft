//! Conservative `p-adic` package surface.
//!
//! p-adic arithmetic needs valuation-based exact representations the calculator
//! does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `p-adic` package.
pub const COMMANDS: &[&str] = &[
    "Padic",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
