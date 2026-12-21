//! Conservative `LieAlgebras` package surface.
//!
//! Lie-algebra constructions need structure-constant tables and representation
//! data the text calculator does not model, so registered calls stay inert
//! instead of guessing an answer.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `LieAlgebras` package.
pub const COMMANDS: &[&str] = &[
    "LieAlgebra",
    "StructureConstants",
    "KillingForm",
    "AdjointRepresentation",
    "Derivation",
    "Centre",
    "Radical",
    "SolvableRadical",
    "Nilradical",
    "IsSimple",
    "IsSemisimple",
    "CartanSubalgebra",
    "RootSystem",
];

/// Dispatches a `LieAlgebras` command, returning `None` for unsupported forms.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "LieAlgebra" => inert_command("LieAlgebra", children),
        "StructureConstants" => inert_command("StructureConstants", children),
        "KillingForm" => inert_command("KillingForm", children),
        "AdjointRepresentation" => inert_command("AdjointRepresentation", children),
        "Derivation" => inert_command("Derivation", children),
        "Centre" => inert_command("Centre", children),
        "Radical" => inert_command("Radical", children),
        "SolvableRadical" => inert_command("SolvableRadical", children),
        "Nilradical" => inert_command("Nilradical", children),
        "IsSimple" => inert_command("IsSimple", children),
        "IsSemisimple" => inert_command("IsSemisimple", children),
        "CartanSubalgebra" => inert_command("CartanSubalgebra", children),
        "RootSystem" => inert_command("RootSystem", children),
        _ => None,
    }
}

/// Keeps an unsupported call inert, preserving its arguments.
fn inert_command(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}
