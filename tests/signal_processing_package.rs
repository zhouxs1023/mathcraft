//! Verifies the conservative `SignalProcessing` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn signal_processing_resample_stays_unevaluated() {
    assert!(handles("Resample"));
    assert!(symbolic("with(SignalProcessing)").contains("Resample"));
    let out = symbolic("SignalProcessing[Resample]([1,2,3,4], 2)");
    assert!(out.starts_with("SignalProcessing(Resample"), "unexpected: {out}");
}

#[test]
fn signal_processing_package_exports_all_requested_commands() {
    let exports = symbolic("with(SignalProcessing)");
    for name in [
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
    ] {
        assert!(handles(name), "{name} should be owned by SignalProcessing");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn signal_processing_spectrogram_stays_unevaluated() {
    assert!(handles("Spectrogram"));
    assert!(symbolic("with(SignalProcessing)").contains("Spectrogram"));
    let out = symbolic("SignalProcessing[Spectrogram]([1,2,3,4])");
    assert!(
        out.starts_with("SignalProcessing(Spectrogram"),
        "unexpected: {out}"
    );
}

#[test]
fn signal_processing_window_stays_unevaluated() {
    assert!(handles("Window"));
    assert!(symbolic("with(SignalProcessing)").contains("Window"));
    let out = symbolic("SignalProcessing[Window](Hann, 8)");
    assert!(out.starts_with("SignalProcessing(Window"), "unexpected: {out}");
}

#[test]
fn signal_processing_filter_stays_unevaluated() {
    assert!(handles("Filter"));
    assert!(symbolic("with(SignalProcessing)").contains("Filter"));
    let out = symbolic("SignalProcessing[Filter]([1,-1],[1], [1,2,3])");
    assert!(out.starts_with("SignalProcessing(Filter"), "unexpected: {out}");
}

#[test]
fn signal_processing_correlation_stays_unevaluated() {
    assert!(handles("Correlation"));
    assert!(symbolic("with(SignalProcessing)").contains("Correlation"));
    let out = symbolic("SignalProcessing[Correlation]([1,2],[3,4])");
    assert!(
        out.starts_with("SignalProcessing(Correlation"),
        "unexpected: {out}"
    );
}

#[test]
fn signal_processing_convolution_stays_unevaluated() {
    assert!(handles("Convolution"));
    assert!(symbolic("with(SignalProcessing)").contains("Convolution"));
    let out = symbolic("SignalProcessing[Convolution]([1,2],[3,4])");
    assert!(
        out.starts_with("SignalProcessing(Convolution"),
        "unexpected: {out}"
    );
}

#[test]
fn signal_processing_idft_stays_unevaluated() {
    assert!(handles("IDFT"));
    assert!(symbolic("with(SignalProcessing)").contains("IDFT"));
    let out = symbolic("SignalProcessing[IDFT]([1,2,3,4])");
    assert!(out.starts_with("SignalProcessing(IDFT"), "unexpected: {out}");
}

#[test]
fn signal_processing_dft_stays_unevaluated() {
    assert!(handles("DFT"));
    assert!(symbolic("with(SignalProcessing)").contains("DFT"));
    let out = symbolic("SignalProcessing[DFT]([1,2,3,4])");
    assert!(out.starts_with("SignalProcessing(DFT"), "unexpected: {out}");
}

#[test]
fn signal_processing_ifft_stays_unevaluated() {
    assert!(handles("IFFT"));
    assert!(symbolic("with(SignalProcessing)").contains("IFFT"));
    let out = symbolic("SignalProcessing[IFFT]([1,2,3,4])");
    assert!(out.starts_with("SignalProcessing(IFFT"), "unexpected: {out}");
}

#[test]
fn signal_processing_fft_stays_unevaluated() {
    assert!(handles("FFT"));
    assert!(symbolic("with(SignalProcessing)").contains("FFT"));
    let out = symbolic("SignalProcessing[FFT]([1,2,3,4])");
    assert!(out.starts_with("SignalProcessing(FFT"), "unexpected: {out}");
}

#[test]
fn signal_processing_package_is_registered() {
    assert!(handles("SignalProcessing"));
    assert!(symbolic("with(SignalProcessing)").starts_with('['));
}
