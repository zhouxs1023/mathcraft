//! Verifies the conservative `Grassmann` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn grassmann_grassmann_stays_unevaluated() {
    assert!(handles("Grassmann"));
    assert!(symbolic("with(Grassmann)").contains("Grassmann"));
    let out = symbolic("Grassmann[Grassmann]()");
    assert!(out.starts_with("Grassmann(Grassmann"), "unexpected: {out}");
}

#[test]
fn grassmann_grassmann_algebra_stays_unevaluated() {
    assert!(handles("GrassmannAlgebra"));
    assert!(symbolic("with(Grassmann)").contains("GrassmannAlgebra"));
    let out = symbolic("Grassmann[GrassmannAlgebra]([e1, e2])");
    assert!(
        out.starts_with("Grassmann(GrassmannAlgebra"),
        "unexpected: {out}"
    );
}

#[test]
fn grassmann_wedge_is_exported() {
    assert!(handles("&wedge"));
    assert!(symbolic("with(Grassmann)").contains("&wedge"));
}

#[test]
fn grassmann_hodge_star_stays_unevaluated() {
    assert!(handles("HodgeStar"));
    assert!(symbolic("with(Grassmann)").contains("HodgeStar"));
    let out = symbolic("Grassmann[HodgeStar](e1)");
    assert!(out.starts_with("Grassmann(HodgeStar"), "unexpected: {out}");
}

#[test]
fn grassmann_grade_stays_unevaluated() {
    assert!(handles("Grade"));
    assert!(symbolic("with(Grassmann)").contains("Grade"));
    let out = symbolic("Grassmann[Grade](u)");
    assert!(out.starts_with("Grassmann(Grade"), "unexpected: {out}");
}

#[test]
fn grassmann_contract_stays_unevaluated() {
    assert!(handles("Contract"));
    assert!(symbolic("with(Grassmann)").contains("Contract"));
    let out = symbolic("Grassmann[Contract](u, v)");
    assert!(out.starts_with("Grassmann(Contract"), "unexpected: {out}");
}

#[test]
fn grassmann_clifford_stays_unevaluated() {
    assert!(handles("Clifford"));
    assert!(symbolic("with(Grassmann)").contains("Clifford"));
    let out = symbolic("Grassmann[Clifford]([e1, e2])");
    assert!(out.starts_with("Grassmann(Clifford"), "unexpected: {out}");
}

#[test]
fn grassmann_dual_basis_stays_unevaluated() {
    assert!(handles("DualBasis"));
    assert!(symbolic("with(Grassmann)").contains("DualBasis"));
    let out = symbolic("Grassmann[DualBasis]([e1, e2])");
    assert!(out.starts_with("Grassmann(DualBasis"), "unexpected: {out}");
}

#[test]
fn grassmann_package_exports_all_requested_commands() {
    let exports = symbolic("with(Grassmann)");
    for name in [
        "Grassmann",
        "GrassmannAlgebra",
        "&wedge",
        "HodgeStar",
        "Grade",
        "Contract",
        "Clifford",
        "DualBasis",
    ] {
        assert!(handles(name), "{name} should be owned by Grassmann");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn grassmann_package_is_registered() {
    assert!(handles("Grassmann"));
    assert!(symbolic("with(Grassmann)").starts_with('['));
}
