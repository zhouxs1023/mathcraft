//! Verifies the conservative `Tolerances` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn tolerances_tolerance_stays_unevaluated() {
    assert!(handles("Tolerance"));
    assert!(symbolic("with(Tolerances)").contains("Tolerance"));
    let out = symbolic("Tolerances[Tolerance]()");
    assert!(
        out.starts_with("Tolerances(Tolerance"),
        "unexpected: {out}"
    );
}

#[test]
fn tolerances_plt_stays_unevaluated() {
    assert!(handles("PlusTolerance"));
    assert!(symbolic("with(Tolerances)").contains("PlusTolerance"));
    let out = symbolic("Tolerances[PlusTolerance]()");
    assert!(
        out.starts_with("Tolerances(PlusTolerance"),
        "unexpected: {out}"
    );
}

#[test]
fn tolerances_tpl_stays_unevaluated() {
    assert!(handles("TimesTolerance"));
    assert!(symbolic("with(Tolerances)").contains("TimesTolerance"));
    let out = symbolic("Tolerances[TimesTolerance]()");
    assert!(
        out.starts_with("Tolerances(TimesTolerance"),
        "unexpected: {out}"
    );
}

#[test]
fn tolerances_package_exports_all_requested_commands() {
    let exports = symbolic("with(Tolerances)");
    for name in ["Tolerances", "Tolerance", "PlusTolerance", "TimesTolerance"] {
        assert!(handles(name), "{name} should be owned by Tolerances");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn tolerances_package_is_registered() {
    assert!(handles("Tolerances"));
    assert!(symbolic("with(Tolerances)").starts_with('['));
}