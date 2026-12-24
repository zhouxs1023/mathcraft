//! Verifies the conservative `Statistics` hypothesis-test command surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn statistics_hypothesis_tests_stays_unevaluated() {
    assert!(handles("HypothesisTests"));
    assert!(handles("Statistics:-HypothesisTests"));
    assert!(symbolic("with(Statistics)").contains("HypothesisTests"));
    let out = symbolic("Statistics[HypothesisTests]()");
    assert!(
        out.starts_with("Statistics(HypothesisTests"),
        "unexpected: {out}"
    );
}

#[test]
fn statistics_t_test_stays_unevaluated() {
    assert!(handles("TTest"));
    assert!(symbolic("with(Statistics)").contains("TTest"));
    let out = symbolic("Statistics[TTest]([1, 2, 3], 2)");
    assert!(out.starts_with("Statistics(TTest"), "unexpected: {out}");
}

#[test]
fn statistics_z_test_stays_unevaluated() {
    assert!(handles("ZTest"));
    assert!(symbolic("with(Statistics)").contains("ZTest"));
    let out = symbolic("Statistics[ZTest]([1, 2, 3], 2, 1)");
    assert!(out.starts_with("Statistics(ZTest"), "unexpected: {out}");
}

#[test]
fn statistics_chi_square_test_stays_unevaluated() {
    assert!(handles("ChiSquareTest"));
    assert!(symbolic("with(Statistics)").contains("ChiSquareTest"));
    let out = symbolic("Statistics[ChiSquareTest]([1, 2, 3], 1)");
    assert!(
        out.starts_with("Statistics(ChiSquareTest"),
        "unexpected: {out}"
    );
}

#[test]
fn statistics_f_test_stays_unevaluated() {
    assert!(handles("FTest"));
    assert!(symbolic("with(Statistics)").contains("FTest"));
    let out = symbolic("Statistics[FTest]([1, 2, 3], [2, 4, 6])");
    assert!(out.starts_with("Statistics(FTest"), "unexpected: {out}");
}

#[test]
fn statistics_anova_stays_unevaluated() {
    assert!(handles("ANOVA"));
    assert!(symbolic("with(Statistics)").contains("ANOVA"));
    let out = symbolic("Statistics[ANOVA]([[1, 2, 3], [4, 5, 6]])");
    assert!(out.starts_with("Statistics(ANOVA"), "unexpected: {out}");
}

#[test]
fn statistics_correlation_test_stays_unevaluated() {
    assert!(handles("CorrelationTest"));
    assert!(symbolic("with(Statistics)").contains("CorrelationTest"));
    let out = symbolic("Statistics[CorrelationTest]([1, 2, 3], [2, 4, 6])");
    assert!(
        out.starts_with("Statistics(CorrelationTest"),
        "unexpected: {out}"
    );
}

#[test]
fn statistics_goodness_of_fit_stays_unevaluated() {
    assert!(handles("GoodnessOfFit"));
    assert!(symbolic("with(Statistics)").contains("GoodnessOfFit"));
    let out = symbolic("Statistics[GoodnessOfFit]([1, 2, 3], ChiSquare(2))");
    assert!(
        out.starts_with("Statistics(GoodnessOfFit"),
        "unexpected: {out}"
    );
}

#[test]
fn statistics_confidence_interval_stays_unevaluated() {
    assert!(handles("ConfidenceInterval"));
    assert!(symbolic("with(Statistics)").contains("ConfidenceInterval"));
    let out = symbolic("Statistics[ConfidenceInterval](Normal(0, 1), 0.95)");
    assert!(
        out.starts_with("Statistics(ConfidenceInterval"),
        "unexpected: {out}"
    );
}

#[test]
fn statistics_hypothesis_tests_package_exports_all_requested_commands() {
    let exports = symbolic("with(Statistics)");
    for name in [
        "HypothesisTests",
        "Statistics:-HypothesisTests",
        "TTest",
        "ZTest",
        "ChiSquareTest",
        "FTest",
        "ANOVA",
        "CorrelationTest",
        "GoodnessOfFit",
        "ConfidenceInterval",
    ] {
        assert!(handles(name), "{name} should be owned by Statistics");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}
