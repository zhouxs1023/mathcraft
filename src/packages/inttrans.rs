//! Maple `inttrans` package (partial).
//!
//! Exposes the integral-transform commands through the package registry. The
//! evaluator itself lives in [`crate::symbolic::inttrans`].

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `inttrans` package.
pub const COMMANDS: &[&str] = crate::symbolic::inttrans::COMMANDS;

/// Routes `inttrans` commands to the shared transform evaluator.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    crate::symbolic::inttrans::command(name, children)
}
