//! Verifies the conservative `AudioTools` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn audio_tools_audio_tools_stays_unevaluated() {
    assert!(handles("AudioTools"));
    assert!(symbolic("with(AudioTools)").contains("AudioTools"));
    let out = symbolic("AudioTools[AudioTools]()");
    assert!(out.starts_with("AudioTools(AudioTools"), "unexpected: {out}");
}

#[test]
fn audio_tools_read_audio_stays_unevaluated() {
    assert!(handles("ReadAudio"));
    assert!(symbolic("with(AudioTools)").contains("ReadAudio"));
    let out = symbolic("AudioTools[ReadAudio](f)");
    assert!(out.starts_with("AudioTools(ReadAudio"), "unexpected: {out}");
}

#[test]
fn audio_tools_write_audio_stays_unevaluated() {
    assert!(handles("WriteAudio"));
    assert!(symbolic("with(AudioTools)").contains("WriteAudio"));
    let out = symbolic("AudioTools[WriteAudio](a, f)");
    assert!(out.starts_with("AudioTools(WriteAudio"), "unexpected: {out}");
}

#[test]
fn audio_tools_audio_stays_unevaluated() {
    assert!(handles("Audio"));
    assert!(symbolic("with(AudioTools)").contains("Audio"));
    let out = symbolic("AudioTools[Audio](data)");
    assert!(out.starts_with("AudioTools(Audio"), "unexpected: {out}");
}

#[test]
fn audio_tools_sample_rate_stays_unevaluated() {
    assert!(handles("SampleRate"));
    assert!(symbolic("with(AudioTools)").contains("SampleRate"));
    let out = symbolic("AudioTools[SampleRate](a)");
    assert!(out.starts_with("AudioTools(SampleRate"), "unexpected: {out}");
}

#[test]
fn audio_tools_mono_to_stereo_stays_unevaluated() {
    assert!(handles("MonoToStereo"));
    assert!(symbolic("with(AudioTools)").contains("MonoToStereo"));
    let out = symbolic("AudioTools[MonoToStereo](a)");
    assert!(out.starts_with("AudioTools(MonoToStereo"), "unexpected: {out}");
}

#[test]
fn audio_tools_stereo_to_mono_stays_unevaluated() {
    assert!(handles("StereoToMono"));
    assert!(symbolic("with(AudioTools)").contains("StereoToMono"));
    let out = symbolic("AudioTools[StereoToMono](a)");
    assert!(out.starts_with("AudioTools(StereoToMono"), "unexpected: {out}");
}

#[test]
fn audio_tools_audio_spectrum_stays_unevaluated() {
    assert!(handles("AudioSpectrum"));
    assert!(symbolic("with(AudioTools)").contains("AudioSpectrum"));
    let out = symbolic("AudioTools[AudioSpectrum](a)");
    assert!(out.starts_with("AudioTools(AudioSpectrum"), "unexpected: {out}");
}

#[test]
fn audio_tools_envelope_stays_unevaluated() {
    assert!(handles("Envelope"));
    assert!(symbolic("with(AudioTools)").contains("Envelope"));
    let out = symbolic("AudioTools[Envelope](a)");
    assert!(out.starts_with("AudioTools(Envelope"), "unexpected: {out}");
}

#[test]
fn audio_tools_package_exports_all_requested_commands() {
    let exports = symbolic("with(AudioTools)");
    for name in [
        "AudioTools",
        "ReadAudio",
        "WriteAudio",
        "Audio",
        "SampleRate",
        "MonoToStereo",
        "StereoToMono",
        "AudioSpectrum",
        "Envelope",
    ] {
        assert!(handles(name), "{name} should be owned by AudioTools");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn audio_tools_package_is_registered() {
    assert!(handles("AudioTools"));
    assert!(symbolic("with(AudioTools)").starts_with('['));
}
