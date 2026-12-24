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

#[test]
fn group_theory_finitely_presented_group_stays_unevaluated() {
    assert!(handles("FinitelyPresentedGroup"));
    assert!(symbolic("with(GroupTheory)").contains("FinitelyPresentedGroup"));
    let out = symbolic("GroupTheory[FinitelyPresentedGroup]([a, b], [a^2, b^3])");
    assert!(
        out.starts_with("GroupTheory(FinitelyPresentedGroup"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_abelian_group_stays_unevaluated() {
    assert!(handles("AbelianGroup"));
    assert!(symbolic("with(GroupTheory)").contains("AbelianGroup"));
    let out = symbolic("GroupTheory[AbelianGroup]([2, 3])");
    assert!(
        out.starts_with("GroupTheory(AbelianGroup"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_order_stays_unevaluated() {
    assert!(handles("Order"));
    assert!(symbolic("with(GroupTheory)").contains("Order"));
    let out = symbolic("GroupTheory[Order](G)");
    assert!(out.starts_with("GroupTheory(Order"), "unexpected: {out}");
}

#[test]
fn group_theory_elements_stays_unevaluated() {
    assert!(handles("Elements"));
    assert!(symbolic("with(GroupTheory)").contains("Elements"));
    let out = symbolic("GroupTheory[Elements](G)");
    assert!(out.starts_with("GroupTheory(Elements"), "unexpected: {out}");
}

#[test]
fn group_theory_subgroup_stays_unevaluated() {
    assert!(handles("Subgroup"));
    assert!(symbolic("with(GroupTheory)").contains("Subgroup"));
    let out = symbolic("GroupTheory[Subgroup]([1, 2], G)");
    assert!(out.starts_with("GroupTheory(Subgroup"), "unexpected: {out}");
}

#[test]
fn group_theory_normal_subgroup_stays_unevaluated() {
    assert!(handles("NormalSubgroup"));
    assert!(symbolic("with(GroupTheory)").contains("NormalSubgroup"));
    let out = symbolic("GroupTheory[NormalSubgroup](H, G)");
    assert!(
        out.starts_with("GroupTheory(NormalSubgroup"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_quotient_group_stays_unevaluated() {
    assert!(handles("QuotientGroup"));
    assert!(symbolic("with(GroupTheory)").contains("QuotientGroup"));
    let out = symbolic("GroupTheory[QuotientGroup](N, G)");
    assert!(
        out.starts_with("GroupTheory(QuotientGroup"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_centre_stays_unevaluated() {
    assert!(handles("Centre"));
    assert!(symbolic("with(GroupTheory)").contains("Centre"));
    let out = symbolic("GroupTheory[Centre](G)");
    assert!(out.starts_with("GroupTheory(Centre"), "unexpected: {out}");
}

#[test]
fn group_theory_commutator_subgroup_stays_unevaluated() {
    assert!(handles("CommutatorSubgroup"));
    assert!(symbolic("with(GroupTheory)").contains("CommutatorSubgroup"));
    let out = symbolic("GroupTheory[CommutatorSubgroup](G)");
    assert!(
        out.starts_with("GroupTheory(CommutatorSubgroup"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_is_simple_stays_unevaluated() {
    assert!(handles("IsSimple"));
    assert!(symbolic("with(GroupTheory)").contains("IsSimple"));
    let out = symbolic("GroupTheory[IsSimple](G)");
    assert!(out.starts_with("GroupTheory(IsSimple"), "unexpected: {out}");
}

#[test]
fn group_theory_is_nilpotent_stays_unevaluated() {
    assert!(handles("IsNilpotent"));
    assert!(symbolic("with(GroupTheory)").contains("IsNilpotent"));
    let out = symbolic("GroupTheory[IsNilpotent](G)");
    assert!(out.starts_with("GroupTheory(IsNilpotent"), "unexpected: {out}");
}

#[test]
fn group_theory_is_solvable_stays_unevaluated() {
    assert!(handles("IsSolvable"));
    assert!(symbolic("with(GroupTheory)").contains("IsSolvable"));
    let out = symbolic("GroupTheory[IsSolvable](G)");
    assert!(out.starts_with("GroupTheory(IsSolvable"), "unexpected: {out}");
}

#[test]
fn group_theory_sylow_subgroup_stays_unevaluated() {
    assert!(handles("SylowSubgroup"));
    assert!(symbolic("with(GroupTheory)").contains("SylowSubgroup"));
    let out = symbolic("GroupTheory[SylowSubgroup](2, G)");
    assert!(
        out.starts_with("GroupTheory(SylowSubgroup"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_conjugacy_classes_stays_unevaluated() {
    assert!(handles("ConjugacyClasses"));
    assert!(symbolic("with(GroupTheory)").contains("ConjugacyClasses"));
    let out = symbolic("GroupTheory[ConjugacyClasses](G)");
    assert!(
        out.starts_with("GroupTheory(ConjugacyClasses"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_character_table_stays_unevaluated() {
    assert!(handles("CharacterTable"));
    assert!(symbolic("with(GroupTheory)").contains("CharacterTable"));
    let out = symbolic("GroupTheory[CharacterTable](G)");
    assert!(
        out.starts_with("GroupTheory(CharacterTable"),
        "unexpected: {out}"
    );
}

#[test]
fn group_theory_package_exports_all_requested_commands() {
    let exports = symbolic("with(GroupTheory)");
    for name in [
        "GroupTheory",
        "Group",
        "PermutationGroup",
        "FinitelyPresentedGroup",
        "AbelianGroup",
        "Order",
        "Elements",
        "Subgroup",
        "NormalSubgroup",
        "QuotientGroup",
        "Centre",
        "CommutatorSubgroup",
        "IsSimple",
        "IsNilpotent",
        "IsSolvable",
        "SylowSubgroup",
        "ConjugacyClasses",
        "CharacterTable",
    ] {
        assert!(handles(name), "{name} should be owned by GroupTheory");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn group_theory_package_is_registered() {
    assert!(handles("GroupTheory"));
    assert!(symbolic("with(GroupTheory)").starts_with('['));
}
