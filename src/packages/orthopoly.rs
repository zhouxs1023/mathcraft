//! Conservative `orthopoly` package surface.
//!
//! Maple spells these commands as short names inside the package, for example
//! `orthopoly[T](2, x)`. The single-letter names are deliberately *not*
//! exported as unqualified commands: that would claim ordinary calls such as
//! `T(x)` for this package. Only the package-qualified form is dispatched.
//!
//! The underlying symbolic evaluators are shared with the full function names;
//! unsupported degrees, parameters, or arities stay unevaluated.

use crate::symbolic::pipeline::Term;

/// No unqualified exports: the short names are ambiguous on their own.
pub const COMMANDS: &[&str] = &[];

/// Dispatch a package-qualified `orthopoly[Name](args)` command.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "G" => crate::symbolic::orthopoly::command("GegenbauerC", children),
        "H" => crate::symbolic::orthopoly::command("HermiteH", children),
        "L" => crate::symbolic::orthopoly::command("LaguerreL", children),
        "P" => crate::symbolic::legendre::command("LegendreP", children),
        "T" => crate::symbolic::orthopoly::command("ChebyshevT", children),
        "U" => crate::symbolic::orthopoly::command("ChebyshevU", children),
        "J" => crate::symbolic::orthopoly::command("JacobiP", children),
        _ => None,
    }
}
