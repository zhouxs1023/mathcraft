//! Conservative `AudioTools` package surface.
//!
//! Audio loading, transforms, and analysis carry binary/signal semantics the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `AudioTools` package.
pub const COMMANDS: &[&str] = &[
    "AudioTools",
    "ReadAudio",
    "WriteAudio",
    "Audio",
    "SampleRate",
    "MonoToStereo",
    "StereoToMono",
    "AudioSpectrum",
    "Envelope",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
