//! Verifies the supplemented `PDEtools` command surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn pdetools_pdsolve_is_exported_and_works() {
    assert!(handles("PDEtools"));
    assert!(handles("pdsolve"));
    assert!(symbolic("with(PDEtools)").contains("pdsolve"));
    let sol = symbolic("PDEtools[pdsolve](diff(f(x,y),x)=x*y, f(x,y))");
    assert!(sol.contains("_F1"), "unexpected: {sol}");
}
