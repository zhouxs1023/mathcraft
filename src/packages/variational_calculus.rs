//! Conservative `VariationalCalculus` package surface.
//!
//! Variational calculus requires symbolic functionals and Euler-Lagrange
//! solving that the calculator does not model, so registered calls stay inert
//! instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `VariationalCalculus` package.
pub const COMMANDS: &[&str] = &[
    "VariationalCalculus",
    "EulerLagrangeEquation",
    "FirstIntegrals",
    "JacobiEquation",
    "VariationalDerivative",
    "NoetherTheorem",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
