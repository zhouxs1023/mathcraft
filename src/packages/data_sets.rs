//! Conservative `DataSets` package surface.
//!
//! The calculator has no bundled data files, so dataset requests stay inert
//! instead of guessing which dataset a name should load.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `DataSets` package.
pub const COMMANDS: &[&str] = &["DataSets"];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
