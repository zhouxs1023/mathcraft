//! Verifies the conservative `OrthogonalPolynomials` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn orthogonal_polynomials_orthogonal_polynomials_stays_unevaluated() {
    assert!(handles("OrthogonalPolynomials"));
    assert!(symbolic("with(OrthogonalPolynomials)").contains("OrthogonalPolynomials"));
    let out = symbolic("OrthogonalPolynomials[OrthogonalPolynomials]()");
    assert!(out.starts_with("OrthogonalPolynomials(OrthogonalPolynomials"), "unexpected: {out}");
}
