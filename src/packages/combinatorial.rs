//! Conservative `Combinatorial` package surface.
//!
//! Advanced combinatorial structures (partitions, tableaux, posets) need
//! dedicated data structures the calculator does not model, so registered
//! calls stay inert instead of guessing a result.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Combinatorial` package.
pub const COMMANDS: &[&str] = &[
    "Partition",
    "SetPartition",
    "YoungTableau",
    "StandardTableau",
    "HookLength",
    "Poset",
    "HasseDiagram",
    "MobiusFunction",
    "OrderIdeals",
    "RamseyNumber",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
