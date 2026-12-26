//! Verifies the conservative `LibraryTools` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn library_tools_library_tools_stays_unevaluated() {
    assert!(handles("LibraryTools"));
    assert!(symbolic("with(LibraryTools)").contains("LibraryTools"));
    let out = symbolic("LibraryTools[LibraryTools]()");
    assert!(
        out.starts_with("LibraryTools(LibraryTools"),
        "unexpected: {out}"
    );
}

#[test]
fn library_tools_save_library_stays_unevaluated() {
    assert!(handles("SaveLibrary"));
    assert!(symbolic("with(LibraryTools)").contains("SaveLibrary"));
    let out = symbolic("LibraryTools[SaveLibrary](\"lib.mla\", [f])");
    assert!(
        out.starts_with("LibraryTools(SaveLibrary"),
        "unexpected: {out}"
    );
}

#[test]
fn library_tools_read_library_stays_unevaluated() {
    assert!(handles("ReadLibrary"));
    assert!(symbolic("with(LibraryTools)").contains("ReadLibrary"));
    let out = symbolic("LibraryTools[ReadLibrary](\"lib.mla\")");
    assert!(
        out.starts_with("LibraryTools(ReadLibrary"),
        "unexpected: {out}"
    );
}

#[test]
fn library_tools_package_exports_all_requested_commands() {
    let exports = symbolic("with(LibraryTools)");
    for name in ["LibraryTools", "SaveLibrary", "ReadLibrary"] {
        assert!(handles(name), "{name} should be owned by LibraryTools");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn library_tools_package_is_registered() {
    assert!(handles("LibraryTools"));
    assert!(symbolic("with(LibraryTools)").starts_with('['));
}

#[test]
fn library_tools_save_stays_unevaluated() {
    assert!(handles("Save"));
    assert!(symbolic("with(LibraryTools)").contains("Save"));
    let out = symbolic("LibraryTools:-Save(lib, [f])");
    assert!(out.starts_with("LibraryTools(Save"), "unexpected: {out}");
}

#[test]
fn library_tools_read_stays_unevaluated() {
    assert!(handles("Read"));
    assert!(symbolic("with(LibraryTools)").contains("Read"));
    let out = symbolic("LibraryTools:-Read(lib)");
    assert!(out.starts_with("LibraryTools(Read"), "unexpected: {out}");
}
