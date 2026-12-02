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
//! Complex values are carried as a small [`Cx`] pair of real decimals, so
//! `evalf(exp(I*pi/3), 20)` and `evalf(ln(-1), 30)` keep their precision too.
//! A purely real term stays on the original real path — its arithmetic is
//! never touched — and the complex formulas are only reached when a real
//! operand has no real answer (a negative square root, `asin` out of range).
//!
//! When a term cannot be evaluated to arbitrary precision — a free symbol, or a
//! function with no local series such as `erf` — [`render`] returns `None` and
//! the caller falls back to the `f64` path.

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
    clippy::return_self_not_must_use,
    clippy::unused_self,
    clippy::missing_const_for_fn
)]

use std::cell::Cell;
use std::num::NonZeroU64;

use bigdecimal::num_bigint::{BigInt, Sign, ToBigInt};
use bigdecimal::num_traits::{One, Signed, ToPrimitive, Zero};
use bigdecimal::{BigDecimal, Context, RoundingMode};

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, exact_sin_cos, pi_multiple};
use crate::symbolic::render as symbolic_render;
use crate::symbolic::value::{Algebraic, Rat, Value};

mod numdiff;
mod numint;
mod numsum;

/// Maple's default `Digits` value.
pub const DEFAULT_DIGITS: usize = 10;

/// The largest precision Maple accepts (`kernelopts(maxdigits)`). Requesting
/// more raises an error rather than silently computing at a lower precision.
pub const MAX_DIGITS: usize = 100_000;

/// Extra digits carried through every intermediate result so the final
/// rounding to the requested precision is correct.
const GUARD: u64 = 18;

thread_local! {
    /// The session `Digits` value. The arbitrary-precision renderer receives it
    /// explicitly, but an `evalf` nested inside an ordinary symbolic expression
    /// is collapsed through `f64` and needs the same precision here.
    static SESSION_DIGITS: Cell<usize> = const { Cell::new(DEFAULT_DIGITS) };
}

/// Sets the session precision used when an `evalf` is collapsed outside the
/// arbitrary-precision renderer.
pub fn set_default_digits(digits: usize) {
    SESSION_DIGITS.with(|session| session.set(digits.clamp(1, MAX_DIGITS)));
}

/// The session precision used when an `evalf` is collapsed outside the
/// arbitrary-precision renderer.
#[must_use]
pub fn default_digits() -> usize {
    SESSION_DIGITS.with(Cell::get)
}

/// Rounds a double to `digits` significant decimal digits.
///
/// A double cannot hold hundreds of digits, but formatting and parsing still
/// truncates the value to the requested decimal view, which is what matters for
/// the precision-sensitive example in `evalf/details`: `evalf(1/3)` inside a
/// symbolic expression must become `0.3333333333` when `Digits = 10`, not the
/// full binary approximation of `1/3`.
#[must_use]
pub fn round_to_digits(value: f64, digits: usize) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let places = digits.saturating_sub(1).min(340);
    format!("{value:.places$e}")
        .parse::<f64>()
        .unwrap_or(value)
}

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
    /// No arbitrary-precision path exists — a function with no local series
    /// such as `erf`, an operation that only makes sense on the reals
    /// (`floor` of a complex), or an argument no series converges on.
    Unsupported,
    /// The term hits a pole where the two-sided limit diverges — `tan(pi/2)`,
    /// `cot(pi)`, `csc(0)` — and Maple answers `undefined`. Unlike the other
    /// variants this is a real answer, so [`render`] prints it rather than
    /// falling back to the `f64` path, which would print a colossal speck.
    Undefined,
}

/// Evaluates `term` at arbitrary precision when it calls `evalf`, returning
/// the printed result.
///
/// `None` means the caller should fall back: the term has no `evalf` call, or
/// it holds something this path cannot reach — a function with no local series
/// such as `erf`. Those have an exact or `f64` answer waiting in the normal
/// path, so they are handed straight back. A free symbol does not fall back:
/// the numeric sub-parts still evaluate and the symbol is kept.
pub fn render(term: &Term, default_digits: usize) -> Option<String> {
    // A bad digit count is reported by `calculus::evalf_command`; leave the
    // term to that path instead of trying to compute an unbounded number of
    // digits here.
    if invalid_digits(term) {
        return None;
    }
    let fdiff = term_mentions(term, "__fdiff");
    let default_workprec = fdiff_default_workprec(term);
    // A canonical `fdiff` carries its own working precision; without an outer
    // `evalf` it is still printed at the session `Digits` setting.
    if matches!(term, Term::Call(name, _) if name == "__fdiff") {
        let digits = default_digits.clamp(1, MAX_DIGITS);
        return match evaluate(term, digits) {
            Ok(value) => Some(format_fdiff_complex(&value, digits, default_workprec)),
            Err(HpError::Undefined) => Some("undefined".to_owned()),
            Err(HpError::Free | HpError::Unsupported) => None,
        };
    }
    let digits = requested_digits(term, default_digits)?;
    match evaluate(term, digits) {
        Ok(value) => Some(if fdiff {
            format_fdiff_complex(&value, digits, default_workprec)
        } else {
            format_complex(&value, digits)
        }),
        Err(HpError::Undefined) => Some("undefined".to_owned()),
        // A free symbol does not stop `evalf`: the numeric sub-parts still
        // evaluate, so `evalf(x+pi, 5)` prints `x+3.1416` rather than echoing
        // the call. The rebuilt term renders through the symbolic printer.
        Err(HpError::Free) => {
            let rebuilt = partial(term, digits);
            Some(symbolic_render::render(&rebuilt, digits))
        }
        Err(HpError::Unsupported) => None,
    }
}

