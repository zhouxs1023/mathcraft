//! Conservative `ParametricProblems` package surface.
//!
//! Parametric polynomial system solving carries semi-algebraic set semantics
//! the calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `ParametricProblems` package.
pub const COMMANDS: &[&str] = &[
    "ParametricProblems",
    "CylindricalDecomposition",
    "QuantifierElimination",
    "GenericValues",
    "RealRootClassification",
    "SignConditions",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}