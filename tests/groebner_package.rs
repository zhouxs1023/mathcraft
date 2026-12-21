//! Verifies the conservative `Groebner` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| {
        constant_name(name)
            .map(Term::Const)
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn groebner_package_exports_basis() {
    assert!(handles("Groebner"));
    assert!(symbolic("with(Groebner)").contains("Basis"));
}

#[test]
fn groebner_univariate_basis() {
    let out = symbolic("Groebner[Basis]([x^2-1, x^3-1], plex(x))");
    assert_eq!(out, "[x-1]", "unexpected: {out}");

    let out = symbolic("Groebner[Basis]([x^2+1], plex(x))");
    assert_eq!(out, "[x^2+1]", "unexpected: {out}");
}

#[test]
fn groebner_package_exports_normal_form() {
    assert!(handles("NormalForm"));
    assert!(symbolic("with(Groebner)").contains("NormalForm"));
}

#[test]
fn groebner_univariate_normal_form() {
    let out = symbolic("Groebner[NormalForm](x^3, [x^2-1], plex(x))");
    assert_eq!(out, "x", "unexpected: {out}");

    let out = symbolic("Groebner[Reduce](x^2, [x-1], plex(x))");
    assert_eq!(out, "1", "unexpected: {out}");
}

#[test]
fn groebner_package_exports_reduce() {
    assert!(handles("Reduce"));
    assert!(symbolic("with(Groebner)").contains("Reduce"));
}

#[test]
fn groebner_trivial_cases() {
    let out = symbolic("Groebner[Basis]([], plex(x))");
    assert_eq!(out, "[]", "unexpected: {out}");

    let out = symbolic("Groebner[Basis]([x*y-1], tdeg(x,y))");
    assert_eq!(out, "[x*y-1]", "unexpected: {out}");
}

#[test]
fn groebner_leading_monomial() {
    assert!(handles("LeadingMonomial"));
    assert_eq!(
        symbolic("Groebner[LeadingMonomial](3*x^2 + x + 1, plex(x))"),
        "x^2"
    );
    assert_eq!(symbolic("Groebner[LeadingMonomial](7, plex(x))"), "1");
}

#[test]
fn groebner_leading_coefficient() {
    assert!(handles("LeadingCoefficient"));
    assert_eq!(
        symbolic("Groebner[LeadingCoefficient](3*x^2 + x + 1, plex(x))"),
        "3"
    );
    assert_eq!(
        symbolic("Groebner[LeadingCoefficient](x^2/2 + 1, plex(x))"),
        "1/2"
    );
}

#[test]
fn groebner_leading_term() {
    assert!(handles("LeadingTerm"));
    assert_eq!(
        symbolic("Groebner[LeadingTerm](3*x^2 + x + 1, plex(x))"),
        "3*x^2"
    );
}

#[test]
fn groebner_monomial_order_stays_unevaluated() {
    assert!(handles("MonomialOrder"));
    let out = symbolic("Groebner[MonomialOrder](plex(x,y))");
    assert!(out.starts_with("MonomialOrder("), "unexpected: {out}");
}

#[test]
fn groebner_package_exports_all_commands() {
    let exports = symbolic("with(Groebner)");
    for name in [
        "Basis",
        "NormalForm",
        "Reduce",
        "InterReduce",
        "LeadingTerm",
        "LeadingCoefficient",
        "LeadingMonomial",
        "HilbertDimension",
        "HilbertPolynomial",
        "IsZeroDimensional",
        "IsRadical",
        "Radical",
        "EliminationIdeal",
        "TestOrder",
        "MonomialOrder",
    ] {
        assert!(handles(name), "{name} should be owned by Groebner");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn groebner_test_order_stays_unevaluated() {
    assert!(handles("TestOrder"));
    let out = symbolic("Groebner[TestOrder](x, y, plex(x,y))");
    assert!(out.starts_with("TestOrder("), "unexpected: {out}");
}

#[test]
fn groebner_elimination_ideal_stays_unevaluated() {
    assert!(handles("EliminationIdeal"));
    let out = symbolic("Groebner[EliminationIdeal]([x^2-y, y-1], [y])");
    assert!(out.starts_with("EliminationIdeal("), "unexpected: {out}");
}

#[test]
fn groebner_radical_stays_unevaluated() {
    assert!(handles("Radical"));
    let out = symbolic("Groebner[Radical]([x^2-1], plex(x))");
    assert!(out.starts_with("Radical("), "unexpected: {out}");
}

#[test]
fn groebner_is_radical_stays_unevaluated() {
    assert!(handles("IsRadical"));
    let out = symbolic("Groebner[IsRadical]([x^2-1], plex(x))");
    assert!(out.starts_with("IsRadical("), "unexpected: {out}");
}

#[test]
fn groebner_is_zero_dimensional_stays_unevaluated() {
    assert!(handles("IsZeroDimensional"));
    let out = symbolic("Groebner[IsZeroDimensional]([x^2-1], plex(x))");
    assert!(out.starts_with("IsZeroDimensional("), "unexpected: {out}");
}

#[test]
fn groebner_hilbert_polynomial_stays_unevaluated() {
    assert!(handles("HilbertPolynomial"));
    let out = symbolic("Groebner[HilbertPolynomial]([x^2-1], plex(x))");
    assert!(out.starts_with("HilbertPolynomial("), "unexpected: {out}");
}

#[test]
fn groebner_hilbert_dimension_stays_unevaluated() {
    assert!(handles("HilbertDimension"));
    let out = symbolic("Groebner[HilbertDimension]([x^2-1, x^3-1], plex(x))");
    assert!(out.starts_with("HilbertDimension("), "unexpected: {out}");
}

#[test]
fn groebner_inter_reduce_stays_unevaluated() {
    assert!(handles("InterReduce"));
    let out = symbolic("Groebner[InterReduce]([x^2-1, x^3-1], plex(x))");
    assert!(out.starts_with("InterReduce("), "unexpected: {out}");
}

#[test]
fn groebner_multivariate_nontrivial_stays_unevaluated() {
    let out = symbolic("Groebner[Basis]([x+y, x-y], tdeg(x,y))");
    assert!(out.contains("Basis"), "unexpected: {out}");
    assert!(out.contains("x + y") || out.contains("x+y"), "unexpected: {out}");
}
