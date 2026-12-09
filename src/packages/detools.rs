//! Maple `DEtools` package (partial).
//!
//! Exposes DE helper commands via the package registry. Most commands delegate
//! to the shared ODE/PDE implementation in `symbolic::odetools`.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `DEtools` package.
pub const COMMANDS: &[&str] = &[
    "dfieldplot",
    "phaseportrait",
    "DEplot",
    "DEplot3d",
    "odeadvisor",
    "symgen",
    "intfactor",
    "reduceOrder",
    "reduce_order",
    "initialcondition",
    "dchange",
    "ode_invariants",
    "ODEInvariants",
];

/// Routes `DEtools` commands.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "ode_invariants" => crate::symbolic::odetools::command("ODEInvariants", children),
        _ => crate::symbolic::odetools::command(name, children),
    }
}
