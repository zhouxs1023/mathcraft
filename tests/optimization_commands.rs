//! Verifies the Maple-style Optimization commands.

use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn minimize_unconstrained_quadratic() {
    let out = symbolic("Minimize((x-2)^2 + 3)");
    assert!(out.starts_with("3"), "unexpected: {out}");
    assert!(out.contains("x=2") || out.contains("x = 2"), "unexpected: {out}");
}
