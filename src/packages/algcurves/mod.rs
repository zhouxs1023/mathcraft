//! Maple's `algcurves` package for plane algebraic curves.
//!
//! The package splits into:
//!
//! * [`curves`] — the exactly implementable commands: `homogeneous`, `genus`,
//!   `is_hyperelliptic`, and `j_invariant`.
//! * [`resultant`] — Sylvester resultants over exact rational polynomials,
//!   used by the smoothness test behind `genus`.
//!
//! Every other command in Maple's package list (`AbelMap`,
//! `algfun_series_sol`, `differentials`, `homology`, `implicitize`,
//! `integral_basis`, `intersectcurves`, `monodromy`, `parametrization`,
//! `periodmatrix`, `plot_knot`, `plot_real_curve`, `puiseux`, `Siegel`,
//! `singularities`, `Weierstrassform`) is registered so that both the
//! unqualified and the `algcurves[Command](...)` forms survive evaluation, but
//! it stays unevaluated: it needs Puiseux expansions, homology bases, period
//! matrices, birational transformations, or plot objects that the calculator
//! does not represent.  Guessing would be worse than returning the call.

mod curves;
mod resultant;

use crate::symbolic::pipeline::Term;

/// Routes the `algcurves` commands implemented by this package.
///
/// Returns `None` for the commands that stay unevaluated and for arguments
/// outside the exactly supported families; the caller then keeps the original
/// call.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    curves::command(name, children)
}
