//! Exact values: rational arithmetic, radicals, and a float fallback.
//!
//! [`Value`] is what every numeric expression evaluates to:
//!
//! | Variant | Holds | Example |
//! |---------|-------|---------|
//! | [`Value::Exact`] | a reduced rational | `1/3`, `1024` |
//! | [`Value::Radical`] | `rational + coeff*√radicand` | `sqrt(2)`, `1+2*sqrt(3)` |
//! | [`Value::Float`] | an IEEE-754 double | `1.414…`, `sin(1)` |
//! | [`Value::Complex`] | exact `re + im*I` | `2*I*sqrt(2)` |
//! | [`Value::FloatComplex`] | inexact `re + im*I` | `sin(1)+2*I` |
//!
//! The exact paths keep Maple's answers intact: `1/3` stays `1/3`, `sqrt(2)`
//! stays `sqrt(2)` rather than decaying to a decimal, and `(-8)^(1/2)` is
//! `2*I*sqrt(2)` instead of a wrong real number. A decimal literal or a
//! transcendant drags the expression into [`Value::Float`], printed with the
//! requested number of significant digits.
//!
//! This module is the leaf of the calculator: it depends on nothing else
//! except the `gamma` approximation used by `factorial`.

use crate::symbolic::builtins::{doublefactorial_complex, gamma, gamma_complex};

/// A value produced by evaluating the DAG.
///
/// [`Value::Exact`] carries a fully reduced rational, so `1/3` stays `1/3`
/// instead of decaying into `0.3333333333`. Anything irrational degrades to a
/// [`Value::Radical`] when it is a square root and to a [`Value::Float`]
/// otherwise — the same exact/inexact split Maple uses. Results that leave the
/// reals land in [`Value::Complex`], the way Maple answers `sqrt(-4)` with
/// `2*I`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    /// A fully reduced rational number.
    Exact(Rat),
    /// `rational + coeff*√radicand`, for example `sqrt(2)`.
    Radical(Algebraic),
    /// An IEEE-754 double.
    Float(f64),
    /// `re + im*I`, both parts exact.
    Complex(Algebraic, Algebraic),
    /// `re + im*I` after inexact arithmetic, e.g. `sin(1) + 2*I`.
    FloatComplex(f64, f64),
}

/// Zero, used to build complex values without repeating the literal.
const ZERO: Algebraic = Algebraic {
    rational: Rat { num: 0, den: 1 },
    coeff: Rat { num: 0, den: 1 },
    radicand: 1,
};

/// One, the other half of the imaginary unit.
const ONE: Algebraic = Algebraic {
    rational: Rat { num: 1, den: 1 },
    coeff: Rat { num: 0, den: 1 },
    radicand: 1,
};

impl Value {
    /// The imaginary unit, `I`.
    pub const I: Self = Self::Complex(ZERO, ONE);

    /// A literal straight from the source: integers are exact, decimals are not.
    ///
    /// Division never reaches this path as a fraction — `1/3` parses into a
    /// `Div` node with two exact children — so an integral constant can only
    /// have come from an integer literal (`3.0` is the only harmless casualty).
    pub fn literal(v: f64) -> Self {
        if v.fract() == 0.0 && v.abs() < 1.701_411_834_604_692e38 {
            #[allow(clippy::cast_possible_truncation)]
            return Self::Exact(Rat::from_int(v as i128));
        }
        Self::Float(v)
    }

    /// The value `v` as an IEEE float.
    pub const fn from_f64(v: f64) -> Self {
        Self::Float(v)
    }

    /// The exact integer `n`.
    pub const fn from_int(v: i128) -> Self {
        Self::Exact(Rat::from_int(v))
    }

    /// Builds a value from an algebraic number, collapsing it to
    /// [`Value::Exact`] when the radical part vanishes.
    #[must_use]
    pub fn algebraic(value: Algebraic) -> Self {
        value
            .to_rational()
            .map_or(Self::Radical(value), Self::Exact)
    }

    /// Builds `re + im*I`, collapsing to a real value when the imaginary part
    /// is zero.
    #[must_use]
    pub fn complex(re: Algebraic, im: Algebraic) -> Self {
        if im.is_zero() {
            return Self::algebraic(re);
        }
        Self::Complex(re, im)
    }

    /// Whether this value has left the real numbers.
    #[must_use]
    pub fn is_complex(self) -> bool {
        match self {
            Self::Complex(_, im) => !im.is_zero(),
            Self::FloatComplex(_, im) => im != 0.0,
            _ => false,
        }
    }

