//! Conservative `SpatialGraphs` package surface.
//!
//! Spatial graph algorithms carry geometric embedding semantics the calculator
//! does not model, so registered calls stay inert instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `SpatialGraphs` package.
pub const COMMANDS: &[&str] = &[
    "SpatialGraphs",
    "SpatialGraph",
    "GeographicGraph",
    "DistanceGraph",
    "NearestNeighbourGraph",
    "SpatialEmbedding",
    "GeographicDistance",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}