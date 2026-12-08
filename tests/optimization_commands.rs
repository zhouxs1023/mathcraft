//! Verifies the Maple-style Optimization commands.

use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

fn first_number(out: &str) -> f64 {
    let token: String = out
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        .collect();
    token.parse().unwrap_or_else(|_| panic!("number in: {out}"))
}

#[test]
fn minimize_unconstrained_quadratic() {
    let out = symbolic("Minimize((x-2)^2 + 3)");
    let value = first_number(&out);
    assert!((value - 3.0).abs() < 1e-3, "unexpected: {out}");
    assert!(out.contains("x=2") || out.contains("x = 2") || out.contains("1.999") || out.contains("2.000"), "unexpected: {out}");
}

#[test]
fn maximize_unconstrained_quadratic() {
    let out = symbolic("Maximize(-(x-1)^2 + 5)");
    let value = first_number(&out);
    assert!((value - 5.0).abs() < 1e-3, "unexpected: {out}");
    assert!(out.contains("x=1") || out.contains("x = 1") || out.contains("0.999") || out.contains("1.000"), "unexpected: {out}");
}

#[test]
fn lpsolve_linear_program() {
    let out = symbolic("LPSolve(-x-y, {x>=0, y>=0, x+y<=1})");
    let value = first_number(&out);
    assert!((value + 1.0).abs() < 1e-2, "unexpected: {out}");
    assert!(out.contains("x=") && out.contains("y="), "unexpected: {out}");
}

#[test]
fn lssolve_linear_residuals() {
    let out = symbolic("LSSolve([x-1, x-3])");
    let value = first_number(&out);
    assert!((value - 2.0).abs() < 1e-2, "unexpected: {out}");
    assert!(out.contains("x=2") || out.contains("x = 2") || out.contains("1.999") || out.contains("2.000"), "unexpected: {out}");
}

#[test]
fn nlpsolve_quadratic_constraint() {
    let out = symbolic("NLPSolve((x-1)^2 + (y-2)^2, {x+y=1})");
    let value = first_number(&out);
    assert!((value - 2.0).abs() < 5e-2, "unexpected: {out}");
}

#[test]
fn qpsolve_quadratic_program() {
    let out = symbolic("QPSolve((x-1)^2 + (y-2)^2, {x+y=1, x>=0, y>=0})");
    let value = first_number(&out);
    assert!((value - 2.0).abs() < 5e-2, "unexpected: {out}");
    assert!(out.contains("x=") && out.contains("y="), "unexpected: {out}");
}

#[test]
fn interactive_returns_inert_descriptor() {
    let out = symbolic("Optimization[Interactive]((x-1)^2)");
    assert_eq!(out, "Interactive()");
}
