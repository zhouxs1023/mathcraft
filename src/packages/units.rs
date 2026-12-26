//! Conservative `Units` package surface.
//!
//! Units and dimensions need a complete unit database and dimensional algebra.
//! The calculator does not model that, so registered calls stay inert instead
//! of guessing a conversion.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Units` package.
pub const COMMANDS: &[&str] = &[
    "Convert",
    "StandardUnits",
    "AddUnit",
    "RemoveUnit",
    "GetDimension",
    "HasDimension",
    "Temperature",
    "Constants",
    "Standard",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
