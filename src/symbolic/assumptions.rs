//! Maple's assumption system: `assume`, `is`, `coulditbe` and `assuming`.
//!
//! The session registry keeps one property per variable. `assume(x > 0)`
//! records `Positive`; `simplify` (and the other commands that consult
//! assumptions) merge the registry into [`Options`](crate::symbolic::simplify_options::Options),
//! while `assuming` installs the same kind of entry only for the expression on
//! its left.
//!
//! ```text
//! assume(x > 0)                -> session: x = Positive
//! simplify(sqrt(x^2))          -> x
//! is(x, positive)              -> true
//! coulditbe(x, integer)        -> true
//! sqrt(y^2) assuming y < 0     -> -y
//! ```
//!
//! The reasoning is deliberately conservative: an answer is `true` or `false`
//! only when the registry or an exact value proves it, and `FAIL`/`true`
//! otherwise (`is`/`coulditbe` respectively).

use std::cell::RefCell;

use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::simplify_options::Assumption;
use crate::symbolic::value::Value;

thread_local! {
    /// The properties recorded by `assume`, in the order they were set.
    static SESSION: RefCell<Vec<(String, Assumption)>> = const { RefCell::new(Vec::new()) };
}

/// The three-valued answer Maple's `is` reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truth {
    /// The predicate always holds.
    True,
    /// The predicate never holds.
    False,
    /// Not enough information.
    Unknown,
}

impl Truth {
    /// The answer as the term `is` returns: `true`, `false` or `FAIL`.
    pub fn as_term(self) -> Term {
        match self {
            Self::True => Term::Var("true".to_owned()),
            Self::False => Term::Var("false".to_owned()),
            Self::Unknown => Term::Var("FAIL".to_owned()),
        }
    }
}

/// The session assumptions, in the order they were first recorded.
pub fn session_assumptions() -> Vec<(String, Assumption)> {
    SESSION.with(|cell| cell.borrow().clone())
}

/// Records one property. A later `assume` for the same variable replaces the
/// earlier one; this engine does not keep ranges.
pub fn set(name: &str, assumption: Assumption) {
    SESSION.with(|cell| {
        let mut entries = cell.borrow_mut();
        if let Some(entry) = entries.iter_mut().find(|(known, _)| known == name) {
            entry.1 = assumption;
        } else {
            entries.push((name.to_owned(), assumption));
        }
    });
}

/// Drops every property recorded for `name` (`forget(x)`).
pub fn forget(name: &str) {
    SESSION.with(|cell| cell.borrow_mut().retain(|(known, _)| known != name));
}

/// Applies `assume(a, b, ...)`. Returns whether every argument was a
/// condition the engine understands.
pub fn assume(conditions: &[Term]) -> bool {
    let mut parsed = Vec::new();
    for condition in conditions {
        parsed.extend(parse_conditions(condition));
    }
    if parsed.is_empty() {
        return false;
    }
    for (name, assumption) in parsed {
        set(&name, assumption);
    }
    true
}

/// Runs `f` with `conditions` installed on top of the session assumptions,
/// then restores the previous registry.
pub fn with_assumptions<T>(conditions: &[Term], f: impl FnOnce() -> T) -> T {
    let saved = session_assumptions();
    let mut parsed = Vec::new();
    for condition in conditions {
        parsed.extend(parse_conditions(condition));
    }
    for (name, assumption) in parsed {
        set(&name, assumption);
    }
    let result = f();
    SESSION.with(|cell| *cell.borrow_mut() = saved);
    result
}

/// Parses one condition into `(variable, property)` pairs.
///
/// `assume(x > 0, y::integer)` and the single `and(...)` form are both
/// accepted. A bare variable means `real`, as in Maple's `assume(x)`.
pub fn parse_conditions(term: &Term) -> Vec<(String, Assumption)> {
    let mut out = Vec::new();
    collect_conditions(term, &mut out);
    out
}

fn collect_conditions(term: &Term, out: &mut Vec<(String, Assumption)>) {
    if let Term::Call(name, args) = term
        && name == "and"
    {
        for arg in args {
            collect_conditions(arg, out);
        }
        return;
    }
    if let Some(pair) = parse_condition(term) {
        out.push(pair);
    }
}

