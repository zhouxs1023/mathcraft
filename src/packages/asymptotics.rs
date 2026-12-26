//! Conservative `Asymptotics` package surface.
//!
//! Asymptotic expansions need symbolic asymptotic scales and saddle-point analysis the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Asymptotics` package.
pub const COMMANDS: &[&str] = &[
    "Asymptotics",
    "Asymptotic",
    "SeriesAsymptotic",
    "LaplaceMethod",
    "MethodOfSteepestDescent",
    "DominantTerm",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
