//! Verifies the conservative `ListTools` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn list_tools_list_tools_stays_unevaluated() {
    assert!(handles("ListTools"));
    assert!(symbolic("with(ListTools)").contains("ListTools"));
    let out = symbolic("ListTools[ListTools]()");
    assert!(out.starts_with("ListTools(ListTools"), "unexpected: {out}");
}

#[test]
fn list_tools_flatten_stays_unevaluated() {
    assert!(handles("Flatten"));
    assert!(symbolic("with(ListTools)").contains("Flatten"));
    let out = symbolic("ListTools[Flatten](x)");
    assert!(out.starts_with("ListTools(Flatten"), "unexpected: {out}");
}

#[test]
fn list_tools_reverse_stays_unevaluated() {
    assert!(handles("Reverse"));
    assert!(symbolic("with(ListTools)").contains("Reverse"));
    let out = symbolic("ListTools[Reverse](x)");
    assert!(out.starts_with("ListTools(Reverse"), "unexpected: {out}");
}

#[test]
fn list_tools_rotate_stays_unevaluated() {
    assert!(handles("Rotate"));
    assert!(symbolic("with(ListTools)").contains("Rotate"));
    let out = symbolic("ListTools[Rotate](x)");
    assert!(out.starts_with("ListTools(Rotate"), "unexpected: {out}");
}

#[test]
fn list_tools_search_stays_unevaluated() {
    assert!(handles("Search"));
    assert!(symbolic("with(ListTools)").contains("Search"));
    let out = symbolic("ListTools[Search](x)");
    assert!(out.starts_with("ListTools(Search"), "unexpected: {out}");
}

#[test]
fn list_tools_search_all_stays_unevaluated() {
    assert!(handles("SearchAll"));
    assert!(symbolic("with(ListTools)").contains("SearchAll"));
    let out = symbolic("ListTools[SearchAll](x)");
    assert!(out.starts_with("ListTools(SearchAll"), "unexpected: {out}");
}
