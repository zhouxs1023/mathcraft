//! Verifies the conservative `Fractals` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn fractals_fractals_stays_unevaluated() {
    assert!(handles("Fractals"));
    assert!(symbolic("with(Fractals)").contains("Fractals"));
    let out = symbolic("Fractals[Fractals]()");
    assert!(out.starts_with("Fractals(Fractals"), "unexpected: {out}");
}

#[test]
fn fractals_mandelbrot_stays_unevaluated() {
    assert!(handles("Mandelbrot"));
    assert!(symbolic("with(Fractals)").contains("Mandelbrot"));
    let out = symbolic("Fractals[Mandelbrot](z)");
    assert!(out.starts_with("Fractals(Mandelbrot"), "unexpected: {out}");
}

#[test]
fn fractals_julia_stays_unevaluated() {
    assert!(handles("Julia"));
    assert!(symbolic("with(Fractals)").contains("Julia"));
    let out = symbolic("Fractals[Julia](z, c)");
    assert!(out.starts_with("Fractals(Julia"), "unexpected: {out}");
}

#[test]
fn fractals_newton_fractal_stays_unevaluated() {
    assert!(handles("NewtonFractal"));
    assert!(symbolic("with(Fractals)").contains("NewtonFractal"));
    let out = symbolic("Fractals[NewtonFractal](f, z)");
    assert!(
        out.starts_with("Fractals(NewtonFractal"),
        "unexpected: {out}"
    );
}

#[test]
fn fractals_iterate_fractal_stays_unevaluated() {
    assert!(handles("IterateFractal"));
    assert!(symbolic("with(Fractals)").contains("IterateFractal"));
    let out = symbolic("Fractals[IterateFractal](f, z0, n)");
    assert!(
        out.starts_with("Fractals(IterateFractal"),
        "unexpected: {out}"
    );
}

#[test]
fn fractals_escape_time_stays_unevaluated() {
    assert!(handles("EscapeTime"));
    assert!(symbolic("with(Fractals)").contains("EscapeTime"));
    let out = symbolic("Fractals[EscapeTime](f, z0, n)");
    assert!(out.starts_with("Fractals(EscapeTime"), "unexpected: {out}");
}

#[test]
fn fractals_fractal_plot_stays_unevaluated() {
    assert!(handles("FractalPlot"));
    assert!(symbolic("with(Fractals)").contains("FractalPlot"));
    let out = symbolic("Fractals[FractalPlot](f, -2..2)");
    assert!(out.starts_with("Fractals(FractalPlot"), "unexpected: {out}");
}

#[test]
fn fractals_package_exports_all_requested_commands() {
    let exports = symbolic("with(Fractals)");
    for name in [
        "Fractals",
        "Mandelbrot",
        "Julia",
        "NewtonFractal",
        "IterateFractal",
        "EscapeTime",
        "FractalPlot",
    ] {
        assert!(handles(name), "{name} should be owned by Fractals");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn fractals_package_is_registered() {
    assert!(handles("Fractals"));
    assert!(symbolic("with(Fractals)").starts_with('['));
}
