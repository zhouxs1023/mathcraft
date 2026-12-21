//! Conservative `XMLTools` package surface.
//!
//! XML calls are registered as package exports but are not parsed or built by
//! the text calculator, so they stay unevaluated instead of guessing a tree.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `XMLTools` package.
pub const COMMANDS: &[&str] = &["ParseXML", "BuildXML"];

/// Dispatches an `XMLTools` command, returning `None` for unsupported forms.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "ParseXML" => inert("ParseXML", children),
        "BuildXML" => inert("BuildXML", children),
        _ => None,
    }
}

fn inert(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}
