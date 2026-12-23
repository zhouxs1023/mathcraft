//! Verifies the conservative `ThermophysicalData` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn thermophysical_data_vapor_pressure_stays_unevaluated() {
    assert!(handles("VaporPressure"));
    assert!(symbolic("with(ThermophysicalData)").contains("VaporPressure"));
    let out = symbolic("ThermophysicalData[VaporPressure]()");
    assert!(
        out.starts_with("ThermophysicalData(VaporPressure"),
        "unexpected: {out}"
    );
}

#[test]
fn thermophysical_data_heat_capacity_stays_unevaluated() {
    assert!(handles("HeatCapacity"));
    assert!(symbolic("with(ThermophysicalData)").contains("HeatCapacity"));
    let out = symbolic("ThermophysicalData[HeatCapacity]()");
    assert!(
        out.starts_with("ThermophysicalData(HeatCapacity"),
        "unexpected: {out}"
    );
}

#[test]
fn thermophysical_data_enthalpy_stays_unevaluated() {
    assert!(handles("Enthalpy"));
    assert!(symbolic("with(ThermophysicalData)").contains("Enthalpy"));
    let out = symbolic("ThermophysicalData[Enthalpy]()");
    assert!(
        out.starts_with("ThermophysicalData(Enthalpy"),
        "unexpected: {out}"
    );
}

#[test]
fn thermophysical_data_entropy_stays_unevaluated() {
    assert!(handles("Entropy"));
    assert!(symbolic("with(ThermophysicalData)").contains("Entropy"));
    let out = symbolic("ThermophysicalData[Entropy]()");
    assert!(
        out.starts_with("ThermophysicalData(Entropy"),
        "unexpected: {out}"
    );
}

#[test]
fn thermophysical_data_package_exports_all_requested_commands() {
    let exports = symbolic("with(ThermophysicalData)");
    for name in [
        "ThermophysicalData", "VaporPressure", "HeatCapacity", "Enthalpy", "Entropy",
    ] {
        assert!(handles(name), "{name} should be owned by ThermophysicalData");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn thermophysical_data_package_is_registered() {
    assert!(handles("ThermophysicalData"));
    assert!(symbolic("with(ThermophysicalData)").starts_with('['));
}