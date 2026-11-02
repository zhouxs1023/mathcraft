//! Rubi's `/;` conditions, evaluated to three values.
//!
//! Mathematica's condition predicates are two-valued but not all of them are
//! decidable without assumptions: `GtQ[m, 0]` is `False` when `m` is a bare
//! symbol, while `NeQ[m, -1]` is `True` because `Unequal` only reports `False`
//! for expressions it can prove identical. [`Tri`] keeps the difference
//! visible: a rule fires only on [`Tri::True`], and [`Tri::Unknown`] marks a
//! predicate this engine does not implement yet, so the gap can be measured
//! instead of being silently approximated.
//!
//! ## What is implemented
//!
//! Structural: `FreeQ`, `NeQ`, `EqQ`, `SameQ`, `UnsameQ`, `Equal`, `Unequal`,
//! `AtomQ`, `ListQ`, `MatchQ`, `TrueQ`, `FalseQ`.
//!
//! Numeric: `IntegerQ`, `RationalQ`, `RealQ`, `NumberQ`, `PosQ`, `NegQ`,
//! `GtQ`, `LtQ`, `GeQ`, `LeQ`.
//!
//! Structural heads: `SumQ`, `ProductQ`, `PowerQ`, `LogQ`, `TrigQ`,
//! `InverseTrigQ`, `HyperbolicQ`, `InverseHyperbolicQ`.
//!
//! Polynomials, through [`runtime`](super::runtime): `PolynomialQ`, `LinearQ`.
//!
//! Logic: `And`, `Or`, `Not`.
//!
//! Everything else — `HyperQ` (from older Rubi versions and unused by the
//! pinned corpus), `SumSimplerQ`, `SimplerQ` and the rest of the simplification
//! helpers — reports [`Tri::Unknown`] for now.

use std::cmp::Ordering;

use super::expr::Expr;
use super::pattern::{self, Bindings, Slot};
use super::runtime;
use crate::symbolic::value::Value;

/// A condition's three-valued result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tri {
    /// Provably true.
    True,
    /// Provably false, or false by the predicate's own defaults.
    False,
    /// Not decidable with the predicates this engine implements.
    Unknown,
}

impl Tri {
    /// Whether the condition is provably true, the only state that lets a rule
    /// fire.
    pub fn is_true(self) -> bool {
        self == Self::True
    }

    /// Three-valued conjunction.
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::True, Self::True) => Self::True,
            _ => Self::Unknown,
        }
    }

    /// Three-valued disjunction.
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::True, _) | (_, Self::True) => Self::True,
            (Self::False, Self::False) => Self::False,
            _ => Self::Unknown,
        }
    }

    /// Three-valued negation.
    fn not(self) -> Self {
        match self {
            Self::True => Self::False,
            Self::False => Self::True,
            Self::Unknown => Self::Unknown,
        }
    }
}

/// Evaluates a rule's `/;` condition under a match's bindings.
pub fn eval(condition: &Expr, bindings: &Bindings) -> Tri {
    evaluate(&resolve(condition, bindings))
}

/// Whether a `_?predicate` constraint holds for one argument.
pub(crate) fn test(name: &str, subject: &Expr) -> bool {
    evaluate(&Expr::Call(name.to_owned(), vec![subject.clone()])).is_true()
}

/// Replaces every bound pattern name with the expression it matched.
fn resolve(expr: &Expr, bindings: &Bindings) -> Expr {
    match expr {
        Expr::Sym(name) => match bindings.get(name) {
            Some(Slot::One(value)) => value.clone(),
            _ => expr.clone(),
        },
        Expr::Call(head, arguments) => Expr::Call(
            head.clone(),
            arguments
                .iter()
                .map(|argument| resolve(argument, bindings))
                .collect(),
        ),
        // A pattern inside `MatchQ[...]` is data, not a reference to a binding.
        other => other.clone(),
    }
}

