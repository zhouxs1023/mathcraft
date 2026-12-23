//! Conservative `PolyhedralSets` package surface.
//!
//! Polyhedral geometry (H/V representations, faces, volumes) needs dedicated
//! geometric data structures the calculator does not model, so registered calls
//! stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `PolyhedralSets` package.
pub const COMMANDS: &[&str] = &[
    "Polyhedron",
    "ConvexHull",
    "Intersection",
    "Union",
    "MinkowskiSum",
    "Faces",
    "Vertices",
    "Edges",
    "Facets",
    "IsBounded",
    "IsFullDimensional",
    "Volume",
    "ContainsPoint",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
