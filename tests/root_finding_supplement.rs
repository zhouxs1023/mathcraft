//! Verifies the supplemented `RootFinding` command surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn root_finding_contour_stays_unevaluated() {
    assert!(handles("Contour"));
    assert!(symbolic("with(RootFinding)").contains("Contour"));
    let bracket = symbolic("RootFinding[Contour](f(z), z)");
    let module = symbolic("RootFinding:-Contour(f(z), z)");
    assert_eq!(module, bracket);
    assert!(bracket.starts_with("RootFinding(Contour"), "unexpected: {bracket}");
}

#[test]
fn root_finding_package_exports_all_requested_commands() {
    let exports = symbolic("with(RootFinding)");
    for name in [
        "NextZero",
        "AnalyticRoots",
        "PolynomialRoots",
        "IsolateRoot",
        "RootBounding",
        "RealRoots",
        "ComplexRoots",
        "Contour",
    ] {
        assert!(handles(name), "{name} should be owned by RootFinding");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn root_finding_complex_roots_stays_unevaluated() {
    assert!(handles("ComplexRoots"));
    assert!(symbolic("with(RootFinding)").contains("ComplexRoots"));
    let out = symbolic("RootFinding[ComplexRoots](x^2+2, x)");
    assert!(out.starts_with("RootFinding(ComplexRoots"), "unexpected: {out}");
}

#[test]
fn root_finding_real_roots_stays_unevaluated() {
    assert!(handles("RealRoots"));
    assert!(symbolic("with(RootFinding)").contains("RealRoots"));
    let out = symbolic("RootFinding[RealRoots](x^2-2, x)");
    assert!(out.starts_with("RootFinding(RealRoots"), "unexpected: {out}");
}

#[test]
fn root_finding_root_bounding_stays_unevaluated() {
    assert!(handles("RootBounding"));
    assert!(symbolic("with(RootFinding)").contains("RootBounding"));
    let out = symbolic("RootFinding[RootBounding](x^2-2, x)");
    assert!(out.starts_with("RootFinding(RootBounding"), "unexpected: {out}");
}

#[test]
fn root_finding_isolate_root_stays_unevaluated() {
    assert!(handles("IsolateRoot"));
    assert!(symbolic("with(RootFinding)").contains("IsolateRoot"));
    let out = symbolic("RootFinding[IsolateRoot](x^2-2, x)");
    assert!(out.starts_with("RootFinding(IsolateRoot"), "unexpected: {out}");
}

#[test]
fn root_finding_polynomial_roots_stays_unevaluated() {
    assert!(handles("PolynomialRoots"));
    assert!(symbolic("with(RootFinding)").contains("PolynomialRoots"));
    let out = symbolic("RootFinding[PolynomialRoots](x^2-2, x)");
    assert!(
        out.starts_with("RootFinding(PolynomialRoots"),
        "unexpected: {out}"
    );
}

#[test]
fn root_finding_analytic_roots_stays_unevaluated() {
    assert!(handles("AnalyticRoots"));
    assert!(symbolic("with(RootFinding)").contains("AnalyticRoots"));
    let out = symbolic("RootFinding[AnalyticRoots](cos(x), x=0..2)");
    assert!(
        out.starts_with("RootFinding(AnalyticRoots"),
        "unexpected: {out}"
    );
}

#[test]
fn root_finding_next_zero_stays_unevaluated() {
    assert!(handles("NextZero"));
    assert!(symbolic("with(RootFinding)").contains("NextZero"));
    let out = symbolic("RootFinding[NextZero](cos(x), x=0)");
    assert!(out.starts_with("RootFinding(NextZero"), "unexpected: {out}");
}

#[test]
fn root_finding_package_is_registered() {
    assert!(handles("RootFinding"));
    let exports = symbolic("with(RootFinding)");
    for name in ["Bisection", "Newton", "Secant"] {
        assert!(handles(name), "{name} should be owned by RootFinding");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}