/// Evaluates an already-resolved condition.
fn evaluate(condition: &Expr) -> Tri {
    match condition {
        Expr::Sym(name) if name == "True" => Tri::True,
        Expr::Sym(name) if name == "False" => Tri::False,
        Expr::Call(head, arguments) => match head.as_str() {
            "And" => arguments.iter().map(evaluate).fold(Tri::True, Tri::and),
            "Or" => arguments.iter().map(evaluate).fold(Tri::False, Tri::or),
            "Not" => match arguments.as_slice() {
                [single] => evaluate(single).not(),
                _ => Tri::Unknown,
            },
            other => predicate(other, arguments),
        },
        _ => Tri::Unknown,
    }
}

/// Dispatch for a single predicate.
fn predicate(head: &str, arguments: &[Expr]) -> Tri {
    let [left, right] = arguments else {
        return unary_predicate(head, arguments);
    };
    match head {
        "FreeQ" => free_of(left, right),
        "NeQ" | "Unequal" => settle(left != right),
        "EqQ" => settle(left == right),
        "SameQ" => settle(left == right),
        "UnsameQ" => settle(left != right),
        "Equal" => equal(left, right),
        "GtQ" => ordering(left, right, |order| order == Ordering::Greater),
        "LtQ" => ordering(left, right, |order| order == Ordering::Less),
        "GeQ" => ordering(left, right, |order| order != Ordering::Less),
        "LeQ" => ordering(left, right, |order| order != Ordering::Greater),
        "Greater" => ordering(left, right, |order| order == Ordering::Greater),
        "Less" => ordering(left, right, |order| order == Ordering::Less),
        "GreaterEqual" => ordering(left, right, |order| order != Ordering::Less),
        "LessEqual" => ordering(left, right, |order| order != Ordering::Greater),
        "MatchQ" => settle(pattern::matches(right, left, &mut Bindings::new())),
        "PolynomialQ" => symbolic_test(right, |name| runtime::polynomial_q(left, name)),
        "LinearQ" => symbolic_test(right, |name| runtime::linear_q(left, name)),
        _ => Tri::Unknown,
    }
}

/// Dispatch for the one-argument predicates.
fn unary_predicate(head: &str, arguments: &[Expr]) -> Tri {
    let [subject] = arguments else {
        return Tri::Unknown;
    };
    match head {
        "IntegerQ" => {
            settle(matches!(subject, Expr::Num(Value::Exact(rational)) if rational.den == 1))
        }
        "RationalQ" => settle(matches!(subject, Expr::Num(Value::Exact(_)))),
        "RealQ" => settle(matches!(subject, Expr::Num(Value::Float(_)))),
        "NumberQ" => settle(matches!(subject, Expr::Num(_))),
        "AtomQ" => settle(matches!(subject, Expr::Num(_) | Expr::Sym(_))),
        "ListQ" => settle(matches!(subject, Expr::Call(name, _) if name == "List")),
        "SymbolQ" => settle(matches!(subject, Expr::Sym(_))),
        "SumQ" => settle(matches!(subject, Expr::Call(name, _) if name == "Plus")),
        "ProductQ" => settle(matches!(subject, Expr::Call(name, _) if name == "Times")),
        "PowerQ" => settle(matches!(subject, Expr::Call(name, _) if name == "Power")),
        "LogQ" => settle(matches!(subject, Expr::Call(name, _) if name == "Log")),
        "TrigQ" => settle(is_trig(subject)),
        "InverseTrigQ" => settle(is_inverse_trig(subject)),
        "HyperbolicQ" => settle(is_hyperbolic(subject)),
        "InverseHyperbolicQ" => settle(is_inverse_hyperbolic(subject)),
        "PosQ" => {
            settle(ordering_against_zero(subject).is_some_and(|order| order == Ordering::Greater))
        }
        "NegQ" => {
            settle(ordering_against_zero(subject).is_some_and(|order| order == Ordering::Less))
        }
        "TrueQ" => settle(evaluate(subject).is_true()),
        "FalseQ" => settle(evaluate(subject) == Tri::False),
        _ => Tri::Unknown,
    }
}

/// `True` / `False` from a Rust boolean.
fn settle(value: bool) -> Tri {
    if value { Tri::True } else { Tri::False }
}

