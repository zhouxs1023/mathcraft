//! Conservative `GroupTheory` package surface.
//!
//! Group structure and subgroup algorithms carry algebraic invariants the
//! calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `GroupTheory` package.
pub const COMMANDS: &[&str] = &[
    "GroupTheory",
    "Group",
    "PermutationGroup",
    "FinitelyPresentedGroup",
    "AbelianGroup",
    "Order",
    "Elements",
    "Subgroup",
    "NormalSubgroup",
    "QuotientGroup",
    "Centre",
    "CommutatorSubgroup",
    "IsSimple",
    "IsNilpotent",
    "IsSolvable",
    "SylowSubgroup",
    "ConjugacyClasses",
    "CharacterTable",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
