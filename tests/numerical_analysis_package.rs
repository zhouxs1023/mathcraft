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
fn numerical_analysis_spline_matches_curve_fitting() {
    assert!(handles("Spline"));
    assert!(symbolic("with(NumericalAnalysis)").contains("Spline"));
    let pkg = symbolic("NumericalAnalysis[Spline]([[0,0],[1,1],[2,0]], x)");
    let curve = symbolic("CurveFitting[Spline]([[0,0],[1,1],[2,0]], x)");
    assert_eq!(pkg, curve);
    assert!(!pkg.starts_with("NumericalAnalysis("), "unexpected: {pkg}");
}

#[test]
fn numerical_analysis_orthogonal_collocation_stays_unevaluated() {
    assert!(handles("OrthogonalCollocation"));
    assert!(symbolic("with(NumericalAnalysis)").contains("OrthogonalCollocation"));
    let out = symbolic("NumericalAnalysis[OrthogonalCollocation]([0, 1], 3)");
    assert!(
        out.starts_with("NumericalAnalysis(OrthogonalCollocation"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_chebyshev_collocation_stays_unevaluated() {
    assert!(handles("ChebyshevCollocation"));
    assert!(symbolic("with(NumericalAnalysis)").contains("ChebyshevCollocation"));
    let out = symbolic("NumericalAnalysis[ChebyshevCollocation](3)");
    assert!(
        out.starts_with("NumericalAnalysis(ChebyshevCollocation"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_legendre_collocation_stays_unevaluated() {
    assert!(handles("LegendreCollocation"));
    assert!(symbolic("with(NumericalAnalysis)").contains("LegendreCollocation"));
    let out = symbolic("NumericalAnalysis[LegendreCollocation](3)");
    assert!(
        out.starts_with("NumericalAnalysis(LegendreCollocation"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_spectral_derivative_matrix_stays_unevaluated() {
    assert!(handles("SpectralDerivativeMatrix"));
    assert!(symbolic("with(NumericalAnalysis)").contains("SpectralDerivativeMatrix"));
    let out = symbolic("NumericalAnalysis[SpectralDerivativeMatrix]([0, 1], 3)");
    assert!(
        out.starts_with("NumericalAnalysis(SpectralDerivativeMatrix"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_package_exports_all_requested_commands() {
    let exports = symbolic("with(NumericalAnalysis)");
    for name in [
        "Newton",
        "Secant",
        "FixedPointIteration",
        "TrapezoidalRule",
        "SimpsonRule",
        "Romberg",
        "EulerMethod",
        "RungeKutta",
        "AdamsBashforth",
        "BVP",
        "Interpolate",
        "Spline",
        "OrthogonalCollocation",
        "ChebyshevCollocation",
        "LegendreCollocation",
        "SpectralDerivativeMatrix",
    ] {
        assert!(handles(name), "{name} should be owned by NumericalAnalysis");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn numerical_analysis_interpolate_stays_unevaluated() {
    assert!(handles("Interpolate"));
    assert!(symbolic("with(NumericalAnalysis)").contains("Interpolate"));
    let out = symbolic("NumericalAnalysis[Interpolate]([[0,0],[1,1]], x)");
    assert!(
        out.starts_with("NumericalAnalysis(Interpolate"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_bvp_stays_unevaluated() {
    assert!(handles("BVP"));
    assert!(symbolic("with(NumericalAnalysis)").contains("BVP"));
    let out = symbolic("NumericalAnalysis[BVP](diff(y(x),x,x)=-y(x), y(0)=0, y(1)=1)");
    assert!(out.starts_with("NumericalAnalysis(BVP"), "unexpected: {out}");
}

#[test]
fn numerical_analysis_adams_bashforth_stays_unevaluated() {
    assert!(handles("AdamsBashforth"));
    assert!(symbolic("with(NumericalAnalysis)").contains("AdamsBashforth"));
    let out = symbolic("NumericalAnalysis[AdamsBashforth](diff(y(x),x)=y(x), y(0)=1, x=1)");
    assert!(
        out.starts_with("NumericalAnalysis(AdamsBashforth"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_runge_kutta_stays_unevaluated() {
    assert!(handles("RungeKutta"));
    assert!(symbolic("with(NumericalAnalysis)").contains("RungeKutta"));
    let out = symbolic("NumericalAnalysis[RungeKutta](diff(y(x),x)=y(x), y(0)=1, x=1)");
    assert!(
        out.starts_with("NumericalAnalysis(RungeKutta"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_euler_method_stays_unevaluated() {
    assert!(handles("EulerMethod"));
    assert!(symbolic("with(NumericalAnalysis)").contains("EulerMethod"));
    let out = symbolic("NumericalAnalysis[EulerMethod](diff(y(x),x)=y(x), y(0)=1, x=1)");
    assert!(
        out.starts_with("NumericalAnalysis(EulerMethod"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_romberg_stays_unevaluated() {
    assert!(handles("Romberg"));
    assert!(symbolic("with(NumericalAnalysis)").contains("Romberg"));
    let out = symbolic("NumericalAnalysis[Romberg](x^2, x=0..1)");
    assert!(out.starts_with("NumericalAnalysis(Romberg"), "unexpected: {out}");
}

#[test]
fn numerical_analysis_simpson_rule_stays_unevaluated() {
    assert!(handles("SimpsonRule"));
    assert!(symbolic("with(NumericalAnalysis)").contains("SimpsonRule"));
    let out = symbolic("NumericalAnalysis[SimpsonRule](x^2, x=0..1)");
    assert!(
        out.starts_with("NumericalAnalysis(SimpsonRule"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_trapezoidal_rule_stays_unevaluated() {
    assert!(handles("TrapezoidalRule"));
    assert!(symbolic("with(NumericalAnalysis)").contains("TrapezoidalRule"));
    let out = symbolic("NumericalAnalysis[TrapezoidalRule](x^2, x=0..1)");
    assert!(
        out.starts_with("NumericalAnalysis(TrapezoidalRule"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_fixed_point_iteration_stays_unevaluated() {
    assert!(handles("FixedPointIteration"));
    assert!(symbolic("with(NumericalAnalysis)").contains("FixedPointIteration"));
    let out = symbolic("NumericalAnalysis[FixedPointIteration](cos(x), x=0.5)");
    assert!(
        out.starts_with("NumericalAnalysis(FixedPointIteration"),
        "unexpected: {out}"
    );
}

#[test]
fn numerical_analysis_secant_finds_root() {
    assert!(handles("Secant"));
    assert!(symbolic("with(NumericalAnalysis)").contains("Secant"));
    let out = symbolic("NumericalAnalysis[Secant](cos(x)-x, x=0..1)");
    let value: f64 = out.parse().expect("numeric: {out}");
    assert!((value - 0.739_085_133_2).abs() < 1e-6, "unexpected: {out}");
}

#[test]
fn numerical_analysis_newton_finds_root() {
    assert!(handles("Newton"));
    assert!(symbolic("with(NumericalAnalysis)").contains("Newton"));
    let out = symbolic("NumericalAnalysis[Newton](cos(x)-x, x=0.5)");
    let value: f64 = out.parse().expect("numeric: {out}");
    assert!((value - 0.739_085_133_2).abs() < 1e-6, "unexpected: {out}");
}

#[test]
fn numerical_analysis_package_is_registered() {
    assert!(handles("NumericalAnalysis"));
    let exports = symbolic("with(NumericalAnalysis)");
    assert!(exports.starts_with('['), "unexpected: {exports}");
}
