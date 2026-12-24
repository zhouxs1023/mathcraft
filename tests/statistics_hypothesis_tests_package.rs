//! Verifies the conservative `Statistics` hypothesis-test command surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn statistics_hypothesis_tests_stays_unevaluated() {
    assert!(handles("HypothesisTests"));
    assert!(handles("Statistics:-HypothesisTests"));
    assert!(symbolic("with(Statistics)").contains("HypothesisTests"));
    let out = symbolic("Statistics[HypothesisTests]()");
    assert!(
        out.starts_with("Statistics(HypothesisTests"),
        "unexpected: {out}"
    );
}
