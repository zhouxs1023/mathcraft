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
