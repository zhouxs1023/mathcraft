//! Verifies the conservative `RegularChains` package surface.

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
fn polynomial_ring_and_triangularize() {
    let ring = symbolic("RegularChains[PolynomialRing]([y,x])");
    assert!(ring.starts_with("PolynomialRing("), "unexpected: {ring}");

    let out = symbolic("RegularChains[Triangularize]([x-y, y^2-1], PolynomialRing([y,x]))");
    assert!(out.starts_with("[regular_chain"), "unexpected: {out}");

    let out = symbolic("RegularChains[Triangularize]([x*y-1, x+y], PolynomialRing([y,x]))");
    assert!(!out.starts_with("[regular_chain"), "unexpected: {out}");
}

#[test]
fn chain_inspection() {
    let equations = symbolic("RegularChains[Equations](regular_chain([x-y, y^2-1]))");
    assert!(equations.starts_with('['), "unexpected: {equations}");

    let inequations = symbolic(
        "RegularChains[Inequations](regular_chain([y*x-1, y^2-y]), PolynomialRing([y,x]))",
    );
    assert_eq!(inequations, "[y]", "unexpected: {inequations}");
}

#[test]
fn polynomial_inspection() {
    let main = symbolic("RegularChains[MainVariable](y*x-1, PolynomialRing([y,x]))");
    assert_eq!(main, "x", "unexpected: {main}");

    let initial = symbolic("RegularChains[Initial](y*x-1, PolynomialRing([y,x]))");
    assert_eq!(initial, "y", "unexpected: {initial}");

    let degree = symbolic("RegularChains[MainDegree](y^2-y, PolynomialRing([y,x]))");
    assert_eq!(degree, "2", "unexpected: {degree}");

    let tail = symbolic("RegularChains[Tail](y*x-1, PolynomialRing([y,x]))");
    assert!(!tail.starts_with("Tail("), "unexpected: {tail}");
}

#[test]
fn normal_form_and_pseudo_remainder() {
    let reduced = symbolic("RegularChains[NormalForm](x^2-1, regular_chain([x-1]))");
    assert_eq!(reduced, "0", "unexpected: {reduced}");

    let remainder = symbolic("RegularChains[SparsePseudoRemainder](x^2-1, x-1)");
    assert_eq!(remainder, "0", "unexpected: {remainder}");
}
