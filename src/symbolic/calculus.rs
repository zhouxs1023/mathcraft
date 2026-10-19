//! Maple's calculus commands: `eval`, `limit`, `solve`, `simplify`.
//!
//! They read a [`Term`] tree and answer with another one, because their answer
//! can still hold free symbols — `eval(a*x, x=2)` is `2*a` and `solve(a*x-b,
//! x)` is `b/a`. Only the parts of the answer with no free symbol left are
//! evaluated, which is exactly how the rest of the pipeline behaves.
//!
//! They are lowered while the tree is still structured (see [`crate::symbolic::pipeline`])
//! rather than through [`crate::symbolic::builtins::call_builtin`], because by
//! then the arguments would already have been evaluated into numbers and the
//! equations (`x=2`) and free symbols they need would be gone.

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Lowers `eval`, `limit`, `solve` and `simplify` while the structure is still
/// there to read, returning `None` for every other name so the caller falls
/// back to ordinary function lowering.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "eval" => eval(children),
        "simplify" => simplify(children),
        "limit" => limit(children),
        "solve" => solve(children),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Evaluates a term when it has no free symbol left, and leaves it alone when
/// one remains.
fn keep(term: Term) -> Term {
    match collapse(&term) {
        Ok(Some(value)) => Term::Num(value),
        _ => term,
    }
}

fn value_of(term: &Term) -> Option<Value> {
    collapse(term).ok().flatten()
}

/// Reads `name=value`, the equation form every command's bindings use.
fn as_equation(term: &Term) -> Option<(&str, &Term)> {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
        && let Term::Var(bound) = &args[0]
    {
        return Some((bound, &args[1]));
    }
    None
}

/// Replaces every occurrence of `name` in `term` with `value`.
fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Op(op, args) => Term::Op(*op, substitute_all(args, name, value)),
        Term::Call(func, args) => Term::Call(func.clone(), substitute_all(args, name, value)),
        _ => term.clone(),
    }
}

fn substitute_all(terms: &[Term], name: &str, value: &Term) -> Vec<Term> {
    terms
        .iter()
        .map(|term| substitute(term, name, value))
        .collect()
}

const fn undefined() -> Term {
    Term::Num(Value::Float(f64::NAN))
}

fn infinity(positive: bool) -> Term {
    let from = Term::Const("infinity");
    if positive {
        from
    } else {
        Term::Op(OpKind::Neg, vec![from])
    }
}

// ---------------------------------------------------------------------------
// eval
// ---------------------------------------------------------------------------

/// `eval(f, x=v)` — the maple replacement form: substitute, then evaluate what
/// the substitution made constant. The other bindings in `f` were already
/// applied while lowering, so `a:=5` shows in the answer.
fn eval(children: &[Term]) -> Option<Term> {
    let (expr, bindings) = match children {
        [] => return None,
        // `eval(x)` has nothing to replace: what it reads is what it is.
        [expr] => (expr, &children[0..0]),
        _ => (&children[0], &children[1..]),
    };
    let mut result = expr.clone();
    for binding in bindings {
        let (name, value) = as_equation(binding)?;
        result = substitute(&result, name, value);
    }
    Some(keep(result))
}

// ---------------------------------------------------------------------------
// simplify
// ---------------------------------------------------------------------------

/// `simplify(f)` — folds whatever became constant and hands the structure
/// back; the printer already collects like terms and extracts common factors
/// for the rest (the identities Maple's `simplify` knows, like `sin^2+cos^2`,
/// are not part of this).
fn simplify(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(keep(children[0].clone()))
}

// ---------------------------------------------------------------------------
// limit
// ---------------------------------------------------------------------------

/// Probe distances, ordered from the far side of the point inwards.
const EPSILONS: [f64; 9] = [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9];
/// Probe magnitudes, walking out along the axis for a limit at infinity.
const MAGNITUDES: [f64; 9] = [1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9];

/// What a single side of the approach did.
enum Side {
    /// The samples settle on a value.
    Finite(f64),
    /// The samples run away with this sign.
    Infinite(bool),
    /// Nothing usable: the function oscillates or is undefined here.
    Missing,
}

/// `limit(f, x=a)` — a continuous point is answered by substitution, and a
/// 0/0 form or a pole is answered by probing both sides of `a`.
fn limit(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let f = &children[0];
    let (name, point) = as_equation(&children[1])?;
    Some(limit_of(f, name, point))
}

