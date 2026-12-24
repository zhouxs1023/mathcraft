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

#[test]
fn group_theory_group_stays_unevaluated() {
    assert!(handles("Group"));
    assert!(symbolic("with(GroupTheory)").contains("Group"));
    let out = symbolic("GroupTheory[Group]([1, 2, 3], [1, 2])");
    assert!(out.starts_with("GroupTheory(Group"), "unexpected: {out}");
}

#[test]
fn group_theory_permutation_group_stays_unevaluated() {
    assert!(handles("PermutationGroup"));
    assert!(symbolic("with(GroupTheory)").contains("PermutationGroup"));
    let out = symbolic("GroupTheory[PermutationGroup]([1, 2])");
    assert!(
        out.starts_with("GroupTheory(PermutationGroup"),
        "unexpected: {out}"
    );
}
