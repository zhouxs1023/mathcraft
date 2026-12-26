//! Conservative `BooleanNetworks` package surface.
//!
//! Boolean and gene-regulatory networks need state-graph search the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `BooleanNetworks` package.
pub const COMMANDS: &[&str] = &[
    "BooleanNetworks",
    "BooleanNetwork",
    "StateTransitionGraph",
    "Attractors",
    "BasinsOfAttraction",
    "SynchronousUpdate",
    "AsynchronousUpdate",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
