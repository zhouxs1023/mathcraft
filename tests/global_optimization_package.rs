//! Verifies the conservative `GlobalOptimization` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn global_optimization_global_maximize_stays_unevaluated() {
    assert!(handles("GlobalMaximize"));
    assert!(symbolic("with(GlobalOptimization)").contains("GlobalMaximize"));
    let out = symbolic("GlobalOptimization[GlobalMaximize](-(x-2)^2+3, x=-5..5)");
    assert!(
        out.starts_with("GlobalOptimization(GlobalMaximize"),
        "unexpected: {out}"
    );
}

#[test]
fn global_optimization_global_minimize_stays_unevaluated() {
    assert!(handles("GlobalMinimize"));
    assert!(symbolic("with(GlobalOptimization)").contains("GlobalMinimize"));
    let out = symbolic("GlobalOptimization[GlobalMinimize]((x-2)^2+3, x=-5..5)");
    assert!(
        out.starts_with("GlobalOptimization(GlobalMinimize"),
        "unexpected: {out}"
    );
}

#[test]
fn global_optimization_package_is_registered() {
    assert!(handles("GlobalOptimization"));
    assert!(symbolic("with(GlobalOptimization)").starts_with('['));
}
