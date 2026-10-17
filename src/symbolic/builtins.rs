//! The built-in function library.
//!
//! [`call_builtin`] dispatches on a function name and works purely on
//! [`Value`]s, so it never sees the symbolic layer. Transcendants return
//! floats; the rest keep the exactness of their arguments where they can
//! (`abs`, `floor`, `min`, `gcd`, `mod`, `fact`, …).
//!
//! [`gamma`] and [`erf`] are local approximations because `f64::tgamma` is
//! still unstable in `std`; [`erf`] is evaluated as an incomplete gamma, so it
//! is accurate to ~1e-15. [`constant_name`] and [`constant_value`] back the
//! named constants (`pi`, `e`, `tau`, `gamma`, …).

use std::cmp::Ordering;

use crate::symbolic::value::{Rat, Value, floor_mod, power_checked};

/// The canonical name of a built-in constant, if `name` is one.
/// `Pi`, `PI` and `pi` all map to `"pi"`, so the symbolic layer can print
/// the name back rather than a decimal.
pub fn constant_name(name: &str) -> Option<&'static str> {
    Some(match name {
        // The imaginary unit. Maple is case-sensitive here: `I` is the unit
        // while `i` stays an ordinary index symbol.
        "I" | "I_" | "ImaginaryUnit" => "I",
        "pi" | "Pi" | "PI" | "Pi_" => "pi",
        "e" | "E" => "e",
        "tau" | "Tau" | "Tau_" => "tau",
        "phi" | "Phi" | "Golden" | "golden" => "phi",
        "catalan" | "Catalan" => "catalan",
        "euler" | "Euler" => "euler",
        // Maple spells Euler's constant `gamma`; the Gamma *function* is the
        // separately named `GAMMA` (see [`call_builtin`]).
        "gamma" | "EulerGamma" | "eulergamma" => "gamma",
        "inf" | "Inf" | "infinity" | "Infinity" | "INF" => "infinity",
        "nan" | "NaN" | "NAN" => "nan",
        _ => return None,
    })
}

/// The [`Value`] a canonical constant name stands for.
///
/// The imaginary unit is not an IEEE double, so it gets its own answer; every
/// other constant is a plain float.
pub fn constant_symbol(canonical: &str) -> Value {
    if canonical == "I" {
        return Value::I;
    }
    Value::Float(constant_value(canonical))
}

/// The IEEE value of a canonical constant name from [`constant_name`].
pub fn constant_value(canonical: &str) -> f64 {
    match canonical {
        "pi" => std::f64::consts::PI,
        "e" => std::f64::consts::E,
        "tau" => std::f64::consts::TAU,
        "phi" => 1.618_033_988_749_895_f64,
        "catalan" => 0.915_965_594_177_219_f64,
        "euler" => 0.577_215_664_901_533_f64,
        // Euler–Mascheroni constant, as Maple's `gamma`.
        "gamma" => 0.577_215_664_901_532_9_f64,
        "infinity" => f64::INFINITY,
        _ => f64::NAN,
    }
}


