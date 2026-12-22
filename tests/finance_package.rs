//! Verifies the conservative `Finance` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn finance_package_exports_all_requested_commands() {
    let exports = symbolic("with(Finance)");
    for name in [
        "PresentValue",
        "FutureValue",
        "Annuity",
        "Rate",
        "NPV",
        "IRR",
        "BondPrice",
        "BondYield",
        "BlackScholes",
        "Delta",
        "Gamma",
        "Vega",
    ] {
        assert!(handles(name), "{name} should be owned by Finance");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn finance_vega_stays_unevaluated() {
    assert!(handles("Vega"));
    assert!(symbolic("with(Finance)").contains("Vega"));
    let out = symbolic("Finance[Vega](100, 100, 0.05, 0.2, 1)");
    assert!(out.starts_with("Finance(Vega"), "unexpected: {out}");
}

#[test]
fn finance_gamma_stays_unevaluated() {
    assert!(handles("Gamma"));
    assert!(symbolic("with(Finance)").contains("Gamma"));
    let out = symbolic("Finance[Gamma](100, 100, 0.05, 0.2, 1)");
    assert!(out.starts_with("Finance(Gamma"), "unexpected: {out}");
}

#[test]
fn finance_delta_stays_unevaluated() {
    assert!(handles("Delta"));
    assert!(symbolic("with(Finance)").contains("Delta"));
    let out = symbolic("Finance[Delta](100, 100, 0.05, 0.2, 1, call)");
    assert!(out.starts_with("Finance(Delta"), "unexpected: {out}");
}

#[test]
fn finance_black_scholes_stays_unevaluated() {
    assert!(handles("BlackScholes"));
    assert!(symbolic("with(Finance)").contains("BlackScholes"));
    let out = symbolic("Finance[BlackScholes](100, 100, 0.05, 0.2, 1, call)");
    assert!(out.starts_with("Finance(BlackScholes"), "unexpected: {out}");
}

#[test]
fn finance_bond_yield_stays_unevaluated() {
    assert!(handles("BondYield"));
    assert!(symbolic("with(Finance)").contains("BondYield"));
    let out = symbolic("Finance[BondYield](950, 1000, 0.05, 10)");
    assert!(out.starts_with("Finance(BondYield"), "unexpected: {out}");
}

#[test]
fn finance_bond_price_stays_unevaluated() {
    assert!(handles("BondPrice"));
    assert!(symbolic("with(Finance)").contains("BondPrice"));
    let out = symbolic("Finance[BondPrice](1000, 0.05, 0.04, 10)");
    assert!(out.starts_with("Finance(BondPrice"), "unexpected: {out}");
}

#[test]
fn finance_irr_stays_unevaluated() {
    assert!(handles("IRR"));
    assert!(symbolic("with(Finance)").contains("IRR"));
    let out = symbolic("Finance[IRR]([-100, 60, 60])");
    assert!(out.starts_with("Finance(IRR"), "unexpected: {out}");
}

#[test]
fn finance_npv_stays_unevaluated() {
    assert!(handles("NPV"));
    assert!(symbolic("with(Finance)").contains("NPV"));
    let out = symbolic("Finance[NPV](0.05, [-100, 60, 60])");
    assert!(out.starts_with("Finance(NPV"), "unexpected: {out}");
}

#[test]
fn finance_rate_stays_unevaluated() {
    assert!(handles("Rate"));
    assert!(symbolic("with(Finance)").contains("Rate"));
    let out = symbolic("Finance[Rate](1000, 1500, 5)");
    assert!(out.starts_with("Finance(Rate"), "unexpected: {out}");
}

#[test]
fn finance_annuity_stays_unevaluated() {
    assert!(handles("Annuity"));
    assert!(symbolic("with(Finance)").contains("Annuity"));
    let out = symbolic("Finance[Annuity](100, 0.05, 10)");
    assert!(out.starts_with("Finance(Annuity"), "unexpected: {out}");
}

#[test]
fn finance_future_value_stays_unevaluated() {
    assert!(handles("FutureValue"));
    assert!(symbolic("with(Finance)").contains("FutureValue"));
    let out = symbolic("Finance[FutureValue](1000, 0.05, 10)");
    assert!(out.starts_with("Finance(FutureValue"), "unexpected: {out}");
}

#[test]
fn finance_present_value_stays_unevaluated() {
    assert!(handles("PresentValue"));
    assert!(symbolic("with(Finance)").contains("PresentValue"));
    let out = symbolic("Finance[PresentValue](1000, 0.05, 10)");
    assert!(out.starts_with("Finance(PresentValue"), "unexpected: {out}");
}

#[test]
fn finance_package_is_registered() {
    assert!(handles("Finance"));
    assert!(symbolic("with(Finance)").starts_with('['));
}
