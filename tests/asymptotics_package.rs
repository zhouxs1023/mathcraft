//! Verifies the conservative `Asymptotics` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn asymptotics_asymptotics_stays_unevaluated() {
    assert!(handles("Asymptotics"));
    assert!(symbolic("with(Asymptotics)").contains("Asymptotics"));
    let out = symbolic("Asymptotics[Asymptotics]()");
    assert!(out.starts_with("Asymptotics(Asymptotics"), "unexpected: {out}");
}

#[test]
fn asymptotics_asymptotic_stays_unevaluated() {
    assert!(handles("Asymptotic"));
    assert!(symbolic("with(Asymptotics)").contains("Asymptotic"));
    let out = symbolic("Asymptotics[Asymptotic]()");
    assert!(out.starts_with("Asymptotics(Asymptotic"), "unexpected: {out}");
}

#[test]
fn asymptotics_series_asymptotic_stays_unevaluated() {
    assert!(handles("SeriesAsymptotic"));
    assert!(symbolic("with(Asymptotics)").contains("SeriesAsymptotic"));
    let out = symbolic("Asymptotics[SeriesAsymptotic]()");
    assert!(out.starts_with("Asymptotics(SeriesAsymptotic"), "unexpected: {out}");
}

#[test]
fn asymptotics_laplace_method_stays_unevaluated() {
    assert!(handles("LaplaceMethod"));
    assert!(symbolic("with(Asymptotics)").contains("LaplaceMethod"));
    let out = symbolic("Asymptotics[LaplaceMethod]()");
    assert!(out.starts_with("Asymptotics(LaplaceMethod"), "unexpected: {out}");
}

#[test]
fn asymptotics_method_of_steepest_descent_stays_unevaluated() {
    assert!(handles("MethodOfSteepestDescent"));
    assert!(symbolic("with(Asymptotics)").contains("MethodOfSteepestDescent"));
    let out = symbolic("Asymptotics[MethodOfSteepestDescent]()");
    assert!(out.starts_with("Asymptotics(MethodOfSteepestDescent"), "unexpected: {out}");
}

#[test]
fn asymptotics_dominant_term_stays_unevaluated() {
    assert!(handles("DominantTerm"));
    assert!(symbolic("with(Asymptotics)").contains("DominantTerm"));
    let out = symbolic("Asymptotics[DominantTerm]()");
    assert!(out.starts_with("Asymptotics(DominantTerm"), "unexpected: {out}");
}
