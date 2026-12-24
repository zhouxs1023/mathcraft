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
fn pdetools_polynomial_solutions_stays_unevaluated() {
    assert!(handles("PolynomialSolutions"));
    assert!(symbolic("with(PDEtools)").contains("PolynomialSolutions"));
    let out = symbolic("PDEtools[PolynomialSolutions](PDE, f(x,y))");
    assert!(out.starts_with("PDEtools(PolynomialSolutions"), "unexpected: {out}");
}

#[test]
fn pdetools_numeric_pde_stays_unevaluated() {
    assert!(handles("NumericPDE"));
    assert!(handles("PDEtools:-NumericPDE"));
    assert!(symbolic("with(PDEtools)").contains("NumericPDE"));
    let out = symbolic("PDEtools[NumericPDE](PDE, f(x,t))");
    assert!(out.starts_with("PDEtools(NumericPDE"), "unexpected: {out}");
}

#[test]
fn pdetools_package_exports_all_requested_commands() {
    let exports = symbolic("with(PDEtools)");
    for name in [
        "pdsolve",
        "pdetest",
        "separability",
        "SeparationVariables",
        "InvariantSolutions",
        "Symmetry",
        "Infinitesimals",
        "ReducedPDE",
        "ConsistencyTest",
        "EulerLagrange",
        "DivergenceLagrange",
        "LaplacePDE",
        "WavePDE",
        "HeatPDE",
        "PolynomialSolutions",
        "NumericPDE",
        "PDEtools:-NumericPDE",
    ] {
        assert!(handles(name), "{name} should be owned by PDEtools");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn pdetools_heat_pde_stays_unevaluated() {
    assert!(handles("HeatPDE"));
    assert!(symbolic("with(PDEtools)").contains("HeatPDE"));
    let out = symbolic("PDEtools[HeatPDE](f(x,t), k)");
    assert!(out.starts_with("PDEtools(HeatPDE"), "unexpected: {out}");
}

#[test]
fn pdetools_wave_pde_stays_unevaluated() {
    assert!(handles("WavePDE"));
    assert!(symbolic("with(PDEtools)").contains("WavePDE"));
    let out = symbolic("PDEtools[WavePDE](f(x,t), c)");
    assert!(out.starts_with("PDEtools(WavePDE"), "unexpected: {out}");
}

#[test]
fn pdetools_laplace_pde_stays_unevaluated() {
    assert!(handles("LaplacePDE"));
    assert!(symbolic("with(PDEtools)").contains("LaplacePDE"));
    let out = symbolic("PDEtools[LaplacePDE](f(x,y))");
    assert!(out.starts_with("PDEtools(LaplacePDE"), "unexpected: {out}");
}

#[test]
fn pdetools_divergence_lagrange_stays_unevaluated() {
    assert!(handles("DivergenceLagrange"));
    assert!(symbolic("with(PDEtools)").contains("DivergenceLagrange"));
    let out = symbolic("PDEtools[DivergenceLagrange](L, u(x,t))");
    assert!(out.starts_with("PDEtools(DivergenceLagrange"), "unexpected: {out}");
}

#[test]
fn pdetools_euler_lagrange_stays_unevaluated() {
    assert!(handles("EulerLagrange"));
    assert!(symbolic("with(PDEtools)").contains("EulerLagrange"));
    let out = symbolic("PDEtools[EulerLagrange](L, u(x,t))");
    assert!(out.starts_with("PDEtools(EulerLagrange"), "unexpected: {out}");
}

#[test]
fn pdetools_consistency_test_stays_unevaluated() {
    assert!(handles("ConsistencyTest"));
    assert!(symbolic("with(PDEtools)").contains("ConsistencyTest"));
    let out = symbolic("PDEtools[ConsistencyTest](PDE, f(x,y))");
    assert!(out.starts_with("PDEtools(ConsistencyTest"), "unexpected: {out}");
}

#[test]
fn pdetools_reduced_pde_stays_unevaluated() {
    assert!(handles("ReducedPDE"));
    assert!(symbolic("with(PDEtools)").contains("ReducedPDE"));
    let out = symbolic("PDEtools[ReducedPDE](PDE, S)");
    assert!(out.starts_with("PDEtools(ReducedPDE"), "unexpected: {out}");
}

#[test]
fn pdetools_infinitesimals_stays_unevaluated() {
    assert!(handles("Infinitesimals"));
    assert!(symbolic("with(PDEtools)").contains("Infinitesimals"));
    let out = symbolic("PDEtools[Infinitesimals](PDE, f(x,y))");
    assert!(out.starts_with("PDEtools(Infinitesimals"), "unexpected: {out}");
}

#[test]
fn pdetools_symmetry_stays_unevaluated() {
    assert!(handles("Symmetry"));
    assert!(symbolic("with(PDEtools)").contains("Symmetry"));
    let out = symbolic("PDEtools[Symmetry](PDE, f(x,y))");
    assert!(out.starts_with("PDEtools(Symmetry"), "unexpected: {out}");
}

#[test]
fn pdetools_invariant_solutions_stays_unevaluated() {
    assert!(handles("InvariantSolutions"));
    assert!(symbolic("with(PDEtools)").contains("InvariantSolutions"));
    let out = symbolic("PDEtools[InvariantSolutions](PDE, f(x,y))");
    assert!(out.starts_with("PDEtools(InvariantSolutions"), "unexpected: {out}");
}

#[test]
fn pdetools_separation_variables_stays_unevaluated() {
    assert!(handles("SeparationVariables"));
    assert!(symbolic("with(PDEtools)").contains("SeparationVariables"));
    let out = symbolic("PDEtools[SeparationVariables](PDE, f(x,y))");
    assert!(out.starts_with("PDEtools(SeparationVariables"), "unexpected: {out}");
}

#[test]
fn pdetools_pdetest_is_exported_and_works() {
    assert!(handles("pdetest"));
    assert!(symbolic("with(PDEtools)").contains("pdetest"));
    let check = symbolic(
        "PDEtools[pdetest](f(x,y)=x^2*y/2+_F1(y), diff(f(x,y),x)=x*y)",
    );
    assert_eq!(check, "0");
}

#[test]
fn pdetools_pdsolve_is_exported_and_works() {
    assert!(handles("PDEtools"));
    assert!(handles("pdsolve"));
    assert!(symbolic("with(PDEtools)").contains("pdsolve"));
    let sol = symbolic("PDEtools[pdsolve](diff(f(x,y),x)=x*y, f(x,y))");
    assert!(sol.contains("_F1"), "unexpected: {sol}");
}
