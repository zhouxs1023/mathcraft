//! Conservative `JSONTools` package surface.
//!
//! JSON calls are registered as package exports but are not decoded or encoded
//! by the text calculator, so they stay unevaluated instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `JSONTools` package.
pub const COMMANDS: &[&str] = &["ParseJSON", "EncodeJSON"];

/// Dispatches a `JSONTools` command, returning `None` for unsupported forms.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "ParseJSON" => inert("ParseJSON", children),
        "EncodeJSON" => inert("EncodeJSON", children),
        _ => None,
    }
}

fn inert(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}