    /// Whether this value is a hard zero in any representation.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        match self {
            Self::Exact(r) => r.num == 0,
            Self::Radical(a) => a.is_zero(),
            Self::Float(f) => f == 0.0,
            Self::Complex(re, im) => re.is_zero() && im.is_zero(),
            Self::FloatComplex(re, im) => re == 0.0 && im == 0.0,
        }
    }

    /// The `(real, imaginary)` pair, or `None` when either side is a float: a
    /// decimal literal must not silently become exact.
    const fn exact_parts(self) -> Option<(Algebraic, Algebraic)> {
        match self {
            Self::Exact(r) => Some((Algebraic::rational(r), ZERO)),
            Self::Radical(a) => Some((a, ZERO)),
            Self::Complex(re, im) => Some((re, im)),
            _ => None,
        }
    }

    /// The `(real, imaginary)` pair as IEEE doubles.
    #[must_use]
    pub fn float_parts(self) -> (f64, f64) {
        match self {
            Self::Exact(r) => (r.to_f64(), 0.0),
            Self::Radical(a) => (a.to_f64(), 0.0),
            Self::Float(f) => (f, 0.0),
            Self::Complex(re, im) => (re.to_f64(), im.to_f64()),
            Self::FloatComplex(re, im) => (re, im),
        }
    }

    /// The real part, staying exact, as Maple's `re` reports it.
    ///
    /// `re(I)` is `0` and `re(2+3*I)` is `2`; a value that never left the reals
    /// is its own real part.
    #[must_use]
    pub fn re(self) -> Self {
        match self {
            Self::Complex(re, _) => Self::algebraic(re),
            Self::FloatComplex(re, _) => Self::Float(re),
            real => real,
        }
    }

    /// The imaginary part, staying exact, as Maple's `im` reports it.
    ///
    /// `im(I)` is `1` and `im(2+3*I)` is `3`; a real value has no imaginary
    /// part.
    #[must_use]
    pub fn im(self) -> Self {
        match self {
            Self::Complex(_, im) => Self::algebraic(im),
            Self::FloatComplex(_, im) => Self::Float(im),
            _ => Self::from_int(0),
        }
    }

    /// The complex argument in radians.
    ///
    /// A negative real is `pi` and everything else on the real axis is `0`;
    /// the usual complex angles come back as the nearest double, since a
    /// `Value` cannot hold a symbolic `pi` multiple. `evalf` recomputes the
    /// argument at full precision in `bigfloat`.
    #[must_use]
    pub fn arg(self) -> Self {
        match self {
            Self::Complex(re, im) => Self::Float(im.to_f64().atan2(re.to_f64())),
            Self::FloatComplex(re, im) => Self::Float(im.atan2(re)),
            Self::Exact(Rat { num: 0, .. }) => Self::from_int(0),
            Self::Exact(r) => Self::Float(if r.num < 0 { std::f64::consts::PI } else { 0.0 }),
            Self::Radical(a) => Self::Float(if a.to_f64() < 0.0 {
                std::f64::consts::PI
            } else {
                0.0
            }),
            Self::Float(f) => Self::Float(if f < 0.0 { std::f64::consts::PI } else { 0.0 }),
        }
    }

    /// The complex conjugate, staying exact. A real value is unchanged.
    #[must_use]
    pub fn conjugate(self) -> Self {
        match self {
            Self::Complex(re, im) => Self::Complex(re, im.neg()),
            Self::FloatComplex(re, im) => Self::FloatComplex(re, -im),
            real => real,
        }
    }

    /// The absolute value, staying exact.
    #[must_use]
    pub fn abs(self) -> Self {
        match self {
            Self::Exact(r) => r.num.checked_abs().map_or_else(
                || Self::Float(r.to_f64().abs()),
                |n| Self::Exact(Rat { num: n, den: r.den }),
            ),
            Self::Radical(a) => a
                .mul(a)
                .and_then(Algebraic::sqrt)
                .map_or_else(|| Self::Float(a.to_f64().abs()), Self::algebraic),
            Self::Float(f) => Self::Float(f.abs()),
            Self::Complex(re, im) => re
                .mul(re)
                .and_then(|r| im.mul(im).and_then(|i| r.add(i)))
                .and_then(Algebraic::sqrt)
                .map_or_else(
                    || Self::Float(re.to_f64().hypot(im.to_f64())),
                    Self::algebraic,
                ),
            Self::FloatComplex(re, im) => Self::Float(re.hypot(im)),
        }
    }

    /// The nearest `f64`; complex values give `NaN`, as in IEEE arithmetic.
    pub fn to_f64(self) -> f64 {
        match self {
            Self::Exact(r) => r.to_f64(),
            Self::Radical(a) => a.to_f64(),
            Self::Float(f) => f,
            // A complex whose imaginary part vanished still is its real part:
            // `0.0+0.0*I` is `0`, not a NaN speck.
            Self::FloatComplex(re, 0.0) => re,
            Self::Complex(..) | Self::FloatComplex(..) => f64::NAN,
        }
    }

    /// Whether this value is exact — a rational, a radical or an exact complex —
    /// rather than a binary floating point number.
    #[must_use]
    pub const fn is_exact(self) -> bool {
        matches!(self, Self::Exact(_) | Self::Radical(_) | Self::Complex(..))
    }

    /// Whether this value carries a square root, which is what can fall outside
    /// a single exact field (`sqrt(2)+sqrt(3)` lives in neither `Q(√2)` nor
    /// `Q(√3)`).
    #[must_use]
    pub const fn has_surd(self) -> bool {
        matches!(self, Self::Radical(_) | Self::Complex(..))
    }

    /// The exact sum, or `None` when the two values share no exact field —
    /// `sqrt(2)` and `sqrt(3)` cannot be added in either `Q(√2)` or `Q(√3)`.
    /// Unlike [`Value::add`] this never falls back to a float, so a caller can
    /// keep the original sum symbolic the way Maple does.
    #[must_use]
    pub fn add_exact(self, other: Self) -> Option<Self> {
        ComplexOp::Add.combine(self.exact_parts()?, other.exact_parts()?)
    }

    /// The exact difference; see [`Value::add_exact`].
    #[must_use]
    pub fn sub_exact(self, other: Self) -> Option<Self> {
        ComplexOp::Sub.combine(self.exact_parts()?, other.exact_parts()?)
    }

    /// Adds through the LCM, so `1/3 + 1/6` never forms `1/18`.
    #[must_use]
    pub fn add(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .add(b)
                .map_or_else(|| Self::Float(a.to_f64() + b.to_f64()), Self::Exact),
            (Self::Float(a), Self::Float(b)) => Self::Float(a + b),
            _ => Self::combine(self, other, ComplexOp::Add, |a, b| a + b),
        }
    }

    /// Subtracts via [`Rat::add`] and [`Rat::neg`].
    #[must_use]
    pub fn sub(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .sub(b)
                .map_or_else(|| Self::Float(a.to_f64() - b.to_f64()), Self::Exact),
            (Self::Float(a), Self::Float(b)) => Self::Float(a - b),
            _ => Self::combine(self, other, ComplexOp::Sub, |a, b| a - b),
        }
    }

    /// Multiplies, or `None` on `i128` overflow.
    #[must_use]
    pub fn mul(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .mul(b)
                .map_or_else(|| Self::Float(a.to_f64() * b.to_f64()), Self::Exact),
            (Self::Float(a), Self::Float(b)) => Self::Float(a * b),
            _ => Self::combine(self, other, ComplexOp::Mul, |a, b| a * b),
        }
    }

    /// Exact division, including the `1/0 → infinity` and `0/0 → undefined`
    /// fallbacks that keep the float semantics intact.
    #[must_use]
    pub fn div(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .div(b)
                .map_or_else(|| Self::Float(a.to_f64() / b.to_f64()), Self::Exact),
            (Self::Float(a), Self::Float(b)) => Self::Float(a / b),
            _ => Self::combine(self, other, ComplexOp::Div, |a, b| a / b),
        }
    }

    /// The negated rational, or `None` when `i128::MIN` cannot be negated.
    #[must_use]
    pub fn neg(self) -> Self {
        match self {
            Self::Exact(r) => r
                .neg()
                .map_or_else(|| Self::Float(-r.to_f64()), Self::Exact),
            Self::Radical(a) => Self::algebraic(a.neg()),
            Self::Float(f) => Self::Float(-f),
            Self::Complex(re, im) => Self::complex(re.neg(), im.neg()),
            Self::FloatComplex(re, im) => Self::FloatComplex(-re, -im),
        }
    }

    /// Floored remainder — `mod(10, 3) = 1`, `mod(-10, 3) = 2`,
    /// `mod(-10, -3) = -1`. The result carries the divisor's sign, the way
    /// Maple's `mod` does.
    #[must_use]
    pub fn floor_mod(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a.floor_mod(b).map_or_else(
                || Self::Float(float_floor_mod(a.to_f64(), b.to_f64())),
                Self::Exact,
            ),
            _ if self.is_complex() || other.is_complex() => Self::Float(f64::NAN),
            _ => Self::Float(float_floor_mod(self.to_f64(), other.to_f64())),
        }
    }

    /// `sqrt`, exact where it can be: `sqrt(4) → 2`, `sqrt(2) → sqrt(2)`,
    /// `sqrt(-4) → 2*I`, `sqrt(-8) → 2*I*sqrt(2)`.
    #[must_use]
    pub fn sqrt(self) -> Self {
        match self {
            Self::Exact(r) => {
                if let Some(root) = Algebraic::sqrt_rational(r) {
                    return Self::algebraic(root);
                }
                if let Some(positive) = r.neg()
                    && let Some(root) = Algebraic::sqrt_rational(positive)
                {
                    return Self::algebraic(root).mul(Self::I);
                }
                Self::Float(r.to_f64().sqrt())
            }
            Self::Radical(a) => a
                .sqrt()
                .map_or_else(|| Self::Float(a.to_f64().sqrt()), Self::algebraic),
            Self::Float(f) => {
                // A negative double has an imaginary root, the way `sqrt(-0.5)`
                // is `0.7071…*I` rather than `NaN`.
                if f < 0.0 {
                    Self::FloatComplex(0.0, (-f).sqrt())
                } else {
                    Self::Float(f.sqrt())
                }
            }
            Self::Complex(re, im) => {
                let (x, y) = (re.to_f64(), im.to_f64());
                let (real, imaginary) = sqrt_parts(x, y);
                Self::FloatComplex(real, imaginary)
            }
            Self::FloatComplex(re, im) => {
                let (real, imaginary) = sqrt_parts(re, im);
                Self::FloatComplex(real, imaginary)
            }
        }
    }

    /// Builds a floating result from a complex pair, dropping numerical noise
    /// on either axis the way Maple's display does.
    fn from_float_parts(re: f64, im: f64) -> Self {
        let epsilon = 1e-12 * re.hypot(im);
        let real = if re.abs() < epsilon { 0.0 } else { re };
        let imaginary = if im.abs() < epsilon { 0.0 } else { im };
        if imaginary == 0.0 {
            Self::Float(real)
        } else {
            Self::FloatComplex(real, imaginary)
        }
    }

    /// Factorial that stays exact while it fits in `i128` (`20!` is printed in
    /// full, like Maple), then degrades to `f64` — or to Gamma for a
    /// non-integer argument, which is how Maple reads `0.5!` as `√π/2`.
    #[must_use]
    pub fn factorial(self) -> Self {
        if let Self::Exact(r) = self
            && r.den == 1
            && (0..=170).contains(&r.num)
        {
            #[allow(clippy::cast_possible_truncation)]
            let limit = r.num as f64;
            let mut acc = Rat::from_int(1);
            let mut k = 2_i128;
            while k <= r.num {
                let Some(step) = acc.mul(Rat::from_int(k)) else {
                    // `34!` overflows `i128` — fall back to binary floating point.
                    return Self::Float(factorial_float(limit));
                };
                acc = step;
                k += 1;
            }
            return Self::Exact(acc);
        }
        if self.is_complex() {
            let (re, im) = self.float_parts();
            let (re, im) = gamma_complex((re + 1.0, im));
            return Self::from_float_parts(re, im);
        }
        let x = self.to_f64();
        if x < 0.0 && x.fract() == 0.0 {
            // `(-5)!` sits on a pole of the Gamma function.
            return Self::Float(f64::NAN);
        }
        Self::Float(gamma(x + 1.0))
    }

    /// The exact double factorial of a non-negative integer, or `None` once
    /// the product outgrows `i128`.
    fn exact_doublefactorial(n: i128) -> Option<Rat> {
        let mut acc = Rat::from_int(1);
        let mut k = if n % 2 == 0 { 2 } else { 1 };
        while k <= n {
            acc = acc.mul(Rat::from_int(k))?;
            k += 2;
        }
        Some(acc)
    }

    /// Maple's `doublefactorial`, distinct from the postfix `!!` (which is a
    /// repeated factorial). Integer answers stay exact, including negative
    /// odd integers such as `(-7)!! = -1/15`; everything else follows Maple's
    /// analytic continuation through the Gamma function.
    #[must_use]
    pub fn doublefactorial(self) -> Self {
        if let Self::Exact(r) = self
            && r.den == 1
        {
            if r.num >= 0
                && let Some(acc) = Self::exact_doublefactorial(r.num)
            {
                return Self::Exact(acc);
            }
            if r.num < 0 && r.num % 2 != 0 {
                // (-m)!! = (-1)^((m-1)/2) / (m-2)!! for positive odd m.
                let m = -r.num;
                let denominator = Self::exact_doublefactorial(m - 2)
                    .unwrap_or_else(|| Rat::from_int(1));
                if let Some(reciprocal) = Rat::from_int(1).div(denominator) {
                    let negative = ((m - 1) / 2) % 2 == 1;
                    let signed = if negative {
                        Rat {
                            num: -reciprocal.num,
                            den: reciprocal.den,
                        }
                    } else {
                        reciprocal
                    };
                    return Self::Exact(signed);
                }
            }
        }
        let (re, im) = self.float_parts();
        let (re, im) = doublefactorial_complex((re, im));
        Self::from_float_parts(re, im)
    }

    /// Shared tail of the four arithmetic operations.
    ///
    /// Two values in the same radical field combine exactly; anything that
    /// meets a float (a decimal literal, a transcendant) falls back to binary
    /// arithmetic, which is what keeps `1./3` inexact.
    fn combine(a: Self, b: Self, op: ComplexOp, approximate: fn(f64, f64) -> f64) -> Self {
        if let (Some(parts_a), Some(parts_b)) = (a.exact_parts(), b.exact_parts())
            && let Some(value) = op.combine(parts_a, parts_b)
        {
            return value;
        }
        if a.is_complex() || b.is_complex() {
            // Cartesian arithmetic in binary floating point: `(a+bi)+(c+di)`
            // stays componentwise, while `mul` and `div` need `I^2 = -1`.
            let (x, y) = a.float_parts();
            let (u, v) = b.float_parts();
            let (re, im) = match op {
                ComplexOp::Add => (x + u, y + v),
                ComplexOp::Sub => (x - u, y - v),
                ComplexOp::Mul => (x * u - y * v, x * v + y * u),
                ComplexOp::Div => {
                    let norm = u * u + v * v;
                    ((x * u + y * v) / norm, (y * u - x * v) / norm)
                }
            };
            return Self::FloatComplex(re, im);
        }
        Self::Float(approximate(a.to_f64(), b.to_f64()))
    }
}

