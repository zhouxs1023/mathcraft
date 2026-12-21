//! Verifies the conservative `conformal` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn conformal_derivative_map_stays_unevaluated() {
    assert!(handles("DerivativeMap"));
    assert!(symbolic("with(conformal)").contains("DerivativeMap"));
    let out = symbolic("conformal[DerivativeMap](f(z), z)");
    assert!(out.starts_with("conformal(DerivativeMap"), "unexpected: {out}");
}

#[test]
fn conformal_map_evaluation_stays_unevaluated() {
    assert!(handles("MapEvaluation"));
    assert!(symbolic("with(conformal)").contains("MapEvaluation"));
    let out = symbolic("conformal[MapEvaluation](f(z), z, z0)");
    assert!(out.starts_with("conformal(MapEvaluation"), "unexpected: {out}");
}

#[test]
fn conformal_polygon_map_stays_unevaluated() {
    assert!(handles("PolygonMap"));
    assert!(symbolic("with(conformal)").contains("PolygonMap"));
    let out = symbolic("conformal[PolygonMap](z, a, b, c)");
    assert!(out.starts_with("conformal(PolygonMap"), "unexpected: {out}");
}

#[test]
fn conformal_half_plane_map_stays_unevaluated() {
    assert!(handles("HalfPlaneMap"));
    assert!(symbolic("with(conformal)").contains("HalfPlaneMap"));
    let out = symbolic("conformal[HalfPlaneMap](z, a, b)");
    assert!(out.starts_with("conformal(HalfPlaneMap"), "unexpected: {out}");
}

#[test]
fn conformal_disk_map_stays_unevaluated() {
    assert!(handles("DiskMap"));
    assert!(symbolic("with(conformal)").contains("DiskMap"));
    let out = symbolic("conformal[DiskMap](z, a, r)");
    assert!(out.starts_with("conformal(DiskMap"), "unexpected: {out}");
}

#[test]
fn conformal_schwarz_christoffel_stays_unevaluated() {
    assert!(handles("SchwarzChristoffel"));
    assert!(symbolic("with(conformal)").contains("SchwarzChristoffel"));
    let out = symbolic("conformal[SchwarzChristoffel](z, a, b)");
    assert!(out.starts_with("conformal(SchwarzChristoffel"), "unexpected: {out}");
}

#[test]
fn conformal_conformal_map_stays_unevaluated() {
    assert!(handles("ConformalMap"));
    assert!(symbolic("with(conformal)").contains("ConformalMap"));
    let out = symbolic("conformal[ConformalMap](f(z), z)");
    assert!(out.starts_with("conformal(ConformalMap"), "unexpected: {out}");
}

#[test]
fn conformal_package_is_registered() {
    assert!(handles("conformal"));
    assert!(symbolic("with(conformal)").starts_with('['), "unexpected: {}", symbolic("with(conformal)"));
}
