//! Conservative `Wavelets` package surface.
//!
//! Wavelet transforms, filter banks and thresholding need sampled-data kernels
//! and coefficient structures the calculator does not model, so registered calls
//! stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Wavelets` package.
pub const COMMANDS: &[&str] = &[
    "DiscreteWaveletTransform",
    "InverseDiscreteWaveletTransform",
    "WaveletCoefficients",
    "Threshold",
    "HaarWavelet",
    "DaubechiesWavelet",
    "SymletWavelet",
    "CoifletWavelet",
    "WaveletFilterBank",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
