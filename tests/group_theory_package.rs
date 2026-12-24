//! Verifies the conservative `GroupTheory` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn group_theory_group_theory_stays_unevaluated() {
    assert!(handles("GroupTheory"));
    assert!(symbolic("with(GroupTheory)").contains("GroupTheory"));
    let out = symbolic("GroupTheory[GroupTheory]()");
    assert!(out.starts_with("GroupTheory(GroupTheory"), "unexpected: {out}");
}
