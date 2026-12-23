//! Verifies the conservative `LREtools` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn lretools_guess_recurrence_stays_unevaluated() {
    assert!(handles("GuessRecurrence"));
    assert!(symbolic("with(LREtools)").contains("GuessRecurrence"));
    let out = symbolic("LREtools[GuessRecurrence]([1, 1, 2, 3, 5, 8], u(n))");
    assert!(
        out.starts_with("LREtools(GuessRecurrence"),
        "unexpected: {out}"
    );
}

#[test]
fn lretools_operator_to_recurrence_stays_unevaluated() {
    assert!(handles("OperatorToRecurrence"));
    assert!(symbolic("with(LREtools)").contains("OperatorToRecurrence"));
    let out = symbolic("LREtools[OperatorToRecurrence]((n+1)*E-(n+2), u(n), E)");
    assert!(
        out.starts_with("LREtools(OperatorToRecurrence"),
        "unexpected: {out}"
    );
}

#[test]
fn lretools_recurrence_to_operator_stays_unevaluated() {
    assert!(handles("RecurrenceToOperator"));
    assert!(symbolic("with(LREtools)").contains("RecurrenceToOperator"));
    let out = symbolic(
        "LREtools[RecurrenceToOperator]((n+1)*u(n+1)-(n+2)*u(n)=0, u(n), E)",
    );
    assert!(
        out.starts_with("LREtools(RecurrenceToOperator"),
        "unexpected: {out}"
    );
}

#[test]
fn lretools_order_stays_unevaluated() {
    assert!(handles("Order"));
    assert!(symbolic("with(LREtools)").contains("Order"));
    let out = symbolic("LREtools[Order]((n+1)*u(n+1)-(n+2)*u(n)=0, u(n))");
    assert!(out.starts_with("LREtools(Order"), "unexpected: {out}");
}

#[test]
fn lretools_hypergeometric_solution_stays_unevaluated() {
    assert!(handles("HypergeometricSolution"));
    assert!(symbolic("with(LREtools)").contains("HypergeometricSolution"));
    let out = symbolic(
        "LREtools[HypergeometricSolution]((n+1)*u(n+1)-(n+2)*u(n)=0, u(n))",
    );
    assert!(
        out.starts_with("LREtools(HypergeometricSolution"),
        "unexpected: {out}"
    );
}

#[test]
fn lretools_is_hypergeometric_solution_stays_unevaluated() {
    assert!(handles("IsHypergeometricSolution"));
    assert!(symbolic("with(LREtools)").contains("IsHypergeometricSolution"));
    let out = symbolic(
        "LREtools[IsHypergeometricSolution]((n+1)*u(n+1)-(n+2)*u(n)=0, u(n))",
    );
    assert!(
        out.starts_with("LREtools(IsHypergeometricSolution"),
        "unexpected: {out}"
    );
}

#[test]
fn rsolve_is_already_available() {
    assert_eq!(
        symbolic("rsolve({f(n)=f(n-1)+1, f(0)=0}, f)"),
        "n"
    );
    assert_eq!(symbolic("rsolve({f(n)=2*f(n-1), f(0)=3}, f)"), "3*2^n");
}

#[test]
fn lretools_package_exports_all_requested_commands() {
    let exports = symbolic("with(LREtools)");
    for name in [
        "IsHypergeometricSolution",
        "HypergeometricSolution",
        "Order",
        "RecurrenceToOperator",
        "OperatorToRecurrence",
        "GuessRecurrence",
    ] {
        assert!(handles(name), "{name} should be owned by LREtools");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn lretools_package_is_registered() {
    assert!(handles("LREtools"));
    assert!(symbolic("with(LREtools)").starts_with('['));
}
