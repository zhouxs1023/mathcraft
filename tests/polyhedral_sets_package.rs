//! Verifies the conservative `PolyhedralSets` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn polyhedral_sets_contains_point_stays_unevaluated() {
    assert!(handles("ContainsPoint"));
    assert!(symbolic("with(PolyhedralSets)").contains("ContainsPoint"));
    let out = symbolic("PolyhedralSets[ContainsPoint](p, [0, 0])");
    assert!(
        out.starts_with("PolyhedralSets(ContainsPoint"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_volume_stays_unevaluated() {
    assert!(handles("Volume"));
    assert!(symbolic("with(PolyhedralSets)").contains("Volume"));
    let out = symbolic("PolyhedralSets[Volume](p)");
    assert!(
        out.starts_with("PolyhedralSets(Volume"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_is_full_dimensional_stays_unevaluated() {
    assert!(handles("IsFullDimensional"));
    assert!(symbolic("with(PolyhedralSets)").contains("IsFullDimensional"));
    let out = symbolic("PolyhedralSets[IsFullDimensional](p)");
    assert!(
        out.starts_with("PolyhedralSets(IsFullDimensional"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_is_bounded_stays_unevaluated() {
    assert!(handles("IsBounded"));
    assert!(symbolic("with(PolyhedralSets)").contains("IsBounded"));
    let out = symbolic("PolyhedralSets[IsBounded](p)");
    assert!(
        out.starts_with("PolyhedralSets(IsBounded"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_facets_stays_unevaluated() {
    assert!(handles("Facets"));
    assert!(symbolic("with(PolyhedralSets)").contains("Facets"));
    let out = symbolic("PolyhedralSets[Facets](p)");
    assert!(out.starts_with("PolyhedralSets(Facets"), "unexpected: {out}");
}

#[test]
fn polyhedral_sets_edges_stays_unevaluated() {
    assert!(handles("Edges"));
    assert!(symbolic("with(PolyhedralSets)").contains("Edges"));
    let out = symbolic("PolyhedralSets[Edges](p)");
    assert!(out.starts_with("PolyhedralSets(Edges"), "unexpected: {out}");
}

#[test]
fn polyhedral_sets_vertices_stays_unevaluated() {
    assert!(handles("Vertices"));
    assert!(symbolic("with(PolyhedralSets)").contains("Vertices"));
    let out = symbolic("PolyhedralSets[Vertices](p)");
    assert!(
        out.starts_with("PolyhedralSets(Vertices"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_faces_stays_unevaluated() {
    assert!(handles("Faces"));
    assert!(symbolic("with(PolyhedralSets)").contains("Faces"));
    let out = symbolic("PolyhedralSets[Faces](p)");
    assert!(out.starts_with("PolyhedralSets(Faces"), "unexpected: {out}");
}

#[test]
fn polyhedral_sets_minkowski_sum_stays_unevaluated() {
    assert!(handles("MinkowskiSum"));
    assert!(symbolic("with(PolyhedralSets)").contains("MinkowskiSum"));
    let out = symbolic("PolyhedralSets[MinkowskiSum](p1, p2)");
    assert!(
        out.starts_with("PolyhedralSets(MinkowskiSum"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_union_stays_unevaluated() {
    assert!(handles("Union"));
    assert!(symbolic("with(PolyhedralSets)").contains("Union"));
    let out = symbolic("PolyhedralSets[Union](p1, p2)");
    assert!(out.starts_with("PolyhedralSets(Union"), "unexpected: {out}");
}

#[test]
fn polyhedral_sets_intersection_stays_unevaluated() {
    assert!(handles("Intersection"));
    assert!(symbolic("with(PolyhedralSets)").contains("Intersection"));
    let out = symbolic("PolyhedralSets[Intersection](p1, p2)");
    assert!(
        out.starts_with("PolyhedralSets(Intersection"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_convex_hull_stays_unevaluated() {
    assert!(handles("ConvexHull"));
    assert!(symbolic("with(PolyhedralSets)").contains("ConvexHull"));
    let out = symbolic("PolyhedralSets[ConvexHull]([[0,0],[1,0],[0,1]])");
    assert!(
        out.starts_with("PolyhedralSets(ConvexHull"),
        "unexpected: {out}"
    );
}

#[test]
fn polyhedral_sets_polyhedron_stays_unevaluated() {
    assert!(handles("Polyhedron"));
    assert!(symbolic("with(PolyhedralSets)").contains("Polyhedron"));
    let out = symbolic("PolyhedralSets[Polyhedron]([{x>=0, y>=0, x+y<=1}], [x, y])");
    assert!(out.starts_with("PolyhedralSets(Polyhedron"), "unexpected: {out}");
}

#[test]
fn polyhedral_sets_package_exports_all_requested_commands() {
    let exports = symbolic("with(PolyhedralSets)");
    for name in [
        "Polyhedron",
        "ConvexHull",
        "Intersection",
        "Union",
        "MinkowskiSum",
        "Faces",
        "Vertices",
        "Edges",
        "Facets",
        "IsBounded",
        "IsFullDimensional",
        "Volume",
        "ContainsPoint",
    ] {
        assert!(handles(name), "{name} should be owned by PolyhedralSets");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn polyhedral_sets_package_is_registered() {
    assert!(handles("PolyhedralSets"));
    assert!(symbolic("with(PolyhedralSets)").starts_with('['));
}
