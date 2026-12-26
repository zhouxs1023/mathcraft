//! Verifies the conservative `Interval` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn interval_interval_stays_unevaluated() {
    assert!(handles("Interval"));
    assert!(symbolic("with(Interval)").contains("Interval"));
    let out = symbolic("Interval[Interval]()");
    assert!(
        out.starts_with("Interval(Interval"),
        "unexpected: {out}"
    );
}

#[test]
fn interval_box_stays_unevaluated() {
    assert!(handles("IntervalBox"));
    assert!(symbolic("with(Interval)").contains("IntervalBox"));
    let out = symbolic("Interval[IntervalBox]()");
    assert!(
        out.starts_with("Interval(IntervalBox"),
        "unexpected: {out}"
    );
}

#[test]
fn interval_union_stays_unevaluated() {
    assert!(handles("IntervalUnion"));
    assert!(symbolic("with(Interval)").contains("IntervalUnion"));
    let out = symbolic("Interval[IntervalUnion]()");
    assert!(
        out.starts_with("Interval(IntervalUnion"),
        "unexpected: {out}"
    );
}

#[test]
fn interval_intersection_stays_unevaluated() {
    assert!(handles("IntervalIntersection"));
    assert!(symbolic("with(Interval)").contains("IntervalIntersection"));
    let out = symbolic("Interval[IntervalIntersection]()");
    assert!(
        out.starts_with("Interval(IntervalIntersection"),
        "unexpected: {out}"
    );
}

#[test]
fn interval_contains_stays_unevaluated() {
    assert!(handles("IntervalContains"));
    assert!(symbolic("with(Interval)").contains("IntervalContains"));
    let out = symbolic("Interval[IntervalContains]()");
    assert!(
        out.starts_with("Interval(IntervalContains"),
        "unexpected: {out}"
    );
}

#[test]
fn interval_overlap_stays_unevaluated() {
    assert!(handles("IntervalOverlap"));
    assert!(symbolic("with(Interval)").contains("IntervalOverlap"));
    let out = symbolic("Interval[IntervalOverlap]()");
    assert!(
        out.starts_with("Interval(IntervalOverlap"),
        "unexpected: {out}"
    );
}

#[test]
fn interval_package_exports_all_requested_commands() {
    let exports = symbolic("with(Interval)");
    for name in [
        "Interval", "IntervalBox", "IntervalUnion", "IntervalIntersection",
        "IntervalContains", "IntervalOverlap",
    ] {
        assert!(handles(name), "{name} should be owned by Interval");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn interval_package_is_registered() {
    assert!(handles("Interval"));
    assert!(symbolic("with(Interval)").starts_with('['));
}

#[test]
fn interval_interval_ode_stays_unevaluated() {
    assert!(handles("IntervalODE"));
    assert!(symbolic("with(Interval)").contains("IntervalODE"));
    let out = symbolic("Interval[IntervalODE]()");
    assert!(out.starts_with("Interval(IntervalODE"), "unexpected: {out}");
}
