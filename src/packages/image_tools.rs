//! Conservative `ImageTools` package surface.
//!
//! Image loading, transforms, and analysis carry binary/visual semantics the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `ImageTools` package.
pub const COMMANDS: &[&str] = &[
    "ImageTools",
    "ReadImage",
    "WriteImage",
    "Image",
    "ConvertImage",
    "Grayscale",
    "RGBToGray",
    "Blur",
    "EdgeDetect",
    "ResizeImage",
    "RotateImage",
    "Histogram",
    "ThresholdImage",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