/// Mathematica's `Head[u]`-based function predicates: an atom can itself be
/// the function head (`TrigQ[Sin]`), so symbols are checked too.
fn head_in(subject: &Expr, heads: &[&str]) -> bool {
    match subject {
        Expr::Call(head, _) => heads.contains(&head.as_str()),
        Expr::Sym(name) => heads.contains(&name.as_str()),
        _ => false,
    }
}

/// `TrigQ[u]`: `Sin`, `Cos`, `Tan`, `Cot`, `Sec`, `Csc`.
fn is_trig(subject: &Expr) -> bool {
    head_in(subject, &["Sin", "Cos", "Tan", "Cot", "Sec", "Csc"])
}

/// `InverseTrigQ[u]`: the six inverse circular functions.
fn is_inverse_trig(subject: &Expr) -> bool {
    head_in(
        subject,
        &["ArcSin", "ArcCos", "ArcTan", "ArcCot", "ArcSec", "ArcCsc"],
    )
}

/// `HyperbolicQ[u]`: `Sinh`, `Cosh`, `Tanh`, `Coth`, `Sech`, `Csch`.
fn is_hyperbolic(subject: &Expr) -> bool {
    head_in(subject, &["Sinh", "Cosh", "Tanh", "Coth", "Sech", "Csch"])
}

/// `InverseHyperbolicQ[u]`: the six inverse hyperbolic functions.
fn is_inverse_hyperbolic(subject: &Expr) -> bool {
    head_in(
        subject,
        &[
            "ArcSinh", "ArcCosh", "ArcTanh", "ArcCoth", "ArcSech", "ArcCsch",
        ],
    )
}

/// Applies a polynomial test that needs the variable as a symbol.
///
/// A non-symbol second argument (`LinearQ[u, _Symbol]`, say) is not something
/// the tests can answer, so it stays undecided instead of guessing.
fn symbolic_test(variable: &Expr, test: impl FnOnce(&str) -> Option<bool>) -> Tri {
    let Expr::Sym(name) = variable else {
        return Tri::Unknown;
    };
    test(name).map_or(Tri::Unknown, settle)
}

/// `FreeQ[expr, symbol]`, the predicate that decides whether a parameter is
/// free of the integration variable.
fn free_of(subject: &Expr, name: &Expr) -> Tri {
    match name {
        Expr::Sym(symbol) => settle(!subject.mentions(symbol)),
        // `FreeQ[x, _Symbol]` and friends need head-aware traversal.
        _ => Tri::Unknown,
    }
}

/// Mathematica's `==`: equal when it can be decided, undecided otherwise.
fn equal(left: &Expr, right: &Expr) -> Tri {
    if left == right {
        return Tri::True;
    }
    match (number(left), number(right)) {
        (Some(a), Some(b)) if a == b => Tri::True,
        (Some(_), Some(_)) => Tri::False,
        _ => Tri::Unknown,
    }
}

/// Compares two numbers with `predicate`, or `False` when either side is not
/// a number — the way `GtQ` behaves without assumptions.
fn ordering(left: &Expr, right: &Expr, predicate: impl FnOnce(Ordering) -> bool) -> Tri {
    let Some(order) = compare(left, right) else {
        return Tri::False;
    };
    settle(predicate(order))
}

/// The sign of a number, or `None` when it is not numeric.
fn ordering_against_zero(subject: &Expr) -> Option<Ordering> {
    let zero = Expr::from_int(0);
    compare(subject, &zero)
}

/// Exact comparison first, so `1/3 < 1/2` never goes through floats.
fn compare(left: &Expr, right: &Expr) -> Option<Ordering> {
    if let (Expr::Num(Value::Exact(a)), Expr::Num(Value::Exact(b))) = (left, right)
        && let (Some(lhs), Some(rhs)) = (a.num.checked_mul(b.den), b.num.checked_mul(a.den))
    {
        return Some(lhs.cmp(&rhs));
    }
    number(left)?.partial_cmp(&number(right)?)
}

/// The value of an expression that is a real number.
fn number(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Num(value @ (Value::Exact(_) | Value::Radical(_) | Value::Float(_))) => {
            Some(value.to_f64())
        }
        _ => None,
    }
}