/// Calls a built-in function by name.
/// Errors for an unknown name, a wrong argument count, or an unsupported
/// arity. Transcendants return floats; the rest keep the exactness of
/// their arguments where they can.
pub fn call_builtin(name: &str, args: &[Value]) -> Result<Value, String> {
    let n = args.len();
    let a = args.first().copied().unwrap_or(Value::Float(f64::NAN));
    let b = args.get(1).copied().unwrap_or(Value::Float(f64::NAN));
    let arity = |k: usize| -> Result<(), String> {
        if n == k {
            Ok(())
        } else {
            Err(format!("`{name}` expects {k} argument(s), got {n}"))
        }
    };
    // Transcendants always work on the floating-point view.
    let x = a.to_f64();
    let y = b.to_f64();

    Ok(match name {
        // Internal marker for decimal literals: always inexact.
        "__dec" => {
            arity(1)?;
            Value::from_f64(x)
        }
        // --- trigonometry -------------------------------------------------
        "sin" | "sine" => {
            arity(1)?;
            Value::from_f64(x.sin())
        }
        "cos" | "cosine" => {
            arity(1)?;
            Value::from_f64(x.cos())
        }
        "tan" | "tangent" => {
            arity(1)?;
            Value::from_f64(x.tan())
        }
        "cot" | "cotangent" => {
            arity(1)?;
            Value::from_f64(1.0 / x.tan())
        }
        "sec" | "secant" => {
            arity(1)?;
            Value::from_f64(1.0 / x.cos())
        }
        "csc" | "cosecant" => {
            arity(1)?;
            Value::from_f64(1.0 / x.sin())
        }
        "asin" | "arcsin" => {
            arity(1)?;
            Value::from_f64(x.asin())
        }
        "acos" | "arccos" => {
            arity(1)?;
            Value::from_f64(x.acos())
        }
        "atan" | "arctan" => {
            arity(1)?;
            Value::from_f64(x.atan())
        }
        "atan2" => {
            arity(2)?;
            Value::from_f64(x.atan2(y))
        }
        // --- hyperbolic ---------------------------------------------------
        "sinh" => {
            arity(1)?;
            Value::from_f64(x.sinh())
        }
        "cosh" => {
            arity(1)?;
            Value::from_f64(x.cosh())
        }
        "tanh" => {
            arity(1)?;
            Value::from_f64(x.tanh())
        }
        "asinh" | "arcsinh" => {
            arity(1)?;
            Value::from_f64(x.asinh())
        }
        "acosh" | "arccosh" => {
            arity(1)?;
            Value::from_f64(x.acosh())
        }
        "atanh" | "arctanh" => {
            arity(1)?;
            Value::from_f64(x.atanh())
        }
        // --- exponentials / logarithms ------------------------------------
        "exp" => {
            arity(1)?;
            Value::from_f64(x.exp())
        }
        "expm1" => {
            arity(1)?;
            Value::from_f64(x.exp_m1())
        }
        // `ln(x)` and `log(x)` are the natural log; `log[b](x)` — which the
        // parser flattens to two arguments — is the logarithm in base `b`.
        "ln" | "log" => match n {
            1 => Value::from_f64(x.ln()),
            2 if name == "log" => Value::from_f64(y.ln() / x.ln()),
            _ => {
                let expects = if name == "log" { "1 or 2" } else { "1" };
                return Err(format!("`{name}` expects {expects} argument(s), got {n}"));
            }
        },
        "log10" | "lg" => {
            arity(1)?;
            Value::from_f64(x.log10())
        }
        "log2" => {
            arity(1)?;
            Value::from_f64(x.log2())
        }
        // --- roots / powers -----------------------------------------------
        "sqrt" => {
            arity(1)?;
            a.sqrt()
        }
        "cbrt" => {
            arity(1)?;
            Value::from_f64(x.cbrt())
        }
        "pow" => {
            arity(2)?;
            power_checked(a, b)?
        }
        "nroot" => {
            arity(2)?;
            power_checked(a, Value::from_int(1).div(b))?
        }
        // --- rounding / misc ----------------------------------------------
        "abs" => {
            arity(1)?;
            a.abs()
        }
        "sign" | "sgn" => {
            arity(1)?;
            sign_value(a)
        }
        "floor" => {
            arity(1)?;
            Value::literal(x.floor())
        }
        "ceil" => {
            arity(1)?;
            Value::literal(x.ceil())
        }
        "round" => {
            arity(1)?;
            Value::literal(x.round())
        }
        "trunc" => {
            arity(1)?;
            Value::literal(x.trunc())
        }
        "frac" => {
            arity(1)?;
            Value::from_f64(x.fract())
        }
        "radians" => {
            arity(1)?;
            Value::from_f64(x.to_radians())
        }
        "degrees" => {
            arity(1)?;
            Value::from_f64(x.to_degrees())
        }
        "erf" => {
            arity(1)?;
            Value::from_f64(erf(x))
        }
        // Maple's Gamma function is `GAMMA`; `gamma` (bare) is Euler's
        // constant, but `gamma(x)` still reads as the function here.
        "GAMMA" | "gamma" => {
            arity(1)?;
            Value::from_f64(gamma(x))
        }
        "Beta" | "beta" => {
            arity(2)?;
            Value::from_f64(gamma(x) * gamma(y) / gamma(x + y))
        }
        // `evalf(x)` / `evalf(x, n)` force a floating-point view. `f64` caps
        // the meaningful precision at ~15–17 digits, so `n` is accepted and
        // ignored beyond that.
        "evalf" => {
            if n != 1 && n != 2 {
                return Err(format!("`evalf` expects 1 or 2 argument(s), got {n}"));
            }
            match a {
                Value::Complex(re, im) => Value::FloatComplex(re.to_f64(), im.to_f64()),
                // A complex value is already floating; `to_f64` would answer
                // `NaN` for it, which printed as `undefined`.
                Value::FloatComplex(..) => a,
                _ => Value::Float(a.to_f64()),
            }
        }
        "fact" | "factorial" => {
            arity(1)?;
            a.factorial()
        }
        "binomial" => {
            arity(2)?;
            binomial_value(a, b)
        }
        // --- multi-argument ------------------------------------------------
        "min" => fold(args, cmp_values, Ordering::Less)?,
        "max" => fold(args, cmp_values, Ordering::Greater)?,
        "hypot" => {
            arity(2)?;
            Value::from_f64(x.hypot(y))
        }
        "mod" => {
            arity(2)?;
            floor_mod(a, b)
        }
        "rem" => {
            arity(2)?;
            Value::from_f64(x % y)
        }
        // Maple's integer quotient/remainder: `iquo` truncates toward zero and
        // `irem` keeps the dividend's sign (`-7 = iquo(-7,2)*2 + irem(-7,2)`).
        "iquo" => {
            arity(2)?;
            iquo_value(a, b)
        }
        "irem" => {
            arity(2)?;
            irem_value(a, b)
        }
        "gcd" => {
            arity(2)?;
            gcd_value(a, b)
        }
        "lcm" => {
            arity(2)?;
            lcm_value(a, b)
        }
        "re" => {
            arity(1)?;
            a.re()
        }
        "im" => {
            arity(1)?;
            a.im()
        }
        _ => return Err(format!("unknown function `{name}` — try :help")),
    })
}

