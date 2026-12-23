//! Verifies the conservative `SpatialGraphs` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn spatial_graphs_spatial_graph_stays_unevaluated() {
    assert!(handles("SpatialGraph"));
    assert!(symbolic("with(SpatialGraphs)").contains("SpatialGraph"));
    let out = symbolic("SpatialGraphs[SpatialGraph]()");
    assert!(
        out.starts_with("SpatialGraphs(SpatialGraph"),
        "unexpected: {out}"
    );
}

#[test]
fn spatial_graphs_geographic_graph_stays_unevaluated() {
    assert!(handles("GeographicGraph"));
    assert!(symbolic("with(SpatialGraphs)").contains("GeographicGraph"));
    let out = symbolic("SpatialGraphs[GeographicGraph]()");
    assert!(
        out.starts_with("SpatialGraphs(GeographicGraph"),
        "unexpected: {out}"
    );
}

#[test]
fn spatial_graphs_distance_graph_stays_unevaluated() {
    assert!(handles("DistanceGraph"));
    assert!(symbolic("with(SpatialGraphs)").contains("DistanceGraph"));
    let out = symbolic("SpatialGraphs[DistanceGraph]()");
    assert!(
        out.starts_with("SpatialGraphs(DistanceGraph"),
        "unexpected: {out}"
    );
}

#[test]
fn spatial_graphs_nearest_neighbour_graph_stays_unevaluated() {
    assert!(handles("NearestNeighbourGraph"));
    assert!(symbolic("with(SpatialGraphs)").contains("NearestNeighbourGraph"));
    let out = symbolic("SpatialGraphs[NearestNeighbourGraph]()");
    assert!(
        out.starts_with("SpatialGraphs(NearestNeighbourGraph"),
        "unexpected: {out}"
    );
}

#[test]
fn spatial_graphs_spatial_embedding_stays_unevaluated() {
    assert!(handles("SpatialEmbedding"));
    assert!(symbolic("with(SpatialGraphs)").contains("SpatialEmbedding"));
    let out = symbolic("SpatialGraphs[SpatialEmbedding]()");
    assert!(
        out.starts_with("SpatialGraphs(SpatialEmbedding"),
        "unexpected: {out}"
    );
}

#[test]
fn spatial_graphs_geographic_distance_stays_unevaluated() {
    assert!(handles("GeographicDistance"));
    assert!(symbolic("with(SpatialGraphs)").contains("GeographicDistance"));
    let out = symbolic("SpatialGraphs[GeographicDistance]()");
    assert!(
        out.starts_with("SpatialGraphs(GeographicDistance"),
        "unexpected: {out}"
    );
}

#[test]
fn spatial_graphs_package_exports_all_requested_commands() {
    let exports = symbolic("with(SpatialGraphs)");
    for name in [
        "SpatialGraphs", "SpatialGraph", "GeographicGraph", "DistanceGraph",
        "NearestNeighbourGraph", "SpatialEmbedding", "GeographicDistance",
    ] {
        assert!(handles(name), "{name} should be owned by SpatialGraphs");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn spatial_graphs_package_is_registered() {
    assert!(handles("SpatialGraphs"));
    assert!(symbolic("with(SpatialGraphs)").starts_with('['));
}