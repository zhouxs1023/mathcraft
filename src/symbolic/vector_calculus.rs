//! Maple's VectorCalculus commands.
//!
//! The wired surface works on Maple's `Vector` representation
//! (`Term::Call("Vector", ...)`) and on plain lists, and keeps every component
//! symbolic. Differentiation reuses [`crate::symbolic::diff`], so a field that
//! `diff` cannot differentiate leaves the whole command inert rather than
//! returning a partially differentiated vector.

use crate::symbolic::diff;
use crate::symbolic::identity;
use crate::symbolic::pipeline::Term;

/// Lowers the VectorCalculus names implemented by this module. Returns `None`
/// for any other name so the caller falls back to ordinary function lowering.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Gradient" => gradient(children),
        _ => None,
    }
}

/// `Gradient(f, [x, y, ...])` — the gradient of a scalar field.
fn gradient(children: &[Term]) -> Option<Term> {
    let [field, variables] = children else {
        return None;
    };
    let variables = variable_list(variables)?;
    let components = variables
        .iter()
        .map(|variable| diff::derivative(field, variable).map(|term| identity::simplify(&term)))
        .collect::<Option<Vec<_>>>()?;
    Some(build_vector(components))
}

/// Reads a comma-separated list or `Vector` of plain variable names.
fn variable_list(term: &Term) -> Option<Vec<&str>> {
    let items = match term {
        Term::Call(name, items) if name == "list" || name == "Vector" => items,
        _ => return None,
    };
    items
        .iter()
        .map(|item| match item {
            Term::Var(name) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// Builds a symbolic `Vector` from component terms.
fn build_vector(components: Vec<Term>) -> Term {
    Term::Call("Vector".to_owned(), components)
}