/// Which arithmetic a [`Value::combine`] call performs.
///
/// Multiplication and division need the full Gaussian formulas — mixing
/// `(2*I)*2` up componentwise would answer `0`.
#[derive(Clone, Copy)]
enum ComplexOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl ComplexOp {
    /// Applies this operation to two `(real, imaginary)` pairs.
    fn combine(self, a: (Algebraic, Algebraic), b: (Algebraic, Algebraic)) -> Option<Value> {
        let (a_re, a_im) = a;
        let (b_re, b_im) = b;
        Some(match self {
            Self::Add => Value::complex(a_re.add(b_re)?, a_im.add(b_im)?),
            Self::Sub => Value::complex(a_re.sub(b_re)?, a_im.sub(b_im)?),
            Self::Mul => Value::complex(
                a_re.mul(b_re)?.sub(a_im.mul(b_im)?)?,
                a_re.mul(b_im)?.add(a_im.mul(b_re)?)?,
            ),
            Self::Div => {
                // (a+bi)/(c+di) = ((a+bi)(c-di)) / (c² + d²)
                let norm = b_re.mul(b_re)?.add(b_im.mul(b_im)?)?;
                Value::complex(
                    a_re.mul(b_re)?.add(a_im.mul(b_im)?)?.div(norm)?,
                    a_im.mul(b_re)?.sub(a_re.mul(b_im)?)?.div(norm)?,
                )
            }
        })
    }
}

