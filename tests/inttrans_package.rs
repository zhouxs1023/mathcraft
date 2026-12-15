//! Verifies the registered `inttrans` package surface.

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
fn inttrans_package_exports_transform_names() {
    assert!(handles("inttrans"));
    for name in [
        "laplace",
        "invlaplace",
        "fourier",
        "invfourier",
        "ztrans",
        "invztrans",
    ] {
        assert!(handles(name), "{name} should be owned by inttrans");
    }

    let exports = symbolic("with(inttrans)");
    for name in ["laplace", "invlaplace", "fourier", "invfourier", "ztrans", "invztrans"] {
        assert!(exports.contains(name), "missing {name} in {exports}");
    }
}

#[test]
fn registered_transforms_stay_unevaluated_until_implemented() {
    assert_eq!(symbolic("laplace(t, t, s)"), "laplace(t, t, s)");
    assert_eq!(
        symbolic("inttrans[laplace](t, t, s)"),
        "inttrans(laplace, t, t, s)"
    );
    assert_eq!(symbolic("invlaplace(1/s, s, t)"), "invlaplace(1/s, s, t)");
}
