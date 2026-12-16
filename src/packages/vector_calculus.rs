//! Maple `VectorCalculus` package (partial).
//!
//! Delegates to the symbolic vector-calculus evaluator in
//! [`crate::symbolic::vector_calculus`].

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `VectorCalculus` package.
pub const COMMANDS: &[&str] = &[
    "Gradient",
    "Divergence",
    "Curl",
    "Laplacian",
    "DirectionalDiff",
    "evalVF",
    "CrossProduct",
    "PathInt",
    "LineIntegral",
    "SurfaceIntegral",
    "Flux",
];

/// Routes `VectorCalculus` package commands.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    crate::symbolic::vector_calculus::command(name, children)
}
