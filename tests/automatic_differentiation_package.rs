//! Verifies the automatic differentiation package surface.
use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn automatic_differentiation_stays_unevaluated() {
    assert!(handles("AutomaticDifferentiation"));
    assert!(symbolic("with(AutomaticDifferentiation)").contains("AutomaticDifferentiation"));
    let out = symbolic("AutomaticDifferentiation[AutomaticDifferentiation]()");
    assert!(
        out.starts_with("AutomaticDifferentiation(AutomaticDifferentiation"),
        "unexpected: {out}"
    );
}

#[test]
fn automatic_differentiation_forward_diff_stays_unevaluated() {
    assert!(handles("ForwardDiff"));
    assert!(symbolic("with(AutomaticDifferentiation)").contains("ForwardDiff"));
    let out = symbolic("AutomaticDifferentiation[ForwardDiff](x^2, x)");
    assert!(
        out.starts_with("AutomaticDifferentiation(ForwardDiff"),
        "unexpected: {out}"
    );
}

#[test]
fn automatic_differentiation_reverse_diff_stays_unevaluated() {
    assert!(handles("ReverseDiff"));
    assert!(symbolic("with(AutomaticDifferentiation)").contains("ReverseDiff"));
    let out = symbolic("AutomaticDifferentiation[ReverseDiff](x^2, x)");
    assert!(
        out.starts_with("AutomaticDifferentiation(ReverseDiff"),
        "unexpected: {out}"
    );
}

#[test]
fn automatic_differentiation_gradient_ad_stays_unevaluated() {
    assert!(handles("GradientAD"));
    assert!(symbolic("with(AutomaticDifferentiation)").contains("GradientAD"));
    let out = symbolic("AutomaticDifferentiation[GradientAD](x^2 + y^2, [x, y])");
    assert!(
        out.starts_with("AutomaticDifferentiation(GradientAD"),
        "unexpected: {out}"
    );
}

#[test]
fn automatic_differentiation_jacobian_ad_stays_unevaluated() {
    assert!(handles("JacobianAD"));
    assert!(symbolic("with(AutomaticDifferentiation)").contains("JacobianAD"));
    let out = symbolic("AutomaticDifferentiation[JacobianAD]([x^2, x*y], [x, y])");
    assert!(
        out.starts_with("AutomaticDifferentiation(JacobianAD"),
        "unexpected: {out}"
    );
}

#[test]
fn automatic_differentiation_hessian_ad_stays_unevaluated() {
    assert!(handles("HessianAD"));
    assert!(symbolic("with(AutomaticDifferentiation)").contains("HessianAD"));
    let out = symbolic("AutomaticDifferentiation[HessianAD](x^2 + x*y, [x, y])");
    assert!(
        out.starts_with("AutomaticDifferentiation(HessianAD"),
        "unexpected: {out}"
    );
}

#[test]
fn automatic_differentiation_exports_all_requested_commands() {
    let exports = symbolic("with(AutomaticDifferentiation)");
    for name in [
        "AutomaticDifferentiation",
        "ForwardDiff",
        "ReverseDiff",
        "GradientAD",
        "JacobianAD",
        "HessianAD",
    ] {
        assert!(handles(name), "{name} should be owned by AutomaticDifferentiation");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}