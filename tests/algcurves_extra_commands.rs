//! Verifies the additional conservative `algcurves` command surface.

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
fn algcurves_differential_stays_unevaluated() {
    assert!(handles("differential"));
    assert!(symbolic("with(algcurves)").contains("differential"));
    assert_eq!(symbolic("differential(f, x, y)"), "differential(f, x, y)");
    assert_eq!(
        symbolic("algcurves[differential](f, x, y)"),
        "algcurves(differential, f, x, y)"
    );
}

#[test]
fn algcurves_riemann_roch_stays_unevaluated() {
    assert!(handles("RiemannRoch"));
    assert!(symbolic("with(algcurves)").contains("RiemannRoch"));
    assert_eq!(symbolic("RiemannRoch(D, f)"), "RiemannRoch(D, f)");
    assert_eq!(
        symbolic("algcurves[RiemannRoch](D, f)"),
        "algcurves(RiemannRoch, D, f)"
    );
}

#[test]
fn algcurves_divisor_stays_unevaluated() {
    assert!(handles("divisor"));
    assert!(symbolic("with(algcurves)").contains("divisor"));
    assert_eq!(symbolic("divisor(f, x, y)"), "divisor(f, x, y)");
    assert_eq!(
        symbolic("algcurves[divisor](f, x, y)"),
        "algcurves(divisor, f, x, y)"
    );
}

#[test]
fn algcurves_place_stays_unevaluated() {
    assert!(handles("algcurves"));
    assert!(handles("place"));
    assert!(symbolic("with(algcurves)").contains("place"));
    assert_eq!(
        symbolic("place(y^2-x^3, x, y)"),
        "place(y^2-x^3, x, y)"
    );
    assert_eq!(
        symbolic("algcurves[place](y^2-x^3, x, y)"),
        "algcurves(place, y^2-x^3, x, y)"
    );
}
