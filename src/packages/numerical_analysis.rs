//! Conservative `NumericalAnalysis` package surface.
//!
//! Commands with an existing evaluator delegate to it; the remaining numerical
//! routines stay inert instead of guessing a discretization or step size.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `NumericalAnalysis` package.
pub const COMMANDS: &[&str] = &[
    "Newton",
    "Secant",
    "FixedPointIteration",
    "TrapezoidalRule",
    "SimpsonRule",
    "Romberg",
    "EulerMethod",
    "RungeKutta",
    "AdamsBashforth",
    "BVP",
    "Interpolate",
    "Spline",
    "OrthogonalCollocation",
    "ChebyshevCollocation",
    "LegendreCollocation",
    "SpectralDerivativeMatrix",
];

/// Routes `NumericalAnalysis` commands, reusing existing evaluators where they
/// already exist.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Newton" | "Secant" => crate::symbolic::root_finding::command(name, children),
        "Spline" => crate::symbolic::curve_fitting::command(name, children),
        _ => None,
    }
}
