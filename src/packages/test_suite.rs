//! Conservative `TestSuite` package surface.
//!
//! Test execution and assertion reporting have workflow/side-effect semantics
//! the calculator does not model, so registered calls stay inert instead of
//! guessing a value.

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `TestSuite` package.
pub const COMMANDS: &[&str] = &[
    "TestSuite",
    "Test",
    "RunTests",
    "AssertEqual",
    "AssertTrue",
    "AssertFalse",
    "AssertError",
    "TestReport",
];

/// Conservative dispatcher: returns `None` so calls remain unevaluated.
#[must_use]
pub fn command(_name: &str, _children: &[Term]) -> Option<Term> {
    None
}
