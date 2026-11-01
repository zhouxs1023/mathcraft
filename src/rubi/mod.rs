//! Rubi: rule-based integration, as a fallback behind the hand-written rules.
//!
//! [Rubi](https://rulebasedintegration.org/) is Albert Rich's integrator: 7000+
//! ordered rewriting rules, written as Mathematica definitions, that together
//! outperform the integration of the major commercial systems on a corpus of
//! 72,944 problems. This module is the native-Rust runtime those rules need.
//!
//! # Where it sits
//!
//! ```text
//! int(f, x) -> crate::symbolic::int   (hand-written fast path)
//!           -> rubi::integrate        (rule engine, only if the fast path fails)
//!           -> "int(f, x)"            (unevaluated, unchanged)
//! ```
//!
//! The hand-written rules stay first: they are fast, they produce the shapes
//! Maple produces, and they are already covered by regression tests. Rubi is
//! consulted only when they decline.
//!
//! # Layers
//!
//! | module | role |
//! |--------|------|
//! | [`expr`] | Mathematica-shaped expressions and the `Term` conversions |
//! | [`pattern`] | matching, with bindings, `Plus`/`Times` orderlessness, `x_.`, `x__` |
//! | [`condition`] | `/;` conditions, three-valued |
//! | [`parse`] | the Mathematica subset rules are written in |
//! | [`rule`] | [`Rule`] and the head-indexed [`RuleSet`] |
//! | [`runtime`] | Rubi's helper functions (`RemoveContent`, `Coefficient`, `Subst`, …) |
//! | [`verify`] | differentiation-based acceptance test |
//! | [`table`] | the rules actually switched on |
//!
//! # The acceptance rule
//!
//! A candidate survives only if [`verify::check`] differentiates it and finds
//! the integrand at the sample points. Rubi's conditions are written for
//! Mathematica's `Unequal`, which reports `True` for expressions it cannot
//! prove equal, so a mis-read condition is a live risk; the verifier is what
//! turns that risk into a dropped rule instead of a wrong answer.
//!
//! # Licensing
//!
//! Rubi is MIT (`Copyright (c) 2018 Rule-Based-Integration Organization`). The
//! notice and the upstream pin live in `src/rubi/LICENSE` and `src/rubi/README.md`.

pub mod condition;
pub mod expr;
pub mod parse;
pub mod pattern;
pub mod rule;
pub mod runtime;
pub mod table;
pub mod verify;
pub mod m3_translator;

pub use expr::Expr;
pub use rule::{Rule, RuleSet};
pub use verify::Verdict;
pub use m3_translator::{RuleData, load_table, pass_rate};

use std::time::{Duration, Instant};

use crate::symbolic::pipeline::Term;
use pattern::{Bindings, Slot};

/// Wall-clock budget for one query, mirroring Rubi's `$TimeLimit`.
const TIME_LIMIT: Duration = Duration::from_secs(2);

/// Rewrite steps allowed per query.
const STEP_LIMIT: u32 = 20_000;

/// How deep nested `Int[...]` sub-problems may go before the query is
/// abandoned. Rubi recurses; a cyclic rule must not.
const DEPTH_LIMIT: u32 = 32;

/// Integrates `expression` with respect to `variable` using the ported rules.
///
/// `None` means no rule applied, and the caller prints the integral as read.
pub fn integrate(expression: &Term, variable: &str) -> Option<Term> {
    integrate_with(table::rules(), expression, variable)
}

/// Integrates with an explicit rule table, the entry point tests and future
/// category-by-category bring-up use.
pub fn integrate_with(rules: &RuleSet, expression: &Term, variable: &str) -> Option<Term> {
    if rules.is_empty() {
        return None;
    }
    let mut budget = Budget::new();
    let integrand = Expr::from_term(expression);
    let variable = Expr::sym(variable);
    solve(rules, &integrand, &variable, 0, &mut budget)?.to_term()
}

