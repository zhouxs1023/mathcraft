//! Verifies the conservative `Grid` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn grid_grid_stays_unevaluated() {
    assert!(handles("Grid"));
    assert!(symbolic("with(Grid)").contains("Grid"));
    let out = symbolic("Grid[Grid]()");
    assert!(out.starts_with("Grid(Grid"), "unexpected: {out}");
}

#[test]
fn grid_grid_launch_stays_unevaluated() {
    assert!(handles("GridLaunch"));
    assert!(symbolic("with(Grid)").contains("GridLaunch"));
    let out = symbolic("Grid[GridLaunch](f, 1)");
    assert!(out.starts_with("Grid(GridLaunch"), "unexpected: {out}");
}

#[test]
fn grid_grid_map_stays_unevaluated() {
    assert!(handles("GridMap"));
    assert!(symbolic("with(Grid)").contains("GridMap"));
    let out = symbolic("Grid[GridMap](f, [1,2,3])");
    assert!(out.starts_with("Grid(GridMap"), "unexpected: {out}");
}

#[test]
fn grid_grid_reduce_stays_unevaluated() {
    assert!(handles("GridReduce"));
    assert!(symbolic("with(Grid)").contains("GridReduce"));
    let out = symbolic("Grid[GridReduce](f, [1,2,3])");
    assert!(out.starts_with("Grid(GridReduce"), "unexpected: {out}");
}

#[test]
fn grid_grid_wait_stays_unevaluated() {
    assert!(handles("GridWait"));
    assert!(symbolic("with(Grid)").contains("GridWait"));
    let out = symbolic("Grid[GridWait](job)");
    assert!(out.starts_with("Grid(GridWait"), "unexpected: {out}");
}

#[test]
fn grid_shared_memory_stays_unevaluated() {
    assert!(handles("SharedMemory"));
    assert!(symbolic("with(Grid)").contains("SharedMemory"));
    let out = symbolic("Grid[SharedMemory](name)");
    assert!(out.starts_with("Grid(SharedMemory"), "unexpected: {out}");
}

#[test]
fn grid_package_exports_all_requested_commands() {
    let exports = symbolic("with(Grid)");
    for name in [
        "Grid",
        "GridLaunch",
        "GridMap",
        "GridReduce",
        "GridWait",
        "SharedMemory",
    ] {
        assert!(handles(name), "{name} should be owned by Grid");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn grid_package_is_registered() {
    assert!(handles("Grid"));
    assert!(symbolic("with(Grid)").starts_with('['));
}
