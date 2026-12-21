//! Maple `DifferentialGeometry` package (conservative surface).
//!
//! Registered so package-qualified calls resolve, but commands currently stay
//! unevaluated unless a future conservative evaluator is added.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `DifferentialGeometry` package.
pub const COMMANDS: &[&str] = &[
    "DGsetup",
    "DGinfo",
    "Tensor",
    "CovariantDerivative",
    "Christoffel",
    "RicciTensor",
    "RiemannTensor",
    "Metric",
    "ExteriorDerivative",
    "LieDerivative",
    "Hook",
    "Pullback",
    "Pushforward",
    "Transformation",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
