//! Conservative `Fractals` package surface.
//!
//! Iterated fractal maps and escape-time rendering carry visual semantics the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Fractals` package.
pub const COMMANDS: &[&str] = &[
    "Fractals",
    "Mandelbrot",
    "Julia",
    "NewtonFractal",
    "IterateFractal",
    "EscapeTime",
    "FractalPlot",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
