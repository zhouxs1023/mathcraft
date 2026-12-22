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
fn global_optimization_multistart_stays_unevaluated() {
    assert!(handles("Multistart"));
    assert!(symbolic("with(GlobalOptimization)").contains("Multistart"));
    let out = symbolic("GlobalOptimization[Multistart](f(x), x=-5..5)");
    assert!(
        out.starts_with("GlobalOptimization(Multistart"),
        "unexpected: {out}"
    );
}

#[test]
fn global_optimization_package_exports_all_requested_commands() {
    let exports = symbolic("with(GlobalOptimization)");
    for name in [
        "GlobalMinimize",
        "GlobalMaximize",
        "SimulatedAnnealing",
        "GeneticAlgorithm",
        "RandomSearch",
        "Multistart",
    ] {
        assert!(handles(name), "{name} should be owned by GlobalOptimization");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn global_optimization_random_search_stays_unevaluated() {
    assert!(handles("RandomSearch"));
    assert!(symbolic("with(GlobalOptimization)").contains("RandomSearch"));
    let out = symbolic("GlobalOptimization[RandomSearch](f(x), x=-5..5)");
    assert!(
        out.starts_with("GlobalOptimization(RandomSearch"),
        "unexpected: {out}"
    );
}

#[test]
fn global_optimization_genetic_algorithm_stays_unevaluated() {
    assert!(handles("GeneticAlgorithm"));
    assert!(symbolic("with(GlobalOptimization)").contains("GeneticAlgorithm"));
    let out = symbolic("GlobalOptimization[GeneticAlgorithm](f(x), x=-5..5)");
    assert!(
        out.starts_with("GlobalOptimization(GeneticAlgorithm"),
        "unexpected: {out}"
    );
}

#[test]
fn global_optimization_simulated_annealing_stays_unevaluated() {
    assert!(handles("SimulatedAnnealing"));
    assert!(symbolic("with(GlobalOptimization)").contains("SimulatedAnnealing"));
    let out = symbolic("GlobalOptimization[SimulatedAnnealing](f(x), x=-5..5)");
    assert!(
        out.starts_with("GlobalOptimization(SimulatedAnnealing"),
        "unexpected: {out}"
    );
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
