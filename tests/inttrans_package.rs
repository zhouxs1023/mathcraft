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
fn laplace_basic_table() {
    assert_eq!(symbolic("laplace(1, t, s)"), "1/s");
    assert_eq!(symbolic("laplace(t, t, s)"), "1/s^2");
    assert_eq!(symbolic("laplace(t^2, t, s)"), "2/s^3");
    assert_eq!(symbolic("laplace(exp(a*t), t, s)"), "1/(-a+s)");
    assert_eq!(
        symbolic("laplace(sin(a*t), t, s)"),
        "a/(a^2+s^2)"
    );
    assert_eq!(
        symbolic("laplace(cos(a*t), t, s)"),
        "s/(a^2+s^2)"
    );
    assert_eq!(symbolic("inttrans[laplace](t, t, s)"), "1/s^2");
}

#[test]
fn invlaplace_basic_table() {
    assert_eq!(symbolic("invlaplace(1/s, s, t)"), "1");
    assert_eq!(symbolic("invlaplace(1/s^2, s, t)"), "t");
    assert_eq!(symbolic("invlaplace(1/(s-a), s, t)"), "exp(a*t)");
    assert_eq!(symbolic("invlaplace(a/(s^2+a^2), s, t)"), "sin(a*t)");
    assert_eq!(symbolic("invlaplace(s/(s^2+a^2), s, t)"), "cos(a*t)");
    assert_eq!(symbolic("inttrans[invlaplace](1/s, s, t)"), "1");
}

#[test]
fn fourier_linearity() {
    // Conservative: no closed-form table yet, but independent factors can be pulled out.
    assert_eq!(symbolic("fourier(a*f(t), t, w)"), "a*fourier(f(t), t, w)");
    assert_eq!(symbolic("inttrans[fourier](f(t), t, w)"), "inttrans(fourier, f(t), t, w)");
}

#[test]
fn invfourier_linearity() {
    assert_eq!(symbolic("invfourier(a*F(w), w, t)"), "a*invfourier(F(w), w, t)");
    assert_eq!(symbolic("inttrans[invfourier](F(w), w, t)"), "inttrans(invfourier, F(w), w, t)");
}

#[test]
fn ztrans_linearity() {
    assert_eq!(symbolic("ztrans(a*f(n), n, z)"), "a*ztrans(f(n), n, z)");
    assert_eq!(symbolic("inttrans[ztrans](f(n), n, z)"), "inttrans(ztrans, f(n), n, z)");
}

#[test]
fn invztrans_linearity() {
    assert_eq!(symbolic("invztrans(a*F(z), z, n)"), "a*invztrans(F(z), z, n)");
    assert_eq!(symbolic("inttrans[invztrans](F(z), z, n)"), "inttrans(invztrans, F(z), z, n)");
}

#[test]
fn unimplemented_transforms_stay_unevaluated() {
    assert_eq!(symbolic("fourier(f(t), t, w)"), "fourier(f(t), t, w)");
    assert_eq!(symbolic("invfourier(F(w), w, t)"), "invfourier(F(w), w, t)");
    assert_eq!(symbolic("ztrans(f(n), n, z)"), "ztrans(f(n), n, z)");
    assert_eq!(symbolic("invztrans(F(z), z, n)"), "invztrans(F(z), z, n)");
}
