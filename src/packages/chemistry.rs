//! Conservative `Chemistry` package surface.
//!
//! Chemical structure and reaction semantics carry stoichiometric and
//! thermodynamic metadata the calculator does not model, so registered calls
//! stay inert instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Chemistry` package.
pub const COMMANDS: &[&str] = &[
    "Chemistry",
    "Molecule",
    "MolecularWeight",
    "BalanceReaction",
    "Concentration",
    "pH",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}