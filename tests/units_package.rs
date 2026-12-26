//! Verifies the conservative `Units` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn units_constants_stays_unevaluated() {
    assert!(handles("Constants"));
    assert!(symbolic("with(Units)").contains("Constants"));
    let out = symbolic("Units:-Constants()");
    assert!(out.starts_with("Units(Constants"), "unexpected: {out}");
    let qualified = symbolic("Units[Constants]()");
    assert!(qualified.starts_with("Units(Constants"), "unexpected: {qualified}");
}

#[test]
fn units_package_exports_all_requested_commands() {
    let exports = symbolic("with(Units)");
    for name in [
        "Convert",
        "StandardUnits",
        "AddUnit",
        "RemoveUnit",
        "GetDimension",
        "HasDimension",
        "Temperature",
        "Constants",
    ] {
        assert!(handles(name), "{name} should be owned by Units");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn units_temperature_stays_unevaluated() {
    assert!(handles("Temperature"));
    assert!(symbolic("with(Units)").contains("Temperature"));
    let out = symbolic("Units[Temperature](100, Celsius, Fahrenheit)");
    assert!(out.starts_with("Units(Temperature"), "unexpected: {out}");
}

#[test]
fn units_has_dimension_stays_unevaluated() {
    assert!(handles("HasDimension"));
    assert!(symbolic("with(Units)").contains("HasDimension"));
    let out = symbolic("Units[HasDimension](1*m, length)");
    assert!(out.starts_with("Units(HasDimension"), "unexpected: {out}");
}

#[test]
fn units_get_dimension_stays_unevaluated() {
    assert!(handles("GetDimension"));
    assert!(symbolic("with(Units)").contains("GetDimension"));
    let out = symbolic("Units[GetDimension](1*m)");
    assert!(out.starts_with("Units(GetDimension"), "unexpected: {out}");
}

#[test]
fn units_remove_unit_stays_unevaluated() {
    assert!(handles("RemoveUnit"));
    assert!(symbolic("with(Units)").contains("RemoveUnit"));
    let out = symbolic("Units[RemoveUnit](furlong)");
    assert!(out.starts_with("Units(RemoveUnit"), "unexpected: {out}");
}

#[test]
fn units_add_unit_stays_unevaluated() {
    assert!(handles("AddUnit"));
    assert!(symbolic("with(Units)").contains("AddUnit"));
    let out = symbolic("Units[AddUnit](furlong, 201.168*m)");
    assert!(out.starts_with("Units(AddUnit"), "unexpected: {out}");
}

#[test]
fn units_standard_units_stays_unevaluated() {
    assert!(handles("StandardUnits"));
    assert!(symbolic("with(Units)").contains("StandardUnits"));
    let out = symbolic("Units[StandardUnits]()");
    assert!(out.starts_with("Units(StandardUnits"), "unexpected: {out}");
}

#[test]
fn units_convert_stays_unevaluated() {
    assert!(handles("Convert"));
    assert!(symbolic("with(Units)").contains("Convert"));
    let out = symbolic("Units[Convert](1*m, cm)");
    assert!(out.starts_with("Units(Convert"), "unexpected: {out}");
}

#[test]
fn units_package_is_registered() {
    assert!(handles("Units"));
    assert!(symbolic("with(Units)").starts_with('['));
}

#[test]
fn units_standard_stays_unevaluated() {
    assert!(handles("Standard"));
    assert!(symbolic("with(Units)").contains("Standard"));
    assert!(symbolic("Units[Standard]()").starts_with("Units(Standard"));
    let out = symbolic("Units:-Standard()");
    assert!(out.starts_with("Units(Standard"), "unexpected: {out}");
}
