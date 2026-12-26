//! Verifies the conservative `TestSuite` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn test_suite_test_suite_stays_unevaluated() {
    assert!(handles("TestSuite"));
    assert!(symbolic("with(TestSuite)").contains("TestSuite"));
    let out = symbolic("TestSuite[TestSuite]()");
    assert!(out.starts_with("TestSuite(TestSuite"), "unexpected: {out}");
}

#[test]
fn test_suite_test_stays_unevaluated() {
    assert!(handles("Test"));
    assert!(symbolic("with(TestSuite)").contains("Test"));
    let out = symbolic("TestSuite[Test](1, 1)");
    assert!(out.starts_with("TestSuite(Test"), "unexpected: {out}");
}

#[test]
fn test_suite_run_tests_stays_unevaluated() {
    assert!(handles("RunTests"));
    assert!(symbolic("with(TestSuite)").contains("RunTests"));
    let out = symbolic("TestSuite[RunTests](suite)");
    assert!(out.starts_with("TestSuite(RunTests"), "unexpected: {out}");
}

#[test]
fn test_suite_assert_equal_stays_unevaluated() {
    assert!(handles("AssertEqual"));
    assert!(symbolic("with(TestSuite)").contains("AssertEqual"));
    let out = symbolic("TestSuite[AssertEqual](1, 1)");
    assert!(out.starts_with("TestSuite(AssertEqual"), "unexpected: {out}");
}

#[test]
fn test_suite_assert_true_stays_unevaluated() {
    assert!(handles("AssertTrue"));
    assert!(symbolic("with(TestSuite)").contains("AssertTrue"));
    let out = symbolic("TestSuite[AssertTrue](true)");
    assert!(out.starts_with("TestSuite(AssertTrue"), "unexpected: {out}");
}

#[test]
fn test_suite_assert_false_stays_unevaluated() {
    assert!(handles("AssertFalse"));
    assert!(symbolic("with(TestSuite)").contains("AssertFalse"));
    let out = symbolic("TestSuite[AssertFalse](false)");
    assert!(out.starts_with("TestSuite(AssertFalse"), "unexpected: {out}");
}

#[test]
fn test_suite_assert_error_stays_unevaluated() {
    assert!(handles("AssertError"));
    assert!(symbolic("with(TestSuite)").contains("AssertError"));
    let out = symbolic("TestSuite[AssertError](f(x))");
    assert!(out.starts_with("TestSuite(AssertError"), "unexpected: {out}");
}

#[test]
fn test_suite_test_report_stays_unevaluated() {
    assert!(handles("TestReport"));
    assert!(symbolic("with(TestSuite)").contains("TestReport"));
    let out = symbolic("TestSuite[TestReport](suite)");
    assert!(out.starts_with("TestSuite(TestReport"), "unexpected: {out}");
}

#[test]
fn test_suite_package_exports_all_requested_commands() {
    let exports = symbolic("with(TestSuite)");
    for name in [
        "TestSuite",
        "Test",
        "RunTests",
        "AssertEqual",
        "AssertTrue",
        "AssertFalse",
        "AssertError",
        "TestReport",
    ] {
        assert!(handles(name), "{name} should be owned by TestSuite");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn test_suite_package_is_registered() {
    assert!(handles("TestSuite"));
    assert!(symbolic("with(TestSuite)").starts_with('['));
}
