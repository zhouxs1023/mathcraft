//! Verifies the conservative `p-adic` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn padic_padic_stays_unevaluated() {
    assert!(handles("p-adic"));
    assert!(handles("padic"));
    assert!(handles("Padic"));
    assert!(symbolic("with(padic)").contains("Padic"));
    let out = symbolic("Padic()");
    assert!(out.starts_with("Padic("), "unexpected: {out}");
}
