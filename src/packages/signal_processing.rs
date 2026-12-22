//! Conservative `SignalProcessing` package surface.
//!
//! Signal transforms and filters need sampled-data and numeric kernels that the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `SignalProcessing` package.
pub const COMMANDS: &[&str] = &[
    "FFT",
    "IFFT",
    "DFT",
    "IDFT",
    "Convolution",
    "Correlation",
    "Filter",
    "Window",
    "Spectrogram",
    "Resample",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
