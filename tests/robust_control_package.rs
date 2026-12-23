//! Verifies the conservative `RobustControl` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn robust_control_mu_analysis_stays_unevaluated() {
    assert!(handles("MuAnalysis"));
    assert!(symbolic("with(RobustControl)").contains("MuAnalysis"));
    let out = symbolic("RobustControl[MuAnalysis](M, Delta)");
    assert!(
        out.starts_with("RobustControl(MuAnalysis"),
        "unexpected: {out}"
    );
}

#[test]
fn robust_control_h_infinity_stays_unevaluated() {
    assert!(handles("HInfinity"));
    assert!(symbolic("with(RobustControl)").contains("HInfinity"));
    let out = symbolic("RobustControl[HInfinity](P)");
    assert!(out.starts_with("RobustControl(HInfinity"), "unexpected: {out}");
}

#[test]
fn robust_control_package_exports_all_requested_commands() {
    let exports = symbolic("with(RobustControl)");
    for name in ["HInfinity", "MuAnalysis"] {
        assert!(handles(name), "{name} should be owned by RobustControl");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn robust_control_package_is_registered() {
    assert!(handles("RobustControl"));
    assert!(symbolic("with(RobustControl)").starts_with('['));
}