fn parse_condition(term: &Term) -> Option<(String, Assumption)> {
    match term {
        Term::Var(name) => Some((name.clone(), Assumption::Real)),
        Term::Call(name, args) if args.len() == 2 => match name.as_str() {
            "::" => {
                let Term::Var(variable) = &args[0] else {
                    return None;
                };
                Some((variable.clone(), Assumption::parse(&args[1])?))
            }
            "lt" | "le" | "gt" | "ge" | "ne" | "eq" => {
                relation_condition(name, &args[0], &args[1])
            }
            _ => None,
        },
        Term::Call(name, args) if args.len() == 1 => {
            let property = Assumption::from_name(name)?;
            let Term::Var(variable) = &args[0] else {
                return None;
            };
            Some((variable.clone(), property))
        }
        _ => None,
    }
}

/// Reads `x > 0` (or `0 < x`) into a sign property. A bound that does not
/// settle the sign still records that the variable is real.
fn relation_condition(op: &str, left: &Term, right: &Term) -> Option<(String, Assumption)> {
    let (variable, bound, flipped) = if let Term::Var(variable) = left {
        (variable, right, false)
    } else if let Term::Var(variable) = right {
        (variable, left, true)
    } else {
        return None;
    };
    let op = if flipped { flip_relation(op) } else { op };
    let value = numeric_value(bound)?;
    if value.is_complex() {
        return None;
    }
    let bound = value.to_f64();
    let property = match op {
        "gt" if bound >= 0.0 => Assumption::Positive,
        "ge" if bound > 0.0 => Assumption::Positive,
        "ge" if bound == 0.0 => Assumption::Nonnegative,
        "lt" if bound <= 0.0 => Assumption::Negative,
        "le" if bound < 0.0 => Assumption::Negative,
        "le" if bound == 0.0 => Assumption::Nonpositive,
        "ne" if bound == 0.0 => Assumption::Nonzero,
        "eq" if bound == 0.0 => Assumption::Zero,
        // A comparison says the variable is real even when the bound leaves
        // its sign open (`x > -5`).
        _ => Assumption::Real,
    };
    Some((variable.clone(), property))
}

fn flip_relation(op: &str) -> &str {
    match op {
        "lt" => "gt",
        "gt" => "lt",
        "le" => "ge",
        "ge" => "le",
        other => other,
    }
}

/// Evaluates a one-argument query such as `x > 0`, `x::integer` or `and(...)`.
pub fn evaluate_query(query: &Term, table: &[(String, Assumption)]) -> Truth {
    if let Term::Call(name, args) = query {
        if name == "and" {
            let mut answer = Truth::True;
            for arg in args {
                match evaluate_query(arg, table) {
                    Truth::False => return Truth::False,
                    Truth::Unknown => answer = Truth::Unknown,
                    Truth::True => {}
                }
            }
            return answer;
        }
        if name == "or" {
            let mut answer = Truth::False;
            for arg in args {
                match evaluate_query(arg, table) {
                    Truth::True => return Truth::True,
                    Truth::Unknown => answer = Truth::Unknown,
                    Truth::False => {}
                }
            }
            return answer;
        }
        if matches!(name.as_str(), "lt" | "le" | "gt" | "ge" | "ne" | "eq") && args.len() == 2 {
            return relation_truth(name, &args[0], &args[1], table);
        }
        if name == "::"
            && args.len() == 2
            && let Some(property) = Assumption::parse(&args[1])
        {
            return property_truth(&args[0], property, table);
        }
    }
    Truth::Unknown
}

/// Evaluates `is(expression, property)`, where `property` is a type name such
/// as `positive`, `integer` or `even`.
pub fn is_property(expression: &Term, property: &Term, table: &[(String, Assumption)]) -> Truth {
    let Some(wanted) = Assumption::parse(property) else {
        return Truth::Unknown;
    };
    property_truth(expression, wanted, table)
}

/// `coulditbe`: false only when `is` proves the predicate false.
pub fn coulditbe(expression: &Term, property: &Term, table: &[(String, Assumption)]) -> Truth {
    match is_property(expression, property, table) {
        Truth::False => Truth::False,
        Truth::True | Truth::Unknown => Truth::True,
    }
}

/// `coulditbe` for the one-argument query form.
pub fn coulditbe_query(query: &Term, table: &[(String, Assumption)]) -> Truth {
    match evaluate_query(query, table) {
        Truth::False => Truth::False,
        Truth::True | Truth::Unknown => Truth::True,
    }
}

