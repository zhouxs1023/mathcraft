//! Verifies the conservative `DifferentialOperators` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn differential_operators_doperator_stays_unevaluated() {
    assert!(handles("DOperator"));
    assert!(symbolic("with(DifferentialOperators)").contains("DOperator"));
    let out = symbolic("DifferentialOperators[DOperator]()");
    assert!(
        out.starts_with("DifferentialOperators(DOperator"),
        "unexpected: {out}"
    );
}

#[test]
fn differential_operators_operator_multiply_stays_unevaluated() {
    assert!(handles("OperatorMultiply"));
    assert!(symbolic("with(DifferentialOperators)").contains("OperatorMultiply"));
    let out = symbolic("DifferentialOperators[OperatorMultiply]()");
    assert!(
        out.starts_with("DifferentialOperators(OperatorMultiply"),
        "unexpected: {out}"
    );
}

#[test]
fn differential_operators_factor_operator_stays_unevaluated() {
    assert!(handles("FactorOperator"));
    assert!(symbolic("with(DifferentialOperators)").contains("FactorOperator"));
    let out = symbolic("DifferentialOperators[FactorOperator]()");
    assert!(
        out.starts_with("DifferentialOperators(FactorOperator"),
        "unexpected: {out}"
    );
}

#[test]
fn differential_operators_formal_solution_stays_unevaluated() {
    assert!(handles("FormalSolution"));
    assert!(symbolic("with(DifferentialOperators)").contains("FormalSolution"));
    let out = symbolic("DifferentialOperators[FormalSolution]()");
    assert!(
        out.starts_with("DifferentialOperators(FormalSolution"),
        "unexpected: {out}"
    );
}

#[test]
fn differential_operators_package_exports_all_requested_commands() {
    let exports = symbolic("with(DifferentialOperators)");
    for name in [
        "DifferentialOperators", "DOperator", "OperatorMultiply", "FactorOperator", "FormalSolution",
    ] {
        assert!(handles(name), "{name} should be owned by DifferentialOperators");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn differential_operators_package_is_registered() {
    assert!(handles("DifferentialOperators"));
    assert!(symbolic("with(DifferentialOperators)").starts_with('['));
}