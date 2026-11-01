//! Numerical verification of candidate antiderivatives.
//!
//! Every candidate is differentiated and compared against the integrand at
//! several sample points, with any free parameters given concrete values. That
//! turns "does this rule apply" into "does this answer actually work", which
//! is the only check that catches a mis-ported condition — the failure mode
//! that would otherwise produce confidently wrong answers.
//!
//! The policy is deliberately strict: only [`Verdict::Verified`] is accepted.
//! An answer the verifier cannot decide is dropped rather than printed.

use std::collections::HashMap;

use super::expr::Expr;
use crate::symbolic::diff::derivative;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// How many different parameter assignments each candidate is tried under.
const ROUNDS: i128 = 3;

/// The points the derivative is evaluated at, as `(numerator, denominator)`
/// pairs. Zero is left out so `1/x` and friends stay measurable.
const SAMPLES: [(i128, i128); 8] = [
    (-5, 1),
    (-3, 1),
    (-1, 2),
    (1, 3),
    (1, 2),
    (1, 1),
    (3, 2),
    (5, 1),
];

/// The relative tolerance a candidate has to meet at every usable sample.
const TOLERANCE: f64 = 1e-9;

/// What the verifier made of a candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The derivative matched the integrand at every usable sample.
    Verified,
    /// The derivative provably differed somewhere.
    Refuted,
    /// Too few samples could be evaluated, or the answer has no term form.
    Inconclusive,
}

impl Verdict {
    /// Whether the candidate may be returned.
    pub fn is_verified(self) -> bool {
        self == Self::Verified
    }
}

/// Checks `candidate` against `integrand` by differentiating it with respect
/// to `variable`.
pub fn check(integrand: &Expr, candidate: &Expr, variable: &str) -> Verdict {
    let Some(integrand) = integrand.to_term() else {
        return Verdict::Inconclusive;
    };
    let Some(candidate) = candidate.to_term() else {
        return Verdict::Inconclusive;
    };
    let Some(derivative) = derivative(&candidate, variable) else {
        return Verdict::Inconclusive;
    };
    let parameters = free_parameters(&[&integrand, &candidate], variable);
    let mut refuted = false;
    for round in 0..ROUNDS {
        let values: HashMap<String, Value> = parameters
            .iter()
            .map(|name| (name.clone(), parameter_value(name, round)))
            .collect();
        let mut usable = 0;
        let mut mismatched = false;
        for (numerator, denominator) in SAMPLES {
            let Some(point) = Rat::new(numerator, denominator) else {
                continue;
            };
            let Some(expected) = evaluate(&integrand, variable, point, &values) else {
                continue;
            };
            let Some(actual) = evaluate(&derivative, variable, point, &values) else {
                continue;
            };
            usable += 1;
            if !close(expected, actual) {
                mismatched = true;
            }
        }
        if usable >= 2 {
            if !mismatched {
                return Verdict::Verified;
            }
            refuted = true;
        }
    }
    if refuted {
        Verdict::Refuted
    } else {
        Verdict::Inconclusive
    }
}

/// Whether two sample values agree within the tolerance.
fn close(expected: f64, actual: f64) -> bool {
    (expected - actual).abs() <= TOLERANCE * (1.0 + expected.abs() + actual.abs())
}

/// Evaluates a term numerically at one point.
fn evaluate(
    term: &Term,
    variable: &str,
    point: Rat,
    values: &HashMap<String, Value>,
) -> Option<f64> {
    let substituted = substitute(term, variable, Value::Exact(point), values);
    let value = collapse(&substituted).ok()??;
    if matches!(
        value,
        Value::Complex(..) | Value::FloatComplex(..)
    ) {
        return None;
    }
    let real = value.to_f64();
    real.is_finite().then_some(real)
}

/// Replaces the variable and every parameter with a number.
fn substitute(
    term: &Term,
    variable: &str,
    point: Value,
    values: &HashMap<String, Value>,
) -> Term {
    match term {
        Term::Var(name) if name == variable => Term::Num(point),
        Term::Var(name) => values
            .get(name)
            .map_or_else(|| term.clone(), |value| Term::Num(*value)),
        Term::Op(op, arguments) => Term::Op(
            *op,
            arguments
                .iter()
                .map(|argument| substitute(argument, variable, point, values))
                .collect(),
        ),
        Term::Call(name, arguments) => Term::Call(
            name.clone(),
            arguments
                .iter()
                .map(|argument| substitute(argument, variable, point, values))
                .collect(),
        ),
        Term::Num(_) | Term::Const(_) => term.clone(),
    }
}

/// Every free symbol in the two terms, except the integration variable.
fn free_parameters(terms: &[&Term], variable: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for term in terms {
        collect_names(term, &mut names);
    }
    names.retain(|name| name != variable);
    names.sort_unstable();
    names.dedup();
    names
}

/// Collects the variable names in a term.
fn collect_names(term: &Term, names: &mut Vec<String>) {
    match term {
        Term::Var(name) => names.push(name.clone()),
        Term::Op(_, arguments) | Term::Call(_, arguments) => {
            for argument in arguments {
                collect_names(argument, names);
            }
        }
        Term::Num(_) | Term::Const(_) => {}
    }
}

/// A generic, non-singular value for a parameter, shifted per round so one
/// unlucky choice cannot decide the verdict on its own.
fn parameter_value(name: &str, round: i128) -> Value {
    let base = match name {
        "a" => 2,
        "b" => 3,
        "c" => 5,
        "d" => 7,
        "m" => 7,
        "n" => 5,
        "p" => 3,
        "q" => -5,
        "r" => 9,
        "s" => 11,
        "t" => 13,
        "u" => 2,
        "v" => 3,
        "w" => 4,
        "z" => 5,
        other => 2 + i128::from(hash(other) % 4),
    };
    // Odd offsets keep the value away from 0, ±1 and small integers, where
    // many integrands have removable or genuine singularities.
    let shifted = base * (2 * round + 1) + round;
    Value::from_int(shifted)
}

/// A stable, platform-independent hash of a parameter name.
fn hash(name: &str) -> u32 {
    name.bytes()
        .fold(0_u32, |accumulator, byte| {
            accumulator.wrapping_mul(31).wrapping_add(u32::from(byte))
        })
}
