//! Conservative `TDA` package surface.
//!
//! Topological data analysis needs simplicial-complex homology computations the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `TDA` package.
pub const COMMANDS: &[&str] = &[
    "TDA",
    "VietorisRipsComplex",
    "PersistentHomology",
    "PersistenceDiagram",
    "BottleneckDistance",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