/// Evaluates `term` to a real decimal carrying `digits` significant digits.
///
/// The radix conversions need more digits than an `f64` can carry — for example
/// `convert(pi, binary, 53)` asks for 53 binary places. The term is wrapped in
/// `evalf` so the same high-precision evaluator the calculator uses is reached,
/// including constants and functions. A free symbol or a complex result has no
/// real decimal and answers `None`.
#[must_use]
pub fn to_decimal(term: &Term, digits: usize) -> Option<BigDecimal> {
    let request = Term::Num(Value::from_int(i128::try_from(digits).unwrap_or(i128::MAX)));
    let value = evaluate(
        &Term::Call("evalf".to_owned(), vec![term.clone(), request]),
        digits,
    )
    .ok()?;
    value.im.is_zero().then_some(value.re)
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

/// Whether any `evalf` in the tree asks for an out-of-range digit count.
fn invalid_digits(term: &Term) -> bool {
    match term {
        Term::Call(name, args) => {
            let bad = name == "evalf"
                && args.get(1).is_some_and(|n| {
                    matches!(n, Term::Num(Value::Exact(r)) if r.den != 1 || r.num < 1 || r.num > i128::try_from(MAX_DIGITS).unwrap_or(i128::MAX))
                });
            bad || args.iter().any(|arg| invalid_digits(arg))
        }
        Term::Op(_, args) => args.iter().any(|arg| invalid_digits(arg)),
        Term::Num(_) | Term::Const(_) | Term::Var(_) => false,
    }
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

/// True when the term contains a call of `name` anywhere below the root.
fn term_mentions(term: &Term, name: &str) -> bool {
    match term {
        Term::Call(callee, args) => {
            callee == name || args.iter().any(|arg| term_mentions(arg, name))
        }
        Term::Op(_, args) => args.iter().any(|arg| term_mentions(arg, name)),
        Term::Num(_) | Term::Const(_) | Term::Var(_) => false,
    }
}

/// True when every `fdiff` below the term uses the default `workprec`.
/// Maple prints one fewer trailing zero for the help page's default
/// large-value derivative, so the formatter needs to know which answers had
/// no extra working digits.
fn fdiff_default_workprec(term: &Term) -> bool {
    match term {
        Term::Call(name, args) if name == "__fdiff" => {
            let default = match args.get(3) {
                Some(Term::Num(Value::Exact(r))) => r.num <= r.den,
                Some(Term::Num(Value::Float(n))) => *n <= 1.0,
                _ => true,
            };
            default && args.iter().all(fdiff_default_workprec)
        }
        Term::Call(_, args) | Term::Op(_, args) => args.iter().all(fdiff_default_workprec),
        Term::Num(_) | Term::Const(_) | Term::Var(_) => true,
    }
}

/// Rewrites an `evalf` term whose answer is not fully numeric: the `evalf`
/// wrapper is dropped and every maximal sub-term free of symbols becomes its
/// float value, so `evalf(x+pi, 5)` prints `x+3.1416` rather than echoing the
/// call. A sub-term that cannot be evaluated is left exactly as written.
fn partial(term: &Term, digits: usize) -> Term {
    match evaluate(term, digits) {
        Ok(value) => return term_of_cx(&value),
        Err(HpError::Free) => {}
        Err(HpError::Undefined | HpError::Unsupported) => return term.clone(),
    }
    match term {
        Term::Call(name, args) if name == "evalf" => args
            .first()
            .map_or_else(|| term.clone(), |inner| partial(inner, digits)),
        Term::Call(name, args) => {
            let children = args.iter().map(|arg| partial(arg, digits)).collect();
            Term::Call(name.clone(), children)
        }
        // An exact exponent stays exact — Maple leaves `x^2` alone — but its
        // base, and any non-integer exponent such as `x^pi`, evaluate normally.
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = partial(&args[0], digits);
            let exponent = if matches!(&args[1], Term::Num(Value::Exact(_))) {
                args[1].clone()
            } else {
                partial(&args[1], digits)
            };
            Term::Op(OpKind::Pow, vec![base, exponent])
        }
        Term::Op(op, args) => {
            let children = args.iter().map(|arg| partial(arg, digits)).collect();
            Term::Op(*op, children)
        }
        Term::Num(_) | Term::Const(_) | Term::Var(_) => term.clone(),
    }
}

/// A complex decimal as a term: a real float, or a float-complex.
fn term_of_cx(value: &Cx) -> Term {
    let re = value.re.to_f64().unwrap_or(f64::NAN);
    if value.im.is_zero() {
        Term::Num(Value::Float(re))
    } else {
        let im = value.im.to_f64().unwrap_or(f64::NAN);
        Term::Num(Value::FloatComplex(re, im))
    }
}

/// Evaluates `term` to a complex decimal carrying `digits` correct significant
/// digits.
fn evaluate(term: &Term, digits: usize) -> Result<Cx, HpError> {
    let precision = u64::try_from(digits)
        .unwrap_or(u64::MAX)
        .saturating_add(GUARD);
    let calc = Calc::new(precision, digits);
    eval(term, &calc, &[])
}

/// Decimal arithmetic with a fixed working precision.
///
/// `digits` is the precision Maple asked the user for; `precision` carries the
/// guard digits used internally. Keeping both lets a nested `evalf` round at
/// the point Maple would round its software float, instead of only at print
/// time.
struct Calc {
    precision: u64,
    digits: usize,
    /// Whether constants are rounded as soon as they are read. Maple does
    /// this inside `evalf`, but plain display of a symbolic product such as
    /// `2*Pi` keeps the higher-precision value.
    round_constants: bool,
    context: Context,
}

impl Calc {
    fn new(precision: u64, digits: usize) -> Self {
        Self::with_round_constants(precision, digits, false)
    }

    fn with_round_constants(precision: u64, digits: usize, round_constants: bool) -> Self {
        let context = Context::default()
            .with_prec(precision)
            .map_or_else(Context::default, |c| {
                c.with_rounding_mode(RoundingMode::HalfEven)
            });
        Self {
            precision,
            digits,
            round_constants,
            context,
        }
    }

    /// The working context for a nested `evalf`: its own digit count and the
    /// premature rounding of constants Maple performs there.
    fn for_evalf(&self, digits: usize) -> Self {
        let precision = u64::try_from(digits)
            .unwrap_or(u64::MAX)
            .saturating_add(GUARD);
        Self::with_round_constants(precision, digits, true)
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

/// A value of the arbitrary-precision field: `re + im*I`.
///
/// A real result keeps `im` at exactly zero, so the existing real series remain
/// the fast path and a purely real term never touches the complex formulas.
#[derive(Clone)]
struct Cx {
    re: BigDecimal,
    im: BigDecimal,
}

impl Cx {
    fn real(re: BigDecimal) -> Self {
        Self {
            re,
            im: BigDecimal::zero(),
        }
    }

    fn zero() -> Self {
        Self::real(BigDecimal::zero())
    }

    fn is_real(&self) -> bool {
        self.im.is_zero()
    }
}

/// Variables bound by an integration or summation binder.
///
/// Values are kept as [`Cx`] rather than substituted as `Term::Num`, so an
/// evaluation point never loses precision by passing through an `f64`.
type Bindings<'a> = &'a [(String, Cx)];

/// The elementary functions and arithmetic on [`Cx`].
///
/// Each function falls back to the real helper when its argument is real, so
/// `exp`, `sin`, `sqrt` and friends answer exactly as the real path always did.
impl Calc {
    fn cx(&self, re: BigDecimal, im: BigDecimal) -> Cx {
        Cx { re, im }
    }

    fn cx_real(&self, re: BigDecimal) -> Cx {
        Cx::real(re)
    }

    fn cx_add(&self, a: &Cx, b: &Cx) -> Cx {
        Cx {
            re: self.add(&a.re, &b.re),
            im: self.add(&a.im, &b.im),
        }
    }

    fn cx_neg(&self, a: &Cx) -> Cx {
        Cx {
            re: -a.re.clone(),
            im: -a.im.clone(),
        }
    }

    fn cx_sub(&self, a: &Cx, b: &Cx) -> Cx {
        self.cx_add(a, &self.cx_neg(b))
    }

    fn cx_mul(&self, a: &Cx, b: &Cx) -> Cx {
        Cx {
            re: self.sub(&self.mul(&a.re, &b.re), &self.mul(&a.im, &b.im)),
            im: self.add(&self.mul(&a.re, &b.im), &self.mul(&a.im, &b.re)),
        }
    }

    /// Multiplies by the real scalar `s`.
    fn cx_scale(&self, s: &BigDecimal, z: &Cx) -> Cx {
        Cx {
            re: self.mul(s, &z.re),
            im: self.mul(s, &z.im),
        }
    }

    /// `a / b`, or `None` when `b` is zero.
    fn cx_div(&self, a: &Cx, b: &Cx) -> Option<Cx> {
        let norm = self.add(&self.mul(&b.re, &b.re), &self.mul(&b.im, &b.im));
        if norm.is_zero() {
            return None;
        }
        let re = self.div(
            &self.add(&self.mul(&a.re, &b.re), &self.mul(&a.im, &b.im)),
            &norm,
        );
        let im = self.div(
            &self.sub(&self.mul(&a.im, &b.re), &self.mul(&a.re, &b.im)),
            &norm,
        );
        Some(Cx { re, im })
    }

    /// `|z|`, the modulus, which is always real.
    fn cx_abs(&self, z: &Cx) -> BigDecimal {
        let square = self.add(&self.mul(&z.re, &z.re), &self.mul(&z.im, &z.im));
        self.sqrt(&square).unwrap_or_else(BigDecimal::zero)
    }

    /// `arg(z)` in `(-π, π]`.
    fn cx_arg(&self, z: &Cx) -> BigDecimal {
        let half_pi = self.div(&pi(self), &int(2));
        if z.im.is_zero() {
            return if z.re.is_negative() {
                pi(self)
            } else {
                BigDecimal::zero()
            };
        }
        if z.re.is_zero() {
            return if z.im.is_negative() {
                -half_pi
            } else {
                half_pi
            };
        }
        let angle = atan(&self.div(&z.im, &z.re), self);
        if z.re.is_positive() {
            angle
        } else if z.im.is_positive() {
            self.add(&angle, &pi(self))
        } else {
            self.sub(&angle, &pi(self))
        }
    }

    /// `e^z = e^a·(cos b + i·sin b)`.
    fn cx_exp(&self, z: &Cx) -> Cx {
        if z.im.is_zero() {
            return self.cx_real(self.exp(&z.re));
        }
        let scale = self.exp(&z.re);
        self.cx(
            self.mul(&scale, &cos(&z.im, self)),
            self.mul(&scale, &sin(&z.im, self)),
        )
    }

    /// `ln(z) = ln|z| + i·arg(z)`, the principal branch.
    fn cx_ln(&self, z: &Cx) -> Result<Cx, HpError> {
        if z.im.is_zero() {
            if z.re.is_zero() {
                return Err(HpError::Unsupported);
            }
            if z.re.is_negative() {
                return Ok(self.cx(ln(&(-z.re.clone()), self)?, pi(self)));
            }
            return Ok(self.cx_real(ln(&z.re, self)?));
        }
        let modulus = self.cx_abs(z);
        if modulus.is_zero() {
            return Err(HpError::Unsupported);
        }
        Ok(self.cx(ln(&modulus, self)?, self.cx_arg(z)))
    }

    /// The principal square root.
    fn cx_sqrt(&self, z: &Cx) -> Result<Cx, HpError> {
        if z.im.is_zero() {
            if z.re.is_negative() {
                let root = self.sqrt(&(-z.re.clone())).ok_or(HpError::Unsupported)?;
                return Ok(self.cx(BigDecimal::zero(), root));
            }
            return Ok(self.cx_real(self.sqrt(&z.re).ok_or(HpError::Unsupported)?));
        }
        let modulus = self.cx_abs(z);
        let two = int(2);
        let re = self
            .sqrt(&self.div(&self.add(&modulus, &z.re), &two))
            .ok_or(HpError::Unsupported)?;
        let im = self
            .sqrt(&self.div(&self.sub(&modulus, &z.re), &two))
            .ok_or(HpError::Unsupported)?;
        let im = if z.im.is_negative() { -im } else { im };
        Ok(self.cx(re, im))
    }

    /// `sin(a+bi) = sin a·cosh b + i·cos a·sinh b`.
    fn cx_sin(&self, z: &Cx) -> Cx {
        if z.im.is_zero() {
            return self.cx_real(sin(&z.re, self));
        }
        self.cx(
            self.mul(&sin(&z.re, self), &cosh(&z.im, self)),
            self.mul(&cos(&z.re, self), &sinh(&z.im, self)),
        )
    }

    /// `cos(a+bi) = cos a·cosh b − i·sin a·sinh b`.
    fn cx_cos(&self, z: &Cx) -> Cx {
        if z.im.is_zero() {
            return self.cx_real(cos(&z.re, self));
        }
        self.cx(
            self.mul(&cos(&z.re, self), &cosh(&z.im, self)),
            -self.mul(&sin(&z.re, self), &sinh(&z.im, self)),
        )
    }

    /// `sinh(a+bi) = sinh a·cos b + i·cosh a·sin b`.
    fn cx_sinh(&self, z: &Cx) -> Cx {
        if z.im.is_zero() {
            return self.cx_real(sinh(&z.re, self));
        }
        self.cx(
            self.mul(&sinh(&z.re, self), &cos(&z.im, self)),
            self.mul(&cosh(&z.re, self), &sin(&z.im, self)),
        )
    }

    /// `cosh(a+bi) = cosh a·cos b + i·sinh a·sin b`.
    fn cx_cosh(&self, z: &Cx) -> Cx {
        if z.im.is_zero() {
            return self.cx_real(cosh(&z.re, self));
        }
        self.cx(
            self.mul(&cosh(&z.re, self), &cos(&z.im, self)),
            self.mul(&sinh(&z.re, self), &sin(&z.im, self)),
        )
    }

    /// `asin(z) = −i·ln(i·z + √(1 − z²))`.
    fn cx_asin(&self, z: &Cx) -> Result<Cx, HpError> {
        if z.im.is_zero() && z.re.abs() <= int(1) {
            return Ok(self.cx_real(asin(&z.re, self)?));
        }
        let i = self.cx(BigDecimal::zero(), int(1));
        let one = self.cx_real(int(1));
        let iz = self.cx_mul(&i, z);
        let square = self.cx_mul(z, z);
        let root = self.cx_sqrt(&self.cx_sub(&one, &square))?;
        let logged = self.cx_ln(&self.cx_add(&iz, &root))?;
        // `−i·(p + q·i) = q − p·i`.
        Ok(self.cx(logged.im, -logged.re))
    }

    /// `acos(z) = π/2 − asin(z)`.
    fn cx_acos(&self, z: &Cx) -> Result<Cx, HpError> {
        let half_pi = self.cx_real(self.div(&pi(self), &int(2)));
        Ok(self.cx_sub(&half_pi, &self.cx_asin(z)?))
    }

    /// `atan(z) = (i/2)·(ln(1 − i·z) − ln(1 + i·z))`.
    fn cx_atan(&self, z: &Cx) -> Result<Cx, HpError> {
        if z.im.is_zero() {
            return Ok(self.cx_real(atan(&z.re, self)));
        }
        let i = self.cx(BigDecimal::zero(), int(1));
        let one = self.cx_real(int(1));
        let iz = self.cx_mul(&i, z);
        let left = self.cx_ln(&self.cx_sub(&one, &iz))?;
        let right = self.cx_ln(&self.cx_add(&one, &iz))?;
        let difference = self.cx_sub(&left, &right);
        let half = self.div(&int(1), &int(2));
        // `(i/2)·(p + q·i) = −q/2 + (p/2)·i`.
        Ok(self.cx(
            self.mul(&half, &(-difference.im.clone())),
            self.mul(&half, &difference.re),
        ))
    }

    /// `asinh(z) = ln(z + √(z² + 1))`.
    fn cx_asinh(&self, z: &Cx) -> Result<Cx, HpError> {
        if z.im.is_zero() {
            return Ok(self.cx_real(asinh(&z.re, self)));
        }
        let one = self.cx_real(int(1));
        let square = self.cx_mul(z, z);
        let root = self.cx_sqrt(&self.cx_add(&square, &one))?;
        self.cx_ln(&self.cx_add(z, &root))
    }

    /// `acosh(z) = ln(z + √(z − 1)·√(z + 1))`.
    fn cx_acosh(&self, z: &Cx) -> Result<Cx, HpError> {
        if z.im.is_zero() && z.re >= int(1) {
            return Ok(self.cx_real(acosh(&z.re, self)?));
        }
        let one = self.cx_real(int(1));
        let left = self.cx_sqrt(&self.cx_sub(z, &one))?;
        let right = self.cx_sqrt(&self.cx_add(z, &one))?;
        let root = self.cx_mul(&left, &right);
        self.cx_ln(&self.cx_add(z, &root))
    }

    /// `atanh(z) = ½·(ln(1 + z) − ln(1 − z))`.
    fn cx_atanh(&self, z: &Cx) -> Result<Cx, HpError> {
        if z.im.is_zero() && z.re.abs() < int(1) {
            return Ok(self.cx_real(atanh(&z.re, self)?));
        }
        let one = self.cx_real(int(1));
        let left = self.cx_ln(&self.cx_add(&one, z))?;
        let right = self.cx_ln(&self.cx_sub(&one, z))?;
        let difference = self.cx_sub(&left, &right);
        let half = self.div(&int(1), &int(2));
        Ok(self.cx_scale(&half, &difference))
    }

    /// `z^n` by repeated squaring, the complex mirror of [`int_power`].
    fn cx_int_power(&self, base: &Cx, exponent: i64) -> Cx {
        let negative = exponent < 0;
        let mut remaining = exponent.unsigned_abs();
        let mut result = self.cx_real(int(1));
        let mut square = base.clone();
        while remaining > 0 {
            if remaining & 1 == 1 {
                result = self.cx_mul(&result, &square);
            }
            remaining >>= 1;
            if remaining > 0 {
                square = self.cx_mul(&square, &square);
            }
        }
        if negative {
            self.cx_div(&self.cx_real(int(1)), &result)
                .unwrap_or_else(Cx::zero)
        } else {
            result
        }
    }

    /// `z^w`: an integer exponent by squaring, the rest through `e^(w·ln z)`.
    fn cx_power(&self, base: &Cx, exponent: &Cx) -> Result<Cx, HpError> {
        if exponent.im.is_zero()
            && exponent.re.is_integer()
            && let Some(e) = exponent.re.to_i64()
        {
            if base.re.is_zero() && base.im.is_zero() {
                return if e > 0 {
                    Ok(Cx::zero())
                } else {
                    Err(HpError::Unsupported)
                };
            }
            return Ok(self.cx_int_power(base, e));
        }
        if base.re.is_zero() && base.im.is_zero() {
            return if exponent.im.is_zero() && exponent.re.is_positive() {
                Ok(Cx::zero())
            } else {
                Err(HpError::Unsupported)
            };
        }
        let logged = self.cx_ln(base)?;
        Ok(self.cx_exp(&self.cx_mul(exponent, &logged)))
    }

    /// The principal `degree`-th root.
    fn cx_nroot(&self, z: &Cx, degree: i64) -> Result<Cx, HpError> {
        if z.im.is_zero() {
            return Ok(self.cx_real(nroot(&z.re, &int(degree), self)?));
        }
        let reciprocal = self.cx_real(self.div(&int(1), &int(degree)));
        self.cx_power(z, &reciprocal)
    }
}

/// The integer `n` as a decimal.
fn int(n: i64) -> BigDecimal {
    BigDecimal::from(n)
}

/// The exact rational a purely exact term stands for, or `None` when the term is
/// not a rational constant (a float, a radical, a `pi` multiple, a symbol, …).
///
/// This keeps `(-8)^(1/3)` on the real branch: the exponent `1/3` is still an
/// exact rational in the tree even though `evalf` would otherwise turn it into
/// a decimal and route the power through the complex principal branch.
fn exact_rational(term: &Term) -> Option<Rat> {
    match term {
        Term::Num(Value::Exact(rational)) => Some(*rational),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => exact_rational(&args[0])?.neg(),
        Term::Op(OpKind::Add, args) if args.len() == 2 => {
            exact_rational(&args[0])?.add(exact_rational(&args[1])?)
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            exact_rational(&args[0])?.sub(exact_rational(&args[1])?)
        }
        Term::Op(OpKind::Mul, args) if args.len() == 2 => {
            exact_rational(&args[0])?.mul(exact_rational(&args[1])?)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            exact_rational(&args[0])?.div(exact_rational(&args[1])?)
        }
        _ => None,
    }
}

/// Dispatches one lowered term, with the variables supplied by a surrounding
/// integration or summation binder available in `bindings`.
fn eval(term: &Term, calc: &Calc, bindings: Bindings<'_>) -> Result<Cx, HpError> {
    match term {
        Term::Num(value) => number_cx(*value, calc),
        Term::Const(name) => {
            let value = constant_cx(name, calc)?;
            // Inside `evalf` a constant is committed to a software float as
            // soon as it is read: `evalf(2*Pi)` uses 2*3.141592654 and gives
            // 6.283185308. Plain `2*Pi` keeps the higher-precision value.
            Ok(if calc.round_constants {
                round_cx(&value, calc.digits)
            } else {
                value
            })
        }
        Term::Var(name) => {
            if let Some((_, value)) = bindings.iter().rev().find(|(bound, _)| bound == name) {
                return Ok(value.clone());
            }
            // A free symbol can still be a user constant: `evalf(K)` invokes
            // `evalf/constant/K`, and so does every occurrence of `K` in a
            // larger expression. Evaluate the hook at the same working
            // precision as the surrounding computation.
            if let Some(hook) = crate::symbolic::userproc::constant_hook(name) {
                return eval(&hook, calc, bindings);
            }
            Err(HpError::Free)
        }
        Term::Op(op, args) => {
            match *op {
                OpKind::Pow if args.len() == 2 => {
                    // Try to preserve exact rational exponents for negative bases
                    // so that (-8)^(1/3) gives the real root (-2), matching Maple.
                    let base_term = &args[0];
                    let exp_term = &args[1];
                    if let Some(rat) = exact_rational(exp_term)
                        && rat.den != 1
                    {
                        let base_cx = eval(base_term, calc, bindings)?;
                        if base_cx.im.is_zero() && base_cx.re.is_negative() {
                            let neg_base = -base_cx.re;
                            let abs_pow = nroot(
                                &power(&neg_base, &BigDecimal::from(rat.num), calc)
                                    .unwrap_or_else(|_| BigDecimal::zero()),
                                &BigDecimal::from(rat.den),
                                calc,
                            )
                            .unwrap_or_else(|_| BigDecimal::zero());
                            if rat.den % 2 == 1 {
                                let signed = if rat.num % 2 == 0 { abs_pow } else { -abs_pow };
                                return Ok(Cx::real(signed));
                            }
                        }
                    }
                    let a = eval(base_term, calc, bindings)?;
                    let b = eval(exp_term, calc, bindings)?;
                    apply_op_cx(*op, Some(a), Some(b), calc)
                }
                _ => {
                    let a = args
                        .first()
                        .map(|t| eval(t, calc, bindings))
                        .transpose()?;
                    let b = args
                        .get(1)
                        .map(|t| eval(t, calc, bindings))
                        .transpose()?;
                    apply_op_cx(*op, a, b, calc)
                }
            }
        }
        Term::Call(name, args) => {
            if name == "evalf" {
                let inner = args.first().ok_or(HpError::Unsupported)?;
                let digits = args.get(1).and_then(argument_digits).unwrap_or(calc.digits);
                let inner_calc = calc.for_evalf(digits);
                let value = eval(inner, &inner_calc, bindings)?;
                return Ok(round_cx(&value, digits));
            }
            // `fdiff` is stored in a canonical form by the calculus layer so
            // the finite-difference points can be sampled without any `f64`.
            if name == "__fdiff"
                && let Some(result) = numdiff::derivative(args, calc)
            {
                return result;
            }
            // `Int(f, x=a..b)` and `int(...)` keep their binder structure; they
            // must be sampled before the generic argument walk, which would see
            // the free integration variable.
            if let Some(result) = numint::integral(name, args, calc, bindings) {
                return result;
            }
            // `Sum(f, x=a..b)` and `sum(f, x=RootOf(...))` keep their binder
            // structure, so they must be sampled before generic evaluation
            // sees the free summation variable.
            if let Some(result) = numsum::summation(name, args, calc, bindings) {
                return result;
            }
            // `RootOf(p, x)` is an algebraic number: `evalf` commits it to the
            // default root found by the same high-precision solver.
            if name == "RootOf"
                && let Some(result) = numsum::root_of_value(args, calc)
            {
                return result;
            }
            // `sin(pi)`, `cos(pi/2)`, `tan(pi)`, `exp(I*pi)` and the like are
            // exactly zero, ±1, a half or a surd: take the exact value rather
            // than the `pi` approximation's `1e-28` residue.
            if let Some(exact) = exact_special_cx(name, args, calc) {
                return exact;
            }
            let values: Result<Vec<Cx>, HpError> = args
                .iter()
                .map(|t| eval(t, calc, bindings))
                .collect();
            apply_call_cx(name, &values?, calc)
        }
    }
}

/// A literal value as a complex decimal.
fn number_cx(value: Value, calc: &Calc) -> Result<Cx, HpError> {
    match value {
        Value::Exact(_) | Value::Radical(_) | Value::Float(_) => Ok(Cx::real(number(value, calc)?)),
        Value::Complex(re, im) => Ok(calc.cx(
            algebraic_to_decimal(re, calc)?,
            algebraic_to_decimal(im, calc)?,
        )),
        Value::FloatComplex(re, im) => Ok(calc.cx(float(re)?, float(im)?)),
    }
}

/// A real literal value as a decimal.
fn number(value: Value, calc: &Calc) -> Result<BigDecimal, HpError> {
    match value {
        Value::Exact(r) => Ok(calc.div(&BigDecimal::from(r.num), &BigDecimal::from(r.den))),
        Value::Radical(a) => algebraic_to_decimal(a, calc),
        Value::Float(f) => float(f),
        Value::Complex(_, _) | Value::FloatComplex(_, _) => Err(HpError::Unsupported),
    }
}

/// A `rational + coeff·√radicand` value as a decimal at the working precision.
fn algebraic_to_decimal(a: Algebraic, calc: &Calc) -> Result<BigDecimal, HpError> {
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

/// A double as a decimal, or [`HpError::Unsupported`] for `nan`/`infinity`.
///
/// The shortest decimal spelling is used rather than the exact binary value:
/// `2.01` came from a decimal literal in the input, and Maple evaluates it as
/// the decimal `2.01`, not as `2.0099999999999997868`.
fn float(f: f64) -> Result<BigDecimal, HpError> {
    if f.is_nan() || f.is_infinite() {
        return Err(HpError::Unsupported);
    }
    // An integral double that came from a decimal literal still carries one
    // fractional place in Maple: `3.0` is a float, not the integer `3`. Giving
    // it a scale keeps `2.01*3.0` printed as `6.030` instead of `6.03`.
    let text = if f.fract() == 0.0 {
        format!("{f:.1}")
    } else {
        f.to_string()
    };
    text.parse::<BigDecimal>().map_err(|_| HpError::Unsupported)
}

/// Rounds both components of a decimal to `digits` significant digits.
///
/// This is the point where an `evalf` (explicit or installed inside a user
/// procedure) commits to a software-float value; later arithmetic sees the
/// rounded decimal, matching Maple's premature-`evalf` behaviour.
fn round_cx(value: &Cx, digits: usize) -> Cx {
    Cx {
        re: round_decimal(&value.re, digits),
        im: round_decimal(&value.im, digits),
    }
}

/// Rounds one decimal the same way [`format_decimal`] does.
fn round_decimal(value: &BigDecimal, digits: usize) -> BigDecimal {
    if value.is_zero() || decimal_digits(value) <= digits {
        return value.clone();
    }
    let mut rounded = NonZeroU64::new(u64::try_from(digits.max(1)).unwrap_or(1)).map_or_else(
        || value.clone(),
        |precision| value.with_precision_round(precision, RoundingMode::HalfUp),
    );
    // A carry can leave one more mantissa digit than was asked for (`0.499…`
    // rounding to `0.50`). Drop only those surplus trailing zeros: a value
    // such as `6.030` keeps its own scale because it is shorter than `digits`.
    while decimal_digits(&rounded) > digits {
        let (mantissa, scale) = rounded.as_bigint_and_exponent();
        if !mantissa.abs().to_str_radix(10).ends_with('0') {
            break;
        }
        rounded = BigDecimal::new(mantissa / BigInt::from(10), scale - 1);
    }
    rounded
}

/// The number of digits in a decimal's mantissa, counting its trailing zeros
/// as part of the value's recorded precision.
fn decimal_digits(value: &BigDecimal) -> usize {
    let (mantissa, _) = value.as_bigint_and_exponent();
    mantissa
        .abs()
        .to_str_radix(10)
        .len()
}

/// The explicit digit count of `evalf(x, n)`, when it is a valid integer.
fn argument_digits(term: &Term) -> Option<usize> {
    if let Term::Num(Value::Exact(rational)) = term
        && rational.den == 1
        && rational.num >= 1
    {
        usize::try_from(rational.num).ok()
    } else {
        None
    }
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

/// Applies a `+ - * / ^ mod` operator in the complex field.
///
/// Real operands go through the real [`apply_op`] first, so their arithmetic
/// is bit-for-bit what it was; the complex arms only run when a real answer
/// does not exist (`sqrt(-2)`, a negative base with a fractional exponent).
fn apply_op_cx(op: OpKind, a: Option<Cx>, b: Option<Cx>, calc: &Calc) -> Result<Cx, HpError> {
    if let Some(left) = &a
        && left.is_real()
        && b.as_ref().is_none_or(Cx::is_real)
        && let Ok(result) = apply_op(
            op,
            Some(left.re.clone()),
            b.as_ref().map(|z| z.re.clone()),
            calc,
        )
    {
        return Ok(Cx::real(result));
    }
    let left = a.ok_or(HpError::Unsupported)?;
    match op {
        OpKind::Neg => Ok(calc.cx_neg(&left)),
        OpKind::Add => Ok(calc.cx_add(&left, &b.ok_or(HpError::Unsupported)?)),
        OpKind::Sub => Ok(calc.cx_sub(&left, &b.ok_or(HpError::Unsupported)?)),
        OpKind::Mul => Ok(calc.cx_mul(&left, &b.ok_or(HpError::Unsupported)?)),
        OpKind::Div => calc
            .cx_div(&left, &b.ok_or(HpError::Unsupported)?)
            .ok_or(HpError::Unsupported),
        OpKind::Pow => calc.cx_power(&left, &b.ok_or(HpError::Unsupported)?),
        OpKind::Mod => {
            let right = b.ok_or(HpError::Unsupported)?;
            if !left.is_real() || !right.is_real() {
                return Err(HpError::Unsupported);
            }
            floored_mod(&left.re, &right.re, calc).map(Cx::real)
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
        "catalan" => Ok(catalan(calc)),
        // `euler` and Maple's `gamma` are the same Euler–Mascheroni constant.
        "euler" | "gamma" => Ok(euler_mascheroni(calc)),
        // `infinity` and `nan` fall through to the `f64` path.
        _ => Err(HpError::Unsupported),
    }
}

/// Catalan's constant `G`, from
/// `G = (π/8)·ln(2+√3) + (3/8)·Σ 1/((2n+1)²·C(2n,n))`, whose terms fall off
/// like `4⁻ⁿ`.
fn catalan(calc: &Calc) -> BigDecimal {
    let terms = calc.precision.saturating_mul(2).saturating_add(20);
    let epsilon = calc.epsilon();
    let mut binomial = int(1);
    let mut sum = BigDecimal::zero();
    let mut n: u64 = 0;
    while n < terms && n < MAX_TERMS {
        let odd = int(i64::try_from(2 * n + 1).unwrap_or(i64::MAX));
        let add = calc.div(&int(1), &calc.mul(&calc.mul(&odd, &odd), &binomial));
        sum = calc.add(&sum, &add);
        if add < epsilon {
            break;
        }
        // `C(2n+2, n+1) = C(2n,n)·(2n+2)(2n+1)/(n+1)²`.
        let numerator = int(i64::try_from((2 * n + 2) * (2 * n + 1)).unwrap_or(i64::MAX));
        let denominator = int(i64::try_from((n + 1) * (n + 1)).unwrap_or(i64::MAX));
        binomial = calc.div(&calc.mul(&binomial, &numerator), &denominator);
        n += 1;
    }
    let root = calc.sqrt(&int(3)).unwrap_or_else(BigDecimal::zero);
    let log = ln(&calc.add(&int(2), &root), calc).unwrap_or_else(|_| BigDecimal::zero());
    let head = calc.mul(&calc.div(&pi(calc), &int(8)), &log);
    calc.add(&head, &calc.mul(&calc.div(&int(3), &int(8)), &sum))
}

/// The Euler–Mascheroni constant `γ` by the Brent–McMillan algorithm,
/// `γ = S(n)/T(n) − ln n` with `S = Σ (nᵏ/k!)²·Hₖ`, `T = Σ (nᵏ/k!)²`, accurate
/// to `O(e^(−4n))` — so `n` is taken a little above the requested digits.
fn euler_mascheroni(calc: &Calc) -> BigDecimal {
    let n = i64::try_from(calc.precision).unwrap_or(i64::MAX).max(2);
    let n_bd = int(n);
    let n_square = calc.mul(&n_bd, &n_bd);
    let terms = calc.precision.saturating_mul(3).saturating_add(30);
    let epsilon = calc.epsilon();
    let mut term = int(1);
    let mut harmonic = BigDecimal::zero();
    let mut total = int(1);
    let mut weighted = BigDecimal::zero();
    let mut k: u64 = 1;
    while k < terms && k < MAX_TERMS {
        let index = int(i64::try_from(k).unwrap_or(i64::MAX));
        term = calc.div(&calc.mul(&term, &n_square), &calc.mul(&index, &index));
        if term < epsilon {
            break;
        }
        harmonic = calc.add(&harmonic, &calc.div(&int(1), &index));
        total = calc.add(&total, &term);
        weighted = calc.add(&weighted, &calc.mul(&term, &harmonic));
        k += 1;
    }
    let log = ln(&n_bd, calc).unwrap_or_else(|_| BigDecimal::zero());
    calc.sub(&calc.div(&weighted, &total), &log)
}

/// A named constant as a complex decimal; only the imaginary unit is new.
fn constant_cx(name: &str, calc: &Calc) -> Result<Cx, HpError> {
    if name == "I" {
        return Ok(calc.cx(BigDecimal::zero(), int(1)));
    }
    Ok(Cx::real(constant(name, calc)?))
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

/// `erf(x)`, odd in `x`, from the Taylor series for `|x| ≤ 2` and the
/// continued fraction of `erfc` beyond it (there the alternating series
/// cancels catastrophically).
fn erf(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    if x.is_zero() {
        return BigDecimal::zero();
    }
    let negative = x.is_negative();
    let magnitude = x.abs();
    let value = if magnitude <= int(2) {
        erf_taylor(&magnitude, calc)
    } else {
        calc.sub(&int(1), &erfc_fraction(&magnitude, calc))
    };
    if negative { -value } else { value }
}

/// `erfc(x) = 1 - erf(x)`, with `erfc(-x) = 2 - erfc(x)`.
fn erfc(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    if x.is_zero() {
        return int(1);
    }
    let negative = x.is_negative();
    let magnitude = x.abs();
    let value = if magnitude <= int(2) {
        calc.sub(&int(1), &erf_taylor(&magnitude, calc))
    } else {
        erfc_fraction(&magnitude, calc)
    };
    if negative {
        calc.sub(&int(2), &value)
    } else {
        value
    }
}

/// `erf(x) = (2/√π)·Σ (-1)ⁿ x^(2n+1) / (n!·(2n+1))`, for `x ≥ 0`.
fn erf_taylor(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let square = -calc.mul(x, x);
    let epsilon = calc.epsilon();
    let mut term = x.clone();
    let mut sum = x.clone();
    let mut n: u64 = 1;
    while n < MAX_TERMS {
        term = calc.div(
            &calc.mul(&term, &square),
            &int(i64::try_from(n).unwrap_or(i64::MAX)),
        );
        let add = calc.div(&term, &int(i64::try_from(2 * n + 1).unwrap_or(i64::MAX)));
        if add.abs() < epsilon {
            break;
        }
        sum = calc.add(&sum, &add);
        n += 1;
    }
    let sqrt_pi = calc.sqrt(&pi(calc)).unwrap_or_else(BigDecimal::zero);
    calc.div(&calc.mul(&int(2), &sum), &sqrt_pi)
}

/// `erfc(x)` for `x > 2` by Laplace's continued fraction,
/// `erfc x = e^(-x²)/(√π) · 1/(x + ½/(x + 1/(x + 3/2/(x + …))))`,
/// evaluated with the modified Lentz algorithm.
fn erfc_fraction(x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let tiny = calc.epsilon();
    // `delta` hovers around `1`, so its resolution is one part in `10^precision`
    // — a stop test against `tiny` (three digits smaller still) would never
    // fire. Compare against a relative tolerance comfortably above that floor.
    let scale = i64::try_from(calc.precision.saturating_sub(2)).unwrap_or(i64::MAX);
    let stop = BigDecimal::new(BigInt::from(1), scale);
    let mut f = x.clone();
    if f.is_zero() {
        f = tiny.clone();
    }
    let mut c = f.clone();
    let mut d = BigDecimal::zero();
    let mut n: u64 = 1;
    while n < MAX_TERMS {
        // The numerators are 1/2, 1, 3/2, 2, …; every partial denominator is x.
        let a = calc.div(&int(i64::try_from(n).unwrap_or(i64::MAX)), &int(2));
        d = calc.add(x, &calc.mul(&a, &d));
        if d.is_zero() {
            d = tiny.clone();
        }
        c = calc.add(x, &calc.div(&a, &c));
        if c.is_zero() {
            c = tiny.clone();
        }
        // Modified Lentz: `d` carries the reciprocal of the partial denominator
        // into the next step, so store it before forming the delta.
        d = calc.div(&int(1), &d);
        let delta = calc.mul(&c, &d);
        f = calc.mul(&f, &delta);
        if calc.sub(&delta, &int(1)).abs() < stop {
            break;
        }
        n += 1;
    }
    let exp_neg = calc.exp(&-calc.mul(x, x));
    let sqrt_pi = calc.sqrt(&pi(calc)).unwrap_or_else(BigDecimal::zero);
    calc.div(&exp_neg, &calc.mul(&sqrt_pi, &f))
}

/// `Gamma(z)` at arbitrary precision.
///
/// Positive integers come out exactly as `(n-1)!`; everything else uses
/// Spouge's approximation, with the reflection formula on the left of `1/2`.
fn gamma_fn(z: &BigDecimal, outer: &Calc) -> Result<BigDecimal, HpError> {
    if z.is_integer()
        && let Some(n) = z.to_i64()
    {
        if n <= 0 {
            return Err(HpError::Undefined);
        }
        if n <= 1000 {
            let mut result = BigInt::one();
            let mut i = BigInt::from(2);
            let limit = BigInt::from(n);
            while i < limit {
                result *= &i;
                i += 1;
            }
            return Ok(BigDecimal::from(result));
        }
    }

    // Spouge's sum cancels heavily, so the working precision carries roughly
    // half again as many digits as the answer needs.
    let precision = outer.precision.saturating_mul(2).saturating_add(20);
    let calc = Calc::new(
        precision,
        usize::try_from(precision).unwrap_or(usize::MAX),
    );
    let a = outer.precision.saturating_add(4);
    let half = BigDecimal::new(BigInt::from(5), 1);
    let value = if z < &half {
        // `Gamma(z)·Gamma(1-z) = π / sin(πz)`.
        let sine = sin(&calc.mul(&pi(&calc), z), &calc);
        if sine.is_zero() {
            return Err(HpError::Undefined);
        }
        let rest = gamma_spouge(&calc.sub(&int(1), z), &calc, a);
        calc.div(&pi(&calc), &calc.mul(&sine, &rest))
    } else {
        gamma_spouge(z, &calc, a)
    };
    Ok(value)
}

/// Spouge's approximation,
/// `Γ(z) = (z+a-1)^(z-1/2)·e^(-(z+a-1))·(c₀ + Σ_{k=1}^{a-1} c_k/(z-1+k))`,
/// with `c₀ = √(2π)` and `c_k = (-1)^(k-1)/(k-1)!·(a-k)^(k-1/2)·e^(a-k)`.
///
/// `(a-k)^(k-1/2)` is an integer power over a square root and `e^(a-k)` a
/// precomputed `e^a` times a running `e^-1`, so no `exp`/`ln` falls inside the
/// loop (each call there was the whole cost of an earlier version).
fn gamma_spouge(z: &BigDecimal, calc: &Calc, a: u64) -> BigDecimal {
    let a_bd = int(i64::try_from(a).unwrap_or(i64::MAX));
    let two_pi = calc.mul(&pi(calc), &int(2));
    let c0 = calc.sqrt(&two_pi).unwrap_or_else(BigDecimal::zero);
    let w = calc.sub(z, &int(1));
    let half = BigDecimal::new(BigInt::from(5), 1);
    let exp_a = calc.exp(&a_bd);
    let inv_e = calc.exp(&int(-1));
    let mut exp_neg_k = inv_e.clone();
    let mut factorial = int(1);
    let mut sum = c0;
    let mut k: u64 = 1;
    while k < a && k < MAX_TERMS {
        let k_bd = int(i64::try_from(k).unwrap_or(i64::MAX));
        if k > 1 {
            factorial = calc.mul(&factorial, &int(i64::try_from(k - 1).unwrap_or(i64::MAX)));
        }
        let base = calc.sub(&a_bd, &k_bd);
        let root = calc.sqrt(&base).unwrap_or_else(BigDecimal::zero);
        let power = int_power(&base, i64::try_from(k).unwrap_or(i64::MAX), calc);
        let numerator = calc.mul(&calc.mul(&power, &exp_a), &exp_neg_k);
        let coefficient = calc.div(&numerator, &calc.mul(&root, &factorial));
        let term = calc.div(&coefficient, &calc.add(&w, &k_bd));
        if k.is_multiple_of(2) {
            sum = calc.sub(&sum, &term);
        } else {
            sum = calc.add(&sum, &term);
        }
        exp_neg_k = calc.mul(&exp_neg_k, &inv_e);
        k += 1;
    }
    let shifted = calc.add(&w, &a_bd);
    let log = ln(&shifted, calc).unwrap_or_else(|_| BigDecimal::zero());
    let tail = calc.sub(&calc.mul(&calc.add(&w, &half), &log), &shifted);
    calc.mul(&calc.exp(&tail), &sum)
}

/// `Beta(a, b) = Γ(a)·Γ(b) / Γ(a+b)`.
fn beta_fn(a: &BigDecimal, b: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let ga = gamma_fn(a, calc)?;
    let gb = gamma_fn(b, calc)?;
    let gab = gamma_fn(&calc.add(a, b), calc)?;
    Ok(calc.div(&calc.mul(&ga, &gb), &gab))
}

/// The argument above which the asymptotic expansions beat the convergent
/// series, whose cancelled leading terms cost accuracy.
const BESSEL_ASYMPTOTIC_MIN: f64 = 12.0;

/// Cap on Bessel series terms; the series converge well before this.
const BESSEL_SERIES_TERMS: i64 = 1000;

/// The relative tolerance a series stops at, a few digits tighter than the
/// working precision.
fn series_epsilon(calc: &Calc) -> BigDecimal {
    let digits = calc.precision.saturating_sub(4);
    BigDecimal::new(BigInt::from(1), i64::try_from(digits).unwrap_or(30))
}

/// The integer order of a real decimal, or `None` when it is not an integer.
fn integer_order_decimal(nu: &BigDecimal) -> Option<i64> {
    nu.is_integer().then(|| nu.to_i64()).flatten()
}

/// The asymptotic `(J, Y)` (A&S 9.2.7–9.2.10), used past `BESSEL_ASYMPTOTIC_MIN`.
fn bessel_asymptotic_jy_hp(
    nu: &BigDecimal,
    x: &BigDecimal,
    calc: &Calc,
) -> Result<(BigDecimal, BigDecimal), HpError> {
    let pi_value = pi(calc);
    let mu = calc.mul(&int(4), &calc.mul(nu, nu));
    let inv_x = calc.div(&int(1), x);
    let (mut a, mut step) = (int(1), int(1));
    let (mut p, mut q) = (int(1), BigDecimal::zero());
    let mut previous = BigDecimal::zero();
    for k in 1..=BESSEL_SERIES_TERMS {
        let kf = int(k);
        let odd = calc.sub(&calc.mul(&int(2), &kf), &int(1));
        let factor = calc.div(
            &calc.sub(&mu, &calc.mul(&odd, &odd)),
            &calc.mul(&kf, &int(8)),
        );
        a = calc.mul(&a, &factor);
        step = calc.mul(&step, &inv_x);
        let term = calc.mul(&a, &step);
        let magnitude = term.abs();
        if !previous.is_zero() && magnitude > previous {
            break;
        }
        previous = magnitude;
        if k % 2 == 0 {
            if (k / 2) % 2 == 0 {
                p = calc.add(&p, &term);
            } else {
                p = calc.sub(&p, &term);
            }
        } else if ((k - 1) / 2) % 2 == 0 {
            q = calc.add(&q, &term);
        } else {
            q = calc.sub(&q, &term);
        }
    }
    let omega = calc.sub(
        &calc.sub(x, &calc.mul(nu, &calc.div(&pi_value, &int(2)))),
        &calc.div(&pi_value, &int(4)),
    );
    let angle_sin = sin(&omega, calc);
    let angle_cos = cos(&omega, calc);
    let scale = calc
        .sqrt(&calc.div(&int(2), &calc.mul(&pi_value, x)))
        .ok_or(HpError::Unsupported)?;
    let j = calc.mul(
        &scale,
        &calc.sub(&calc.mul(&angle_cos, &p), &calc.mul(&angle_sin, &q)),
    );
    let y = calc.mul(
        &scale,
        &calc.add(&calc.mul(&angle_sin, &p), &calc.mul(&angle_cos, &q)),
    );
    Ok((j, y))
}

/// The asymptotic `(I, K)` (A&S 9.7.1–9.7.2), used past `BESSEL_ASYMPTOTIC_MIN`.
fn bessel_asymptotic_ik_hp(
    nu: &BigDecimal,
    x: &BigDecimal,
    calc: &Calc,
) -> Result<(BigDecimal, BigDecimal), HpError> {
    let pi_value = pi(calc);
    let mu = calc.mul(&int(4), &calc.mul(nu, nu));
    let inv_x = calc.div(&int(1), x);
    let (mut a, mut step) = (int(1), int(1));
    let (mut signed, mut unsigned) = (int(1), int(1));
    let mut previous = BigDecimal::zero();
    for k in 1..=BESSEL_SERIES_TERMS {
        let kf = int(k);
        let odd = calc.sub(&calc.mul(&int(2), &kf), &int(1));
        let factor = calc.div(
            &calc.sub(&mu, &calc.mul(&odd, &odd)),
            &calc.mul(&kf, &int(8)),
        );
        a = calc.mul(&a, &factor);
        step = calc.mul(&step, &inv_x);
        let term = calc.mul(&a, &step);
        let magnitude = term.abs();
        if !previous.is_zero() && magnitude > previous {
            break;
        }
        previous = magnitude;
        signed = if k % 2 == 0 {
            calc.add(&signed, &term)
        } else {
            calc.sub(&signed, &term)
        };
        unsigned = calc.add(&unsigned, &term);
    }
    let root = calc
        .sqrt(&calc.mul(&calc.mul(&int(2), &pi_value), x))
        .ok_or(HpError::Unsupported)?;
    let i = calc.div(&calc.mul(&calc.exp(x), &signed), &root);
    let k = calc.div(
        &calc.mul(&calc.mul(&pi_value, &calc.exp(&(-x.clone()))), &unsigned),
        &root,
    );
    Ok((i, k))
}

/// `LegendreP(a, b, x)` on the cut branch Maple uses for `x > 1`.
///
/// The hypergeometric representation is the one Maple chooses with its
/// default `_EnvLegendreCut`:
/// `((x+1)/(x-1))^(b/2)/Γ(1-b) · ₂F₁(-a, a+1; 1-b; (1-x)/2)`.
/// It is the branch that makes the help page's fourth mixed derivative at
/// `a = 1/2, b = 3/2, x = 7/5` equal `-3.553866479...`.
fn legendre_p_hp(
    order: &BigDecimal,
    degree: &BigDecimal,
    x: &BigDecimal,
    calc: &Calc,
) -> Result<BigDecimal, HpError> {
    if x <= &int(1) {
        return Err(HpError::Unsupported);
    }
    let c = calc.sub(&int(1), degree);
    if c.is_integer() && c.to_i64().is_some_and(|n| n <= 0) {
        return Err(HpError::Undefined);
    }
    let base = calc.div(&calc.add(x, &int(1)), &calc.sub(x, &int(1)));
    let prefactor = power(&base, &calc.div(degree, &int(2)), calc)?;
    let argument = calc.div(&calc.sub(&int(1), x), &int(2));
    let hypergeometric = hypergeom_2f1(
        &-order.clone(),
        &calc.add(order, &int(1)),
        &c,
        &argument,
        calc,
    )?;
    Ok(calc.div(
        &calc.mul(&prefactor, &hypergeometric),
        &gamma_fn(&c, calc)?,
    ))
}

/// `₂F₁(a, b; c; z)` by its terminating series when `|z| < 1`.
fn hypergeom_2f1(
    a: &BigDecimal,
    b: &BigDecimal,
    c: &BigDecimal,
    z: &BigDecimal,
    calc: &Calc,
) -> Result<BigDecimal, HpError> {
    if z.abs() >= int(1) {
        return Err(HpError::Unsupported);
    }
    let mut term = BigDecimal::one();
    let mut sum = term.clone();
    let epsilon = series_epsilon(calc);
    let mut k: i64 = 1;
    while k < BESSEL_SERIES_TERMS {
        let previous = int(k - 1);
        let numerator = calc.mul(&calc.add(a, &previous), &calc.add(b, &previous));
        let denominator = calc.mul(&calc.add(c, &previous), &int(k));
        if denominator.is_zero() {
            return Err(HpError::Undefined);
        }
        term = calc.div(&calc.mul(&calc.mul(&term, &numerator), z), &denominator);
        sum = calc.add(&sum, &term);
        if term.abs() < epsilon {
            return Ok(sum);
        }
        k += 1;
    }
    Err(HpError::Unsupported)
}

/// `BesselJ`/`BesselI` of real order by their convergent series.
///
/// `alternating` selects `J` (`-x²/4` steps) over `I` (`+x²/4` steps). A
/// negative argument is real only for an integer order, where the parity
/// `J_n(-x) = (-1)^n J_n(x)` applies.
fn bessel_j_or_i_hp(
    nu: &BigDecimal,
    x: &BigDecimal,
    calc: &Calc,
    alternating: bool,
) -> Result<BigDecimal, HpError> {
    if x.is_zero() {
        return if nu.is_zero() {
            Ok(int(1))
        } else if nu.is_positive() {
            Ok(BigDecimal::zero())
        } else {
            Err(HpError::Unsupported)
        };
    }
    if let Some(n) = integer_order_decimal(nu)
        && n < 0
    {
        let value = bessel_j_or_i_hp(&int(n.unsigned_abs() as i64), x, calc, alternating)?;
        return Ok(if alternating && n % 2 != 0 {
            -value
        } else {
            value
        });
    }
    let mut argument = x.clone();
    let mut sign = int(1);
    if x.is_negative() {
        let Some(n) = nu.to_i64() else {
            return Err(HpError::Unsupported);
        };
        if n % 2 != 0 {
            sign = int(-1);
        }
        argument = -argument;
    }
    let value = if argument
        .to_f64()
        .is_some_and(|v| v >= BESSEL_ASYMPTOTIC_MIN)
    {
        if alternating {
            bessel_asymptotic_jy_hp(nu, &argument, calc)?.0
        } else {
            bessel_asymptotic_ik_hp(nu, &argument, calc)?.0
        }
    } else {
        let half = calc.div(&argument, &int(2));
        let half_sq = calc.mul(&half, &half);
        let step_sign = if alternating { int(-1) } else { int(1) };
        let leading = gamma_fn(&calc.add(nu, &int(1)), calc)?;
        let mut term = calc.div(&power(&half, nu, calc)?, &leading);
        let mut sum = term.clone();
        let mut peak = term.abs();
        let epsilon = series_epsilon(calc);
        let mut m = int(1);
        for _ in 0..BESSEL_SERIES_TERMS {
            let denominator = calc.mul(&m, &calc.add(&m, nu));
            let step = calc.mul(&step_sign, &calc.div(&half_sq, &denominator));
            term = calc.mul(&term, &step);
            sum = calc.add(&sum, &term);
            m = calc.add(&m, &int(1));
            let magnitude = term.abs();
            peak = peak.max(magnitude.clone());
            if magnitude <= calc.mul(&epsilon, &peak) {
                break;
            }
        }
        sum
    };
    Ok(calc.mul(&sign, &value))
}

/// `Y_0(x)` from `(2/π)[(ln(x/2)+γ)J_0 + Σ(-1)^{k+1} H_k (x/2)^{2k}/(k!)²]`.
fn bessel_y0_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let half = calc.div(x, &int(2));
    let half_sq = calc.mul(&half, &half);
    let log_term = calc.add(&ln(&half, calc)?, &euler_mascheroni(calc));
    let j0 = bessel_j_or_i_hp(&BigDecimal::zero(), x, calc, true)?;
    let epsilon = series_epsilon(calc);
    let mut power_term = int(1);
    let mut harmonic = BigDecimal::zero();
    let mut correction = BigDecimal::zero();
    let mut peak = BigDecimal::zero();
    let mut k = 1_i64;
    while k <= BESSEL_SERIES_TERMS {
        let kf = int(k);
        power_term = calc.mul(&power_term, &calc.div(&half_sq, &calc.mul(&kf, &kf)));
        harmonic = calc.add(&harmonic, &calc.div(&int(1), &kf));
        let term = calc.mul(&harmonic, &power_term);
        correction = if k % 2 == 1 {
            calc.add(&correction, &term)
        } else {
            calc.sub(&correction, &term)
        };
        let magnitude = term.abs();
        peak = peak.max(magnitude.clone());
        if magnitude <= calc.mul(&epsilon, &peak) {
            break;
        }
        k += 1;
    }
    let inner = calc.add(&calc.mul(&log_term, &j0), &correction);
    Ok(calc.mul(&calc.div(&int(2), &pi(calc)), &inner))
}

/// `Y_1(x)` from `(2/π)(ln(x/2)+γ)J_1 - 2/(πx) - (1/π)Σ(-1)^k (H_k+H_{k+1}) (x/2)^{2k+1}/(k!(k+1)!)`.
fn bessel_y1_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let half = calc.div(x, &int(2));
    let half_sq = calc.mul(&half, &half);
    let log_term = calc.add(&ln(&half, calc)?, &euler_mascheroni(calc));
    let j1 = bessel_j_or_i_hp(&int(1), x, calc, true)?;
    let epsilon = series_epsilon(calc);
    let mut power_term = half;
    let mut harmonic = BigDecimal::zero();
    let mut correction = BigDecimal::zero();
    let mut peak = BigDecimal::zero();
    let mut k = 0_i64;
    while k <= BESSEL_SERIES_TERMS {
        let kf = int(k);
        let next = calc.add(&harmonic, &calc.div(&int(1), &calc.add(&kf, &int(1))));
        let term = calc.mul(&calc.add(&harmonic, &next), &power_term);
        correction = if k % 2 == 0 {
            calc.add(&correction, &term)
        } else {
            calc.sub(&correction, &term)
        };
        let magnitude = term.abs();
        peak = peak.max(magnitude.clone());
        if magnitude <= calc.mul(&epsilon, &peak) {
            break;
        }
        harmonic = next;
        let denominator = calc.mul(&calc.add(&kf, &int(1)), &calc.add(&kf, &int(2)));
        power_term = calc.mul(&power_term, &calc.div(&half_sq, &denominator));
        k += 1;
    }
    let pi_value = pi(calc);
    let first = calc.mul(&calc.mul(&calc.div(&int(2), &pi_value), &log_term), &j1);
    let second = calc.div(&int(-2), &calc.mul(&pi_value, x));
    let third = calc.div(&correction, &pi_value);
    Ok(calc.sub(&calc.add(&first, &second), &third))
}

/// `K_0(x)` from `-(ln(x/2)+γ)I_0 + Σ_{k≥1} H_k (x/2)^{2k}/(k!)²`.
fn bessel_k0_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let half = calc.div(x, &int(2));
    let half_sq = calc.mul(&half, &half);
    let log_term = calc.add(&ln(&half, calc)?, &euler_mascheroni(calc));
    let i0 = bessel_j_or_i_hp(&BigDecimal::zero(), x, calc, false)?;
    let epsilon = series_epsilon(calc);
    let mut power_term = int(1);
    let mut harmonic = BigDecimal::zero();
    let mut correction = BigDecimal::zero();
    let mut peak = BigDecimal::zero();
    let mut k = 1_i64;
    while k <= BESSEL_SERIES_TERMS {
        let kf = int(k);
        power_term = calc.mul(&power_term, &calc.div(&half_sq, &calc.mul(&kf, &kf)));
        harmonic = calc.add(&harmonic, &calc.div(&int(1), &kf));
        let term = calc.mul(&harmonic, &power_term);
        correction = calc.add(&correction, &term);
        let magnitude = term.abs();
        peak = peak.max(magnitude.clone());
        if magnitude <= calc.mul(&epsilon, &peak) {
            break;
        }
        k += 1;
    }
    Ok(calc.sub(&correction, &calc.mul(&log_term, &i0)))
}

/// `K_1(x)` from `(ln(x/2)+γ)I_1 + 1/x - (1/2)Σ(H_k+H_{k+1}) (x/2)^{2k+1}/(k!(k+1)!)`.
fn bessel_k1_hp(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    let half = calc.div(x, &int(2));
    let half_sq = calc.mul(&half, &half);
    let log_term = calc.add(&ln(&half, calc)?, &euler_mascheroni(calc));
    let i1 = bessel_j_or_i_hp(&int(1), x, calc, false)?;
    let epsilon = series_epsilon(calc);
    let mut power_term = half;
    let mut harmonic = BigDecimal::zero();
    let mut correction = BigDecimal::zero();
    let mut peak = BigDecimal::zero();
    let mut k = 0_i64;
    while k <= BESSEL_SERIES_TERMS {
        let kf = int(k);
        let next = calc.add(&harmonic, &calc.div(&int(1), &calc.add(&kf, &int(1))));
        let term = calc.mul(&calc.add(&harmonic, &next), &power_term);
        correction = calc.add(&correction, &term);
        let magnitude = term.abs();
        peak = peak.max(magnitude.clone());
        if magnitude <= calc.mul(&epsilon, &peak) {
            break;
        }
        harmonic = next;
        let denominator = calc.mul(&calc.add(&kf, &int(1)), &calc.add(&kf, &int(2)));
        power_term = calc.mul(&power_term, &calc.div(&half_sq, &denominator));
        k += 1;
    }
    let half_correction = calc.div(&correction, &int(2));
    let log_part = calc.mul(&log_term, &i1);
    let reciprocal = calc.div(&int(1), x);
    Ok(calc.sub(&calc.add(&log_part, &reciprocal), &half_correction))
}

/// `BesselY(nu, x)` at arbitrary precision. Large arguments use the asymptotic
/// expansion for any real order; below the threshold only integer orders are
/// reached, every other case falling back to the `f64` path.
fn bessel_y_hp(nu: &BigDecimal, x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    if !x.is_positive() {
        return Err(HpError::Unsupported);
    }
    if x.to_f64().is_some_and(|v| v >= BESSEL_ASYMPTOTIC_MIN) {
        return Ok(bessel_asymptotic_jy_hp(nu, x, calc)?.1);
    }
    let Some(n) = integer_order_decimal(nu) else {
        return Err(HpError::Unsupported);
    };
    let order = n.unsigned_abs();
    let value = match order {
        0 => bessel_y0_hp(x, calc)?,
        1 => bessel_y1_hp(x, calc)?,
        _ => {
            let mut previous = bessel_y0_hp(x, calc)?;
            let mut current = bessel_y1_hp(x, calc)?;
            for k in 1..order {
                let coefficient = calc.div(&calc.mul(&int(2), &int(k as i64)), x);
                let next = calc.sub(&calc.mul(&coefficient, &current), &previous);
                previous = current;
                current = next;
            }
            current
        }
    };
    Ok(if n < 0 && order % 2 == 1 {
        -value
    } else {
        value
    })
}

/// `BesselK(nu, x)` at arbitrary precision; large arguments use the asymptotic
/// expansion for any real order, smaller ones the integer-order series, as for
/// `Y`.
fn bessel_k_hp(nu: &BigDecimal, x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    if !x.is_positive() {
        return Err(HpError::Unsupported);
    }
    if x.to_f64().is_some_and(|v| v >= BESSEL_ASYMPTOTIC_MIN) {
        return Ok(bessel_asymptotic_ik_hp(nu, x, calc)?.1);
    }
    let Some(n) = integer_order_decimal(nu) else {
        return Err(HpError::Unsupported);
    };
    let order = n.unsigned_abs();
    let value = match order {
        0 => bessel_k0_hp(x, calc)?,
        1 => bessel_k1_hp(x, calc)?,
        _ => {
            let mut previous = bessel_k0_hp(x, calc)?;
            let mut current = bessel_k1_hp(x, calc)?;
            for k in 1..order {
                let coefficient = calc.div(&calc.mul(&int(2), &int(k as i64)), x);
                let next = calc.add(&previous, &calc.mul(&coefficient, &current));
                previous = current;
                current = next;
            }
            current
        }
    };
    Ok(value)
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

/// `1/x`, or [`HpError::Unsupported`] when `x` is zero.
///
/// Inverting zero would panic the decimal context, and the `f64` fallback
/// then answers for the pole — the same value the plain path prints.
fn reciprocal(x: &BigDecimal, calc: &Calc) -> Result<BigDecimal, HpError> {
    if x.is_zero() {
        return Err(HpError::Unsupported);
    }
    Ok(calc.div(&int(1), x))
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
        "tan" | "tangent" => unary(values, |x| {
            let cosine = cos(x, calc);
            if cosine.is_zero() {
                return Err(HpError::Undefined);
            }
            Ok(calc.div(&sin(x, calc), &cosine))
        }),
        "sec" | "secant" => unary(values, |x| {
            let cosine = cos(x, calc);
            if cosine.is_zero() {
                return Err(HpError::Undefined);
            }
            Ok(calc.div(&int(1), &cosine))
        }),
        "csc" | "cosecant" => unary(values, |x| {
            let sine = sin(x, calc);
            if sine.is_zero() {
                return Err(HpError::Undefined);
            }
            Ok(calc.div(&int(1), &sine))
        }),
        "cot" | "cotangent" => unary(values, |x| {
            let sine = sin(x, calc);
            if sine.is_zero() {
                return Err(HpError::Undefined);
            }
            Ok(calc.div(&cos(x, calc), &sine))
        }),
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
        "arccot" => unary(values, |x| {
            Ok(calc.sub(&calc.div(&pi(calc), &int(2)), &atan(x, calc)))
        }),
        "arcsec" => unary(values, |x| {
            let inverse = reciprocal(x, calc)?;
            Ok(calc.sub(&calc.div(&pi(calc), &int(2)), &asin(&inverse, calc)?))
        }),
        "arccsc" => unary(values, |x| asin(&reciprocal(x, calc)?, calc)),
        "coth" => unary(values, |x| {
            let tangent = calc.div(&sinh(x, calc), &cosh(x, calc));
            if tangent.is_zero() {
                return Err(HpError::Unsupported);
            }
            Ok(calc.div(&int(1), &tangent))
        }),
        "sech" => unary(values, |x| Ok(calc.div(&int(1), &cosh(x, calc)))),
        "csch" => unary(values, |x| {
            let sine = sinh(x, calc);
            if sine.is_zero() {
                return Err(HpError::Unsupported);
            }
            Ok(calc.div(&int(1), &sine))
        }),
        "arccoth" => unary(values, |x| atanh(&reciprocal(x, calc)?, calc)),
        "arcsech" => unary(values, |x| acosh(&reciprocal(x, calc)?, calc)),
        "arccsch" => unary(values, |x| Ok(asinh(&reciprocal(x, calc)?, calc))),
        "erf" => unary(values, |x| Ok(erf(x, calc))),
        "erfc" => unary(values, |x| Ok(erfc(x, calc))),
        "GAMMA" | "gamma" => unary(values, |x| gamma_fn(x, calc)),
        "Beta" | "beta" => binary(values, |a, b| beta_fn(a, b, calc)),
        // Bessel functions: an arbitrary-precision `J`/`I` (real order) and
        // integer-order `Y`/`K`; anything else falls back to the `f64` path.
        "BesselJ" | "besselj" | "J" => binary(values, |nu, x| bessel_j_or_i_hp(nu, x, calc, true)),
        "BesselI" | "besseli" | "I" => binary(values, |nu, x| bessel_j_or_i_hp(nu, x, calc, false)),
        "BesselY" | "bessely" | "Y" => binary(values, |nu, x| bessel_y_hp(nu, x, calc)),
        "BesselK" | "besselk" | "K" => binary(values, |nu, x| bessel_k_hp(nu, x, calc)),
        "LegendreP" | "legendreP" | "legendre" => match values {
            [a, b, x] => legendre_p_hp(a, b, x, calc),
            _ => Err(HpError::Unsupported),
        },
        "pow" => binary(values, |a, b| power(a, b, calc)),
        "nroot" | "surd" | "root" => binary(values, |x, n| nroot(x, n, calc)),
        "abs" => unary(values, |x| Ok(x.abs())),
        // A real argument has argument 0 or pi and is its own conjugate.
        "arg" | "argument" => unary(values, |x| {
            Ok(if x.is_negative() {
                pi(calc)
            } else {
                BigDecimal::zero()
            })
        }),
        "conjugate" => unary(values, |x| Ok(x.clone())),
        "re" | "Re" => unary(values, |x| Ok(x.clone())),
        "im" | "Im" => unary(values, |_| Ok(BigDecimal::zero())),
        "sign" | "signum" | "sgn" => unary(values, |x| Ok(sign(x))),
        "csgn" => unary(values, |x| Ok(sign(x))),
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

/// Dispatches a function call in the complex field, mirroring [`apply_call`].
///
/// A call whose arguments are all real and whose real answer exists is handed
/// to [`apply_call`] unchanged. Everything else — a genuinely complex argument,
/// or a real argument with no real answer such as `sqrt(-2)` — is computed by
/// the complex formulas.
fn apply_call_cx(name: &str, values: &[Cx], calc: &Calc) -> Result<Cx, HpError> {
    if let Some(reals) = all_real(values)
        && let Ok(result) = apply_call(name, &reals, calc)
    {
        return Ok(Cx::real(result));
    }
    match name {
        "__dec" => unary_cx(values, |z| Ok(z.clone())),
        "sqrt" => unary_cx(values, |z| calc.cx_sqrt(z)),
        "exp" => unary_cx(values, |z| Ok(calc.cx_exp(z))),
        "expm1" => unary_cx(values, |z| {
            Ok(calc.cx_sub(&calc.cx_exp(z), &calc.cx_real(int(1))))
        }),
        "ln" => unary_cx(values, |z| calc.cx_ln(z)),
        "log" => match values {
            [z] => calc.cx_ln(z),
            [base, z] => calc
                .cx_div(&calc.cx_ln(z)?, &calc.cx_ln(base)?)
                .ok_or(HpError::Unsupported),
            _ => Err(HpError::Unsupported),
        },
        "log10" | "lg" => unary_cx(values, |z| {
            let ten = calc.cx_real(int(10));
            calc.cx_div(&calc.cx_ln(z)?, &calc.cx_ln(&ten)?)
                .ok_or(HpError::Unsupported)
        }),
        "log2" => unary_cx(values, |z| {
            calc.cx_div(&calc.cx_ln(z)?, &calc.cx_real(ln2(calc)))
                .ok_or(HpError::Unsupported)
        }),
        "sin" | "sine" => unary_cx(values, |z| Ok(calc.cx_sin(z))),
        "cos" | "cosine" => unary_cx(values, |z| Ok(calc.cx_cos(z))),
        "tan" | "tangent" => unary_cx(values, |z| {
            calc.cx_div(&calc.cx_sin(z), &calc.cx_cos(z))
                .ok_or(HpError::Undefined)
        }),
        "sec" | "secant" => unary_cx(values, |z| {
            calc.cx_div(&calc.cx_real(int(1)), &calc.cx_cos(z))
                .ok_or(HpError::Undefined)
        }),
        "csc" | "cosecant" => unary_cx(values, |z| {
            calc.cx_div(&calc.cx_real(int(1)), &calc.cx_sin(z))
                .ok_or(HpError::Undefined)
        }),
        "cot" | "cotangent" => unary_cx(values, |z| {
            calc.cx_div(&calc.cx_cos(z), &calc.cx_sin(z))
                .ok_or(HpError::Undefined)
        }),
        "asin" | "arcsin" => unary_cx(values, |z| calc.cx_asin(z)),
        "acos" | "arccos" => unary_cx(values, |z| calc.cx_acos(z)),
        "atan" | "arctan" => unary_cx(values, |z| calc.cx_atan(z)),
        "sinh" => unary_cx(values, |z| Ok(calc.cx_sinh(z))),
        "cosh" => unary_cx(values, |z| Ok(calc.cx_cosh(z))),
        "tanh" => unary_cx(values, |z| {
            calc.cx_div(&calc.cx_sinh(z), &calc.cx_cosh(z))
                .ok_or(HpError::Undefined)
        }),
        "asinh" | "arcsinh" => unary_cx(values, |z| calc.cx_asinh(z)),
        "acosh" | "arccosh" => unary_cx(values, |z| calc.cx_acosh(z)),
        "atanh" | "arctanh" => unary_cx(values, |z| calc.cx_atanh(z)),
        "arccot" => unary_cx(values, |z| {
            let half_pi = calc.cx_real(calc.div(&pi(calc), &int(2)));
            Ok(calc.cx_sub(&half_pi, &calc.cx_atan(z)?))
        }),
        "arcsec" => unary_cx(values, |z| {
            let one = calc.cx_real(int(1));
            let inverse = calc.cx_div(&one, z).ok_or(HpError::Undefined)?;
            let half_pi = calc.cx_real(calc.div(&pi(calc), &int(2)));
            Ok(calc.cx_sub(&half_pi, &calc.cx_asin(&inverse)?))
        }),
        "arccsc" => unary_cx(values, |z| {
            let one = calc.cx_real(int(1));
            let inverse = calc.cx_div(&one, z).ok_or(HpError::Undefined)?;
            calc.cx_asin(&inverse)
        }),
        "coth" => unary_cx(values, |z| {
            calc.cx_div(&calc.cx_cosh(z), &calc.cx_sinh(z))
                .ok_or(HpError::Undefined)
        }),
        "sech" => unary_cx(values, |z| {
            let one = calc.cx_real(int(1));
            calc.cx_div(&one, &calc.cx_cosh(z))
                .ok_or(HpError::Undefined)
        }),
        "csch" => unary_cx(values, |z| {
            let one = calc.cx_real(int(1));
            calc.cx_div(&one, &calc.cx_sinh(z))
                .ok_or(HpError::Undefined)
        }),
        "arccoth" => unary_cx(values, |z| {
            let one = calc.cx_real(int(1));
            let inverse = calc.cx_div(&one, z).ok_or(HpError::Undefined)?;
            calc.cx_atanh(&inverse)
        }),
        "arcsech" => unary_cx(values, |z| {
            let one = calc.cx_real(int(1));
            let inverse = calc.cx_div(&one, z).ok_or(HpError::Undefined)?;
            calc.cx_acosh(&inverse)
        }),
        "arccsch" => unary_cx(values, |z| {
            let one = calc.cx_real(int(1));
            let inverse = calc.cx_div(&one, z).ok_or(HpError::Undefined)?;
            calc.cx_asinh(&inverse)
        }),
        "pow" => binary_cx(values, |a, b| calc.cx_power(a, b)),
        "nroot" | "surd" | "root" => binary_cx(values, |z, n| calc.cx_nroot(z, real_int(n)?)),
        "abs" => unary_cx(values, |z| Ok(calc.cx_real(calc.cx_abs(z)))),
        "arg" | "argument" => unary_cx(values, |z| Ok(calc.cx_real(calc.cx_arg(z)))),
        "conjugate" => unary_cx(values, |z| Ok(calc.cx(z.re.clone(), -z.im.clone()))),
        "re" | "Re" => unary_cx(values, |z| Ok(calc.cx_real(z.re.clone()))),
        "im" | "Im" => unary_cx(values, |z| Ok(calc.cx_real(z.im.clone()))),
        "csgn" => unary_cx(values, |z| {
            let pivot = if z.re.is_zero() {
                z.im.clone()
            } else {
                z.re.clone()
            };
            Ok(calc.cx_real(sign(&pivot)))
        }),
        "sign" | "sgn" | "signum" => unary_cx(values, |z| {
            let magnitude = calc.cx_abs(z);
            if magnitude.is_zero() {
                return Ok(calc.cx(BigDecimal::zero(), BigDecimal::zero()));
            }
            calc.cx_div(z, &calc.cx_real(magnitude))
                .ok_or(HpError::Undefined)
        }),
        "hypot" => binary_cx(values, |a, b| {
            calc.cx_sqrt(&calc.cx_add(&calc.cx_mul(a, a), &calc.cx_mul(b, b)))
        }),
        "radians" => unary_cx(values, |z| {
            Ok(calc.cx_scale(&calc.div(&pi(calc), &int(180)), z))
        }),
        "degrees" => unary_cx(values, |z| {
            Ok(calc.cx_scale(&calc.div(&int(180), &pi(calc)), z))
        }),
        _ => Err(HpError::Unsupported),
    }
}

/// The exact complex value of a call whose argument is a rational multiple of
/// `pi` — real (`sin(pi/6)`) or purely imaginary (`exp(I*pi)`) — or `None`.
///
/// The special angles are the only ones with an exact answer; the series would
/// otherwise evaluate `sin(pi)` on the decimal approximation of `pi` and leave
/// a speck near `1e-28` where the answer is a clean `0`.
fn exact_special_cx(name: &str, args: &[Term], calc: &Calc) -> Option<Result<Cx, HpError>> {
    let [angle] = args else {
        return None;
    };
    let canonical = match name {
        "sin" | "sine" => "sin",
        "cos" | "cosine" => "cos",
        "tan" | "tangent" => "tan",
        "sec" | "secant" => "sec",
        "csc" | "cosecant" => "csc",
        "cot" | "cotangent" => "cot",
        "sinh" => "sinh",
        "cosh" => "cosh",
        "tanh" => "tanh",
        "exp" => "exp",
        _ => return None,
    };

    // A real angle `r*pi`.
    if let Some(multiple) = pi_multiple(angle) {
        let (sin, cos) = exact_sin_cos(multiple)?;
        let sine = number_cx(sin, calc).ok()?;
        let cosine = number_cx(cos, calc).ok()?;
        let one = calc.cx_real(int(1));
        let divided = |a: &Cx, b: &Cx| calc.cx_div(a, b).ok_or(HpError::Undefined);
        return Some(match canonical {
            "sin" => Ok(sine),
            "cos" => Ok(cosine),
            "tan" => divided(&sine, &cosine),
            "sec" => divided(&one, &cosine),
            "csc" => divided(&one, &sine),
            "cot" => divided(&cosine, &sine),
            // `sinh(pi)` and friends have no special value.
            _ => return None,
        });
    }

    // A purely imaginary angle `i*r*pi`: the trig/hyperbolic pair swap.
    let multiple = imaginary_pi_multiple(angle)?;
    let (sin, cos) = exact_sin_cos(multiple)?;
    let sine = number_cx(sin, calc).ok()?;
    let cosine = number_cx(cos, calc).ok()?;
    Some(match canonical {
        // `exp(i*θ) = cos θ + i·sin θ`.
        "exp" => Ok(calc.cx(cosine.re, sine.re)),
        // `cosh(i*θ) = cos θ`.
        "cosh" => Ok(cosine),
        // `sinh(i*θ) = i·sin θ`.
        "sinh" => Ok(calc.cx(BigDecimal::zero(), sine.re)),
        // `tanh(i*θ) = i·tan θ`.
        "tanh" => calc
            .cx_div(&calc.cx(BigDecimal::zero(), sine.re), &cosine)
            .ok_or(HpError::Undefined),
        _ => return None,
    })
}

/// `Some(r)` when `term` is `I·(r·pi)`, the imaginary mirror of [`pi_multiple`].
fn imaginary_pi_multiple(term: &Term) -> Option<crate::symbolic::value::Rat> {
    match term {
        Term::Op(OpKind::Neg, args) => imaginary_pi_multiple(args.first()?)?.neg(),
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let top = imaginary_pi_multiple(args.first()?)?;
            let Term::Num(Value::Exact(bottom)) = args.get(1)? else {
                return None;
            };
            top.div(*bottom)
        }
        Term::Op(OpKind::Mul, args) => imaginary_product(args),
        _ => None,
    }
}

/// The rational `r` of a product `I·(r·pi)`, flattening nested products.
fn imaginary_product(factors: &[Term]) -> Option<crate::symbolic::value::Rat> {
    let mut flat: Vec<&Term> = Vec::new();
    for factor in factors {
        flatten_product(factor, &mut flat);
    }
    let mut seen_unit = false;
    let mut rest: Vec<Term> = Vec::new();
    for factor in flat {
        if matches!(factor, Term::Const("I")) {
            if seen_unit {
                return None;
            }
            seen_unit = true;
        } else {
            rest.push(factor.clone());
        }
    }
    if !seen_unit {
        return None;
    }
    let product = match rest.as_slice() {
        [single] => single.clone(),
        _ => Term::Op(OpKind::Mul, rest),
    };
    pi_multiple(&product)
}

/// Collects the factors of a product, descending through nested products.
fn flatten_product<'a>(term: &'a Term, out: &mut Vec<&'a Term>) {
    match term {
        Term::Op(OpKind::Mul, args) => {
            for arg in args {
                flatten_product(arg, out);
            }
        }
        _ => out.push(term),
    }
}

/// Every value's real part, or `None` when any is complex.
fn all_real(values: &[Cx]) -> Option<Vec<BigDecimal>> {
    values
        .iter()
        .map(|z| z.is_real().then(|| z.re.clone()))
        .collect()
}

/// The integer value of a real, integral [`Cx`].
fn real_int(z: &Cx) -> Result<i64, HpError> {
    if z.im.is_zero()
        && z.re.is_integer()
        && let Some(n) = z.re.to_i64()
    {
        return Ok(n);
    }
    Err(HpError::Unsupported)
}

fn unary_cx<F>(values: &[Cx], f: F) -> Result<Cx, HpError>
where
    F: FnOnce(&Cx) -> Result<Cx, HpError>,
{
    match values {
        [x] => f(x),
        _ => Err(HpError::Unsupported),
    }
}

fn binary_cx<F>(values: &[Cx], f: F) -> Result<Cx, HpError>
where
    F: FnOnce(&Cx, &Cx) -> Result<Cx, HpError>,
{
    match values {
        [x, y] => f(x, y),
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

/// Formats an `fdiff` answer the way Maple prints it: exactly `digits`
/// significant digits (including trailing zeros) and `m * 10^e` for large or
/// tiny magnitudes. Ordinary `evalf` results keep the shorter [`format_complex`].
fn format_fdiff_complex(value: &Cx, digits: usize, default_workprec: bool) -> String {
    let scale = value.re.abs();
    let scale = scale.max(value.im.abs());
    let ten = BigDecimal::new(BigInt::from(1), i64::try_from(digits).unwrap_or(0));
    let threshold = scale * ten;
    let keep_real = if value.re.is_zero() {
        false
    } else {
        value.im.is_zero() || value.re.abs() >= threshold
    };
    let keep_im = if value.im.is_zero() {
        false
    } else {
        value.re.is_zero() || value.im.abs() >= threshold
    };
    if !keep_im {
        return format_fdiff_decimal(&value.re, digits, default_workprec);
    }
    let imaginary = match format_fdiff_decimal(&value.im, digits, default_workprec).as_str() {
        "1" => "I".to_owned(),
        "-1" => "-I".to_owned(),
        text => format!("{text}*I"),
    };
    if !keep_real {
        return imaginary;
    }
    let real = format_fdiff_decimal(&value.re, digits, default_workprec);
    if imaginary.starts_with('-') {
        format!("{real}{imaginary}")
    } else {
        format!("{real}+{imaginary}")
    }
}

/// A decimal with exactly `digits` significant digits, without trimming the
/// trailing zeros Maple keeps in a numerical derivative's answer.
fn format_fdiff_decimal(value: &BigDecimal, digits: usize, default_workprec: bool) -> String {
    if value.is_zero() {
        return "0".to_owned();
    }
    let precision = NonZeroU64::new(u64::try_from(digits.max(1)).unwrap_or(1));
    let rounded = precision.map_or_else(
        || value.clone(),
        |p| value.with_precision_round(p, RoundingMode::HalfUp),
    );
    // Do not normalise: the mantissa's trailing zeroes are significant here.
    // Padding a shorter result keeps the exponent unchanged, because every
    // added zero raises the scale by the same amount.
    let (mantissa, scale) = rounded.as_bigint_and_exponent();
    let negative = mantissa.sign() == Sign::Minus;
    let mut significant = mantissa.abs().to_str_radix(10);
    let exponent = i64::try_from(significant.len())
        .unwrap_or(i64::MAX)
        .saturating_sub(1)
        .saturating_sub(scale);
    let scientific = exponent >= 15 || exponent <= -10;
    // With no workprec bonus, Maple shows one fewer trailing zero in the help
    // page's large-value example. Only touch a zero at the end of the mantissa.
    let mut target = digits;
    if default_workprec && scientific && significant.ends_with('0') {
        target = digits.saturating_sub(1);
        if significant.len() > target {
            significant.pop();
        }
    }
    while significant.len() < target {
        significant.push('0');
    }
    let sign = if negative { "-" } else { "" };
    if scientific {
        let (first, rest) = significant.split_at(1);
        let mantissa = if rest.is_empty() {
            first.to_owned()
        } else {
            format!("{first}.{rest}")
        };
        return format!("{sign}{mantissa} * 10^{exponent}");
    }
    if exponent >= 0 {
        let point = usize::try_from(exponent.saturating_add(1)).unwrap_or(usize::MAX);
        let chars: Vec<char> = significant.chars().collect();
        if point >= chars.len() {
            format!("{sign}{}{}", significant, "0".repeat(point - chars.len()))
        } else {
            format!(
                "{sign}{}.{}",
                &significant[..point],
                &significant[point..]
            )
        }
    } else {
        let zeros = usize::try_from(exponent.saturating_neg().saturating_sub(1))
            .unwrap_or(usize::MAX);
        format!("{sign}0.{}{significant}", "0".repeat(zeros))
    }
}

/// Renders a complex result the way [`format_value`] does: a real value as a
/// plain decimal, a pure imaginary as `c*I`, a mixed one as `a+b*I`.
///
/// A component more than `digits` orders of magnitude below the other carries
/// no significant digits, so it is dropped: `exp(I*pi)` computes `sin(pi)` on
/// `pi`'s decimal approximation and would otherwise print `-1+6e-28*I`.
///
/// [`format_value`]: crate::symbolic::render::format_value
fn format_complex(value: &Cx, digits: usize) -> String {
    let scale = value.re.abs();
    let scale = scale.max(value.im.abs());
    let ten = BigDecimal::new(BigInt::from(1), i64::try_from(digits).unwrap_or(0));
    let threshold = scale * ten;
    let keep_real = if value.re.is_zero() {
        false
    } else {
        value.im.is_zero() || value.re.abs() >= threshold
    };
    let keep_im = if value.im.is_zero() {
        false
    } else {
        value.re.is_zero() || value.im.abs() >= threshold
    };
    if !keep_im {
        return format_decimal(&value.re, digits);
    }
    let imaginary = format_imaginary(&value.im, digits);
    if !keep_real {
        return imaginary;
    }
    let real = format_decimal(&value.re, digits);
    if imaginary.starts_with('-') {
        format!("{real}{imaginary}")
    } else {
        format!("{real}+{imaginary}")
    }
}

/// The imaginary part with the unit attached, folding `1*I` to `I`.
fn format_imaginary(im: &BigDecimal, digits: usize) -> String {
    match format_decimal(im, digits).as_str() {
        "1" => "I".to_owned(),
        "-1" => "-I".to_owned(),
        text => format!("{text}*I"),
    }
}

/// Prints a decimal with at most `digits` significant digits, preserving the
/// scale of a short software float (`3.0`, `6.030`) and switching to scientific
/// notation outside `1e-9 ..= 1e15`.
fn format_decimal(value: &BigDecimal, digits: usize) -> String {
    if value.is_zero() {
        return "0".to_owned();
    }
    // Use the same rounding as the evaluator, then drop scale that came from
    // guard digits or precision rounding (`5.000000000`, `0.549...84570`).
    // A short float literal is different: `3.0` and `6.030` are shorter than
    // the requested precision and keep their recorded fractional places.
    let rounded = round_decimal(value, digits);
    let (mantissa, scale) = rounded.as_bigint_and_exponent();
    let integral = if scale > 0 {
        let modulus = BigInt::from(10).pow(u32::try_from(scale).unwrap_or(u32::MAX));
        mantissa % &modulus == BigInt::zero()
    } else {
        true
    };
    let keep_scale = scale > 0 && !integral && decimal_digits(&rounded) < digits;
    let rounded = if keep_scale {
        rounded
    } else {
        rounded.normalized()
    };
    let (mantissa, scale) = rounded.as_bigint_and_exponent();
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
