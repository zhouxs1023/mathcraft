//! Conservative `RationalNormalForms` package surface.
//!
//! Rational normal form algorithms carry structural invariants the calculator
//! does not model, so registered calls stay inert instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `RationalNormalForms` package.
pub const COMMANDS: &[&str] = &[
    "RationalNormalForms",
    "RationalCanonicalForm",
    "HermiteForm",
    "RothsteinTrager",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}