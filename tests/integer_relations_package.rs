//! Verifies the conservative `IntegerRelations` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn integer_relations_integer_relations_stays_unevaluated() {
    assert!(handles("IntegerRelations"));
    assert!(symbolic("with(IntegerRelations)").contains("IntegerRelations"));
    let out = symbolic("IntegerRelations[IntegerRelations]()");
    assert!(out.starts_with("IntegerRelations(IntegerRelations"), "unexpected: {out}");
}

#[test]
fn integer_relations_lattice_reduce_stays_unevaluated() {
    assert!(handles("LatticeReduce"));
    assert!(symbolic("with(IntegerRelations)").contains("LatticeReduce"));
    let out = symbolic("IntegerRelations[LatticeReduce]()");
    assert!(out.starts_with("IntegerRelations(LatticeReduce"), "unexpected: {out}");
}

#[test]
fn integer_relations_pslq_stays_unevaluated() {
    assert!(handles("PSLQ"));
    assert!(symbolic("with(IntegerRelations)").contains("PSLQ"));
    let out = symbolic("IntegerRelations[PSLQ]()");
    assert!(out.starts_with("IntegerRelations(PSLQ"), "unexpected: {out}");
}
