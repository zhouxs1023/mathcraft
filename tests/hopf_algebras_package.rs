//! Verifies the conservative `HopfAlgebras` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn hopf_algebras_hopf_algebras_stays_unevaluated() {
    assert!(handles("HopfAlgebras"));
    assert!(symbolic("with(HopfAlgebras)").contains("HopfAlgebras"));
    let out = symbolic("HopfAlgebras[HopfAlgebras]()");
    assert!(out.starts_with("HopfAlgebras(HopfAlgebras"), "unexpected: {out}");
}

#[test]
fn hopf_algebras_coproduct_stays_unevaluated() {
    assert!(handles("Coproduct"));
    assert!(symbolic("with(HopfAlgebras)").contains("Coproduct"));
    let out = symbolic("HopfAlgebras[Coproduct]()");
    assert!(out.starts_with("HopfAlgebras(Coproduct"), "unexpected: {out}");
}

#[test]
fn hopf_algebras_antipode_stays_unevaluated() {
    assert!(handles("Antipode"));
    assert!(symbolic("with(HopfAlgebras)").contains("Antipode"));
    let out = symbolic("HopfAlgebras[Antipode]()");
    assert!(out.starts_with("HopfAlgebras(Antipode"), "unexpected: {out}");
}

#[test]
fn hopf_algebras_product_stays_unevaluated() {
    assert!(handles("Product"));
    assert!(symbolic("with(HopfAlgebras)").contains("Product"));
    let out = symbolic("HopfAlgebras[Product]()");
    assert!(out.starts_with("HopfAlgebras(Product"), "unexpected: {out}");
}

#[test]
fn hopf_algebras_primitive_elements_stays_unevaluated() {
    assert!(handles("PrimitiveElements"));
    assert!(symbolic("with(HopfAlgebras)").contains("PrimitiveElements"));
    let out = symbolic("HopfAlgebras[PrimitiveElements]()");
    assert!(out.starts_with("HopfAlgebras(PrimitiveElements"), "unexpected: {out}");
}
