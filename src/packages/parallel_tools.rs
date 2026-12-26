//! Conservative `Parallel` and `Grid` package surfaces.
//!
//! Threading, distributed execution, and shared-memory coordination have
//! runtime semantics the calculator does not model, so registered calls stay
//! inert instead of guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `Parallel` package.
pub const PARALLEL_COMMANDS: &[&str] = &["Parallel", "Threads", "ThreadMap", "ThreadSeq"];

/// Commands exposed by the `Grid` package.
pub const GRID_COMMANDS: &[&str] = &[
    "Grid",
    "GridLaunch",
    "GridMap",
    "GridReduce",
    "GridWait",
    "SharedMemory",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
