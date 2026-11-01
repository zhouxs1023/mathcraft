//! The pattern matcher Rubi's rules are written against.
//!
//! Mathematica matching is richer than "compare two trees": patterns bind
//! names, `Plus` and `Times` are orderless, `x_.` may stand for the head's
//! identity, and `x__` eats a run of arguments. This module implements that
//! subset, and only that subset: a rule that needs something else fails to
//! match instead of matching approximately.
//!
//! Failing closed is the point. A missed match costs one rule and leaves the
//! integral unevaluated, while a wrong match costs a wrong answer.
//!
//! Matching is continuation-passing because backtracking has to cross the
//! whole tree, not just one argument list. `Int[(a_. + b_.*x_)^m_, x_Symbol]`
//! shows why: the first argument matches with `a -> 0, b -> 1, x -> 3`, which
//! then collides with the second argument's `x_Symbol`; only a continuation
//! lets the first argument be retried with `a -> 3, b -> 2`.

use std::cell::Cell;
use std::collections::HashMap;

use super::condition;
use super::expr::{BlankKind, Expr, Pattern, PatternHead};
use crate::symbolic::value::Value;

/// The most match steps one pattern may spend before it gives up.
///
/// Orderless matching backtracks, so a pathological rule could otherwise take
/// exponential time. Hitting the limit fails the match, never the process.
const STEP_BUDGET: u32 = 20_000;

/// What a pattern variable is bound to.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    /// `x_` bound to one expression.
    One(Expr),
    /// `x__` / `x___` bound to a run of expressions.
    Seq(Vec<Expr>),
}

/// The bindings a successful match produced.
pub type Bindings = HashMap<String, Slot>;

/// What to do with a match: called with the bindings of every way the pattern
/// can match, and returns `true` once the caller is satisfied.
type Continuation<'a> = &'a mut dyn FnMut(&Bindings) -> bool;

/// Matches `pattern` against `subject`, recording what each variable bound to.
pub fn matches(pattern: &Expr, subject: &Expr, bindings: &mut Bindings) -> bool {
    let budget = Cell::new(STEP_BUDGET);
    bindings.clear();
    let mut accept = |found: &Bindings| {
        *bindings = found.clone();
        true
    };
    match_expr(pattern, subject, &Bindings::new(), &budget, &mut accept)
}

/// Matches one expression against one subject.
fn match_expr(
    pattern: &Expr,
    subject: &Expr,
    bindings: &Bindings,
    budget: &Cell<u32>,
    accept: Continuation<'_>,
) -> bool {
    if !spend(budget) {
        return false;
    }
    match pattern {
        Expr::Pattern(variable) => match_variable(variable, subject, bindings, budget, accept),
        Expr::Num(value) => matches!(subject, Expr::Num(other) if other == value) && accept(bindings),
        Expr::Sym(name) => matches!(subject, Expr::Sym(other) if other == name) && accept(bindings),
        Expr::Call(head, arguments) => {
            if let Expr::Call(subject_head, subject_arguments) = subject
                && subject_head == head
            {
                return match_arguments(head, arguments, subject_arguments, bindings, budget, accept);
            }
            // `a_. + b_.*x_` has to match the bare `x` too. Mathematica gets
            // that for free because `Times[1, x]` collapses to `x` and
            // `Optional` supplies the 1; here the identity is made explicit
            // for the same reason, and only when an optional is present so
            // `a_ + b_` still needs two terms.
            if arguments.iter().any(is_optional) {
                let widened = std::slice::from_ref(subject);
                return match_arguments(head, arguments, widened, bindings, budget, accept);
            }
            false
        }
    }
}

/// Matches a pattern variable, checking its `_Head` / `_?test` constraint.
fn match_variable(
    variable: &Pattern,
    subject: &Expr,
    bindings: &Bindings,
    _budget: &Cell<u32>,
    accept: Continuation<'_>,
) -> bool {
    if !constraint_holds(variable.head.as_ref(), subject) {
        return false;
    }
    let Some(name) = &variable.name else {
        return accept(bindings);
    };
    match bindings.get(name) {
        // A name repeated in one pattern has to bind the same expression
        // twice, the way Mathematica's `x_ + x_` only matches `2*x` shapes
        // after evaluation has made both occurrences identical.
        Some(Slot::One(bound)) => bound == subject && accept(bindings),
        Some(Slot::Seq(_)) => false,
        None => {
            let mut next = bindings.clone();
            next.insert(name.clone(), Slot::One(subject.clone()));
            accept(&next)
        }
    }
}

