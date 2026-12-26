//! Verifies the conservative `KnotTheory` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn knot_theory_knot_theory_stays_unevaluated() {
    assert!(handles("KnotTheory"));
    assert!(symbolic("with(KnotTheory)").contains("KnotTheory"));
    let out = symbolic("KnotTheory[KnotTheory]()");
    assert!(out.starts_with("KnotTheory(KnotTheory"), "unexpected: {out}");
}
