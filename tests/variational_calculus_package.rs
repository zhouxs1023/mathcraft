//! Verifies the conservative `VariationalCalculus` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn variational_calculus_variational_calculus_stays_unevaluated() {
    assert!(handles("VariationalCalculus"));
    assert!(symbolic("with(VariationalCalculus)").contains("VariationalCalculus"));
    let out = symbolic("VariationalCalculus[VariationalCalculus]()");
    assert!(
        out.starts_with("VariationalCalculus(VariationalCalculus"),
        "unexpected: {out}"
    );
}

#[test]
fn variational_calculus_euler_lagrange_equation_stays_unevaluated() {
    assert!(handles("EulerLagrangeEquation"));
    assert!(symbolic("with(VariationalCalculus)").contains("EulerLagrangeEquation"));
    let out = symbolic("VariationalCalculus[EulerLagrangeEquation]()");
    assert!(out.starts_with("VariationalCalculus(EulerLagrangeEquation"), "unexpected: {out}");
}

#[test]
fn variational_calculus_first_integrals_stays_unevaluated() {
    assert!(handles("FirstIntegrals"));
    assert!(symbolic("with(VariationalCalculus)").contains("FirstIntegrals"));
    let out = symbolic("VariationalCalculus[FirstIntegrals]()");
    assert!(out.starts_with("VariationalCalculus(FirstIntegrals"), "unexpected: {out}");
}

#[test]
fn variational_calculus_jacobi_equation_stays_unevaluated() {
    assert!(handles("JacobiEquation"));
    assert!(symbolic("with(VariationalCalculus)").contains("JacobiEquation"));
    let out = symbolic("VariationalCalculus[JacobiEquation]()");
    assert!(out.starts_with("VariationalCalculus(JacobiEquation"), "unexpected: {out}");
}

#[test]
fn variational_calculus_variational_derivative_stays_unevaluated() {
    assert!(handles("VariationalDerivative"));
    assert!(symbolic("with(VariationalCalculus)").contains("VariationalDerivative"));
    let out = symbolic("VariationalCalculus[VariationalDerivative]()");
    assert!(out.starts_with("VariationalCalculus(VariationalDerivative"), "unexpected: {out}");
}

#[test]
fn variational_calculus_noether_theorem_stays_unevaluated() {
    assert!(handles("NoetherTheorem"));
    assert!(symbolic("with(VariationalCalculus)").contains("NoetherTheorem"));
    let out = symbolic("VariationalCalculus[NoetherTheorem]()");
    assert!(out.starts_with("VariationalCalculus(NoetherTheorem"), "unexpected: {out}");
}
