//! Exact values: rational arithmetic with an IEEE fallback.
//!
//! [`Value`] is what every numeric expression evaluates to. It is either an
//! exact rational ([`Rat`], `i128` numerator/denominator, always reduced) or an
//! IEEE `f64`; [`Value::add`] and friends keep the exact path whenever both
//! operands are exact and the result still fits, and fall back to floating
//! point otherwise.
//!
//! That is what makes `1/3` stay `1/3`, `2/4` reduce to `1/2`, `sqrt(4)` come
//! out as `2` and `3^40` print in full, while `1./3` (a decimal literal) and
//! `sqrt(2)` still behave like Maple floats.
//!
//! This module depends on nothing else in the calculator apart from the
//! `gamma` approximation used for non-integral factorials.

use crate::symbolic::builtins::gamma;

/// A value produced by evaluating the DAG.
///
/// [`Value::Exact`] carries a fully reduced rational, so `1/3` stays `1/3`
/// instead of decaying into `0.3333333333`. Anything irrational (or too large
/// for `i128`) degrades to [`Value::Float`], which carries the IEEE value the
/// transcendants produce — the same exact/inexact split Maple uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    /// A fully reduced rational number.
    Exact(Rat),
    /// An IEEE-754 double.
    Float(f64),
}

impl Value {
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

    /// The absolute value, staying exact.
    #[must_use]
    pub fn abs(self) -> Self {
        match self {
            Self::Exact(r) => r
                .num
                .checked_abs()
                .map_or_else(|| Self::Float(r.to_f64().abs()), |n| Self::Exact(Rat { num: n, den: r.den })),
            Self::Float(f) => Self::Float(f.abs()),
        }
    }

    /// The nearest `f64` to this rational.
    pub fn to_f64(self) -> f64 {
        match self {
            Self::Exact(r) => r.to_f64(),
            Self::Float(f) => f,
        }
    }

    /// Adds through the LCM, so `1/3 + 1/6` never forms `1/18`.
    #[must_use]
    pub fn add(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .add(b)
                .map_or_else(|| Self::Float(a.to_f64() + b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() + other.to_f64()),
        }
    }

    /// Subtracts via [`Rat::add`] and [`Rat::neg`].
    #[must_use]
    pub fn sub(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .sub(b)
                .map_or_else(|| Self::Float(a.to_f64() - b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() - other.to_f64()),
        }
    }

    /// Multiplies, or `None` on `i128` overflow.
    #[must_use]
    pub fn mul(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .mul(b)
                .map_or_else(|| Self::Float(a.to_f64() * b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() * other.to_f64()),
        }
    }

    /// Exact division, including the `1/0 → infinity` and `0/0 → undefined`
    /// fallbacks that keep the float semantics intact.
    /// Divides, or `None` for a zero divisor or an `i128` overflow.
    #[must_use]
    pub fn div(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .div(b)
                .map_or_else(|| Self::Float(a.to_f64() / b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() / other.to_f64()),
        }
    }

    /// The negated rational, or `None` when `i128::MIN` cannot be negated.
    #[must_use]
    pub fn neg(self) -> Self {
        match self {
            Self::Exact(r) => r.neg().map_or_else(|| Self::Float(-r.to_f64()), Self::Exact),
            Self::Float(f) => Self::Float(-f),
        }
    }

    /// Floored remainder — `mod(10, 3) = 1`, `mod(-10, 3) = 2`.
    #[must_use]
    pub fn floor_mod(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .floor_mod(b)
                .map_or_else(|| Self::Float(a.to_f64() % b.to_f64()), Self::Exact),
            _ => {
                let (x, y) = (self.to_f64(), other.to_f64());
                Self::Float(x - y * (x / y).floor())
            }
        }
    }

    /// `sqrt` that stays exact for perfect squares (`sqrt(4) → 2`,
    /// `sqrt(9/16) → 3/4`) and falls back to `f64` otherwise.
    #[must_use]
    pub fn sqrt(self) -> Self {
        if let Self::Exact(r) = self
            && let Some(root) = r.nth_root(2)
        {
            return Self::Exact(root);
        }
        Self::Float(self.to_f64().sqrt())
    }

    /// Factorial that stays exact while it fits in `i128` (`20!` is printed in
    /// full, like Maple), then degrades to `f64`.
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
        let x = self.to_f64();
        if x < 0.0 && x.fract() == 0.0 {
            // `(-5)!` sits on a pole of the Gamma function.
            return Self::Float(f64::NAN);
        }
        Self::Float(gamma(x + 1.0))
    }
}