fn relation_truth(op: &str, left: &Term, right: &Term, table: &[(String, Assumption)]) -> Truth {
    if let (Some(left), Some(right)) = (numeric_value(left), numeric_value(right)) {
        return numeric_compare(op, left, right);
    }
    // With no numeric sides, only a comparison against zero can be settled
    // from a sign property.
    if is_zero(right) {
        return sign_truth(left, op, table);
    }
    if is_zero(left) {
        return sign_truth(right, flip_relation(op), table);
    }
    Truth::Unknown
}

fn numeric_compare(op: &str, left: Value, right: Value) -> Truth {
    if left.is_complex() || right.is_complex() {
        return match op {
            "eq" => bool_truth(left == right),
            "ne" => bool_truth(left != right),
            _ => Truth::Unknown,
        };
    }
    let (left, right) = (left.to_f64(), right.to_f64());
    let answer = match op {
        "lt" => left < right,
        "le" => left <= right,
        "gt" => left > right,
        "ge" => left >= right,
        "ne" => left != right,
        "eq" => left == right,
        _ => return Truth::Unknown,
    };
    bool_truth(answer)
}

fn sign_truth(subject: &Term, op: &str, table: &[(String, Assumption)]) -> Truth {
    let property = match op {
        "gt" => Assumption::Positive,
        "ge" => Assumption::Nonnegative,
        "lt" => Assumption::Negative,
        "le" => Assumption::Nonpositive,
        "ne" => Assumption::Nonzero,
        "eq" => Assumption::Zero,
        _ => return Truth::Unknown,
    };
    property_truth(subject, property, table)
}

fn property_truth(term: &Term, wanted: Assumption, table: &[(String, Assumption)]) -> Truth {
    if let Some(value) = numeric_value(term) {
        return numeric_truth(value, wanted);
    }
    match term {
        Term::Var(name) => assumption_truth(lookup(table, name), wanted),
        Term::Op(op, args) => operation_truth(*op, args, wanted, table),
        Term::Call(name, args) if name == "abs" && args.len() == 1 => match wanted {
            Assumption::Nonnegative | Assumption::Real => {
                property_truth(&args[0], Assumption::Real, table)
            }
            Assumption::Negative => Truth::False,
            _ => Truth::Unknown,
        },
        _ => Truth::Unknown,
    }
}

fn operation_truth(
    op: crate::dag::symbol::OpKind,
    args: &[Term],
    wanted: Assumption,
    table: &[(String, Assumption)],
) -> Truth {
    use crate::dag::symbol::OpKind;
    match op {
        OpKind::Neg if args.len() == 1 => {
            let flipped = match wanted {
                Assumption::Positive => Some(Assumption::Negative),
                Assumption::Negative => Some(Assumption::Positive),
                Assumption::Nonnegative => Some(Assumption::Nonpositive),
                Assumption::Nonpositive => Some(Assumption::Nonnegative),
                other => Some(other),
            };
            flipped.map_or(Truth::Unknown, |property| {
                property_truth(&args[0], property, table)
            })
        }
        OpKind::Add | OpKind::Sub => additive_truth(args, wanted, table),
        OpKind::Mul => product_truth(args, wanted, table),
        OpKind::Pow if args.len() == 2 => power_truth(&args[0], &args[1], wanted, table),
        _ => Truth::Unknown,
    }
}

fn additive_truth(args: &[Term], wanted: Assumption, table: &[(String, Assumption)]) -> Truth {
    if matches!(wanted, Assumption::Real | Assumption::Integer) {
        return all(args, |term| property_truth(term, wanted, table));
    }
    match wanted {
        Assumption::Positive => {
            if all(args, |term| property_truth(term, Assumption::Positive, table)) == Truth::True
            {
                return Truth::True;
            }
            if all(args, |term| {
                property_truth(term, Assumption::Nonpositive, table)
            }) == Truth::True
            {
                return Truth::False;
            }
            Truth::Unknown
        }
        Assumption::Negative => {
            if all(args, |term| property_truth(term, Assumption::Negative, table)) == Truth::True
            {
                return Truth::True;
            }
            if all(args, |term| {
                property_truth(term, Assumption::Nonnegative, table)
            }) == Truth::True
            {
                return Truth::False;
            }
            Truth::Unknown
        }
        Assumption::Zero => all(args, |term| property_truth(term, Assumption::Zero, table)),
        _ => Truth::Unknown,
    }
}

