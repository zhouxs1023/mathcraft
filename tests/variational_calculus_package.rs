//! Verifies the conservative `VariationalCalculus` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn variational_calculus_variational_calculus_stays_unevaluated() {
    assert!(handles("VariationalCalculus"));
    assert!(symbolic("with(VariationalCalculus)").contains("VariationalCalculus"));
    let out = symbolic("VariationalCalculus[VariationalCalculus]()");
    assert!(
        out.starts_with("VariationalCalculus(VariationalCalculus"),
        "unexpected: {out}"
    );
}
