//! Maple `PDEtools` package (partial).
//!
//! Exposes PDE helper commands via the package registry.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `PDEtools` package.
pub const COMMANDS: &[&str] = &[
    "dchange",
    "pdsolve",
    "pdetest",
    "separability",
    "SeparationVariables",
    "InvariantSolutions",
    "Symmetry",
    "Infinitesimals",
    "ReducedPDE",
    "ConsistencyTest",
    "EulerLagrange",
    "DivergenceLagrange",
    "LaplacePDE",
    "WavePDE",
    "HeatPDE",
    "PolynomialSolutions",
    "ConservedCurrents",
    "ConservedCurrentTest",
    "PDEplot",
    "NumericPDE",
    "PDEtools:-NumericPDE",
];

/// Routes `PDEtools` commands.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    crate::symbolic::odetools::command(name, children)
}
