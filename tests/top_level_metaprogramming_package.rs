//! Verifies the conservative top-level expression-type, metaprogramming,
//! package-loading, and help/printing command surface.

use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn top_level_hastype_stays_unevaluated() {
    let out = symbolic("hastype(x + 1, integer)");
    assert!(out.starts_with("hastype("), "unexpected: {out}");
}

#[test]
fn top_level_couldbe_stays_unevaluated() {
    let out = symbolic("couldbe(x, positive)");
    assert!(out.starts_with("couldbe("), "unexpected: {out}");
}

#[test]
fn top_level_additionally_stays_unevaluated() {
    let out = symbolic("additionally(x > 0)");
    assert!(out.starts_with("additionally("), "unexpected: {out}");
}

#[test]
fn top_level_attributes_stays_unevaluated() {
    let out = symbolic("attributes(x)");
    assert!(out.starts_with("attributes("), "unexpected: {out}");
}

#[test]
fn top_level_setattribute_stays_unevaluated() {
    let out = symbolic("setattribute(x, symmetric)");
    assert!(out.starts_with("setattribute("), "unexpected: {out}");
}

#[test]
fn top_level_map_stays_unevaluated() {
    let out = symbolic("map(f, [1, 2, 3])");
    assert!(out.starts_with("map("), "unexpected: {out}");
}

#[test]
fn top_level_map2_stays_unevaluated() {
    let out = symbolic("map2(f, a, [1, 2, 3])");
    assert!(out.starts_with("map2("), "unexpected: {out}");
}

#[test]
fn top_level_zip_stays_unevaluated() {
    let out = symbolic("zip(f, [1, 2], [3, 4])");
    assert!(out.starts_with("zip("), "unexpected: {out}");
}

#[test]
fn top_level_uses_stays_unevaluated() {
    let out = symbolic("uses(LinearAlgebra, Determinant(M))");
    assert!(out.starts_with("uses("), "unexpected: {out}");
}

#[test]
fn top_level_libname_stays_unevaluated() {
    let out = symbolic("libname()");
    assert!(out.starts_with("libname("), "unexpected: {out}");
}

#[test]
fn top_level_info_stays_unevaluated() {
    let out = symbolic("info(x)");
    assert!(out.starts_with("info("), "unexpected: {out}");
}

#[test]
fn top_level_showstat_stays_unevaluated() {
    let out = symbolic("showstat(f)");
    assert!(out.starts_with("showstat("), "unexpected: {out}");
}

#[test]
fn top_level_print_stays_unevaluated() {
    let out = symbolic("print(x)");
    assert!(out.starts_with("print("), "unexpected: {out}");
}

#[test]
fn top_level_printf_stays_unevaluated() {
    let out = symbolic("printf(\"%d\", 1)");
    assert!(out.starts_with("printf("), "unexpected: {out}");
}

#[test]
fn top_level_sprintf_stays_unevaluated() {
    let out = symbolic("sprintf(\"%d\", 1)");
    assert!(out.starts_with("sprintf("), "unexpected: {out}");
}

#[test]
fn top_level_exports_all_requested_commands() {
    for name in [
        "hastype", "couldbe", "additionally", "attributes", "setattribute", "map", "map2", "zip",
        "uses", "libname", "info", "showstat", "print", "printf", "sprintf",
    ] {
        let out = symbolic(&format!("{name}()"));
        assert!(out.starts_with(&format!("{name}(")), "{name}: unexpected: {out}");
    }
}

#[test]
fn top_level_proc_stays_unevaluated() {
    let out = symbolic("proc(x)");
    assert!(out.starts_with("proc("), "unexpected: {out}");
}

#[test]
fn top_level_local_stays_unevaluated() {
    let out = symbolic("local(x)");
    assert!(out.starts_with("local("), "unexpected: {out}");
}

#[test]
fn top_level_global_stays_unevaluated() {
    let out = symbolic("global(x)");
    assert!(out.starts_with("global("), "unexpected: {out}");
}

#[test]
fn top_level_option_stays_unevaluated() {
    let out = symbolic("option(x)");
    assert!(out.starts_with("option("), "unexpected: {out}");
}

#[test]
fn top_level_return_stays_unevaluated() {
    let out = symbolic("return(x)");
    assert!(out.starts_with("return("), "unexpected: {out}");
}

#[test]
fn top_level_error_stays_unevaluated() {
    let out = symbolic("error(x)");
    assert!(out.starts_with("error("), "unexpected: {out}");
}

#[test]
fn top_level_try_stays_unevaluated() {
    let out = symbolic("try(x)");
    assert!(out.starts_with("try("), "unexpected: {out}");
}

#[test]
fn top_level_catch_stays_unevaluated() {
    let out = symbolic("catch(x)");
    assert!(out.starts_with("catch("), "unexpected: {out}");
}

#[test]
fn top_level_trace_stays_unevaluated() {
    let out = symbolic("trace(x)");
    assert!(out.starts_with("trace("), "unexpected: {out}");
}

#[test]
fn top_level_untrace_stays_unevaluated() {
    let out = symbolic("untrace(x)");
    assert!(out.starts_with("untrace("), "unexpected: {out}");
}

#[test]
fn top_level_memo_stays_unevaluated() {
    let out = symbolic("memo(x)");
    assert!(out.starts_with("memo("), "unexpected: {out}");
}

#[test]
fn top_level_evalproc_stays_unevaluated() {
    let out = symbolic("evalproc(x)");
    assert!(out.starts_with("evalproc("), "unexpected: {out}");
}

#[test]
fn top_level_subsbody_stays_unevaluated() {
    let out = symbolic("subsbody(x)");
    assert!(out.starts_with("subsbody("), "unexpected: {out}");
}
