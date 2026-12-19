//! Verifies the conservative `Geometry` package surface.

use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| {
        constant_name(name)
            .map(Term::Const)
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn geometry_package_registers_unambiguous_exports() {
    let exports = symbolic("with(Geometry)");
    for name in [
        "Angle",
        "FindAngle",
        "AreParallel",
        "ArePerpendicular",
        "centroid",
        "circumcenter",
        "circumcircle",
        "distance",
        "incenter",
        "incircle",
        "midpoint",
        "orthocenter",
        "segment",
        "triangle",
    ] {
        assert!(exports.contains(name), "{exports}");
    }
    assert!(symbolic("Geometry[Unknown](A)").starts_with("Geometry("));
}