/// Checks `x_Symbol` and `x_?predicate`.
fn constraint_holds(head: Option<&PatternHead>, subject: &Expr) -> bool {
    match head {
        None => true,
        Some(PatternHead::Head(name)) => head_matches(name, subject),
        Some(PatternHead::Test(name)) => condition::test(name, subject),
    }
}

/// Whether a subject's head is `name`, for the `_Head` form.
fn head_matches(name: &str, subject: &Expr) -> bool {
    match name {
        "Symbol" => matches!(subject, Expr::Sym(_)),
        "Integer" => matches!(subject, Expr::Num(Value::Exact(rational)) if rational.den == 1),
        "Rational" => matches!(subject, Expr::Num(Value::Exact(rational)) if rational.den != 1),
        "Real" => matches!(subject, Expr::Num(Value::Float(_))),
        "Number" => matches!(subject, Expr::Num(_)),
        "Complex" => matches!(
            subject,
            Expr::Num(Value::Complex(..) | Value::FloatComplex(..))
        ),
        "List" => matches!(subject, Expr::Call(head, _) if head == "List"),
        other => matches!(subject, Expr::Call(head, _) if head == other),
    }
}

/// Whether an argument may stand for nothing at all.
fn is_optional(argument: &Expr) -> bool {
    matches!(
        argument,
        Expr::Pattern(Pattern {
            kind: BlankKind::Optional(_),
            ..
        })
    )
}

/// The value an `x_.` stands for when it matches nothing: `Times` multiplies
/// by 1, `Plus` adds 0, and `Power` has `x^1 = x`.
fn identity_of(head: &str) -> Option<i128> {
    match head {
        "Times" | "Power" => Some(1),
        "Plus" => Some(0),
        _ => None,
    }
}

/// Matches an argument list against a subject's arguments.
fn match_arguments(
    head: &str,
    patterns: &[Expr],
    subjects: &[Expr],
    bindings: &Bindings,
    budget: &Cell<u32>,
    accept: Continuation<'_>,
) -> bool {
    if matches!(head, "Plus" | "Times") {
        match_orderless(head, patterns, subjects, bindings, budget, accept)
    } else {
        match_positional(head, patterns, subjects, bindings, budget, accept)
    }
}

/// Positional matching, where `x__` consumes a run of arguments.
fn match_positional(
    head: &str,
    patterns: &[Expr],
    subjects: &[Expr],
    bindings: &Bindings,
    budget: &Cell<u32>,
    accept: Continuation<'_>,
) -> bool {
    if !spend(budget) {
        return false;
    }
    let Some((pattern, rest)) = patterns.split_first() else {
        return subjects.is_empty() && accept(bindings);
    };
    if let Some(variable) = sequence_variable(pattern) {
        let counts: Vec<usize> = match variable.kind {
            BlankKind::Sequence => (1..=subjects.len()).collect(),
            _ => (0..=subjects.len()).collect(),
        };
        for count in counts {
            let (taken, remaining) = subjects.split_at(count);
            let mut next = bindings.clone();
            if bind_sequence(variable, taken, &mut next)
                && match_positional(head, rest, remaining, &next, budget, accept)
            {
                return true;
            }
        }
        return false;
    }
    if let Some((subject, remaining)) = subjects.split_first() {
        let mut then = |next: &Bindings| {
            match_positional(head, rest, remaining, next, budget, accept)
        };
        if match_expr(pattern, subject, bindings, budget, &mut then) {
            return true;
        }
    }
    let Some(variable) = optional_variable(pattern) else {
        return false;
    };
    let Some(default) = optional_default(variable, head) else {
        return false;
    };
    let mut next = bindings.clone();
    if bind_variable(variable, &default, &mut next)
        && match_positional(head, rest, subjects, &next, budget, accept)
    {
        return true;
    }
    false
}

