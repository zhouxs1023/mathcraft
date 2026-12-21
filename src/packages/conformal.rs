//! Conservative `conformal` package surface.
//!
//! Conformal maps need complex analytic constructors the text calculator does
//! not model, so registered calls stay inert instead of guessing a mapping.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `conformal` package.
pub const COMMANDS: &[&str] = &[
    "ConformalMap",
    "SchwarzChristoffel",
    "DiskMap",
    "HalfPlaneMap",
    "PolygonMap",
    "MapEvaluation",
    "DerivativeMap",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
