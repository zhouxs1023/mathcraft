//! Arbitrary-precision evaluation behind `evalf`.
//!
//! [`render`] re-evaluates a whole term tree in decimal arithmetic, so
//! `evalf(pi, 30)` and `evalf(sqrt(2), 20)` keep as many significant digits as
//! the caller asked for instead of collapsing to an `f64` first.
//!
//! Arithmetic and the elementary functions are built on [`bigdecimal`]:
//! `+`, `-`, `*`, `/`, `exp`, integer powers and `sqrt`/`cbrt` come from the
//! crate; `ln`, the trigonometric functions and their inverses are local series
//! ([`atan`] carries the argument reduction that `pi` itself relies on).
//!
//! Everything is computed with [`GUARD`] extra digits and rounded once, at the
//! end, to the requested precision — the same trick Maple uses so that the last
//! printed digit is correct.
//!
//! When a term cannot be evaluated to arbitrary precision — a free symbol, a
//! complex value, or a function with no local series such as `erf` — [`render`]
//! returns `None` and the caller falls back to the `f64` path.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::float_cmp,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::too_many_lines,
    clippy::module_name_repetitions,
    clippy::missing_panics_doc,
    clippy::return_self_not_must_use
)]

use std::num::NonZeroU64;

use bigdecimal::num_bigint::{BigInt, Sign, ToBigInt};
use bigdecimal::num_traits::{One, Signed, ToPrimitive, Zero};
use bigdecimal::{BigDecimal, Context, RoundingMode};

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

/// Extra digits carried through every intermediate result so the final
/// rounding to the requested precision is correct.
const GUARD: u64 = 18;

/// Cap on the number of iterations of any series loop, a safety net against a
/// pathological input asking for a runaway amount of work.
const MAX_TERMS: u64 = 5_000_000;

/// Why high-precision evaluation could not produce a number.
///
/// Both variants fall back: [`render`] hands the term to the exact/`f64` path,
/// which already knows how to answer.
enum HpError {
    /// The term still holds a free symbol: keep it symbolic.
    Free,
    /// No arbitrary-precision path exists — a value outside the reals
    /// (`sqrt(-2)`), a function with no local series such as `erf`, or an
    /// argument no series converges on.
    Unsupported,
}

/// Evaluates `term` at arbitrary precision when it calls `evalf`, returning
/// the printed result.
///
/// `None` means the caller should fall back: either the term has no `evalf`
/// call, or it holds something this path cannot reach — a free symbol, a value
/// outside the reals (`sqrt(-2)`), a function with no local series such as
/// `erf`, or an argument no series converges on. Those all have an exact or
/// `f64` answer waiting in the normal path, so they are handed straight back.
pub fn render(term: &Term, default_digits: usize) -> Option<String> {
    let digits = requested_digits(term, default_digits)?;
    evaluate(term, digits)
        .ok()
        .map(|value| format_decimal(&value, digits))
}

/// The significant digits `term` asks `evalf` for, or `default` when it never
/// mentions `evalf`.
///
/// The caller's `f64` fallback uses this so an inexact value that arbitrary
/// precision cannot reach — a complex result, for instance — is still printed
/// to the digits `evalf` requested rather than the session default.
#[must_use]
pub fn digits_for(term: &Term, default: usize) -> usize {
    requested_digits(term, default).unwrap_or(default)
}

/// The number of significant digits to compute, or `None` when `term` never
/// mentions `evalf`.
///
/// The largest explicit digit count wins; a bare `evalf(x)` uses the session
/// default (Maple's `Digits`).
fn requested_digits(term: &Term, default_digits: usize) -> Option<usize> {
    let mut found = false;
    let mut best: Option<usize> = None;
    collect(term, &mut found, &mut best);
    found.then(|| best.unwrap_or(default_digits).max(1))
}

/// Walks the tree recording whether `evalf` appears and the largest explicit
/// precision it was given.
fn collect(term: &Term, found: &mut bool, best: &mut Option<usize>) {
    match term {
        Term::Call(name, args) => {
            if name == "evalf" {
                *found = true;
                if let Some(Term::Num(Value::Exact(r))) = args.get(1)
                    && r.den == 1
                    && r.num >= 1
                    && let Ok(n) = usize::try_from(r.num)
                {
                    *best = Some(best.map_or(n, |b| b.max(n)));
                }
            }
            for arg in args {
                collect(arg, found, best);
            }
        }
        Term::Op(_, args) => {
            for arg in args {
                collect(arg, found, best);
            }
        }
        Term::Num(_) | Term::Const(_) | Term::Var(_) => {}
    }
}

