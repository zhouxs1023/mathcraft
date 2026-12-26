//! Verifies the conservative `Combinatorial` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn combinatorial_package_exports_all_requested_commands() {
    let exports = symbolic("with(Combinatorial)");
    for name in [
        "Partition",
        "SetPartition",
        "YoungTableau",
        "StandardTableau",
        "HookLength",
        "Poset",
        "HasseDiagram",
        "MobiusFunction",
        "OrderIdeals",
    ] {
        assert!(handles(name), "{name} should be owned by Combinatorial");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn combinatorial_order_ideals_stays_unevaluated() {
    assert!(handles("OrderIdeals"));
    assert!(symbolic("with(Combinatorial)").contains("OrderIdeals"));
    let out = symbolic("Combinatorial[OrderIdeals]({1,2,3}, {{1,2},{2,3}})");
    assert!(out.starts_with("Combinatorial(OrderIdeals"), "unexpected: {out}");
}

#[test]
fn combinatorial_mobius_function_stays_unevaluated() {
    assert!(handles("MobiusFunction"));
    assert!(symbolic("with(Combinatorial)").contains("MobiusFunction"));
    let out = symbolic("Combinatorial[MobiusFunction]({1,2,3}, {{1,2},{2,3}}, 1, 3)");
    assert!(
        out.starts_with("Combinatorial(MobiusFunction"),
        "unexpected: {out}"
    );
}

#[test]
fn combinatorial_hasse_diagram_stays_unevaluated() {
    assert!(handles("HasseDiagram"));
    assert!(symbolic("with(Combinatorial)").contains("HasseDiagram"));
    let out = symbolic("Combinatorial[HasseDiagram]({1,2,3}, {{1,2},{2,3}})");
    assert!(out.starts_with("Combinatorial(HasseDiagram"), "unexpected: {out}");
}

#[test]
fn combinatorial_poset_stays_unevaluated() {
    assert!(handles("Poset"));
    assert!(symbolic("with(Combinatorial)").contains("Poset"));
    let out = symbolic("Combinatorial[Poset]({1,2,3}, {{1,2},{2,3}})");
    assert!(out.starts_with("Combinatorial(Poset"), "unexpected: {out}");
}

#[test]
fn combinatorial_hook_length_stays_unevaluated() {
    assert!(handles("HookLength"));
    assert!(symbolic("with(Combinatorial)").contains("HookLength"));
    let out = symbolic("Combinatorial[HookLength]([3,2])");
    assert!(out.starts_with("Combinatorial(HookLength"), "unexpected: {out}");
}

#[test]
fn combinatorial_standard_tableau_stays_unevaluated() {
    assert!(handles("StandardTableau"));
    assert!(symbolic("with(Combinatorial)").contains("StandardTableau"));
    let out = symbolic("Combinatorial[StandardTableau]([3,2])");
    assert!(out.starts_with("Combinatorial(StandardTableau"), "unexpected: {out}");
}

#[test]
fn combinatorial_young_tableau_stays_unevaluated() {
    assert!(handles("YoungTableau"));
    assert!(symbolic("with(Combinatorial)").contains("YoungTableau"));
    let out = symbolic("Combinatorial[YoungTableau]([[1,2],[3]])");
    assert!(out.starts_with("Combinatorial(YoungTableau"), "unexpected: {out}");
}

#[test]
fn combinatorial_set_partition_stays_unevaluated() {
    assert!(handles("SetPartition"));
    assert!(symbolic("with(Combinatorial)").contains("SetPartition"));
    let out = symbolic("Combinatorial[SetPartition]({1,2,3})");
    assert!(out.starts_with("Combinatorial(SetPartition"), "unexpected: {out}");
}

#[test]
fn combinatorial_partition_stays_unevaluated() {
    assert!(handles("Partition"));
    assert!(symbolic("with(Combinatorial)").contains("Partition"));
    let out = symbolic("Combinatorial[Partition](5)");
    assert!(out.starts_with("Combinatorial(Partition"), "unexpected: {out}");
}

#[test]
fn combinatorial_package_is_registered() {
    assert!(handles("Combinatorial"));
    assert!(symbolic("with(Combinatorial)").starts_with('['));
}

#[test]
fn combinatorial_ramsey_number_stays_unevaluated() {
    assert!(handles("RamseyNumber"));
    assert!(symbolic("with(Combinatorial)").contains("RamseyNumber"));
    let out = symbolic("Combinatorial[RamseyNumber]()");
    assert!(out.starts_with("Combinatorial(RamseyNumber"), "unexpected: {out}");
}
