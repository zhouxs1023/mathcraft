//! Maple's `inttrans` transform commands (partial).
//!
//! The module owns the dispatch surface shared by the top-level names and the
//! `inttrans[...]` package-qualified form. Every transform is deliberately
//! conservative: a transform that has no implemented table entry returns
//! `None`, which leaves the original call unevaluated instead of inventing an
//! answer.

use crate::symbolic::pipeline::Term;

/// Commands exported by the `inttrans` package.
pub const COMMANDS: &[&str] = &[
    "laplace",
    "invlaplace",
    "fourier",
    "invfourier",
    "ztrans",
    "invztrans",
];

/// Routes `inttrans` commands. Returns `None` for an unsupported name or
/// argument shape so the caller keeps the call inert.
#[must_use]
pub fn command(name: &str, _children: &[Term]) -> Option<Term> {
    let _ = (name, _children);
    None
}
