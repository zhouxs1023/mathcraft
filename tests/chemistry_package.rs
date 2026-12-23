//! Verifies the conservative `Chemistry` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn chemistry_molecule_stays_unevaluated() {
    assert!(handles("Molecule"));
    assert!(symbolic("with(Chemistry)").contains("Molecule"));
    let out = symbolic("Chemistry[Molecule]()");
    assert!(
        out.starts_with("Chemistry(Molecule"),
        "unexpected: {out}"
    );
}

#[test]
fn chemistry_molecular_weight_stays_unevaluated() {
    assert!(handles("MolecularWeight"));
    assert!(symbolic("with(Chemistry)").contains("MolecularWeight"));
    let out = symbolic("Chemistry[MolecularWeight]()");
    assert!(
        out.starts_with("Chemistry(MolecularWeight"),
        "unexpected: {out}"
    );
}

#[test]
fn chemistry_balance_reaction_stays_unevaluated() {
    assert!(handles("BalanceReaction"));
    assert!(symbolic("with(Chemistry)").contains("BalanceReaction"));
    let out = symbolic("Chemistry[BalanceReaction]()");
    assert!(
        out.starts_with("Chemistry(BalanceReaction"),
        "unexpected: {out}"
    );
}

#[test]
fn chemistry_concentration_stays_unevaluated() {
    assert!(handles("Concentration"));
    assert!(symbolic("with(Chemistry)").contains("Concentration"));
    let out = symbolic("Chemistry[Concentration]()");
    assert!(
        out.starts_with("Chemistry(Concentration"),
        "unexpected: {out}"
    );
}

#[test]
fn chemistry_ph_stays_unevaluated() {
    assert!(handles("pH"));
    assert!(symbolic("with(Chemistry)").contains("pH"));
    let out = symbolic("Chemistry[pH]()");
    assert!(
        out.starts_with("Chemistry(pH"),
        "unexpected: {out}"
    );
}

#[test]
fn chemistry_package_exports_all_requested_commands() {
    let exports = symbolic("with(Chemistry)");
    for name in ["Chemistry", "Molecule", "MolecularWeight", "BalanceReaction", "Concentration", "pH"] {
        assert!(handles(name), "{name} should be owned by Chemistry");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn chemistry_package_is_registered() {
    assert!(handles("Chemistry"));
    assert!(symbolic("with(Chemistry)").starts_with('['));
}