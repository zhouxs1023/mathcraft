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