fn limit_of(f: &Term, var: &str, point: &Term) -> Term {
    // A function continuous at the point is its own limit: this also keeps
    // exact answers (`limit(x^2, x=3)` is `9`, not `9.0`).
    if let Some(value) = value_of(&substitute(f, var, point))
        && value.to_f64().is_finite()
    {
        return Term::Num(value);
    }

    match point_value(point) {
        // A finite point: approach from both sides.
        Some(at) if at.is_finite() => {
            let left: Vec<f64> = EPSILONS
                .iter()
                .filter_map(|eps| eval_at(f, var, at - eps))
                .collect();
            let right: Vec<f64> = EPSILONS
                .iter()
                .filter_map(|eps| eval_at(f, var, at + eps))
                .collect();
            combine(&analyze(&left), &analyze(&right))
        }
        // A limit at ±∞: walk outwards along the axis instead.
        Some(at) => {
            let positive = at.is_sign_positive();
            let outward: Vec<f64> = MAGNITUDES
                .iter()
                .map(|magnitude| if positive { *magnitude } else { -*magnitude })
                .filter_map(|step| eval_at(f, var, step))
                .collect();
            match analyze(&outward) {
                Side::Finite(value) => snap(value),
                Side::Infinite(sign) => infinity(sign),
                Side::Missing => undefined(),
            }
        }
        None => undefined(),
    }
}

/// Evaluates `f` at one probe point, dropping it when the answer is not a
/// finite number (a pole or a gap in the domain).
fn eval_at(f: &Term, var: &str, at: f64) -> Option<f64> {
    if !at.is_finite() {
        return None;
    }
    let probe = Term::Num(Value::from_f64(at));
    let value = value_of(&substitute(f, var, &probe))?.to_f64();
    value.is_finite().then_some(value)
}

/// Decides what a ordered run of probe samples is doing.
fn analyze(samples: &[f64]) -> Side {
    let Some(&prev) = samples.get(samples.len().saturating_sub(2)) else {
        return Side::Missing;
    };
    let Some(&last) = samples.last() else {
        return Side::Missing;
    };
    // Settled when the last step is small next to the value itself.
    if (last - prev).abs() <= 1e-4 * (1.0 + last.abs()) {
        return Side::Finite(last);
    }
    // Still moving: it is running away if it grew by orders of magnitude.
    let first = samples.first().copied().unwrap_or(last);
    if last.abs() > 1e6 && last.abs() > first.abs() * 8.0 && last.abs() >= prev.abs() {
        return Side::Infinite(last.is_sign_positive());
    }
    Side::Missing
}

/// Merges the two sides into the limit both of them have to agree on.
fn combine(left: &Side, right: &Side) -> Term {
    match (left, right) {
        (Side::Finite(a), Side::Finite(b)) => {
            let tol = 1e-5 * (1.0 + a.abs().max(b.abs()));
            if (a - b).abs() <= tol {
                snap((a + b) / 2.0)
            } else {
                // The two sides disagree: a jump, or a pole.
                undefined()
            }
        }
        // One side has no samples at all: a one-sided limit.
        (Side::Finite(a), Side::Missing) | (Side::Missing, Side::Finite(a)) => snap(*a),
        (Side::Infinite(a), Side::Infinite(b)) if a == b => infinity(*a),
        // A pole: the function blows up, but both sides agree on the sign.
        (Side::Infinite(a), Side::Finite(_)) | (Side::Finite(_), Side::Infinite(a)) => infinity(*a),
        // Opposite signs, or nothing to read at all.
        _ => undefined(),
    }
}

/// Rounds a probe answer onto the nearest exact integer or named constant, so
/// `limit(sin(x)/x, x=0)` reports `1` rather than `1.0000000000000002`.
fn snap(value: f64) -> Term {
    if !value.is_finite() {
        return undefined();
    }
    let rounded = value.round();
    if rounded.abs() <= 1e15 && (value - rounded).abs() <= 1e-7 * (1.0 + value.abs()) {
        return Term::Num(Value::from_int(rounded as i128));
    }
    if let Some(constant) = named_constant(value) {
        return constant;
    }
    Term::Num(Value::from_f64(value))
}

