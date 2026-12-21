//! Maple-style top-level data structure constructors.
//!
//! `Table` and `Array` are containers rather than numbers, so they are lowered
//! to inert calls that keep their arguments verbatim.

use crate::symbolic::pipeline::Term;

/// Dispatches top-level data structure constructors.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Table" => inert("Table", children),
        "Array" => inert("Array", children),
        _ => None,
    }
}

fn inert(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}
