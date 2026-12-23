//! Conservative `DynamicSystems` package surface.
//!
//! Control-system models, frequency plots and controller synthesis need system
//! objects and response data the calculator does not model, so registered calls
//! stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `DynamicSystems` package.
pub const COMMANDS: &[&str] = &[
    "StateSpace",
    "TransferFunction",
    "BodePlot",
    "NyquistPlot",
    "NicholsPlot",
    "StepResponse",
    "ImpulseResponse",
    "PID",
    "Feedback",
    "Pole",
    "Zero",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