/// The principal square root of `x + y*I`, halved out of the polar form.
fn sqrt_parts(x: f64, y: f64) -> (f64, f64) {
    let radius = x.hypot(y);
    if radius == 0.0 {
        return (0.0, 0.0);
    }
    let scale = radius.sqrt();
    let half = y.atan2(x) / 2.0;
    let epsilon = 1e-12 * scale.abs().max(1.0);
    let sine = scale * half.sin();
    (
        scale * half.cos(),
        if sine.abs() < epsilon { 0.0 } else { sine },
    )
}

/// A number in `Q(√d)` for one square-free `d`: `rational + coeff*√radicand`.
///
/// This is what keeps `sqrt(2)` exact instead of decaying to `1.414…`, the way
/// Maple prints it. The type is always exact: anything that leaves `Q(√d)` is
/// a [`Value::Float`] or a [`Value::FloatComplex`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Algebraic {
    rational: Rat,
    coeff: Rat,
    radicand: u64,
}

impl Algebraic {
    /// The rational `value`.
    pub const fn rational(value: Rat) -> Self {
        Self {
            rational: value,
            coeff: Rat { num: 0, den: 1 },
            radicand: 1,
        }
    }

    /// `coeff*√radicand`, collapsing to a rational when the radical is trivial.
    #[must_use]
    pub const fn surd(coeff: Rat, radicand: u64) -> Self {
        if radicand <= 1 || coeff.num == 0 {
            return Self::rational(coeff);
        }
        Self {
            rational: Rat { num: 0, den: 1 },
            coeff,
            radicand,
        }
    }

