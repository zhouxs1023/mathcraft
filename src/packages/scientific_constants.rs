//! Conservative `ScientificConstants` package surface.
//!
//! Physical-constant databases carry units and CODATA uncertainty metadata the
//! calculator does not model, so registered calls stay inert instead of guessing
//! a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `ScientificConstants` package.
pub const COMMANDS: &[&str] = &[
    "GetConstant",
    "ConstantName",
    "GetError",
    "PlanckConstant",
    "SpeedOfLight",
    "GravitationalConstant",
    "BoltzmannConstant",
    "ElementaryCharge",
    "AvogadroConstant",
    "MolarGasConstant",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
