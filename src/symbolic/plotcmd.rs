//! Maple-style plotting commands (inert descriptors).
//!
//! The text calculator does not render graphics.  Each command validates its
//! arguments enough to reject obviously malformed calls and returns an inert
//! `PLOT(...)` / `PLOT3D(...)` descriptor that preserves the original call.
//! Unsupported forms return `None` so the expression stays unevaluated.

use crate::symbolic::pipeline::Term;

/// A 2D plot descriptor.
fn plot2d(name: &str, children: &[Term]) -> Term {
    Term::Call(
        "PLOT".to_owned(),
        vec![Term::Call(name.to_owned(), children.to_vec())],
    )
}

/// A 3D plot descriptor.
fn plot3d(name: &str, children: &[Term]) -> Term {
    Term::Call(
        "PLOT3D".to_owned(),
        vec![Term::Call(name.to_owned(), children.to_vec())],
    )
}

/// Dispatches top-level / `plots` / `plottools` plotting commands.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "plot" => cmd_plot(children),
        "plot3d" => cmd_plot3d(children),
        _ => None,
    }
}

fn cmd_plot(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("plot", children))
}

fn cmd_plot3d(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot3d("plot3d", children))
}
