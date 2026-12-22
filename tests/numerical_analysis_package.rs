//! Verifies the `NumericalAnalysis` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn numerical_analysis_package_is_registered() {
    assert!(handles("NumericalAnalysis"));
    let exports = symbolic("with(NumericalAnalysis)");
    assert!(exports.starts_with('['), "unexpected: {exports}");
}
