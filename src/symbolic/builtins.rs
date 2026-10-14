//! The built-in function library.
//!
//! [`call_builtin`] dispatches on a function name and works purely on
//! [`Value`]s, so it never sees the symbolic layer. Transcendants return
//! floats; the rest keep the exactness of their arguments where they can
//! (`abs`, `floor`, `min`, `gcd`, `mod`, `fact`, …).
//!
//! [`gamma`] and [`erf`] are local approximations because `f64::tgamma` is
//! still unstable in `std`. [`constant_name`] and [`constant_value`] back the
//! named constants (`pi`, `e`, `tau`, …).

use std::cmp::Ordering;

use crate::symbolic::value::{Value, floor_mod, power_checked};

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
        "ln" | "log" => {
            arity(1)?;
            Value::from_f64(x.ln())
        }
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
        "gamma" => {
            arity(1)?;
            Value::from_f64(gamma(x))
        }
        "fact" | "factorial" => {
            arity(1)?;
            a.factorial()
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
            a
        }
        "im" => {
            arity(1)?;
            Value::from_int(0)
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

/// Error function, Abramowitz & Stegun 7.1.26 (|error| < 1.5e-7).
pub fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736)
            * t
            + 0.254_829_592)
            * t
            * (-z * z).exp();
    sign * y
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

/// `-1`, `0` or `1`, staying exact.
pub fn sign_value(v: Value) -> Value {
    let sign = v.to_f64().signum();
    if sign.is_finite() {
        #[allow(clippy::cast_possible_truncation)]
        return Value::from_int(sign as i128);
    }
    Value::Float(sign)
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
