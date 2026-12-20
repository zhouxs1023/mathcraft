//! Conservative `Logic` package.
//!
//! Registered so package-qualified and unqualified calls resolve. Commands
//! currently stay unevaluated unless a conservative evaluator is added.

use crate::symbolic::pipeline::Term;

/// Unqualified exports owned by this package.
pub const COMMANDS: &[&str] = &[
    "And",
    "Or",
    "Not",
    "Xor",
    "Equivalent",
    "Implies",
    "TruthTable",
    "Satisfy",
    "Tautology",
    "SimplifyBoolean",
    "CNF",
    "DNF",
];

/// Dispatches a `Logic` command, returning `None` for unsupported forms.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}