/// Applies the first rule that matches, whose conditions hold, and whose
/// answer the verifier accepts.
fn solve(
    rules: &RuleSet,
    integrand: &Expr,
    variable: &Expr,
    depth: u32,
    budget: &mut Budget,
) -> Option<Expr> {
    if depth > DEPTH_LIMIT || !budget.spend() {
        return None;
    }
    let name = symbol_name(variable)?;
    if !integrand.mentions(name) {
        return Some(Expr::call("Times", vec![integrand.clone(), variable.clone()]));
    }
    let subject = Expr::call("Int", vec![integrand.clone(), variable.clone()]);
    for rule in rules.candidates(integrand.head()) {
        if !budget.spend() {
            return None;
        }
        let mut bindings = Bindings::new();
        if !pattern::matches(&rule.lhs, &subject, &mut bindings) {
            continue;
        }
        if let Some(condition) = &rule.condition
            && !condition::eval(condition, &bindings).is_true()
        {
            continue;
        }
        let Some(candidate) = substitute(&rule.rhs, &bindings) else {
            continue;
        };
        let Some(candidate) = runtime::eval(&candidate) else {
            continue;
        };
        let Some(candidate) = resolve_nested(rules, &candidate, depth, budget) else {
            continue;
        };
        if verify::check(integrand, &candidate, name).is_verified() {
            return Some(candidate);
        }
    }
    None
}

/// The name of an integration variable.
fn symbol_name(variable: &Expr) -> Option<&str> {
    match variable {
        Expr::Sym(name) => Some(name),
        _ => None,
    }
}

/// Instantiates a rule's right-hand side with the match's bindings.
fn substitute(expression: &Expr, bindings: &Bindings) -> Option<Expr> {
    match expression {
        Expr::Sym(name) => match bindings.get(name) {
            Some(Slot::One(value)) => Some(value.clone()),
            Some(Slot::Seq(_)) => None,
            None => Some(expression.clone()),
        },
        // A pattern left in a right-hand side means the rule is malformed.
        Expr::Pattern(_) => None,
        Expr::Call(head, arguments) => {
            let mut substituted = Vec::with_capacity(arguments.len());
            for argument in arguments {
                if let Expr::Sym(name) = argument
                    && let Some(Slot::Seq(items)) = bindings.get(name)
                {
                    substituted.extend(items.iter().cloned());
                    continue;
                }
                substituted.push(substitute(argument, bindings)?);
            }
            Some(Expr::Call(head.clone(), substituted).normalize())
        }
        Expr::Num(_) => Some(expression.clone()),
    }
}

/// Resolves every `Int[...]` a rule's answer left behind, recursively.
fn resolve_nested(
    rules: &RuleSet,
    expression: &Expr,
    depth: u32,
    budget: &mut Budget,
) -> Option<Expr> {
    let Expr::Call(head, arguments) = expression else {
        return Some(expression.clone());
    };
    if head == "Int" {
        let [integrand, variable] = arguments.as_slice() else {
            return None;
        };
        return solve(rules, integrand, variable, depth + 1, budget);
    }
    let resolved = arguments
        .iter()
        .map(|argument| resolve_nested(rules, argument, depth, budget))
        .collect::<Option<Vec<_>>>()?;
    Some(Expr::Call(head.clone(), resolved))
}

/// The step and wall-clock budget for one query.
struct Budget {
    /// Rewrite steps left.
    steps: u32,
    /// When the query started, or `None` where clocks are unavailable.
    deadline: Option<Instant>,
}

impl Budget {
    /// A fresh budget.
    fn new() -> Self {
        #[cfg(target_family = "wasm")]
        let deadline = None;
        #[cfg(not(target_family = "wasm"))]
        let deadline = Some(Instant::now() + TIME_LIMIT);
        Self {
            steps: STEP_LIMIT,
            deadline,
        }
    }

    /// Charges one step, returning `false` once the budget is gone.
    fn spend(&mut self) -> bool {
        if self.steps == 0 {
            return false;
        }
        self.steps -= 1;
        self.deadline
            .is_none_or(|deadline| Instant::now() < deadline)
    }
}