/// Lanczos approximation (g = 7, n = 9); accurate to ~1e-15 for `x > 0`.
///
/// `f64::tgamma` is still unstable in `std`, so the calculator ships its own.
pub fn gamma(x: f64) -> f64 {
    const COEFFS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];

    if x.is_nan() {
        return f64::NAN;
    }
    if x <= 0.0 && x.fract() == 0.0 {
        // Pole of the Gamma function.
        return f64::NAN;
    }
    if x < 0.5 {
        // Reflection: Gamma(x) = pi / (sin(pi x) * Gamma(1 - x))
        let s = (std::f64::consts::PI * x).sin();
        if s == 0.0 {
            return f64::INFINITY;
        }
        return std::f64::consts::PI / (s * gamma(1.0 - x));
    }
    let z = x - 1.0;
    let mut series = COEFFS[0];
    for (i, c) in COEFFS.iter().enumerate().skip(1) {
        series += c / (z + i as f64);
    }
    let t = z + 7.5;
    // Gamma(x) = sqrt(2*pi) * t^(x-1/2) * e^-t * A(x-1)
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(z + 0.5) * series * (-t).exp()
}

/// `ln Γ(1/2) = ln(√π)`, the constant both incomplete-gamma helpers need.
const LN_SQRT_PI: f64 = 0.572_364_942_924_700_1;

/// Error function, evaluated as the regularised lower incomplete gamma
/// `P(1/2, x²)`: a power series for small `|x|` and a continued fraction for
/// large `|x|`. Accurate to about 1e-15, far better than the old
/// Abramowitz–Stegun 7.1.26 fit (which was limited to 1.5e-7).
pub fn erf(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return x;
    }
    if x.is_infinite() {
        return x.signum();
    }
    let z = x * x;
    if z.is_infinite() {
        // `x²` overflowed — the tail of `erf` is 1 to every precision.
        return x.signum();
    }
    let tail = if z < 1.5 { gser(z) } else { 1.0 - gcf(z) };
    x.signum() * tail
}

/// `P(1/2, x)` by its convergent power series, for `x < a + 1 = 1.5`.
///
/// `P(a,x) = x^a e^-x / Γ(a) · Σ x^n / (a(a+1)…(a+n))`.
fn gser(x: f64) -> f64 {
    const A: f64 = 0.5;
    const ITMAX: usize = 500;
    const EPS: f64 = 1e-16;

    let mut ap = A;
    let mut sum = 1.0 / A;
    let mut del = sum;
    for _ in 0..ITMAX {
        ap += 1.0;
        del *= x / ap;
        sum += del;
        if del.abs() < sum.abs() * EPS {
            break;
        }
    }
    sum * (-x + A * x.ln() - LN_SQRT_PI).exp()
}

/// `Q(1/2, x) = 1 - P(1/2, x)` by its continued fraction (modified Lentz),
/// for `x >= a + 1 = 1.5`.
fn gcf(x: f64) -> f64 {
    const A: f64 = 0.5;
    const ITMAX: usize = 500;
    const EPS: f64 = 1e-16;
    const FPMIN: f64 = 1e-300;

    let mut b = x + 1.0 - A;
    let mut c = 1.0 / FPMIN;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..=ITMAX {
        let an = -(i as f64) * (i as f64 - A);
        b += 2.0;
        d = an * d + b;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = b + an / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < EPS {
            break;
        }
    }
    (-x + A * x.ln() - LN_SQRT_PI).exp() * h
}

/// Folds `args` keeping the extreme element under `cmp`.
pub fn fold(
    args: &[Value],
    cmp: fn(Value, Value) -> Ordering,
    keep: Ordering,
) -> Result<Value, String> {
    let Some((first, rest)) = args.split_first() else {
        return Err("expected at least 1 argument".to_owned());
    };
    let mut acc = *first;
    for next in rest {
        let ordering = cmp(acc, *next);
        if (keep == Ordering::Less && ordering == Ordering::Greater)
            || (keep == Ordering::Greater && ordering == Ordering::Less)
        {
            acc = *next;
        }
    }
    Ok(acc)
}