    /// Zero.
    #[must_use]
    pub const fn zero() -> Self {
        Self::rational(Rat { num: 0, den: 1 })
    }

    /// One.
    #[must_use]
    pub const fn one() -> Self {
        Self::rational(Rat { num: 1, den: 1 })
    }

    /// The rational part, meaningful when [`Self::is_rational`] holds.
    #[must_use]
    pub const fn rational_part(self) -> Rat {
        self.rational
    }

    /// The coefficient of `√radicand`.
    #[must_use]
    pub const fn surd_coefficient(self) -> Rat {
        self.coeff
    }

    /// The radicand under the square root; `1` when there is none.
    #[must_use]
    pub const fn radicand(self) -> u64 {
        self.radicand
    }

    /// Whether the radical part is gone.
    #[must_use]
    pub const fn is_rational(self) -> bool {
        self.radicand <= 1 || self.coeff.num == 0
    }

    /// Whether this is exactly zero.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.is_rational() && self.rational.num == 0
    }

    /// Whether this is exactly one.
    #[must_use]
    pub const fn is_one(self) -> bool {
        self.is_rational() && self.rational.num == 1 && self.rational.den == 1
    }

    /// The rational this represents, when it has no radical part.
    #[must_use]
    pub fn to_rational(self) -> Option<Rat> {
        self.is_rational().then_some(self.rational)
    }

    /// The nearest `f64`.
    #[must_use]
    pub fn to_f64(self) -> f64 {
        self.to_rational().map_or_else(
            || self.rational.to_f64() + self.coeff.to_f64() * (self.radicand as f64).sqrt(),
            Rat::to_f64,
        )
    }

    /// The negated value.
    #[must_use]
    pub fn neg(self) -> Self {
        match (self.rational.neg(), self.coeff.neg()) {
            (Some(rational), Some(coeff)) => Self::compose(rational, coeff, self.radicand),
            _ => Self::zero(),
        }
    }

    /// Adds, or `None` when the two radicals live in different fields.
    #[must_use]
    pub fn add(self, other: Self) -> Option<Self> {
        let radicand = Self::shared_radicand(self.radicand, other.radicand)?;
        let (a_r, a_c) = self.parts_of(radicand);
        let (b_r, b_c) = other.parts_of(radicand);
        Some(Self::compose(a_r.add(b_r)?, a_c.add(b_c)?, radicand))
    }

    /// Subtracts, or `None` for mismatched radicals.
    #[must_use]
    pub fn sub(self, other: Self) -> Option<Self> {
        self.add(other.neg())
    }

    /// Multiplies, or `None` for mismatched radicals.
    ///
    /// `(a + c√d)(b + e√d) = (ab + ced) + (ae + cb)√d`
    ///
    /// Two *pure* surds in different fields still combine, because
    /// `c√d · e√f = ce√(df)` — that is what makes `sqrt(2)*sqrt(3)` equal
    /// `sqrt(6)` instead of falling back to `2.449489743…`. Anything else that
    /// mixes fields (for example `(1+√2)*(1+√3)`) cannot be written in `Q(√d)`
    /// and yields `None`, so the caller falls back to a float.
    #[must_use]
    pub fn mul(self, other: Self) -> Option<Self> {
        if let Some(radicand) = Self::shared_radicand(self.radicand, other.radicand) {
            let scale = Rat::from_int(i128::from(radicand));
            let (a_r, a_c) = self.parts_of(radicand);
            let (b_r, b_c) = other.parts_of(radicand);
            let cross = a_c.mul(b_c)?.mul(scale)?;
            return Some(Self::compose(
                a_r.mul(b_r)?.add(cross)?,
                a_r.mul(b_c)?.add(a_c.mul(b_r)?)?,
                radicand,
            ));
        }
        if self.rational.num != 0 || other.rational.num != 0 {
            return None;
        }
        let product = u128::from(self.radicand).checked_mul(u128::from(other.radicand))?;
        let (square, rest) = split_square(product);
        let square = Rat::from_int(i128::try_from(square).ok()?);
        Some(Self::surd(self.coeff.mul(other.coeff)?.mul(square)?, rest))
    }

    /// Divides by multiplying with the conjugate, so `√2/√2` is exactly `1`.
    #[must_use]
    pub fn div(self, other: Self) -> Option<Self> {
        let radicand = Self::shared_radicand(self.radicand, other.radicand)?;
        let scale = Rat::from_int(i128::from(radicand));
        let (a_r, a_c) = self.parts_of(radicand);
        let (b_r, b_c) = other.parts_of(radicand);
        if b_c.num == 0 {
            return Some(Self::compose(a_r.div(b_r)?, a_c.div(b_r)?, radicand));
        }
        // (a + c√d)/(b + e√d) = ((a + c√d)(b - e√d)) / (b² - e²d)
        let norm = b_r.mul(b_r)?.sub(b_c.mul(b_c)?.mul(scale)?)?;
        let real = a_r.mul(b_r)?.sub(a_c.mul(b_c)?.mul(scale)?)?.div(norm)?;
        let surd = a_c.mul(b_r)?.sub(a_r.mul(b_c)?)?.div(norm)?;
        Some(Self::compose(real, surd, radicand))
    }

    /// The exact square root, when it stays in `Q(√radicand)`.
    #[must_use]
    pub fn sqrt(self) -> Option<Self> {
        Self::sqrt_rational(self.to_rational()?)
    }

    /// `√(num/den)`, written as `√(num*den)/den` so the radicand stays free of
    /// square factors.
    #[must_use]
    pub fn sqrt_rational(value: Rat) -> Option<Self> {
        if value.num < 0 {
            return None;
        }
        // `√0` is `0`, and a zero radicand has no square factors to peel.
        if value.num == 0 {
            return Some(Self::rational(Rat { num: 0, den: 1 }));
        }
        let product = (value.num as u128).checked_mul(value.den as u128)?;
        let (square, rest) = split_square(product);
        let numerator = i128::try_from(square).ok()?;
        let radicand = rest;
        Some(Self::surd(Rat::new(numerator, value.den)?, radicand))
    }

    /// The radicand both values live in, or `None` when they differ.
    fn shared_radicand(a: u64, b: u64) -> Option<u64> {
        if a <= 1 || b <= 1 {
            return Some(a.max(b));
        }
        (a == b).then_some(a)
    }

    /// This value's `(rational, surd)` parts relative to a shared radicand.
    const fn parts_of(self, radicand: u64) -> (Rat, Rat) {
        if self.radicand == radicand {
            (self.rational, self.coeff)
        } else {
            (self.rational, Rat { num: 0, den: 1 })
        }
    }

    /// Rebuilds a value, collapsing it when the radical part cancels.
    const fn compose(rational: Rat, coeff: Rat, radicand: u64) -> Self {
        let value = Self {
            rational,
            coeff,
            radicand,
        };
        if value.is_rational() {
            Self::rational(value.rational)
        } else {
            value
        }
    }
}