/// `x^y`. Exact whenever the answer is rational: integer exponents, and
/// rational exponents whose root is exact (`4^(1/2) = 2`, `8^(1/3) = 2`).
pub fn power(base: Value, exponent: Value) -> Value {
    if let (Value::Exact(a), Value::Exact(b)) = (base, exponent) {
        if b.den == 1 && b.num.abs() <= 1_073_741_824 {
            #[allow(clippy::cast_possible_truncation)]
            let n = b.num as i64;
            if let Some(r) = a.pow_int(n) {
                return Value::Exact(r);
            }
        } else if b.den > 0 && b.den <= 1024 {
            #[allow(clippy::cast_possible_truncation)]
            let q = b.den as u32;
            if let Some(root) = a.nth_root(q) {
                #[allow(clippy::cast_possible_truncation)]
                let p = b.num as i64;
                if let Some(r) = root.pow_int(p) {
                    return Value::Exact(r);
                }
            }
        }
    }
    Value::Float(powf(base.to_f64(), exponent.to_f64()))
}

/// `x^y` on raw floats: integral exponents stay exact and `(-8)^(1/3)` yields
/// the real cube root instead of `NaN`.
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
    if x < 0.0 && y.fract() != 0.0 {
        // 1/3, 1/5, ... have real roots; 1/2, 1/4, ... do not.
        let reciprocal = 1.0 / y;
        if reciprocal.fract() == 0.0 {
            return -((-x).powf(y));
        }
    }
    x.powf(y)
}

/// `x mod y` with Maple semantics (the result carries the divisor's sign).
pub fn floor_mod(x: Value, y: Value) -> Value {
    x.floor_mod(y)
}

/// A fully reduced rational number: `den > 0` and `gcd(|num|, den) == 1`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]

/// A fully reduced rational number: `den > 0`, `gcd(|num|, den) == 1`.
pub struct Rat {
    /// Numerator; the sign lives here.
    pub num: i128,
    /// Denominator, always strictly positive.
    pub den: i128,
}

impl Rat {
    const fn from_int(v: i128) -> Self {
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

    /// Builds a reduced rational, or `None` for a zero denominator / overflow.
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
        // Cross-multiply through the LCM so 1/3 + 1/6 never forms 1/18.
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
    pub fn floor_mod(self, other: Self) -> Option<Self> {
        if other.num == 0 {
            return None;
        }
        // floor(self/other) via euclidean division, so -10 mod 3 = 2.
        let numerator = self.num.checked_mul(other.den)?;
        let denominator = self.den.checked_mul(other.num)?;
        let floored = Self::from_int(numerator.div_euclid(denominator));
        self.sub(other.mul(floored)?)
    }

    /// Floored remainder, Maple-style: `mod(-10, 3) = 2`.
    pub fn pow_int(self, n: i64) -> Option<Self> {
        if n == 0 {
            return Some(Self::from_int(1));
        }
        let mut acc = Self::from_int(1);
        let mut base = self;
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
        if n < 0 {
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
        Self::new(num_root as i128, den_root as i128)
    }
}

/// Integer `n`-th root by binary search; `None` when `v` is negative.
pub fn integer_nth_root(v: u128, n: u32) -> Option<u128> {
    if n == 0 {
        return None;
    }
    if v == 0 || n == 1 || v == 1 {
        return Some(v);
    }
    let mut low: u128 = 1;
    let mut high: u128 = 1 << (127 / n + 1);
    while low < high {
        let mid = low + (high - low) / 2 + 1;
        if mid.checked_pow(n)? <= v {
            low = mid;
        } else {
            high = mid - 1;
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
