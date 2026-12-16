//! Verifies the registered `VectorCalculus` package surface.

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
fn vectorcalculus_package_exports_names() {
    assert!(handles("VectorCalculus"));
    for name in [
        "Gradient",
        "Divergence",
        "Curl",
        "Laplacian",
        "DirectionalDiff",
        "evalVF",
        "CrossProduct",
        "PathInt",
        "LineIntegral",
        "SurfaceIntegral",
        "Flux",
    ] {
        assert!(handles(name), "{name} should be owned by VectorCalculus");
    }

    let exports = symbolic("with(VectorCalculus)");
    for name in ["Gradient", "Divergence", "Curl", "Laplacian"] {
        assert!(exports.contains(name), "missing {name} in {exports}");
    }
}

#[test]
fn vectorcalculus_package_delegates_commands() {
    assert_eq!(
        symbolic("VectorCalculus[Gradient](x^2+y^2, [x,y])"),
        "Vector(2*x, 2*y)"
    );
    assert_eq!(
        symbolic("VectorCalculus[Divergence]([x,y,z], [x,y,z])"),
        "3"
    );
    assert_eq!(symbolic("VectorCalculus[Curl]([-y,x], [x,y])"), "2");
    assert_eq!(
        symbolic("VectorCalculus[Laplacian](x^2+y^2, [x,y])"),
        "4"
    );
}
