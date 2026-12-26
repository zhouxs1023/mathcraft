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

#[test]
fn time_series_time_series_data_stays_unevaluated() {
    assert!(handles("TimeSeriesData"));
    assert!(symbolic("with(TimeSeries)").contains("TimeSeriesData"));
    let out = symbolic("TimeSeries[TimeSeriesData]()");
    assert!(out.starts_with("TimeSeries(TimeSeriesData"), "unexpected: {out}");
}

#[test]
fn time_series_lag_stays_unevaluated() {
    assert!(handles("Lag"));
    assert!(symbolic("with(TimeSeries)").contains("Lag"));
    let out = symbolic("TimeSeries[Lag]()");
    assert!(out.starts_with("TimeSeries(Lag"), "unexpected: {out}");
}

#[test]
fn time_series_autocorrelation_stays_unevaluated() {
    assert!(handles("Autocorrelation"));
    assert!(symbolic("with(TimeSeries)").contains("Autocorrelation"));
    let out = symbolic("TimeSeries[Autocorrelation]()");
    assert!(out.starts_with("TimeSeries(Autocorrelation"), "unexpected: {out}");
}

#[test]
fn time_series_partial_autocorrelation_stays_unevaluated() {
    assert!(handles("PartialAutocorrelation"));
    assert!(symbolic("with(TimeSeries)").contains("PartialAutocorrelation"));
    let out = symbolic("TimeSeries[PartialAutocorrelation]()");
    assert!(out.starts_with("TimeSeries(PartialAutocorrelation"), "unexpected: {out}");
}

#[test]
fn time_series_ar_stays_unevaluated() {
    assert!(handles("AR"));
    assert!(symbolic("with(TimeSeries)").contains("AR"));
    let out = symbolic("TimeSeries[AR]()");
    assert!(out.starts_with("TimeSeries(AR"), "unexpected: {out}");
}

#[test]
fn time_series_ma_stays_unevaluated() {
    assert!(handles("MA"));
    assert!(symbolic("with(TimeSeries)").contains("MA"));
    let out = symbolic("TimeSeries[MA]()");
    assert!(out.starts_with("TimeSeries(MA"), "unexpected: {out}");
}

#[test]
fn time_series_arma_stays_unevaluated() {
    assert!(handles("ARMA"));
    assert!(symbolic("with(TimeSeries)").contains("ARMA"));
    let out = symbolic("TimeSeries[ARMA]()");
    assert!(out.starts_with("TimeSeries(ARMA"), "unexpected: {out}");
}

#[test]
fn time_series_arima_stays_unevaluated() {
    assert!(handles("ARIMA"));
    assert!(symbolic("with(TimeSeries)").contains("ARIMA"));
    let out = symbolic("TimeSeries[ARIMA]()");
    assert!(out.starts_with("TimeSeries(ARIMA"), "unexpected: {out}");
}

#[test]
fn time_series_forecast_stays_unevaluated() {
    assert!(handles("Forecast"));
    assert!(symbolic("with(TimeSeries)").contains("Forecast"));
    let out = symbolic("TimeSeries[Forecast]()");
    assert!(out.starts_with("TimeSeries(Forecast"), "unexpected: {out}");
}
