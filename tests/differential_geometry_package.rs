//! Verifies the registered conservative `DifferentialGeometry` package surface.

use mathcraft::packages::handles;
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
fn differential_geometry_package_exports_names() {
    assert!(handles("DifferentialGeometry"));
    for name in [
        "DGsetup",
        "DGinfo",
        "Tensor",
        "CovariantDerivative",
        "Christoffel",
        "RicciTensor",
        "RiemannTensor",
        "Metric",
        "ExteriorDerivative",
        "LieDerivative",
        "Hook",
        "Pullback",
        "Pushforward",
        "Transformation",
    ] {
        assert!(handles(name), "{name} should be owned by DifferentialGeometry");
    }

    let exports = symbolic("with(DifferentialGeometry)");
    for name in ["DGsetup", "ExteriorDerivative", "LieDerivative"] {
        assert!(exports.contains(name), "missing {name} in {exports}");
    }
}

#[test]
fn differential_geometry_commands_stay_unevaluated() {
    assert_eq!(
        symbolic("DGsetup([x, y], M)"),
        "DGsetup([x, y], M)"
    );
    assert_eq!(
        symbolic("DifferentialGeometry[ExteriorDerivative](f)"),
        "DifferentialGeometry(ExteriorDerivative, f)"
    );
}

#[test]
fn differential_geometry_tensor_stays_unevaluated() {
    assert_eq!(
        symbolic("Tensor(g, [i, j])"),
        "Tensor(g, [i, j])"
    );
}

#[test]
fn differential_geometry_covariant_derivative_stays_unevaluated() {
    assert_eq!(
        symbolic("CovariantDerivative(T, X)"),
        "CovariantDerivative(T, X)"
    );
}

#[test]
fn differential_geometry_christoffel_stays_unevaluated() {
    assert_eq!(
        symbolic("Christoffel(g, [i, j, k])"),
        "Christoffel(g, [i, j, k])"
    );
}

#[test]
fn differential_geometry_ricci_tensor_stays_unevaluated() {
    assert_eq!(symbolic("RicciTensor(g)"), "RicciTensor(g)");
}

#[test]
fn differential_geometry_riemann_tensor_stays_unevaluated() {
    assert_eq!(symbolic("RiemannTensor(g)"), "RiemannTensor(g)");
}

#[test]
fn differential_geometry_metric_stays_unevaluated() {
    assert_eq!(
        symbolic("Metric([dx,dy], [[1,0],[0,1]])"),
        "Metric([dx, dy], [[1, 0], [0, 1]])"
    );
}