fn product_truth(args: &[Term], wanted: Assumption, table: &[(String, Assumption)]) -> Truth {
    match wanted {
        Assumption::Integer | Assumption::Real => {
            all(args, |term| property_truth(term, wanted, table))
        }
        Assumption::Zero => {
            if args
                .iter()
                .any(|term| property_truth(term, Assumption::Zero, table) == Truth::True)
            {
                return Truth::True;
            }
            if all(args, |term| {
                property_truth(term, Assumption::Nonzero, table)
            }) == Truth::True
            {
                return Truth::False;
            }
            Truth::Unknown
        }
        Assumption::Nonzero => all(args, |term| {
            property_truth(term, Assumption::Nonzero, table)
        }),
        Assumption::Positive | Assumption::Negative | Assumption::Nonnegative
        | Assumption::Nonpositive => {
            let mut negative = false;
            let mut zero = false;
            for arg in args {
                if property_truth(arg, Assumption::Negative, table) == Truth::True {
                    negative = !negative;
                } else if property_truth(arg, Assumption::Zero, table) == Truth::True {
                    zero = true;
                } else if property_truth(arg, Assumption::Positive, table) != Truth::True {
                    return Truth::Unknown;
                }
            }
            if zero {
                return match wanted {
                    Assumption::Nonnegative | Assumption::Nonpositive => Truth::True,
                    _ => Truth::False,
                };
            }
            match (negative, wanted) {
                (false, Assumption::Positive | Assumption::Nonnegative) => Truth::True,
                (true, Assumption::Negative | Assumption::Nonpositive) => Truth::True,
                _ => Truth::False,
            }
        }
        _ => Truth::Unknown,
    }
}

fn power_truth(
    base: &Term,
    exponent: &Term,
    wanted: Assumption,
    table: &[(String, Assumption)],
) -> Truth {
    let Some(exponent) = exact_integer_value(exponent) else {
        return Truth::Unknown;
    };
    if exponent == 0 {
        return match wanted {
            Assumption::Positive
            | Assumption::Nonnegative
            | Assumption::Zero
            | Assumption::Integer
            | Assumption::Rational
            | Assumption::Real => Truth::True,
            _ => Truth::Unknown,
        };
    }
    if exponent % 2 == 0 {
        let real = property_truth(base, Assumption::Real, table) == Truth::True;
        let zero = property_truth(base, Assumption::Zero, table);
        let nonzero = property_truth(base, Assumption::Nonzero, table);
        return match wanted {
            Assumption::Nonnegative if real => Truth::True,
            Assumption::Negative if real => Truth::False,
            Assumption::Positive if real => match nonzero {
                Truth::True => Truth::True,
                Truth::False => Truth::False,
                Truth::Unknown => Truth::Unknown,
            },
            Assumption::Nonpositive if real => match zero {
                Truth::True => Truth::True,
                Truth::False => Truth::False,
                Truth::Unknown => Truth::Unknown,
            },
            Assumption::Zero => zero,
            Assumption::Nonzero => nonzero,
            Assumption::Real if real => Truth::True,
            Assumption::Integer | Assumption::Rational if exponent > 0 => {
                property_truth(base, wanted, table)
            }
            _ => Truth::Unknown,
        };
    }
    // An odd exponent keeps the base's sign.
    match wanted {
        Assumption::Integer | Assumption::Rational if exponent < 0 => Truth::Unknown,
        Assumption::Real if exponent < 0 => {
            if property_truth(base, Assumption::Real, table) == Truth::True
                && property_truth(base, Assumption::Nonzero, table) == Truth::True
            {
                Truth::True
            } else {
                Truth::Unknown
            }
        }
        _ => property_truth(base, wanted, table),
    }
}

fn lookup<'a>(table: &'a [(String, Assumption)], name: &str) -> Option<Assumption> {
    table
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, assumption)| *assumption)
}

fn all(args: &[Term], predicate: impl Fn(&Term) -> Truth) -> Truth {
    for arg in args {
        match predicate(arg) {
            Truth::False => return Truth::False,
            Truth::Unknown => return Truth::Unknown,
            Truth::True => {}
        }
    }
    Truth::True
}

fn is_zero(term: &Term) -> bool {
    numeric_value(term).is_some_and(Value::is_zero)
}

fn numeric_value(term: &Term) -> Option<Value> {
    collapse(term).ok().flatten()
}

fn exact_integer_value(term: &Term) -> Option<i128> {
    match numeric_value(term)? {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        Value::Radical(value) if value.is_rational() => {
            let rational = value.rational_part();
            (rational.den == 1).then_some(rational.num)
        }
        _ => None,
    }
}