/// Orderless matching for `Plus` and `Times`: any argument may pair with any
/// pattern, so the search backtracks over permutations.
///
/// Sequence patterns in an orderless head are not supported: their placement
/// is ambiguous, and a wrong guess would be worse than a missing rule.
fn match_orderless(
    head: &str,
    patterns: &[Expr],
    subjects: &[Expr],
    bindings: &Bindings,
    budget: &Cell<u32>,
    accept: Continuation<'_>,
) -> bool {
    if !spend(budget) {
        return false;
    }
    let Some((pattern, rest)) = patterns.split_first() else {
        return subjects.is_empty() && accept(bindings);
    };
    if sequence_variable(pattern).is_some() {
        return false;
    }
    if let Some(variable) = optional_variable(pattern)
        && let Some(default) = optional_default(variable, head)
    {
        let mut next = bindings.clone();
        if bind_variable(variable, &default, &mut next)
            && match_orderless(head, rest, subjects, &next, budget, accept)
        {
            return true;
        }
    }
    for (index, subject) in subjects.iter().enumerate() {
        let mut remaining = subjects.to_vec();
        remaining.remove(index);
        let mut then =
            |next: &Bindings| match_orderless(head, rest, &remaining, next, budget, accept);
        if match_expr(pattern, subject, bindings, budget, &mut then) {
            return true;
        }
    }
    false
}

/// The pattern inside `x__` / `x___`, if this argument is one.
fn sequence_variable(pattern: &Expr) -> Option<&Pattern> {
    match pattern {
        Expr::Pattern(variable)
            if matches!(
                variable.kind,
                BlankKind::Sequence | BlankKind::NullSequence
            ) =>
        {
            Some(variable)
        }
        _ => None,
    }
}

/// The pattern inside `x_.`, if this argument is one.
fn optional_variable(pattern: &Expr) -> Option<&Pattern> {
    match pattern {
        Expr::Pattern(variable) => match variable.kind {
            BlankKind::Optional(_) => Some(variable),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `pattern` can match a subject that is not a call at all.
///
/// The head index uses this: `x_^m_.` is keyed on `Power`, yet it also has to
/// be tried against a bare `x`, because [`match_expr`] widens the subject and
/// lets `m_.` take its default.
pub fn matches_atoms(pattern: &Expr) -> bool {
    matches!(pattern, Expr::Pattern(_))
        || matches!(pattern, Expr::Call(_, arguments) if arguments.iter().any(is_optional))
}

/// Binds a pattern variable to one expression without continuing.
fn bind_variable(variable: &Pattern, subject: &Expr, bindings: &mut Bindings) -> bool {
    if !constraint_holds(variable.head.as_ref(), subject) {
        return false;
    }
    let Some(name) = &variable.name else {
        return true;
    };
    match bindings.get(name) {
        Some(Slot::One(bound)) => bound == subject,
        Some(Slot::Seq(_)) => false,
        None => {
            bindings.insert(name.clone(), Slot::One(subject.clone()));
            true
        }
    }
}

/// Binds `x__` to a run of arguments.
fn bind_sequence(variable: &Pattern, subjects: &[Expr], bindings: &mut Bindings) -> bool {
    if let Some(head) = &variable.head
        && subjects
            .iter()
            .any(|subject| !constraint_holds(Some(head), subject))
    {
        return false;
    }
    let Some(name) = &variable.name else {
        return true;
    };
    match bindings.get(name) {
        Some(Slot::Seq(bound)) => bound == subjects,
        Some(Slot::One(_)) => false,
        None => {
            bindings.insert(name.clone(), Slot::Seq(subjects.to_vec()));
            true
        }
    }
}

/// The expression `x_.` stands for when it matches nothing.
fn optional_default(variable: &Pattern, head: &str) -> Option<Expr> {
    match &variable.kind {
        BlankKind::Optional(Some(default)) => Some((**default).clone()),
        BlankKind::Optional(None) => identity_of(head).map(Expr::from_int),
        _ => None,
    }
}

/// Charges one step to the budget, returning `false` once it is spent.
fn spend(budget: &Cell<u32>) -> bool {
    let left = budget.get();
    if left == 0 {
        return false;
    }
    budget.set(left - 1);
    true
}
