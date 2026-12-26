//! Conservative `TimeSeries` package surface.
//!
//! Time-series modelling needs stochastic estimation and forecasting that the calculator does not model, so registered calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `TimeSeries` package.
pub const COMMANDS: &[&str] = &[
    "TimeSeries",
    "TimeSeriesData",
    "Lag",
    "Autocorrelation",
    "PartialAutocorrelation",
    "AR",
    "MA",
    "ARMA",
    "ARIMA",
    "Forecast",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