fn numeric_truth(value: Value, wanted: Assumption) -> Truth {
    let integer = exact_integer_value_of(value);
    match wanted {
        Assumption::Real => bool_truth(!value.is_complex()),
        Assumption::Complex => Truth::True,
        Assumption::Integer => bool_truth(integer.is_some()),
        Assumption::Rational => bool_truth(match value {
            Value::Exact(_) => true,
            Value::Radical(radical) => radical.is_rational(),
            _ => false,
        }),
        Assumption::Positive => bool_truth(!value.is_complex() && value.to_f64() > 0.0),
        Assumption::Negative => bool_truth(!value.is_complex() && value.to_f64() < 0.0),
        Assumption::Nonnegative => bool_truth(!value.is_complex() && value.to_f64() >= 0.0),
        Assumption::Nonpositive => bool_truth(!value.is_complex() && value.to_f64() <= 0.0),
        Assumption::Nonzero => bool_truth(!value.is_zero()),
        Assumption::Zero => bool_truth(value.is_zero()),
        Assumption::Even => bool_truth(integer.is_some_and(|n| n % 2 == 0)),
        Assumption::Odd => bool_truth(integer.is_some_and(|n| n % 2 != 0)),
        Assumption::Prime => {
            bool_truth(integer.is_some_and(|n| n > 1 && crate::symbolic::builtins::is_prime(n)))
        }
        Assumption::PosInt => bool_truth(integer.is_some_and(|n| n > 0)),
        Assumption::NegInt => bool_truth(integer.is_some_and(|n| n < 0)),
        Assumption::NonNegInt => bool_truth(integer.is_some_and(|n| n >= 0)),
        Assumption::NonPosInt => bool_truth(integer.is_some_and(|n| n <= 0)),
    }
}

fn exact_integer_value_of(value: Value) -> Option<i128> {
    match value {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        Value::Radical(value) if value.is_rational() => {
            let rational = value.rational_part();
            (rational.den == 1).then_some(rational.num)
        }
        _ => None,
    }
}

const fn bool_truth(value: bool) -> Truth {
    if value { Truth::True } else { Truth::False }
}

/// Whether a property recorded by `assume` proves or refutes `wanted`.
fn assumption_truth(have: Option<Assumption>, wanted: Assumption) -> Truth {
    let Some(have) = have else {
        return Truth::Unknown;
    };
    if have == wanted {
        return Truth::True;
    }
    use Assumption::{
        Complex, Even, Integer, NegInt, Negative, NonNegInt, NonPosInt, Nonnegative, Nonpositive,
        Nonzero, Odd, PosInt, Positive, Prime, Rational, Real, Zero,
    };
    let implied = match wanted {
        Real => have.is_real(),
        Positive => matches!(have, Positive | PosInt | Prime),
        Negative => matches!(have, Negative | NegInt),
        Nonnegative => have.is_nonnegative(),
        Nonpositive => have.is_nonpositive(),
        Nonzero => have.is_nonzero(),
        Zero => have == Zero,
        Integer => have.is_integer(),
        Rational => matches!(
            have,
            Rational | Integer | Even | Odd | Prime | Zero | PosInt | NegInt | NonNegInt | NonPosInt
        ),
        Complex => true,
        Even => matches!(have, Even | Zero),
        Odd => have == Odd,
        Prime => have == Prime,
        PosInt => matches!(have, PosInt | Prime),
        NegInt => have == NegInt,
        NonNegInt => matches!(have, NonNegInt | PosInt | Prime | Zero),
        NonPosInt => matches!(have, NonPosInt | NegInt | Zero),
    };
    if implied {
        return Truth::True;
    }
    let refuted = match wanted {
        Positive => matches!(have, Negative | Nonpositive | Zero | NegInt | NonPosInt),
        Negative => matches!(have, Positive | Nonnegative | Zero | PosInt | NonNegInt | Prime),
        Nonnegative => matches!(have, Negative | Nonpositive | NegInt | NonPosInt),
        Nonpositive => matches!(have, Positive | Nonnegative | PosInt | NonNegInt | Prime),
        Nonzero => have == Zero,
        Zero => have.is_nonzero(),
        Even => have == Odd,
        Odd => have == Even,
        Real | Integer | Rational | Complex | Prime | PosInt | NegInt | NonNegInt | NonPosInt => {
            false
        }
    };
    if refuted {
        Truth::False
    } else {
        Truth::Unknown
    }
}
