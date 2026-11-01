//! The rule table the calculator consults.
//!
//! It is empty until M3. The engine, parser and verifier are in place, but no
//! rule is switched on yet: each ported category first has to show a pass rate
//! against Rubi's own corpus without regressing the hand-written rules in
//! [`crate::symbolic::int`]. Leaving the table empty keeps `int(f, x)`
//! byte-for-byte identical to the pre-Rubi behaviour.

use std::sync::LazyLock;

use super::rule::RuleSet;
use super::m3_translator;

/// The ported rules, built once on first use.
static RULES: LazyLock<RuleSet> = LazyLock::new(|| m3_translator::load_extended_table());

/// The rule table the backend consults.
pub fn rules() -> &'static RuleSet {
    &RULES
}
