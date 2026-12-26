//! Conservative `Interval` package surface.
//!
//! Interval arithmetic carries guaranteed enclosure semantics the calculator
//! does not model, so registered calls stay inert instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Interval` package.
pub const COMMANDS: &[&str] = &[
    "Interval",
    "IntervalBox",
    "IntervalUnion",
    "IntervalIntersection",
    "IntervalContains",
    "IntervalOverlap",
    "IntervalODE",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}