/// The handful of constants a limit commonly lands on.
fn named_constant(value: f64) -> Option<Term> {
    use std::f64::consts::{E, FRAC_PI_2, FRAC_PI_4, PI};
    let pi = || Term::Const("pi");
    let over = |denominator: i128| {
        Term::Op(
            OpKind::Div,
            vec![pi(), Term::Num(Value::from_int(denominator))],
        )
    };
    let candidates: [(f64, Term); 5] = [
        (PI, pi()),
        (FRAC_PI_2, over(2)),
        (FRAC_PI_4, over(4)),
        (E, Term::Const("e")),
        (
            2.0 * PI,
            Term::Op(OpKind::Mul, vec![Term::Num(Value::from_int(2)), pi()]),
        ),
    ];
    candidates
        .into_iter()
        .find(|(target, _)| (value - target).abs() <= 1e-7 * (1.0 + target.abs()))
        .map(|(_, term)| term)
}

fn point_value(point: &Term) -> Option<f64> {
    value_of(point).map(Value::to_f64)
}

// ---------------------------------------------------------------------------
// solve
// ---------------------------------------------------------------------------

/// `solve(f, x)` — the value of `x` that makes `f` zero, for a `f` of degree
/// two or less. Two roots come back as a `{a, b}` set, matching Maple's answer
/// for a quadratic.
fn solve(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let var = match &children[1] {
        Term::Var(name) => name.clone(),
        _ => return None,
    };
    solve_for(&as_function(&children[0]), &var)
}

/// `f = g` reads as "solve where `f` equals `g`", so the root lives in `f-g`.
fn as_function(term: &Term) -> Term {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
    {
        return Term::Op(OpKind::Sub, vec![args[0].clone(), args[1].clone()]);
    }
    term.clone()
}

/// Reads `f` as a polynomial in `var` of degree two or less by sampling it,
/// which needs no polynomial machinery and keeps every coefficient exact.
fn solve_for(f: &Term, var: &str) -> Option<Term> {
    let sample = |at: i128| -> Option<Value> {
        let point = Term::Num(Value::from_int(at));
        value_of(&substitute(f, var, &point))
    };

    let c = sample(0)?;
    let at_one = sample(1)?;
    let at_minus_one = sample(-1)?;
    let at_two = sample(2)?;

    // f(x) = a*x^2 + b*x + c, read off from three points.
    let two = Value::from_int(2);
    let a = at_one.add(at_minus_one).div(two).sub(c);
    let b = at_one.sub(at_minus_one).div(two);
    let predicted_two = a
        .mul(Value::from_int(4))
        .add(b.mul(Value::from_int(2)))
        .add(c);
    // Anything past degree two (or not a polynomial at all) does not fit.
    if !fits(&predicted_two, &at_two) {
        return None;
    }

    if a.is_zero() {
        return linear(&b, &c);
    }

    // x = (-b ± sqrt(b^2 - 4ac)) / 2a
    let discriminant = b.mul(b).sub(a.mul(Value::from_int(4)).mul(c));
    let root = discriminant.sqrt();
    let denominator = a.mul(Value::from_int(2));
    let first = b.neg().add(root).div(denominator);
    let second = b.neg().sub(root).div(denominator);
    Some(set_or_single(first, second, discriminant))
}

/// `b*x + c = 0`, or the degenerate answers when the equation has collapsed.
fn linear(b: &Value, c: &Value) -> Option<Term> {
    if b.is_zero() {
        // `0 = 0` holds everywhere, `0 = c` never does: neither is a value for
        // `x`, so the command is reported as unsupported rather than invented.
        return None;
    }
    Some(Term::Num(c.neg().div(*b)))
}

/// A double root is one answer; anything else is a pair, and a pair comes back
/// as a `{a, b}` set the way Maple reports two solutions.
fn set_or_single(first: Value, second: Value, discriminant: Value) -> Term {
    if discriminant.is_zero() || close_enough(&first, &second) {
        return Term::Num(first);
    }
    Term::Call("set".to_owned(), vec![Term::Num(first), Term::Num(second)])
}

fn close_enough(a: &Value, b: &Value) -> bool {
    let (x, y) = (a.to_f64(), b.to_f64());
    (x - y).abs() <= 1e-12 * (1.0 + x.abs().max(y.abs()))
}

/// Checks the sampled value against the degree-two model: exact when the
/// arithmetic stayed rational, approximate once a float is involved.
fn fits(predicted: &Value, actual: &Value) -> bool {
    if predicted.is_zero() {
        return actual.is_zero();
    }
    let (x, y) = (predicted.to_f64(), actual.to_f64());
    x.is_finite() && y.is_finite() && (x - y).abs() <= 1e-9 * (1.0 + x.abs().max(y.abs()))
}
