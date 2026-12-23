//! Verifies the conservative `ScientificConstants` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn scientific_constants_molar_gas_constant_stays_unevaluated() {
    assert!(handles("MolarGasConstant"));
    assert!(symbolic("with(ScientificConstants)").contains("MolarGasConstant"));
    let out = symbolic("ScientificConstants[MolarGasConstant]()");
    assert!(
        out.starts_with("ScientificConstants(MolarGasConstant"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_avogadro_constant_stays_unevaluated() {
    assert!(handles("AvogadroConstant"));
    assert!(symbolic("with(ScientificConstants)").contains("AvogadroConstant"));
    let out = symbolic("ScientificConstants[AvogadroConstant]()");
    assert!(
        out.starts_with("ScientificConstants(AvogadroConstant"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_elementary_charge_stays_unevaluated() {
    assert!(handles("ElementaryCharge"));
    assert!(symbolic("with(ScientificConstants)").contains("ElementaryCharge"));
    let out = symbolic("ScientificConstants[ElementaryCharge]()");
    assert!(
        out.starts_with("ScientificConstants(ElementaryCharge"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_boltzmann_constant_stays_unevaluated() {
    assert!(handles("BoltzmannConstant"));
    assert!(symbolic("with(ScientificConstants)").contains("BoltzmannConstant"));
    let out = symbolic("ScientificConstants[BoltzmannConstant]()");
    assert!(
        out.starts_with("ScientificConstants(BoltzmannConstant"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_gravitational_constant_stays_unevaluated() {
    assert!(handles("GravitationalConstant"));
    assert!(symbolic("with(ScientificConstants)").contains("GravitationalConstant"));
    let out = symbolic("ScientificConstants[GravitationalConstant]()");
    assert!(
        out.starts_with("ScientificConstants(GravitationalConstant"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_speed_of_light_stays_unevaluated() {
    assert!(handles("SpeedOfLight"));
    assert!(symbolic("with(ScientificConstants)").contains("SpeedOfLight"));
    let out = symbolic("ScientificConstants[SpeedOfLight]()");
    assert!(
        out.starts_with("ScientificConstants(SpeedOfLight"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_planck_constant_stays_unevaluated() {
    assert!(handles("PlanckConstant"));
    assert!(symbolic("with(ScientificConstants)").contains("PlanckConstant"));
    let out = symbolic("ScientificConstants[PlanckConstant]()");
    assert!(
        out.starts_with("ScientificConstants(PlanckConstant"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_get_error_stays_unevaluated() {
    assert!(handles("GetError"));
    assert!(symbolic("with(ScientificConstants)").contains("GetError"));
    let out = symbolic("ScientificConstants[GetError](h)");
    assert!(
        out.starts_with("ScientificConstants(GetError"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_constant_name_stays_unevaluated() {
    assert!(handles("ConstantName"));
    assert!(symbolic("with(ScientificConstants)").contains("ConstantName"));
    let out = symbolic("ScientificConstants[ConstantName](6.62607015e-34)");
    assert!(
        out.starts_with("ScientificConstants(ConstantName"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_get_constant_stays_unevaluated() {
    assert!(handles("GetConstant"));
    assert!(symbolic("with(ScientificConstants)").contains("GetConstant"));
    let out = symbolic("ScientificConstants[GetConstant](h)");
    assert!(
        out.starts_with("ScientificConstants(GetConstant"),
        "unexpected: {out}"
    );
}

#[test]
fn scientific_constants_package_exports_all_requested_commands() {
    let exports = symbolic("with(ScientificConstants)");
    for name in [
        "GetConstant",
        "ConstantName",
        "GetError",
        "PlanckConstant",
        "SpeedOfLight",
        "GravitationalConstant",
        "BoltzmannConstant",
        "ElementaryCharge",
        "AvogadroConstant",
        "MolarGasConstant",
    ] {
        assert!(handles(name), "{name} should be owned by ScientificConstants");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn scientific_constants_package_is_registered() {
    assert!(handles("ScientificConstants"));
    assert!(symbolic("with(ScientificConstants)").starts_with('['));
}
