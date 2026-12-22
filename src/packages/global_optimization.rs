//! Conservative `GlobalOptimization` package surface.
//!
//! Global stochastic and multistart optimizers need search strategies and
//! stopping criteria the calculator does not model, so registered calls stay
//! inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `GlobalOptimization` package.
pub const COMMANDS: &[&str] = &[
    "GlobalMinimize",
    "GlobalMaximize",
    "SimulatedAnnealing",
    "GeneticAlgorithm",
    "RandomSearch",
    "Multistart",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
