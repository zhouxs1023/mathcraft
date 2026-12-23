//! Verifies the conservative `Wavelets` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn wavelets_wavelet_filter_bank_stays_unevaluated() {
    assert!(handles("WaveletFilterBank"));
    assert!(symbolic("with(Wavelets)").contains("WaveletFilterBank"));
    let out = symbolic("Wavelets[WaveletFilterBank](DaubechiesWavelet, 4)");
    assert!(
        out.starts_with("Wavelets(WaveletFilterBank"),
        "unexpected: {out}"
    );
}

#[test]
fn wavelets_coiflet_wavelet_stays_unevaluated() {
    assert!(handles("CoifletWavelet"));
    assert!(symbolic("with(Wavelets)").contains("CoifletWavelet"));
    let out = symbolic("Wavelets[CoifletWavelet](3)");
    assert!(
        out.starts_with("Wavelets(CoifletWavelet"),
        "unexpected: {out}"
    );
}

#[test]
fn wavelets_symlet_wavelet_stays_unevaluated() {
    assert!(handles("SymletWavelet"));
    assert!(symbolic("with(Wavelets)").contains("SymletWavelet"));
    let out = symbolic("Wavelets[SymletWavelet](4)");
    assert!(
        out.starts_with("Wavelets(SymletWavelet"),
        "unexpected: {out}"
    );
}

#[test]
fn wavelets_daubechies_wavelet_stays_unevaluated() {
    assert!(handles("DaubechiesWavelet"));
    assert!(symbolic("with(Wavelets)").contains("DaubechiesWavelet"));
    let out = symbolic("Wavelets[DaubechiesWavelet](4)");
    assert!(
        out.starts_with("Wavelets(DaubechiesWavelet"),
        "unexpected: {out}"
    );
}

#[test]
fn wavelets_haar_wavelet_stays_unevaluated() {
    assert!(handles("HaarWavelet"));
    assert!(symbolic("with(Wavelets)").contains("HaarWavelet"));
    let out = symbolic("Wavelets[HaarWavelet](1)");
    assert!(out.starts_with("Wavelets(HaarWavelet"), "unexpected: {out}");
}

#[test]
fn wavelets_threshold_stays_unevaluated() {
    assert!(handles("Threshold"));
    assert!(symbolic("with(Wavelets)").contains("Threshold"));
    let out = symbolic("Wavelets[Threshold]([1,2,3,4], 0.5)");
    assert!(out.starts_with("Wavelets(Threshold"), "unexpected: {out}");
}

#[test]
fn wavelets_wavelet_coefficients_stays_unevaluated() {
    assert!(handles("WaveletCoefficients"));
    assert!(symbolic("with(Wavelets)").contains("WaveletCoefficients"));
    let out = symbolic("Wavelets[WaveletCoefficients]([1,2,3,4], HaarWavelet)");
    assert!(
        out.starts_with("Wavelets(WaveletCoefficients"),
        "unexpected: {out}"
    );
}

#[test]
fn wavelets_inverse_discrete_wavelet_transform_stays_unevaluated() {
    assert!(handles("InverseDiscreteWaveletTransform"));
    assert!(symbolic("with(Wavelets)").contains("InverseDiscreteWaveletTransform"));
    let out = symbolic("Wavelets[InverseDiscreteWaveletTransform]([1,2], HaarWavelet, 1)");
    assert!(
        out.starts_with("Wavelets(InverseDiscreteWaveletTransform"),
        "unexpected: {out}"
    );
}

#[test]
fn wavelets_discrete_wavelet_transform_stays_unevaluated() {
    assert!(handles("DiscreteWaveletTransform"));
    assert!(symbolic("with(Wavelets)").contains("DiscreteWaveletTransform"));
    let out = symbolic("Wavelets[DiscreteWaveletTransform]([1,2,3,4], HaarWavelet, 1)");
    assert!(
        out.starts_with("Wavelets(DiscreteWaveletTransform"),
        "unexpected: {out}"
    );
}

#[test]
fn wavelets_package_exports_all_requested_commands() {
    let exports = symbolic("with(Wavelets)");
    for name in [
        "DiscreteWaveletTransform",
        "InverseDiscreteWaveletTransform",
        "WaveletCoefficients",
        "Threshold",
        "HaarWavelet",
        "DaubechiesWavelet",
        "SymletWavelet",
        "CoifletWavelet",
        "WaveletFilterBank",
    ] {
        assert!(handles(name), "{name} should be owned by Wavelets");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn wavelets_package_is_registered() {
    assert!(handles("Wavelets"));
    assert!(symbolic("with(Wavelets)").starts_with('['));
}
