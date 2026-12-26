//! Verifies the conservative `TDA` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn tda_tda_stays_unevaluated() {
    assert!(handles("TDA"));
    assert!(symbolic("with(TDA)").contains("TDA"));
    let out = symbolic("TDA[TDA]()");
    assert!(out.starts_with("TDA(TDA"), "unexpected: {out}");
}

#[test]
fn tda_vietoris_rips_complex_stays_unevaluated() {
    assert!(handles("VietorisRipsComplex"));
    assert!(symbolic("with(TDA)").contains("VietorisRipsComplex"));
    let out = symbolic("TDA[VietorisRipsComplex]()");
    assert!(out.starts_with("TDA(VietorisRipsComplex"), "unexpected: {out}");
}

#[test]
fn tda_persistent_homology_stays_unevaluated() {
    assert!(handles("PersistentHomology"));
    assert!(symbolic("with(TDA)").contains("PersistentHomology"));
    let out = symbolic("TDA[PersistentHomology]()");
    assert!(out.starts_with("TDA(PersistentHomology"), "unexpected: {out}");
}

#[test]
fn tda_persistence_diagram_stays_unevaluated() {
    assert!(handles("PersistenceDiagram"));
    assert!(symbolic("with(TDA)").contains("PersistenceDiagram"));
    let out = symbolic("TDA[PersistenceDiagram]()");
    assert!(out.starts_with("TDA(PersistenceDiagram"), "unexpected: {out}");
}

#[test]
fn tda_bottleneck_distance_stays_unevaluated() {
    assert!(handles("BottleneckDistance"));
    assert!(symbolic("with(TDA)").contains("BottleneckDistance"));
    let out = symbolic("TDA[BottleneckDistance]()");
    assert!(out.starts_with("TDA(BottleneckDistance"), "unexpected: {out}");
}
