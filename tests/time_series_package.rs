//! Verifies the conservative `TimeSeries` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn time_series_time_series_stays_unevaluated() {
    assert!(handles("TimeSeries"));
    assert!(symbolic("with(TimeSeries)").contains("TimeSeries"));
    let out = symbolic("TimeSeries[TimeSeries]()");
    assert!(out.starts_with("TimeSeries(TimeSeries"), "unexpected: {out}");
}
