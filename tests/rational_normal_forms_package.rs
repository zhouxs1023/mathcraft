//! Verifies the conservative `RationalNormalForms` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn rational_normal_forms_rnf_stays_unevaluated() {
    assert!(handles("RationalNormalForms"));
    assert!(symbolic("with(RationalNormalForms)").contains("RationalNormalForms"));
    let out = symbolic("RationalNormalForms[RationalNormalForms]()");
    assert!(
        out.starts_with("RationalNormalForms(RationalNormalForms"),
        "unexpected: {out}"
    );
}

#[test]
fn rational_normal_forms_rcf_stays_unevaluated() {
    assert!(handles("RationalCanonicalForm"));
    assert!(symbolic("with(RationalNormalForms)").contains("RationalCanonicalForm"));
    let out = symbolic("RationalNormalForms[RationalCanonicalForm]()");
    assert!(
        out.starts_with("RationalNormalForms(RationalCanonicalForm"),
        "unexpected: {out}"
    );
}

#[test]
fn rational_normal_forms_hermite_stays_unevaluated() {
    assert!(handles("HermiteForm"));
    assert!(symbolic("with(RationalNormalForms)").contains("HermiteForm"));
    let out = symbolic("RationalNormalForms[HermiteForm]()");
    assert!(
        out.starts_with("RationalNormalForms(HermiteForm"),
        "unexpected: {out}"
    );
}

#[test]
fn rational_normal_forms_rothstein_stays_unevaluated() {
    assert!(handles("RothsteinTrager"));
    assert!(symbolic("with(RationalNormalForms)").contains("RothsteinTrager"));
    let out = symbolic("RationalNormalForms[RothsteinTrager]()");
    assert!(
        out.starts_with("RationalNormalForms(RothsteinTrager"),
        "unexpected: {out}"
    );
}

#[test]
fn rational_normal_forms_package_exports_all_requested_commands() {
    let exports = symbolic("with(RationalNormalForms)");
    for name in [
        "RationalNormalForms", "RationalCanonicalForm", "HermiteForm", "RothsteinTrager",
    ] {
        assert!(handles(name), "{name} should be owned by RationalNormalForms");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn rational_normal_forms_package_is_registered() {
    assert!(handles("RationalNormalForms"));
    assert!(symbolic("with(RationalNormalForms)").starts_with('['));
}