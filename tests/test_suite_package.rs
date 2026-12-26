//! Verifies the conservative `TestSuite` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn test_suite_test_suite_stays_unevaluated() {
    assert!(handles("TestSuite"));
    assert!(symbolic("with(TestSuite)").contains("TestSuite"));
    let out = symbolic("TestSuite[TestSuite]()");
    assert!(out.starts_with("TestSuite(TestSuite"), "unexpected: {out}");
}
