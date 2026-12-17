//! Verifies the conservative `orthopoly` package surface.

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
fn orthopoly_package_exports_short_names_through_qualified_calls() {
    assert_eq!(symbolic("orthopoly[T](2, x)"), "2*x^2-1");
    assert_eq!(symbolic("orthopoly[U](2, x)"), "4*x^2-1");
    assert_eq!(symbolic("orthopoly[H](2, x)"), "4*x^2-2");
    assert_eq!(symbolic("orthopoly[L](2, x)"), "x^2/2-2*x+1");
    assert_eq!(symbolic("orthopoly[P](2, x)"), "3/2*x^2-1/2");
    assert_eq!(symbolic("orthopoly[G](2, 1, x)"), "4*x^2-1");
    assert_eq!(symbolic("orthopoly[J](2, 0, 0, x)"), "3/2*x^2-1/2");
}

#[test]
fn orthopoly_package_does_not_claim_unqualified_short_names() {
    assert_eq!(symbolic("T(2, x)"), "T(2, x)");
    assert_eq!(symbolic("with(orthopoly)"), "[]");
}

#[test]
fn orthopoly_package_stays_unevaluated_for_unsupported_forms() {
    assert!(symbolic("orthopoly[T](1/2, x)").starts_with("orthopoly("));
    assert!(symbolic("orthopoly[G](2, lambda, x)").starts_with("orthopoly("));
    assert!(symbolic("orthopoly[Unknown](2, x)").starts_with("orthopoly("));
}