/// Evaluates `term` to a decimal carrying `digits` correct significant digits.
fn evaluate(term: &Term, digits: usize) -> Result<BigDecimal, HpError> {
    let precision = u64::try_from(digits)
        .unwrap_or(u64::MAX)
        .saturating_add(GUARD);
    let calc = Calc::new(precision);
    eval(term, &calc)
}

/// Decimal arithmetic with a fixed working precision.
struct Calc {
    precision: u64,
    context: Context,
}

impl Calc {
    fn new(precision: u64) -> Self {
        let context = Context::default()
            .with_prec(precision)
            .map_or_else(Context::default, |c| {
                c.with_rounding_mode(RoundingMode::HalfEven)
            });
        Self { precision, context }
    }

    fn add(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal {
        self.context.add_refs(a, b)
    }

    fn sub(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal {
        let negated = -b.clone();
        self.context.add_refs(a, &negated)
    }

    fn mul(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal {
        self.context.multiply(a, b)
    }

    fn div(&self, a: &BigDecimal, b: &BigDecimal) -> BigDecimal {
        let inverse = self.context.invert(b);
        self.context.multiply(a, &inverse)
    }

    fn sqrt(&self, a: &BigDecimal) -> Option<BigDecimal> {
        a.sqrt_with_context(&self.context)
    }

    fn exp(&self, a: &BigDecimal) -> BigDecimal {
        a.exp_with_context(&self.context)
    }

    /// A tolerance well below the last kept digit, used to stop series.
    fn epsilon(&self) -> BigDecimal {
        BigDecimal::new(
            BigInt::from(1),
            i64::try_from(self.precision).unwrap_or(i64::MAX) + 3,
        )
    }
}

/// The integer `n` as a decimal.
fn int(n: i64) -> BigDecimal {
    BigDecimal::from(n)
}

/// Dispatches one lowered term.
fn eval(term: &Term, calc: &Calc) -> Result<BigDecimal, HpError> {
    match term {
        Term::Num(value) => number(*value, calc),
        Term::Const(name) => constant(name, calc),
        Term::Var(_) => Err(HpError::Free),
        Term::Op(op, args) => {
            let a = args.first().map(|t| eval(t, calc)).transpose()?;
            let b = args.get(1).map(|t| eval(t, calc)).transpose()?;
            apply_op(*op, a, b, calc)
        }
        Term::Call(name, args) => {
            if name == "evalf" {
                let inner = args.first().ok_or(HpError::Unsupported)?;
                return eval(inner, calc);
            }
            let values: Result<Vec<BigDecimal>, HpError> =
                args.iter().map(|t| eval(t, calc)).collect();
            apply_call(name, &values?, calc)
        }
    }
}

/// A literal value as a decimal.
fn number(value: Value, calc: &Calc) -> Result<BigDecimal, HpError> {
    match value {
        Value::Exact(r) => Ok(calc.div(&BigDecimal::from(r.num), &BigDecimal::from(r.den))),
        Value::Radical(a) => {
            let rational = a.rational_part();
            let base = calc.div(
                &BigDecimal::from(rational.num),
                &BigDecimal::from(rational.den),
            );
            let coeff = a.surd_coefficient();
            let radicand = a.radicand();
            if coeff.num == 0 || radicand <= 1 {
                return Ok(base);
            }
            let root = calc
                .sqrt(&BigDecimal::from(radicand))
                .ok_or(HpError::Unsupported)?;
            let scale = BigDecimal::from(coeff.num);
            let root = calc.mul(&scale, &root);
            let root = calc.div(&root, &BigDecimal::from(coeff.den));
            Ok(calc.add(&base, &root))
        }
        Value::Float(f) => float(f),
        Value::Complex(_, _) | Value::FloatComplex(_, _) => Err(HpError::Unsupported),
    }
}

/// A double as a decimal, or [`HpError::Unsupported`] for `nan`/`infinity`.
fn float(f: f64) -> Result<BigDecimal, HpError> {
    if f.is_nan() || f.is_infinite() {
        return Err(HpError::Unsupported);
    }
    BigDecimal::try_from(f).map_err(|_| HpError::Unsupported)
}

/// Applies a `+ - * / ^ mod` operator.
fn apply_op(
    op: OpKind,
    a: Option<BigDecimal>,
    b: Option<BigDecimal>,
    calc: &Calc,
) -> Result<BigDecimal, HpError> {
    let a = a.ok_or(HpError::Unsupported)?;
    match op {
        OpKind::Neg => Ok(-a),
        OpKind::Add => Ok(calc.add(&a, &b.ok_or(HpError::Unsupported)?)),
        OpKind::Sub => Ok(calc.sub(&a, &b.ok_or(HpError::Unsupported)?)),
        OpKind::Mul => Ok(calc.mul(&a, &b.ok_or(HpError::Unsupported)?)),
        OpKind::Div => {
            let b = b.ok_or(HpError::Unsupported)?;
            if b.is_zero() {
                return Err(HpError::Unsupported);
            }
            Ok(calc.div(&a, &b))
        }
        OpKind::Pow => {
            let b = b.ok_or(HpError::Unsupported)?;
            power(&a, &b, calc)
        }
        OpKind::Mod => {
            let b = b.ok_or(HpError::Unsupported)?;
            floored_mod(&a, &b, calc)
        }
    }
}

/// A named constant at the working precision.
fn constant(name: &str, calc: &Calc) -> Result<BigDecimal, HpError> {
    match name {
        "pi" => Ok(pi(calc)),
        "e" => Ok(calc.exp(&int(1))),
        "tau" => Ok(calc.mul(&pi(calc), &int(2))),
        "phi" => {
            let root = calc.sqrt(&int(5)).ok_or(HpError::Unsupported)?;
            Ok(calc.div(&calc.add(&int(1), &root), &int(2)))
        }
        // `I`, `catalan`, `euler`, `gamma`, `infinity` and `nan` have no
        // arbitrary-precision series, so they fall through to the `f64` path.
        _ => Err(HpError::Unsupported),
    }
}

/// `π` by Machin's formula, `16·atan(1/5) − 4·atan(1/239)`.
fn pi(calc: &Calc) -> BigDecimal {
    let a = atan(&calc.div(&int(1), &int(5)), calc);
    let b = atan(&calc.div(&int(1), &int(239)), calc);
    calc.sub(&calc.mul(&int(16), &a), &calc.mul(&int(4), &b))
}

/// `ln(x)` for `x > 0`, reduced by powers of two so the `atanh` series only
/// ever sees an argument in `[1, 2)`.
fn ln(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    if x.is_zero() {
        return Err(HpError::Unsupported);
    }
    if x.is_negative() {
        return Err(HpError::Unsupported);
    }
    let one = int(1);
    let two = int(2);
    if x == &one {
        return Ok(BigDecimal::zero());
    }

    let mut exponent: i64 = 0;
    let mut mantissa = x.clone();
    while mantissa >= two {
        mantissa = calc.div(&mantissa, &two);
        exponent += 1;
    }
    while mantissa < one {
        mantissa = calc.mul(&mantissa, &two);
        exponent -= 1;
    }

    let ratio = calc.div(&calc.sub(&mantissa, &one), &calc.add(&mantissa, &one));
    let ln_mantissa = calc.mul(&int(2), &atanh_series(&ratio, calc));
    if exponent == 0 {
        Ok(ln_mantissa)
    } else {
        let ln_two = ln2(calc);
        Ok(calc.add(&ln_mantissa, &calc.mul(&int(exponent), &ln_two)))
    }
}

/// `ln(2) = 2·atanh(1/3)`.
fn ln2(calc: &Calc) -> BigDecimal {
    let ratio = calc.div(&int(1), &int(3));
    calc.mul(&int(2), &atanh_series(&ratio, calc))
}

/// `atanh(t) = t + t³/3 + t⁵/5 + …`, valid for `|t| < 1`.
fn atanh_series(t: &BigDecimal, calc: &Calc) -> BigDecimal {
    let square = calc.mul(t, t);
    let epsilon = calc.epsilon();
    let mut power = t.clone();
    let mut sum = t.clone();
    let mut k: u64 = 1;
    while k < MAX_TERMS {
        power = calc.mul(&power, &square);
        let add = calc.div(&power, &int((2 * k + 1) as i64));
        if add.abs() < epsilon {
            break;
        }
        sum = calc.add(&sum, &add);
        k += 1;
    }
    sum
}

/// `atan(x)`, reduced to a small argument by reciprocal and half-angle steps.
fn atan(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    if x.is_zero() {
        return BigDecimal::zero();
    }
    let negative = x.is_negative();
    let one = int(1);
    let mut reduced = x.abs();
    let reciprocal = reduced > one;
    if reciprocal {
        reduced = calc.div(&one, &reduced);
    }

    let half = BigDecimal::new(BigInt::from(5), 1);
    let mut halvings = 0u32;
    while reduced > half && halvings < 64 {
        let square = calc.mul(&reduced, &reduced);
        let root = calc
            .sqrt(&calc.add(&one, &square))
            .unwrap_or_else(BigDecimal::zero);
        reduced = calc.div(&reduced, &calc.add(&one, &root));
        halvings += 1;
    }

    let square = calc.mul(&reduced, &reduced);
    let epsilon = calc.epsilon();
    let mut power = reduced.clone();
    let mut sum = reduced;
    let mut k: u64 = 1;
    while k < MAX_TERMS {
        power = calc.mul(&power, &square);
        let add = calc.div(&power, &int((2 * k + 1) as i64));
        if add.abs() < epsilon {
            break;
        }
        if k % 2 == 1 {
            sum = calc.sub(&sum, &add);
        } else {
            sum = calc.add(&sum, &add);
        }
        k += 1;
    }

    let mut result = sum;
    for _ in 0..halvings {
        result = calc.mul(&result, &int(2));
    }
    if reciprocal {
        let half_pi = calc.div(&pi(calc), &int(2));
        result = calc.sub(&half_pi, &result);
    }
    if negative {
        result = -result;
    }
    result
}

/// `sin(x)` after reducing the angle modulo `2π`.
fn sin(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let angle = reduce_angle(x, calc);
    let square = calc.mul(&angle, &angle);
    let epsilon = calc.epsilon();
    let mut term = angle.clone();
    let mut sum = angle;
    let mut k: u64 = 1;
    while k < MAX_TERMS {
        term = calc.mul(&term, &square);
        term = calc.div(&term, &int(((2 * k) * (2 * k + 1)) as i64));
        if term.abs() < epsilon {
            break;
        }
        if k % 2 == 1 {
            sum = calc.sub(&sum, &term);
        } else {
            sum = calc.add(&sum, &term);
        }
        k += 1;
    }
    sum
}

/// `cos(x)` after reducing the angle modulo `2π`.
fn cos(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let angle = reduce_angle(x, calc);
    let square = calc.mul(&angle, &angle);
    let epsilon = calc.epsilon();
    let mut term = int(1);
    let mut sum = int(1);
    let mut k: u64 = 1;
    while k < MAX_TERMS {
        term = calc.mul(&term, &square);
        term = calc.div(&term, &int(((2 * k - 1) * (2 * k)) as i64));
        if term.abs() < epsilon {
            break;
        }
        if k % 2 == 1 {
            sum = calc.sub(&sum, &term);
        } else {
            sum = calc.add(&sum, &term);
        }
        k += 1;
    }
    sum
}

/// Brings `x` into `(-π, π]` so the Taylor series converges quickly.
fn reduce_angle(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let two_pi = calc.mul(&pi(calc), &int(2));
    let turns = calc.div(x, &two_pi).round(0);
    calc.sub(x, &calc.mul(&turns, &two_pi))
}

/// `x^y`, exact-integer powers through repeated squaring and the rest through
/// `exp(y·ln x)`.
fn power(base: &BigDecimal, exponent: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    if exponent.is_integer()
        && let Some(e) = exponent.to_i64()
    {
        if base.is_zero() {
            return if e > 0 {
                Ok(BigDecimal::zero())
            } else {
                Err(HpError::Unsupported)
            };
        }
        return Ok(int_power(base, e, calc));
    }
    if base.is_zero() {
        return if exponent.is_positive() {
            Ok(BigDecimal::zero())
        } else {
            Err(HpError::Unsupported)
        };
    }
    if base.is_negative() {
        return Err(HpError::Unsupported);
    }
    Ok(calc.exp(&calc.mul(exponent, &ln(base, calc)?)))
}

/// `base^e` for an `i64` exponent.
fn int_power(base: &BigDecimal, exponent: i64, calc: &Calc) -> BigDecimal {
    if exponent == 0 {
        return int(1);
    }
    let magnitude = exponent.unsigned_abs();
    let magnitude = i64::try_from(magnitude).unwrap_or(i64::MAX);
    let raised = base.powi_with_context(magnitude, &calc.context);
    if exponent < 0 {
        raised.inverse_with_context(&calc.context)
    } else {
        raised
    }
}

/// `a mod b` with the sign of `b` (Maple's floored remainder).
fn floored_mod(a: &BigDecimal, b: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    if b.is_zero() {
        return Err(HpError::Unsupported);
    }
    let quotient = floor(&calc.div(a, b));
    Ok(calc.sub(a, &calc.mul(&quotient, b)))
}

/// The integer part with the given rounding direction.
fn truncate(x: &BigDecimal) -> BigDecimal {
    x.to_bigint()
        .map_or_else(BigDecimal::zero, BigDecimal::from)
}

fn floor(x: &BigDecimal) -> BigDecimal {
    x.to_bigint().map_or_else(BigDecimal::zero, |value| {
        let value = if x.is_negative() && !x.is_integer() {
            value - BigInt::one()
        } else {
            value
        };
        BigDecimal::from(value)
    })
}

fn ceil(x: &BigDecimal) -> BigDecimal {
    x.to_bigint().map_or_else(BigDecimal::zero, |value| {
        let value = if x.is_positive() && !x.is_integer() {
            value + BigInt::one()
        } else {
            value
        };
        BigDecimal::from(value)
    })
}

/// The sign of `x` as `-1`, `0` or `1`.
fn sign(x: &BigDecimal) -> BigDecimal {
    match x.sign() {
        Sign::Minus => int(-1),
        Sign::NoSign => BigDecimal::zero(),
        Sign::Plus => int(1),
    }
}

/// Dispatches a function call, mirroring the names [`call_builtin`] knows.
///
/// [`call_builtin`]: crate::symbolic::builtins::call_builtin
fn apply_call(name: &str, values: &[BigDecimal], calc: &Calc) -> Result<BigDecimal, HpError> {
    match name {
        // Decimal literals arrive marked inexact; the value itself is what we
        // want, already carried at working precision.
        "__dec" => unary(values, |x| Ok(x.clone())),
        "sqrt" => unary(values, |x| calc.sqrt(x).ok_or(HpError::Unsupported)),
        "cbrt" => unary(values, |x| Ok(x.cbrt_with_context(&calc.context))),
        "exp" => unary(values, |x| Ok(calc.exp(x))),
        "expm1" => unary(values, |x| Ok(calc.sub(&calc.exp(x), &int(1)))),
        "ln" => unary(values, |x| ln(x, calc)),
        "log" => match values {
            [x] => ln(x, calc),
            [base, x] => Ok(calc.div(&ln(x, calc)?, &ln(base, calc)?)),
            _ => Err(HpError::Unsupported),
        },
        "log10" | "lg" => unary(
            values,
            |x| Ok(calc.div(&ln(x, calc)?, &ln(&int(10), calc)?)),
        ),
        "log2" => unary(values, |x| Ok(calc.div(&ln(x, calc)?, &ln2(calc)))),
        "sin" | "sine" => unary(values, |x| Ok(sin(x, calc))),
        "cos" | "cosine" => unary(values, |x| Ok(cos(x, calc))),
        "tan" | "tangent" => unary(values, |x| Ok(calc.div(&sin(x, calc), &cos(x, calc)))),
        "sec" | "secant" => unary(values, |x| Ok(calc.div(&int(1), &cos(x, calc)))),
        "csc" | "cosecant" => unary(values, |x| Ok(calc.div(&int(1), &sin(x, calc)))),
        "cot" | "cotangent" => unary(values, |x| Ok(calc.div(&cos(x, calc), &sin(x, calc)))),
        "asin" | "arcsin" => unary(values, |x| asin(x, calc)),
        "acos" | "arccos" => unary(values, |x| {
            Ok(calc.sub(&calc.div(&pi(calc), &int(2)), &asin(x, calc)?))
        }),
        "atan" | "arctan" => unary(values, |x| Ok(atan(x, calc))),
        "sinh" => unary(values, |x| Ok(sinh(x, calc))),
        "cosh" => unary(values, |x| Ok(cosh(x, calc))),
        "tanh" => unary(values, |x| Ok(calc.div(&sinh(x, calc), &cosh(x, calc)))),
        "asinh" | "arcsinh" => unary(values, |x| Ok(asinh(x, calc))),
        "acosh" | "arccosh" => unary(values, |x| acosh(x, calc)),
        "atanh" | "arctanh" => unary(values, |x| atanh(x, calc)),
        "pow" => binary(values, |a, b| power(a, b, calc)),
        "nroot" => binary(values, |x, n| nroot(x, n, calc)),
        "abs" => unary(values, |x| Ok(x.abs())),
        "sign" | "signum" | "sgn" => unary(values, |x| Ok(sign(x))),
        "floor" => unary(values, |x| Ok(floor(x))),
        "ceil" => unary(values, |x| Ok(ceil(x))),
        "round" => unary(values, |x| Ok(x.with_scale_round(0, RoundingMode::HalfUp))),
        "trunc" => unary(values, |x| Ok(truncate(x))),
        "frac" => unary(values, |x| Ok(calc.sub(x, &truncate(x)))),
        "hypot" => binary(values, |a, b| {
            let sum = calc.add(&calc.mul(a, a), &calc.mul(b, b));
            calc.sqrt(&sum).ok_or(HpError::Unsupported)
        }),
        "radians" => unary(values, |x| Ok(calc.div(&calc.mul(x, &pi(calc)), &int(180)))),
        "degrees" => unary(values, |x| Ok(calc.div(&calc.mul(x, &int(180)), &pi(calc)))),
        "min" => Ok(fold_compare(values, true)),
        "max" => Ok(fold_compare(values, false)),
        "fact" | "factorial" => factorial(values),
        "binomial" => binomial(values),
        "iquo" => binary(values, |a, b| integer_op(a, b, true)),
        "irem" => binary(values, |a, b| integer_op(a, b, false)),
        _ => Err(HpError::Unsupported),
    }
}

fn unary<F>(values: &[BigDecimal], f: F) -> Result<BigDecimal, HpError>
where
    F: FnOnce(&BigDecimal) -> Result<BigDecimal, HpError>,
{
    match values {
        [x] => f(x),
        _ => Err(HpError::Unsupported),
    }
}

fn binary<F>(values: &[BigDecimal], f: F) -> Result<BigDecimal, HpError>
where
    F: FnOnce(&BigDecimal, &BigDecimal) -> Result<BigDecimal, HpError>,
{
    match values {
        [x, y] => f(x, y),
        _ => Err(HpError::Unsupported),
    }
}

fn sinh(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let positive = calc.exp(x);
    let negative = calc.exp(&(-x.clone()));
    calc.div(&calc.sub(&positive, &negative), &int(2))
}

fn cosh(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let positive = calc.exp(x);
    let negative = calc.exp(&(-x.clone()));
    calc.div(&calc.add(&positive, &negative), &int(2))
}

fn asin(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let one = int(1);
    if x.abs() > one {
        return Err(HpError::Unsupported);
    }
    if x == &one {
        return Ok(calc.div(&pi(calc), &int(2)));
    }
    if x == &(-one.clone()) {
        return Ok(-calc.div(&pi(calc), &int(2)));
    }
    let square = calc.mul(x, x);
    let root = calc
        .sqrt(&calc.sub(&one, &square))
        .ok_or(HpError::Unsupported)?;
    Ok(atan(&calc.div(x, &root), calc))
}

fn asinh(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let square = calc.mul(x, x);
    let root = calc
        .sqrt(&calc.add(&square, &int(1)))
        .unwrap_or_else(BigDecimal::zero);
    ln(&calc.add(x, &root), calc).unwrap_or_else(|_| BigDecimal::zero())
}

fn acosh(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    if x < &int(1) {
        return Err(HpError::Unsupported);
    }
    let square = calc.mul(x, x);
    let root = calc
        .sqrt(&calc.sub(&square, &int(1)))
        .ok_or(HpError::Unsupported)?;
    ln(&calc.add(x, &root), calc)
}

fn atanh(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let one = int(1);
    if x.abs() >= one {
        return Err(HpError::Unsupported);
    }
    let ratio = calc.div(&calc.add(&one, x), &calc.sub(&one, x));
    Ok(calc.mul(&calc.div(&int(1), &int(2)), &ln(&ratio, calc)?))
}

/// The real `n`-th root of `x` for an integer `n`.
fn nroot(x: &BigDecimal, n: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let degree = n.to_i64().filter(|d| *d != 0).ok_or(HpError::Unsupported)?;
    if degree % 2 == 0 && x.is_negative() {
        return Err(HpError::Unsupported);
    }
    let negative = x.is_negative();
    let magnitude = x.abs();
    let root = calc.exp(&calc.div(&ln(&magnitude, calc)?, &int(degree)));
    Ok(if negative { -root } else { root })
}

/// Reduces a list to its smallest or largest element.
fn fold_compare(values: &[BigDecimal], smallest: bool) -> BigDecimal {
    let mut iter = values.iter();
    let Some(first) = iter.next() else {
        return BigDecimal::zero();
    };
    let mut best = first.clone();
    for value in iter {
        let take = if smallest {
            value < &best
        } else {
            value > &best
        };
        if take {
            best = value.clone();
        }
    }
    best
}

/// `n!` for a non-negative integer, or [`HpError::Unsupported`].
fn factorial(values: &[BigDecimal]) -> Result<BigDecimal, HpError> {
    let [x] = values else {
        return Err(HpError::Unsupported);
    };
    let n = x.to_bigint().ok_or(HpError::Unsupported)?;
    if n.sign() == Sign::Minus {
        return Err(HpError::Unsupported);
    }
    let mut result = BigInt::one();
    let mut i = BigInt::one();
    while i <= n {
        result *= &i;
        i += 1;
    }
    Ok(BigDecimal::from(result))
}

/// The binomial coefficient `C(n, k)` for non-negative integers.
fn binomial(values: &[BigDecimal]) -> Result<BigDecimal, HpError> {
    let [n, k] = values else {
        return Err(HpError::Unsupported);
    };
    let n = n.to_bigint().ok_or(HpError::Unsupported)?;
    let k = k.to_bigint().ok_or(HpError::Unsupported)?;
    if n.sign() == Sign::Minus || k.sign() == Sign::Minus {
        return Ok(BigDecimal::zero());
    }
    if k > n {
        return Ok(BigDecimal::zero());
    }
    let k = if k > (&n - &k) { &n - &k } else { k };
    let mut result = BigInt::one();
    let mut i = BigInt::zero();
    while i < k {
        result *= &n - &i;
        i += 1;
        result /= &i;
    }
    Ok(BigDecimal::from(result))
}

/// Truncated integer division (`iquo`) or remainder (`irem`).
fn integer_op(a: &BigDecimal, b: &BigDecimal, quotient: bool) -> Result<BigDecimal, HpError> {
    let a = a.to_bigint().ok_or(HpError::Unsupported)?;
    let b = b.to_bigint().ok_or(HpError::Unsupported)?;
    if b.is_zero() {
        return Err(HpError::Unsupported);
    }
    let value = if quotient { a / b } else { a % b };
    Ok(BigDecimal::from(value))
}

/// Prints a decimal with `digits` significant digits, trimming trailing zeros
/// and switching to scientific notation outside `1e-9 ..= 1e15`, matching
/// [`format_value`](crate::symbolic::render::format_value).
fn format_decimal(value: &BigDecimal, digits: usize) -> String {
    if value.is_zero() {
        return "0".to_owned();
    }
    let precision = NonZeroU64::new(u64::try_from(digits.max(1)).unwrap_or(1));
    let rounded = precision.map_or_else(
        || value.clone(),
        |p| value.with_precision_round(p, RoundingMode::HalfUp),
    );
    let (mantissa, scale) = rounded.normalized().as_bigint_and_exponent();
    let negative = mantissa.sign() == Sign::Minus;
    let magnitude = mantissa.abs().to_str_radix(10);
    let length = i64::try_from(magnitude.len()).unwrap_or(i64::MAX);
    let exponent = length - 1 - scale;
    let chars: Vec<char> = magnitude.chars().collect();

    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if exponent >= 15 || exponent <= -10 {
        out.push(chars[0]);
        if chars.len() > 1 {
            out.push('.');
            for ch in &chars[1..] {
                out.push(*ch);
            }
        }
        out.push('e');
        out.push_str(&exponent.to_string());
    } else if exponent >= 0 {
        let point = usize::try_from(exponent + 1).unwrap_or(0);
        if point >= chars.len() {
            for ch in &chars {
                out.push(*ch);
            }
            for _ in 0..(point - chars.len()) {
                out.push('0');
            }
        } else {
            for ch in &chars[..point] {
                out.push(*ch);
            }
            out.push('.');
            for ch in &chars[point..] {
                out.push(*ch);
            }
        }
    } else {
        out.push_str("0.");
        for _ in 0..(-exponent - 1) {
            out.push('0');
        }
        for ch in &chars {
            out.push(*ch);
        }
    }
    out
}
