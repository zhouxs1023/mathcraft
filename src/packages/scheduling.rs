//! Conservative `Scheduling` package surface.
//!
//! Scheduling optimization needs discrete search and Gantt-chart rendering the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Scheduling` package.
pub const COMMANDS: &[&str] = &[
    "Scheduling",
    "JobShop",
    "FlowShop",
    "Makespan",
    "SchedulePlot",
    "ResourceConstraint",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