/// Orders two values, exact-first: rational cross-multiplication keeps big
/// fractions from colliding on the same `f64`.
pub fn cmp_values(a: Value, b: Value) -> Ordering {
    if let (Value::Exact(x), Value::Exact(y)) = (a, b)
        && let Some(left) = x.num.checked_mul(y.den)
        && let Some(right) = y.num.checked_mul(x.den)
    {
        return left.cmp(&right);
    }
    a.to_f64()
        .partial_cmp(&b.to_f64())
        .unwrap_or(Ordering::Equal)
}

/// `-1`, `0` or `1`, staying exact. `sign(0)` is `0`, as in Maple.
pub fn sign_value(v: Value) -> Value {
    let x = v.to_f64();
    if x.is_nan() {
        return Value::Float(f64::NAN);
    }
    if x == 0.0 {
        // Covers both `0` and `-0.0`; `f64::signum` would wrongly say `1`.
        return Value::from_int(0);
    }
    let sign = x.signum();
    if sign.is_finite() {
        #[allow(clippy::cast_possible_truncation)]
        return Value::from_int(sign as i128);
    }
    Value::Float(sign)
}

/// `binomial(n, k)` / `n choose k`: exact for integer arguments (including a
/// negative `n`, via the falling factorial), Gamma-based otherwise.
pub fn binomial_value(n: Value, k: Value) -> Value {
    if let (Value::Exact(nr), Value::Exact(kr)) = (n, k)
        && nr.den == 1
        && kr.den == 1
    {
        if kr.num < 0 {
            return Value::from_int(0);
        }
        if kr.num <= 4096
            && let Some(value) = binomial_exact(nr, kr.num)
        {
            return Value::Exact(value);
        }
    }
    let (n, k) = (n.to_f64(), k.to_f64());
    Value::from_f64(gamma(n + 1.0) / (gamma(k + 1.0) * gamma(n - k + 1.0)))
}

/// `n(n-1)…(n-k+1) / k!` on exact rationals, or `None` on `i128` overflow.
fn binomial_exact(n: Rat, k: i128) -> Option<Rat> {
    let mut numerator = Rat::from_int(1);
    let mut i = 0_i128;
    while i < k {
        numerator = numerator.mul(n.sub(Rat::from_int(i))?)?;
        i += 1;
    }
    let mut denominator = Rat::from_int(1);
    let mut j = 2_i128;
    while j <= k {
        denominator = denominator.mul(Rat::from_int(j))?;
        j += 1;
    }
    numerator.div(denominator)
}

/// `iquo(a, b)`: the quotient truncated toward zero.
pub fn iquo_value(a: Value, b: Value) -> Value {
    if let (Value::Exact(x), Value::Exact(y)) = (a, b)
        && x.den == 1
        && y.den == 1
    {
        if y.num == 0 {
            return Value::Float(f64::NAN);
        }
        return Value::from_int(x.num / y.num);
    }
    let (x, y) = (a.to_f64(), b.to_f64());
    Value::from_f64((x / y).trunc())
}

/// `irem(a, b)`: the remainder of truncated division, carrying `a`'s sign.
pub fn irem_value(a: Value, b: Value) -> Value {
    let quotient = iquo_value(a, b);
    a.sub(quotient.mul(b))
}

/// `gcd` on integers; anything non-integral falls back to the float version.
pub fn gcd_value(a: Value, b: Value) -> Value {
    if let (Value::Exact(x), Value::Exact(y)) = (a, b)
        && x.den == 1
        && y.den == 1
    {
        return Value::from_int(integer_gcd(x.num.unsigned_abs(), y.num.unsigned_abs()) as i128);
    }
    Value::from_f64(gcd(a.to_f64(), b.to_f64()))
}

/// Least common multiple, exact for integral arguments.
pub fn lcm_value(a: Value, b: Value) -> Value {
    let g = gcd_value(a, b);
    if g.to_f64() == 0.0 {
        return Value::from_int(0);
    }
    a.mul(b).abs().div(g)
}

/// Euclid on unsigned integers; `0` when either side is `0`.
pub const fn integer_gcd(mut x: u128, mut y: u128) -> u128 {
    while y != 0 {
        let t = x % y;
        x = y;
        y = t;
    }
    x
}


/// Greatest common divisor on floats, for non-integral arguments.
pub fn gcd(mut x: f64, mut y: f64) -> f64 {
    if !x.is_finite() || !y.is_finite() {
        return f64::NAN;
    }
    x = x.abs();
    y = y.abs();
    while y > 0.0 {
        let t = x % y;
        x = y;
        y = t;
    }
    x
}
