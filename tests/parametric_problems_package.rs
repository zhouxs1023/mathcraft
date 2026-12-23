//! Verifies the conservative `ParametricProblems` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn parametric_problems_cylindrical_decomposition_stays_unevaluated() {
    assert!(handles("CylindricalDecomposition"));
    assert!(symbolic("with(ParametricProblems)").contains("CylindricalDecomposition"));
    let out = symbolic("ParametricProblems[CylindricalDecomposition]()");
    assert!(
        out.starts_with("ParametricProblems(CylindricalDecomposition"),
        "unexpected: {out}"
    );
}

#[test]
fn parametric_problems_quantifier_elimination_stays_unevaluated() {
    assert!(handles("QuantifierElimination"));
    assert!(symbolic("with(ParametricProblems)").contains("QuantifierElimination"));
    let out = symbolic("ParametricProblems[QuantifierElimination]()");
    assert!(
        out.starts_with("ParametricProblems(QuantifierElimination"),
        "unexpected: {out}"
    );
}

#[test]
fn parametric_problems_generic_values_stays_unevaluated() {
    assert!(handles("GenericValues"));
    assert!(symbolic("with(ParametricProblems)").contains("GenericValues"));
    let out = symbolic("ParametricProblems[GenericValues]()");
    assert!(
        out.starts_with("ParametricProblems(GenericValues"),
        "unexpected: {out}"
    );
}

#[test]
fn parametric_problems_real_root_classification_stays_unevaluated() {
    assert!(handles("RealRootClassification"));
    assert!(symbolic("with(ParametricProblems)").contains("RealRootClassification"));
    let out = symbolic("ParametricProblems[RealRootClassification]()");
    assert!(
        out.starts_with("ParametricProblems(RealRootClassification"),
        "unexpected: {out}"
    );
}

#[test]
fn parametric_problems_sign_conditions_stays_unevaluated() {
    assert!(handles("SignConditions"));
    assert!(symbolic("with(ParametricProblems)").contains("SignConditions"));
    let out = symbolic("ParametricProblems[SignConditions]()");
    assert!(
        out.starts_with("ParametricProblems(SignConditions"),
        "unexpected: {out}"
    );
}

#[test]
fn parametric_problems_package_exports_all_requested_commands() {
    let exports = symbolic("with(ParametricProblems)");
    for name in [
        "ParametricProblems", "CylindricalDecomposition", "QuantifierElimination",
        "GenericValues", "RealRootClassification", "SignConditions",
    ] {
        assert!(handles(name), "{name} should be owned by ParametricProblems");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn parametric_problems_package_is_registered() {
    assert!(handles("ParametricProblems"));
    assert!(symbolic("with(ParametricProblems)").starts_with('['));
}