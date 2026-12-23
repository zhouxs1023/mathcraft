//! Conservative `ThermophysicalData` package surface.
//!
//! Thermophysical property databases carry units and reference-state metadata
//! the calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `ThermophysicalData` package.
pub const COMMANDS: &[&str] = &[
    "ThermophysicalData",
    "VaporPressure",
    "HeatCapacity",
    "Enthalpy",
    "Entropy",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}