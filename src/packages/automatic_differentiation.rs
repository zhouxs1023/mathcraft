//! Conservative `AutomaticDifferentiation` package surface.
//!
//! Automatic differentiation operations remain unevaluated during symbolic
//! processing to maintain precision during numeric collapse.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `AutomaticDifferentiation` package.
pub const COMMANDS: &[&str] = &[
    "AutomaticDifferentiation",
    "ForwardDiff",
    "ReverseDiff",
    "GradientAD",
    "JacobianAD",
    "HessianAD",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}