/// `floor(a / b)` on integers, with `b` allowed to be negative.
///
/// `i128` division truncates toward zero, so one correction step is needed
/// whenever the remainder's sign disagrees with the divisor's.
const fn floor_div(a: i128, b: i128) -> i128 {
    let quotient = a / b;
    let remainder = a % b;
    if remainder != 0 && (remainder < 0) != (b < 0) {
        quotient - 1
    } else {
        quotient
    }
}

/// Splits `n` into `(square, rest)` with `n = square² * rest`, peeling off the
/// small prime squares and then any remaining perfect square.
fn split_square(mut n: u128) -> (u128, u64) {
    // Every square divides zero, so the loop below would never end: `0` is its
    // own square and has no factors left over.
    if n == 0 {
        return (0, 0);
    }
    let mut square: u128 = 1;
    let mut p: u128 = 2;
    while p < 10_000 {
        let factor = p * p;
        while n.is_multiple_of(factor) {
            n /= factor;
            square *= p;
        }
        p += 1;
    }
    // Only absorb a root that multiplies back exactly: `floor(√2)` is `1`,
    // which is not `√2`.
    if let Some(root) = integer_nth_root(n, 2)
        && root.checked_mul(root) == Some(n)
    {
        square *= root;
        n = 1;
    }
    // A radicand beyond `u64` is not a real case here, but keep it square-free
    // rather than panicking.
    (square, u64::try_from(n).unwrap_or(u64::MAX))
}

/// `x^y`, erroring on `0^negative` the way Maple reports a division by zero.
///
/// Integer exponents stay exact, half-integer exponents produce radicals
/// (`sqrt(2)`, `2*I*sqrt(2)`), and an odd root of a negative number stays real
/// (`(-8)^(1/3) = -2`).
pub fn power_checked(base: Value, exponent: Value) -> Result<Value, String> {
    if base.is_zero() && !exponent.is_complex() && exponent.to_f64() < 0.0 {
        return Err("division by zero".to_owned());
    }
    Ok(power(base, exponent))
}

