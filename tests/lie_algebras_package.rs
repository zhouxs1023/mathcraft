//! Verifies the registered conservative `LieAlgebras` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| {
        constant_name(name)
            .map(Term::Const)
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn lie_algebras_package_is_registered() {
    assert!(handles("LieAlgebras"));
}

#[test]
fn lie_algebras_root_system_stays_unevaluated() {
    assert!(handles("RootSystem"));
    assert!(symbolic("with(LieAlgebras)").contains("RootSystem"));
    let out = symbolic("LieAlgebras[RootSystem](L)");
    assert!(out.starts_with("RootSystem("), "unexpected: {out}");
}

#[test]
fn lie_algebras_package_exports_all_commands() {
    let exports = symbolic("with(LieAlgebras)");
    for name in [
        "LieAlgebra",
        "StructureConstants",
        "KillingForm",
        "AdjointRepresentation",
        "Derivation",
        "Centre",
        "Radical",
        "SolvableRadical",
        "Nilradical",
        "IsSimple",
        "IsSemisimple",
        "CartanSubalgebra",
        "RootSystem",
    ] {
        assert!(handles(name), "{name} should be owned by LieAlgebras");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn lie_algebras_cartan_subalgebra_stays_unevaluated() {
    assert!(handles("CartanSubalgebra"));
    assert!(symbolic("with(LieAlgebras)").contains("CartanSubalgebra"));
    let out = symbolic("LieAlgebras[CartanSubalgebra](L)");
    assert!(out.starts_with("CartanSubalgebra("), "unexpected: {out}");
}

#[test]
fn lie_algebras_is_semisimple_stays_unevaluated() {
    assert!(handles("IsSemisimple"));
    assert!(symbolic("with(LieAlgebras)").contains("IsSemisimple"));
    let out = symbolic("LieAlgebras[IsSemisimple](L)");
    assert!(out.starts_with("IsSemisimple("), "unexpected: {out}");
}

#[test]
fn lie_algebras_is_simple_stays_unevaluated() {
    assert!(handles("IsSimple"));
    assert!(symbolic("with(LieAlgebras)").contains("IsSimple"));
    let out = symbolic("LieAlgebras[IsSimple](L)");
    assert!(out.starts_with("IsSimple("), "unexpected: {out}");
}

#[test]
fn lie_algebras_nilradical_stays_unevaluated() {
    assert!(handles("Nilradical"));
    assert!(symbolic("with(LieAlgebras)").contains("Nilradical"));
    let out = symbolic("LieAlgebras[Nilradical](L)");
    assert!(out.starts_with("Nilradical("), "unexpected: {out}");
}

#[test]
fn lie_algebras_solvable_radical_stays_unevaluated() {
    assert!(handles("SolvableRadical"));
    assert!(symbolic("with(LieAlgebras)").contains("SolvableRadical"));
    let out = symbolic("LieAlgebras[SolvableRadical](L)");
    assert!(out.starts_with("SolvableRadical("), "unexpected: {out}");
}

#[test]
fn lie_algebras_radical_stays_unevaluated() {
    assert!(handles("Radical"));
    assert!(symbolic("with(LieAlgebras)").contains("Radical"));
    let out = symbolic("LieAlgebras[Radical](L)");
    assert!(out.starts_with("Radical("), "unexpected: {out}");
}

#[test]
fn lie_algebras_centre_stays_unevaluated() {
    assert!(handles("Centre"));
    assert!(symbolic("with(LieAlgebras)").contains("Centre"));
    let out = symbolic("LieAlgebras[Centre](L)");
    assert!(out.starts_with("Centre("), "unexpected: {out}");
}

#[test]
fn lie_algebras_derivation_stays_unevaluated() {
    assert!(handles("Derivation"));
    assert!(symbolic("with(LieAlgebras)").contains("Derivation"));
    let out = symbolic("LieAlgebras[Derivation](L)");
    assert!(out.starts_with("Derivation("), "unexpected: {out}");
}

#[test]
fn lie_algebras_adjoint_representation_stays_unevaluated() {
    assert!(handles("AdjointRepresentation"));
    assert!(symbolic("with(LieAlgebras)").contains("AdjointRepresentation"));
    let out = symbolic("LieAlgebras[AdjointRepresentation](L)");
    assert!(out.starts_with("AdjointRepresentation("), "unexpected: {out}");
}

#[test]
fn lie_algebras_killing_form_stays_unevaluated() {
    assert!(handles("KillingForm"));
    assert!(symbolic("with(LieAlgebras)").contains("KillingForm"));
    let out = symbolic("LieAlgebras[KillingForm](L)");
    assert!(out.starts_with("KillingForm("), "unexpected: {out}");
}

#[test]
fn lie_algebras_structure_constants_stay_unevaluated() {
    assert!(handles("StructureConstants"));
    assert!(symbolic("with(LieAlgebras)").contains("StructureConstants"));
    let out = symbolic("LieAlgebras[StructureConstants](L)");
    assert!(out.starts_with("StructureConstants("), "unexpected: {out}");
}

#[test]
fn lie_algebras_lie_algebra_stays_unevaluated() {
    assert!(handles("LieAlgebra"));
    assert!(symbolic("with(LieAlgebras)").contains("LieAlgebra"));
    let out = symbolic("LieAlgebras[LieAlgebra]([[0,1],[0,0]])");
    assert!(out.starts_with("LieAlgebra("), "unexpected: {out}");
}
