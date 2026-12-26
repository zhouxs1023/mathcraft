//! Verifies the conservative `BEM` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn bem_bem_stays_unevaluated() {
    assert!(handles("BEM"));
    assert!(symbolic("with(BEM)").contains("BEM"));
    let out = symbolic("BEM[BEM]()");
    assert!(out.starts_with("BEM(BEM"), "unexpected: {out}");
}

#[test]
fn bem_boundary_element_matrix_stays_unevaluated() {
    assert!(handles("BoundaryElementMatrix"));
    assert!(symbolic("with(BEM)").contains("BoundaryElementMatrix"));
    let out = symbolic("BEM[BoundaryElementMatrix]()");
    assert!(out.starts_with("BEM(BoundaryElementMatrix"), "unexpected: {out}");
}