/// `x^y`, exact wherever the answer can be written exactly.
#[must_use]
pub fn power(base: Value, exponent: Value) -> Value {
    if let (Value::Exact(a), Value::Exact(b)) = (base, exponent) {
        // Reduce p/q, so a half-integer exponent arrives with an odd p.
        let common = Rat::gcd(b.num.unsigned_abs(), b.den.unsigned_abs());
        #[allow(clippy::cast_possible_truncation)]
        let (p, q) = (b.num / common as i128, b.den / common as i128);

        if q == 1 && p.unsigned_abs() <= 1_073_741_824 {
            #[allow(clippy::cast_possible_truncation)]
            let n = p as i64;
            if let Some(result) = a.pow_int(n) {
                return Value::Exact(result);
            }
        } else if q == 2 {
            // x^(p/2) = x^((p-1)/2) * √x, picking up `I` when x is negative.
            let whole = p.div_euclid(2);
            let integer_part = power(Value::Exact(a), Value::from_int(whole));
            let negative = a.num < 0;
            let magnitude = if negative {
                match a.neg() {
                    Some(positive) => positive,
                    None => return Value::Float(powf(a.to_f64(), b.to_f64())),
                }
            } else {
                a
            };
            let Some(root) = Algebraic::sqrt_rational(magnitude) else {
                return Value::Float(powf(a.to_f64(), b.to_f64()));
            };
            let result = integer_part.mul(Value::algebraic(root));
            return if negative {
                result.mul(Value::I)
            } else {
                result
            };
        } else if (2..=1024).contains(&q) {
            #[allow(clippy::cast_possible_truncation)]
            let n = q as u32;
            // a^(p/q) = (a^(1/q))^p — the reduced `p`, not `p*q`.
            if let Some(root) = a.nth_root(n)
                && let Ok(rounds) = i64::try_from(p)
                && let Some(result) = root.pow_int(rounds)
            {
                return Value::Exact(result);
            }
        }
    }

    if base.is_complex() || exponent.is_complex() || base.to_f64() < 0.0 {
        return complex_power(base, exponent);
    }
    // A radical raised to an integer power stays in `Q(√d)`, so `sqrt(2)^3`
    // is `2*sqrt(2)` rather than a decimal.
    if let (Value::Radical(_), Value::Exact(e)) = (base, exponent)
        && e.den == 1
        && e.num.unsigned_abs() <= 1024
    {
        let mut acc = Value::from_int(1);
        let mut i = 0_u128;
        while i < e.num.unsigned_abs() {
            acc = acc.mul(base);
            i += 1;
        }
        return if e.num < 0 {
            Value::from_int(1).div(acc)
        } else {
            acc
        };
    }
    Value::Float(powf(base.to_f64(), exponent.to_f64()))
}

/// `x^y` on the principal branch: `(2*I)^2` is exactly `-4`, and a negative
/// base picks up the angle `π·exponent`.
fn complex_power(base: Value, exponent: Value) -> Value {
    // An integral exponent is a repeated multiplication, which keeps `I`
    // exact: `(2*I)^2` stays `-4`.
    if !exponent.is_complex() {
        let n = exponent.to_f64();
        if n.fract() == 0.0 && n.abs() <= 1024.0 {
            #[allow(clippy::cast_possible_truncation)]
            let rounds = n as i64;
            let mut acc = Value::from_int(1);
            let mut i = 0_i64;
            while i < rounds.abs() {
                acc = acc.mul(base);
                i += 1;
            }
            return if rounds < 0 {
                Value::from_int(1).div(acc)
            } else {
                acc
            };
        }
    }

    let (x, y) = base.float_parts();
    let n = exponent.to_f64();
    let radius = x.hypot(y);
    if radius == 0.0 {
        return if n == 0.0 {
            Value::from_int(1)
        } else if n < 0.0 {
            Value::Float(f64::INFINITY)
        } else {
            Value::Float(0.0)
        };
    }
    let angle = y.atan2(x) * n;
    let magnitude = radius.powf(n);
    // Snap the components that should be zero but carry `cos(π/2)` noise, so
    // `(-8)^(1/2)` prints `2*I*sqrt(2)` rather than `1.7e-16+…`.
    let epsilon = 1e-12 * magnitude.abs().max(1.0);
    let cosine = angle.cos();
    let sine = angle.sin();
    let cosine = if cosine.abs() < epsilon { 0.0 } else { cosine };
    let sine = if sine.abs() < epsilon { 0.0 } else { sine };
    Value::FloatComplex(magnitude * cosine, magnitude * sine)
}

/// `x^y` on raw floats: an integral exponent is multiplied out exactly.
pub fn powf(x: f64, y: f64) -> f64 {
    if y.fract() == 0.0 && y.abs() <= 1024.0 {
        #[allow(clippy::cast_possible_truncation)]
        let n = y as i64;
        let mut acc = 1.0_f64;
        let mut i = 0_i64;
        while i < n.abs() {
            acc *= x;
            i += 1;
        }
        return if n >= 0 { acc } else { 1.0 / acc };
    }
    x.powf(y)
}

/// `x mod y` with Maple semantics (the result carries the divisor's sign).
pub fn floor_mod(x: Value, y: Value) -> Value {
    x.floor_mod(y)
}

/// Floored remainder on IEEE doubles, so the exact and inexact paths agree:
/// `x - y*floor(x/y)` takes the sign of `y`.
fn float_floor_mod(x: f64, y: f64) -> f64 {
    x - y * (x / y).floor()
}

/// A fully reduced rational number: `den > 0`, `gcd(|num|, den) == 1`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rat {
    /// Numerator; the sign lives here.
    pub num: i128,
    /// Denominator, always strictly positive.
    pub den: i128,
}

impl Rat {
    /// The exact integer `v`.
    pub const fn from_int(v: i128) -> Self {
        Self { num: v, den: 1 }
    }

    /// Greatest common divisor of two unsigned integers.
    pub const fn gcd(mut a: u128, mut b: u128) -> u128 {
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        a
    }

