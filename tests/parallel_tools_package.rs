//! Verifies the conservative `Parallel` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn parallel_parallel_stays_unevaluated() {
    assert!(handles("Parallel"));
    assert!(symbolic("with(Parallel)").contains("Parallel"));
    let out = symbolic("Parallel[Parallel]()");
    assert!(out.starts_with("Parallel(Parallel"), "unexpected: {out}");
}

#[test]
fn parallel_threads_stays_unevaluated() {
    assert!(handles("Threads"));
    assert!(symbolic("with(Parallel)").contains("Threads"));
    let out = symbolic("Parallel[Threads]()");
    assert!(out.starts_with("Parallel(Threads"), "unexpected: {out}");
}

#[test]
fn parallel_thread_map_stays_unevaluated() {
    assert!(handles("ThreadMap"));
    assert!(symbolic("with(Parallel)").contains("ThreadMap"));
    let out = symbolic("Parallel[ThreadMap](f, [1,2,3])");
    assert!(out.starts_with("Parallel(ThreadMap"), "unexpected: {out}");
}

#[test]
fn parallel_thread_seq_stays_unevaluated() {
    assert!(handles("ThreadSeq"));
    assert!(symbolic("with(Parallel)").contains("ThreadSeq"));
    let out = symbolic("Parallel[ThreadSeq](f, [1,2,3])");
    assert!(out.starts_with("Parallel(ThreadSeq"), "unexpected: {out}");
}

#[test]
fn parallel_package_exports_all_requested_commands() {
    let exports = symbolic("with(Parallel)");
    for name in [
        "Parallel",
        "Threads",
        "ThreadMap",
        "ThreadSeq",
    ] {
        assert!(handles(name), "{name} should be owned by Parallel");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn parallel_package_is_registered() {
    assert!(handles("Parallel"));
    assert!(symbolic("with(Parallel)").starts_with('['));
}