    /// Builds a reduced rational, or `None` for a zero denominator or an
    /// `i128` overflow.
    pub fn new(num: i128, den: i128) -> Option<Self> {
        if den == 0 {
            return None;
        }
        let (mut n, mut d) = if den < 0 {
            (num.checked_neg()?, den.checked_neg()?)
        } else {
            (num, den)
        };
        let g = Self::gcd(n.unsigned_abs(), d.unsigned_abs());
        if g > 1 {
            n /= g as i128;
            d /= g as i128;
        }
        Some(Self { num: n, den: d })
    }

    /// The nearest `f64` to this rational.
    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    /// The negated rational, or `None` when `i128::MIN` cannot be negated.
    pub fn neg(self) -> Option<Self> {
        Some(Self {
            num: self.num.checked_neg()?,
            den: self.den,
        })
    }

    /// Adds through the LCM, so `1/3 + 1/6` never forms `1/18`.
    pub fn add(self, other: Self) -> Option<Self> {
        let g = Self::gcd(self.den.unsigned_abs(), other.den.unsigned_abs()) as i128;
        let left = self.den.checked_div(g)?;
        let right = other.den.checked_div(g)?;
        let num = self
            .num
            .checked_mul(right)?
            .checked_add(other.num.checked_mul(left)?)?;
        Self::new(num, self.den.checked_mul(other.den.checked_div(g)?)?)
    }

    /// Subtracts via [`Rat::add`] and [`Rat::neg`].
    pub fn sub(self, other: Self) -> Option<Self> {
        self.add(other.neg()?)
    }

    /// Multiplies, or `None` on `i128` overflow.
    pub fn mul(self, other: Self) -> Option<Self> {
        Self::new(
            self.num.checked_mul(other.num)?,
            self.den.checked_mul(other.den)?,
        )
    }

    /// Divides, or `None` for a zero divisor or an `i128` overflow.
    pub fn div(self, other: Self) -> Option<Self> {
        Self::new(
            self.num.checked_mul(other.den)?,
            self.den.checked_mul(other.num)?,
        )
    }

    /// `x mod y` with Maple semantics (result carries the divisor's sign).
    ///
    /// Built from a *floored* quotient, so `mod(-10, -3)` is `-1` rather than
    /// the `2` a Euclidean remainder would give.
    pub fn floor_mod(self, other: Self) -> Option<Self> {
        if other.num == 0 {
            return None;
        }
        let numerator = self.num.checked_mul(other.den)?;
        let denominator = self.den.checked_mul(other.num)?;
        let floored = Self::from_int(floor_div(numerator, denominator));
        self.sub(other.mul(floored)?)
    }

    /// Raises to an integer power.
    pub fn pow_int(self, n: i64) -> Option<Self> {
        if n == 0 {
            return Some(Self::from_int(1));
        }
        // A negative exponent inverts the base once, so the squaring below
        // stays in small rationals and the final inversion is exact.
        let (mut base, invert) = if n < 0 {
            (Self::from_int(1).div(self)?, true)
        } else {
            (self, false)
        };
        let mut acc = Self::from_int(1);
        let mut k = n.unsigned_abs();
        // Square-and-multiply keeps intermediates as small as possible.
        while k > 0 {
            if k & 1 == 1 {
                acc = acc.mul(base)?;
            }
            k >>= 1;
            if k > 0 {
                base = base.mul(base)?;
            }
        }
        if invert {
            return acc.div(Self::from_int(1));
        }
        Some(acc)
    }

    /// The exact `n`-th root when one exists (`9^(1/2) = 3`, `(1/8)^(1/3) = 1/2`).
    pub fn nth_root(self, n: u32) -> Option<Self> {
        if n == 0 || n > 64 {
            return None;
        }
        if self.num < 0 {
            // Only odd roots of a negative rational stay real.
            if n.is_multiple_of(2) {
                return None;
            }
            let positive = Self {
                num: self.num.checked_neg()?,
                den: self.den,
            };
            return positive.nth_root(n)?.neg();
        }
        let num_root = integer_nth_root(self.num.unsigned_abs(), n)?;
        let den_root = integer_nth_root(self.den.unsigned_abs(), n)?;
        // Guard against a "root" that does not multiply back exactly.
        if num_root.checked_pow(n)? != self.num.unsigned_abs()
            || den_root.checked_pow(n)? != self.den.unsigned_abs()
        {
            return None;
        }
        Self::new(
            i128::try_from(num_root).ok()?,
            i128::try_from(den_root).ok()?,
        )
    }
}

/// The integer `n`-th root of `v`, rounded down.
///
/// An exponentiation that overflows `u128` counts as "too large", so the search
/// never gives up on values whose root exists but whose probe overflows.
pub fn integer_nth_root(v: u128, n: u32) -> Option<u128> {
    if n == 0 {
        return None;
    }
    if v == 0 || n == 1 || v == 1 {
        return Some(v);
    }
    let above = |base: u128| base.checked_pow(n).is_none_or(|power| power > v);
    let mut low: u128 = 1;
    let mut high: u128 = 2;
    while !above(high) {
        low = high;
        high = high.saturating_mul(2);
    }
    while low < high {
        let mid = low + (high - low) / 2 + 1;
        if above(mid) {
            high = mid - 1;
        } else {
            low = mid;
        }
    }
    Some(low)
}

/// `n!` on floats, used once the exact `i128` path overflows.
pub fn factorial_float(n: f64) -> f64 {
    let mut acc = 1.0_f64;
    let mut k = 2.0_f64;
    while k <= n {
        acc *= k;
        k += 1.0;
    }
    acc
}
