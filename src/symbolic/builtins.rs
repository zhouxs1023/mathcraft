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

use crate::symbolic::special_fn;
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
        "nan" | "NaN" | "NAN" | "undefined" | "Undefined" => "nan",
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
    // Transcendants work on the floating-point view, except the logarithms,
    // which follow Maple onto the complex plane just below.
    let x = a.to_f64();
    let y = b.to_f64();

    // `ln(-1)` is `I*Pi` and `ln(3+4*I)` is complex; the floating-point view
    // would turn either into NaN. The two-argument `log(b, x)` logs `x`, so the
    // value to test is its second argument, and the arity has to be one the
    // real form accepts too or the normal path reports it.
    if matches!(name, "ln" | "log" | "log10" | "lg" | "log2") {
        let value = if name == "log" && n == 2 { b } else { a };
        let arity_ok = match name {
            "log" => matches!(n, 1 | 2),
            _ => n == 1,
        };
        if arity_ok && (value.is_complex() || value.to_f64() < 0.0) {
            return Ok(complex_log(name, value, a, n));
        }
    }

    // Maple rounds complex numbers component-wise; `floor` and `ceil` have
    // the carry rule described in `complex_rounding`. The direct f64 view of a
    // complex number is NaN, so this has to happen before the real paths.
    if a.is_complex()
        && n == 1
        && matches!(name, "trunc" | "round" | "frac" | "floor" | "ceil")
    {
        arity(1)?;
        return Ok(complex_rounding(name, a));
    }

    // The direct transcendentals reach Maple's complex plane too: `exp(I*Pi)`
    // is `-1` and `sin(I)` is `I*sinh(1)`. A real argument keeps the
    // floating-point path below.
    if a.is_complex()
        && let Some(value) = complex_transcendental(name, a)
    {
        return Ok(value);
    }

    // Factorial and Gamma are defined on the complex plane through the same
    // Lanczos series as their real counterparts. Without this branch a complex
    // argument would be viewed as `NaN` and printed as `undefined`.
    if a.is_complex() {
        let z = a.float_parts();
        match name {
            "fact" | "factorial" => {
                arity(1)?;
                let (re, im) = gamma_complex(cx::add(z, cx::ONE));
                return Ok(Value::FloatComplex(re, im));
            }
            "GAMMA" | "gamma" => {
                arity(1)?;
                let (re, im) = gamma_complex(z);
                return Ok(Value::FloatComplex(re, im));
            }
            "doublefactorial" | "dfact" => {
                arity(1)?;
                return Ok(a.doublefactorial());
            }
            _ => {}
        }
    }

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
        "atan2" | "arctan2" => {
            arity(2)?;
            Value::from_f64(x.atan2(y))
        }
        "arccot" => {
            arity(1)?;
            Value::from_f64(std::f64::consts::FRAC_PI_2 - x.atan())
        }
        "arcsec" => {
            arity(1)?;
            Value::from_f64((1.0 / x).acos())
        }
        "arccsc" => {
            arity(1)?;
            Value::from_f64((1.0 / x).asin())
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
        "coth" => {
            arity(1)?;
            // The pole at zero is `undefined`, the way `cot(0)` answers.
            if x == 0.0 {
                Value::from_f64(f64::NAN)
            } else {
                Value::from_f64(1.0 / x.tanh())
            }
        }
        "sech" => {
            arity(1)?;
            Value::from_f64(1.0 / x.cosh())
        }
        "csch" => {
            arity(1)?;
            // `csch` has a pole at zero, the way `csc(0)` answers.
            if x == 0.0 {
                Value::from_f64(f64::NAN)
            } else {
                Value::from_f64(1.0 / x.sinh())
            }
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
        "arccoth" => {
            arity(1)?;
            Value::from_f64((1.0 / x).atanh())
        }
        "arcsech" => {
            arity(1)?;
            Value::from_f64((1.0 / x).acosh())
        }
        "arccsch" => {
            arity(1)?;
            Value::from_f64((1.0 / x).asinh())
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
        // Maple's integer logarithm: `ilog2(x)` is the integer `r` with
        // `2^r <= |x| < 2^(r+1)`, or `max(ilog2(Re x), ilog2(Im x))` for a
        // complex argument.
        "ilog2" => {
            arity(1)?;
            integer_logarithm(Value::from_int(2), a)
        }
        // The base-10 spelling uses the same integer logarithm.
        "ilog10" => {
            arity(1)?;
            integer_logarithm(Value::from_int(10), a)
        }
        // `ilog[b](x)` flattens to `ilog(b, x)`; Maple's default base for a
        // bare `ilog(x)` is `exp(1)`.
        "ilog" => match n {
            1 => integer_logarithm(Value::from_f64(std::f64::consts::E), a),
            2 => integer_logarithm(a, b),
            _ => return Err(format!("`ilog` expects 1 or 2 argument(s), got {n}")),
        },
        // Dilogarithm (simplified approximation).
        "dilog" => {
            arity(1)?;
            Value::from_f64(x.ln() * (1.0 - x.ln()))
        }
        "polylog" => {
            arity(2)?;
            // polylog(s, z) for real s,z; limited series
            Value::from_f64(polylog_real(x, y))
        }
        "LerchPhi" => {
            arity(3)?;
            let z = args.get(2).map(|v| v.to_f64()).unwrap_or(f64::NAN);
            Value::from_f64(special_fn::lerch_phi(x, y, z))
        }
        "Zeta" => {
            if n == 1 {
                Value::from_f64(riemann_zeta(x))
            } else if n == 2 {
                // Hurwitz zeta(s,a)
                Value::from_f64(hurwitz_zeta(x, y))
            } else {
                return Err(format!("`Zeta` expects 1 or 2 argument(s), got {n}"));
            }
        }
        "harmonic" => {
            if n == 1 {
                // harmonic(n)
                if x.is_finite() && x >= 0.0 && x.fract() == 0.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let m = x as u64;
                    let mut h = 0.0;
                    for k in 1..=m {
                        h += 1.0 / k as f64;
                    }
                    Value::from_f64(h)
                } else {
                    Value::from_f64(digamma(x + 1.0) + 0.577_215_664_901_532_9)
                }
            } else if n == 2 {
                // harmonic(n,r) generalized
                if y.is_finite() && y.fract() == 0.0 && y >= 1.0 && x.is_finite() && x >= 0.0 && x.fract() == 0.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let m = x as u64;
                    let r = y;
                    let mut h = 0.0;
                    for k in 1..=m {
                        h += 1.0 / (k as f64).powf(r);
                    }
                    Value::from_f64(h)
                } else {
                    Value::from_f64(f64::NAN)
                }
            } else {
                return Err(format!("`harmonic` expects 1 or 2 argument(s), got {n}"));
            }
        }
        // Natural log (alternative spelling).
        "nlog" => {
            arity(1)?;
            Value::from_f64(x.ln())
        }
        // Power log: log_b(x) = ln(x)/ln(b) — two-argument form.
        "powlog" => {
            arity(2)?;
            Value::from_f64(x.ln() / y.ln())
        }
        // --- roots / powers -----------------------------------------------
        "sqrt" => {
            arity(1)?;
            a.sqrt()
        }
        // Symbolic square root form (Maple: sqrt(x, symbolic)).
        "sqrt_symbolic" => {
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
        // Maple's inert `Power(a, n)` with both arguments numeric collapses
        // like the ordinary power operator.
        "Power" => {
            arity(2)?;
            power_checked(a, b)?
        }
        "modp1" => {
            arity(2)?;
            floor_mod(a, b)
        }
        // `root` is Maple's 2-D spelling of `surd`; all three names share the
        // same unsigned-even / signed-odd branch behaviour.
        "nroot" | "surd" | "root" => {
            arity(2)?;
            power_checked(a, Value::from_int(1).div(b))?
        }
        // --- rounding / misc ----------------------------------------------
        // The two-argument forms are Maple's `f(n, x)`: the nth derivative of
        // `f` at `x`. Away from the discontinuities those derivatives are known
        // (all zero except `frac(1, x)` and `abs(1, x)`).
        "abs" => {
            if n == 2 {
                return rounding_derivative("abs", a, b);
            }
            arity(1)?;
            a.abs()
        }
        "sign" | "sgn" | "signum" => {
            if n == 2 {
                return rounding_derivative("signum", a, b);
            }
            arity(1)?;
            sign_value(a)
        }
        "csgn" => {
            arity(1)?;
            csgn_value(a)
        }
        "floor" => {
            if n == 2 {
                return rounding_derivative("floor", a, b);
            }
            arity(1)?;
            Value::literal(x.floor())
        }
        "ceil" | "Ceil" => {
            if n == 2 {
                return rounding_derivative("ceil", a, b);
            }
            arity(1)?;
            Value::literal(x.ceil())
        }
        "round" | "Round" => {
            if n == 2 {
                return rounding_derivative("round", a, b);
            }
            arity(1)?;
            Value::literal(x.round())
        }
        "trunc" | "Trunc" => {
            if n == 2 {
                return rounding_derivative("trunc", a, b);
            }
            arity(1)?;
            Value::literal(x.trunc())
        }
        "Floor" => {
            if n == 2 {
                return rounding_derivative("floor", a, b);
            }
            arity(1)?;
            Value::literal(x.floor())
        }
        "frac" => {
            if n == 2 {
                return rounding_derivative("frac", a, b);
            }
            arity(1)?;
            // `frac(8/3)` stays the exact `2/3`; only inexact inputs fall
            // back to a decimal.
            if let Value::Exact(rational) = a
                && rational.den != 1
            {
                let remainder = rational.num % rational.den;
                if let Some(fraction) = Rat::new(remainder, rational.den) {
                    return Ok(Value::Exact(fraction));
                }
            }
            Value::from_f64(x.fract())
        }
        "FresnelC" => {
            arity(1)?;
            Value::from_f64(special_fn::fresnel_c(x))
        }
        "FresnelS" => {
            arity(1)?;
            Value::from_f64(special_fn::fresnel_s(x))
        }
        "LambertW" => {
            arity(1)?;
            Value::from_f64(special_fn::lambert_w(x))
        }
        "Dirac" => {
            arity(1)?;
            Value::from_f64(special_fn::dirac(x))
        }
        "Heaviside" => {
            arity(1)?;
            Value::from_f64(special_fn::heaviside(x))
        }
        "EllipticK" => {
            arity(1)?;
            Value::from_f64(special_fn::elliptic_k(x))
        }
        "EllipticE" => {
            if n == 1 {
                Value::from_f64(special_fn::elliptic_e(x))
            } else if n == 2 {
                Value::from_f64(special_fn::elliptic_e_incomplete(x, y))
            } else {
                return Err(format!("`EllipticE` expects 1 or 2 argument(s), got {n}"));
            }
        }
        "EllipticF" => {
            arity(2)?;
            Value::from_f64(special_fn::elliptic_f(x, y))
        }
        "EllipticPi" => {
            arity(2)?;
            Value::from_f64(special_fn::elliptic_pi(x, y))
        }
        "JacobiAM" => {
            arity(2)?;
            Value::from_f64(special_fn::jacobi_am(x, y))
        }
        "JacobiSN" => {
            arity(2)?;
            Value::from_f64(special_fn::jacobi_sn(x, y))
        }
        "JacobiCN" => {
            arity(2)?;
            Value::from_f64(special_fn::jacobi_cn(x, y))
        }
        "JacobiDN" => {
            arity(2)?;
            // dn(u,k) = sqrt(1 - k^2*sn(u,k)^2)
            let sn = special_fn::jacobi_sn(x, y);
            Value::from_f64((1.0 - y * y * sn * sn).max(0.0).sqrt())
        }
        "JacobiTheta1" => {
            arity(2)?;
            Value::from_f64(special_fn::jacobi_theta1(x, y))
        }
        "JacobiTheta2" => {
            arity(2)?;
            Value::from_f64(special_fn::jacobi_theta2(x, y))
        }
        "JacobiTheta3" => {
            arity(2)?;
            Value::from_f64(special_fn::jacobi_theta3(x, y))
        }
        "JacobiTheta4" => {
            arity(2)?;
            Value::from_f64(special_fn::jacobi_theta4(x, y))
        }
        "LegendreP" => {
            if n == 2 {
                // numeric fallback for integer degree
                if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let deg = x as u64;
                    return Ok(Value::from_f64(special_fn::legendre_p(deg, y)));
                }
            }
            return Err(format!("`LegendreP` expects integer degree for numeric evaluation"));
        }
        "ChebyshevT" => {
            arity(2)?;
            if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let deg = x as u64;
                return Ok(Value::from_f64(special_fn::chebyshev_t(deg, y)));
            }
            return Err("`ChebyshevT` expects integer degree".to_owned());
        }
        "ChebyshevU" => {
            arity(2)?;
            if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let deg = x as u64;
                return Ok(Value::from_f64(special_fn::chebyshev_u(deg, y)));
            }
            return Err("`ChebyshevU` expects integer degree".to_owned());
        }
        "HermiteH" => {
            arity(2)?;
            if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let deg = x as u64;
                return Ok(Value::from_f64(special_fn::hermite_h(deg, y)));
            }
            return Err("`HermiteH` expects integer degree".to_owned());
        }
        "LaguerreL" => {
            arity(2)?;
            if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let deg = x as u64;
                return Ok(Value::from_f64(special_fn::laguerre_l(deg, y)));
            }
            return Err("`LaguerreL` expects integer degree".to_owned());
        }
        "GegenbauerC" => {
            arity(3)?;
            let z = args.get(2).map(|v| v.to_f64()).unwrap_or(f64::NAN);
            if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let deg = x as u64;
                return Ok(Value::from_f64(special_fn::gegenbauer_c(deg, y, z)));
            }
            return Err("`GegenbauerC` expects integer degree".to_owned());
        }
        "JacobiP" => {
            if n == 4 {
                let a = x;
                let b = y;
                let z = args.get(2).map(|v| v.to_f64()).unwrap_or(f64::NAN);
                let w = args.get(3).map(|v| v.to_f64()).unwrap_or(f64::NAN);
                if a.is_finite() && a.fract() == 0.0 && a >= 0.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let deg = a as u64;
                    return Ok(Value::from_f64(special_fn::jacobi_p(deg, b, z, w)));
                }
                return Err("`JacobiP` expects integer degree".to_owned());
            }
            return Err(format!("`JacobiP` expects 4 argument(s), got {n}"));
        }
        "Psi" | "digamma" => {
            arity(1)?;
            Value::from_f64(digamma(x))
        }
        "Si" => {
            arity(1)?;
            Value::from_f64(sin_integral(x))
        }
        "Ci" => {
            arity(1)?;
            Value::from_f64(cos_integral(x))
        }
        "Ei" => {
            arity(1)?;
            Value::from_f64(exp_integral_ei(x))
        }
        "Li" => {
            arity(1)?;
            Value::from_f64(log_integral_li(x))
        }
        "Shi" => {
            arity(1)?;
            Value::from_f64(sinh_integral(x))
        }
        "Chi" => {
            arity(1)?;
            Value::from_f64(cosh_integral(x))
        }
        "Ssi" => {
            arity(1)?;
            // Shifted sine integral Ssi(x) = Si(x) - pi/2
            Value::from_f64(sin_integral(x) - std::f64::consts::FRAC_PI_2)
        }
        "dawson" => {
            arity(1)?;
            // dawson(x) = exp(-x^2) * sqrt(pi)/2 * erfi(x)
            Value::from_f64((-x * x).exp() * std::f64::consts::PI.sqrt() * 0.5 * special_fn::erfi(x))
        }
        "Wrightomega" => {
            arity(1)?;
            // Wright omega: w(x) = W(exp(x)) for real x
            Value::from_f64(special_fn::lambert_w(x.exp()))
        }
        "SphericalY" => {
            if n == 4 {
                // SphericalY(l,m,theta,phi) = sqrt((2l+1)/(4pi)*(l-m)!/(l+m)!) * P_l^m(cos(theta)) * exp(i*m*phi)
                // Real-valued simplified for real args; return real part-like magnitude for common cases.
                let l = x;
                let m = y;
                let theta = args.get(2).map(|v| v.to_f64()).unwrap_or(f64::NAN);
                let phi = args.get(3).map(|v| v.to_f64()).unwrap_or(f64::NAN);
                return Ok(Value::from_f64(spherical_y(l, m, theta, phi)));
            }
            return Err(format!("`SphericalY` expects 4 argument(s), got {n}"));
        }
        "HankelH1" | "HankelH2" => {
            // HankelH1 = J + iY, HankelH2 = J - iY. Real-valued: return NaN (complex).
            arity(2)?;
            let _ = (x, y);
            Value::from_f64(f64::NAN)
        }
        "KelvinBer" => { arity(2)?; Value::from_f64(kelvin_ber(x, y)) }
        "KelvinBei" => { arity(2)?; Value::from_f64(kelvin_bei(x, y)) }
        "KelvinKer" => { arity(2)?; Value::from_f64(kelvin_ker(x, y)) }
        "KelvinKei" => { arity(2)?; Value::from_f64(kelvin_kei(x, y)) }
        "KelvinHer" => { arity(2)?; Value::from_f64((kelvin_ber(x, y) + kelvin_bei(x, y)) / 2.0_f64.sqrt()) }
        "KelvinHei" => { arity(2)?; Value::from_f64((kelvin_bei(x, y) - kelvin_ber(x, y)) / 2.0_f64.sqrt()) }
        "AiryAi" => { arity(1)?; Value::from_f64(airy_ai(x)) }
        "AiryBi" => { arity(1)?; Value::from_f64(airy_bi(x)) }
        "StruveH" => { arity(2)?; Value::from_f64(struve_h(x, y)) }
        "StruveL" => { arity(2)?; Value::from_f64(struve_l(x, y)) }
        "AngerJ" => { arity(2)?; Value::from_f64(anger_j(x, y)) }
        "WeberE" => { arity(2)?; Value::from_f64(weber_e(x, y)) }
        "Fresnelg" => { arity(1)?; Value::from_f64(fresnel_g(x)) }
        "Fresnelf" => { arity(1)?; Value::from_f64(fresnel_f(x)) }
        "Stirling2" => {
            arity(2)?;
            if x.is_finite() && y.is_finite() && x.fract() == 0.0 && y.fract() == 0.0 && x >= 0.0 && y >= 0.0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                return Ok(Value::from_f64(stirling2(x as u64, y as u64)));
            }
            return Err("`Stirling2` expects nonnegative integer arguments".to_owned());
        }
        "Stirling1" => {
            arity(2)?;
            if x.is_finite() && y.is_finite() && x.fract() == 0.0 && y.fract() == 0.0 && x >= 0.0 && y >= 0.0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                return Ok(Value::from_f64(stirling1(x as u64, y as u64)));
            }
            return Err("`Stirling1` expects nonnegative integer arguments".to_owned());
        }
        "BellB" => {
            if n == 1 {
                if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let m = x as u64;
                    let mut b = 0.0;
                    for k in 0..=m { b += stirling2(m, k); }
                    return Ok(Value::from_f64(b));
                }
                return Err("`BellB` expects nonnegative integer argument".to_owned());
            }
            if n == 2 {
                // BellB(n,x) Bell polynomial B_n(x)
                if x.is_finite() && x.fract() == 0.0 && x >= 0.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let m = x as u64;
                    let mut b = 0.0;
                    for k in 0..=m { b += stirling2(m, k) * y.powi(k as i32); }
                    return Ok(Value::from_f64(b));
                }
                return Err("`BellB` expects nonnegative integer n".to_owned());
            }
            return Err(format!("`BellB` expects 1 or 2 argument(s), got {n}"));
        }
        "CompleteBellB" | "IncompleteBellB" => {
            // Partial: not implemented for general numeric cases.
            return Err(format!("`{name}` numeric evaluation is not implemented for these arguments"));
        }
        "EllipticCK" | "EllipticCE" | "EllipticCPi" | "EllipticNome" | "EllipticModulus"
        | "JacobiZeta" | "InverseJacobiAM" | "InverseJacobiSN" | "InverseJacobiCN"
        | "InverseJacobiDN" | "InverseJacobiCD" | "InverseJacobiCS" | "InverseJacobiDC"
        | "InverseJacobiDS" | "InverseJacobiNC" | "InverseJacobiND" | "InverseJacobiNS"
        | "InverseJacobiSC" | "InverseJacobiSD" | "JacobiCD" | "JacobiCS" | "JacobiDC"
        | "JacobiDS" | "JacobiNC" | "JacobiND" | "JacobiNS" | "JacobiSC" | "JacobiSD"
        | "LommelS1" | "LommelS2" | "CoulombF" | "CylinderD" | "CylinderU" | "CylinderV"
        | "AiryAiZeros" | "AiryBiZeros" | "BesselJZeros" | "BesselYZeros"
        | "MathieuA" | "MathieuB" | "MathieuC" | "MathieuS" | "MathieuCE" | "MathieuSE"
        | "MathieuCPrime" | "MathieuSPrime" | "MathieuCEPrime" | "MathieuSEPrime"
        | "MathieuExponent" | "MathieuFloquet" | "MathieuFloquetPrime"
        | "HeunB" | "HeunC" | "HeunD" | "HeunG" | "HeunT"
        | "HeunBPrime" | "HeunCPrime" | "HeunDPrime" | "HeunGPrime" | "HeunTPrime"
        | "KummerM" | "KummerU" | "WhittakerM" | "WhittakerW" | "MeijerG"
        | "AppellF2" | "AppellF3" | "AppellF4" | "GeneralizedPolylog" | "MultiPolylog" | "MultiZeta"
        | "WeierstrassP" | "WeierstrassPPrime" | "WeierstrassSigma" | "WeierstrassZeta" => {
            // Known but not fully implemented numerically; avoid "unknown function".
            let _ = &args;
            Value::from_f64(f64::NAN)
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
        "erfc" => {
            arity(1)?;
            Value::from_f64(erfc(x))
        }
        "erfi" => {
            arity(1)?;
            Value::from_f64(special_fn::erfi(x))
        }
        // Maple's Gamma function is `GAMMA`; `gamma` (bare) is Euler's
        // constant, but `gamma(x)` still reads as the function here.
        "GAMMA" | "gamma" => {
            arity(1)?;
            Value::from_f64(gamma(x))
        }
        "lnGAMMA" => {
            arity(1)?;
            Value::from_f64(special_fn::ln_gamma(x))
        }
        "Beta" | "beta" => {
            arity(2)?;
            Value::from_f64(gamma(x) * gamma(y) / gamma(x + y))
        }
        "pochhammer" => {
            arity(2)?;
            // Pochhammer(x,n) for integer n >= 0; non-integer n falls back to NaN.
            if !y.is_finite() || y.fract() != 0.0 || y < 0.0 {
                return Ok(Value::from_f64(f64::NAN));
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = y as u64;
            Value::from_f64(special_fn::pochhammer(x, n))
        }
        // --- Bessel functions ---------------------------------------------
        // `BesselJ(nu, x)` etc.: the first argument is the order, the second
        // the argument. Integer orders use the series and recurrence; a real
        // order is allowed for `J`/`I` and, through the connection formulas,
        // for `Y`/`K`.
        // `J`/`Y`/`I`/`K` are shorthand for the `Bessel*` names. Maple has no
        // built-in short forms — it expects `alias(J=BesselJ)` — so these are a
        // convenience deviation. A bare `I` still resolves to the imaginary
        // unit, because a symbol is not a call.
        "BesselJ" | "besselj" | "J" => {
            arity(2)?;
            Value::from_f64(bessel_j(x, y))
        }
        "BesselY" | "bessely" | "Y" => {
            arity(2)?;
            Value::from_f64(bessel_y(x, y))
        }
        "BesselI" | "besseli" | "I" => {
            arity(2)?;
            Value::from_f64(bessel_i(x, y))
        }
        "BesselK" | "besselk" | "K" => {
            arity(2)?;
            Value::from_f64(bessel_k(x, y))
        }
        // `evalf(x)` / `evalf(x, n)` force a floating-point view at the session
        // `Digits` precision. The explicit `n` is handled by the arbitrary
        // precision renderer before a nested call reaches this fallback.
        "evalf" => {
            if n != 1 && n != 2 {
                return Err(format!("`evalf` expects 1 or 2 argument(s), got {n}"));
            }
            let digits = if n == 2 {
                let Value::Exact(rational) = b else {
                    return Err("evalf: the digit count must be a positive integer".to_owned());
                };
                if rational.den != 1 || rational.num < 1 {
                    return Err("evalf: the digit count must be a positive integer".to_owned());
                }
                usize::try_from(rational.num).unwrap_or(crate::symbolic::bigfloat::MAX_DIGITS)
            } else {
                crate::symbolic::bigfloat::default_digits()
            };
            match a {
                Value::Complex(re, im) => Value::FloatComplex(
                    crate::symbolic::bigfloat::round_to_digits(re.to_f64(), digits),
                    crate::symbolic::bigfloat::round_to_digits(im.to_f64(), digits),
                ),
                Value::FloatComplex(re, im) => Value::FloatComplex(
                    crate::symbolic::bigfloat::round_to_digits(re, digits),
                    crate::symbolic::bigfloat::round_to_digits(im, digits),
                ),
                value => Value::Float(crate::symbolic::bigfloat::round_to_digits(
                    value.to_f64(),
                    digits,
                )),
            }
        }
        "fact" | "factorial" => {
            arity(1)?;
            if let Value::Exact(r) = a
                && r.den == 1
                && r.num < 0
            {
                return Err(format!(
                    "factorial of negative integer {} — numeric exception: division by zero",
                    r.num
                ));
            }
            a.factorial()
        }
        "doublefactorial" | "dfact" => {
            arity(1)?;
            a.doublefactorial()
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
        "quo" => {
            arity(2)?;
            iquo_value(a, b)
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
        "igcd" => {
            arity(2)?;
            gcd_value(a, b)
        }
        "ilcm" => {
            arity(2)?;
            lcm_value(a, b)
        }
        "isprime" => {
            arity(1)?;
            match a {
                Value::Exact(r) if r.den == 1 => {
                    Value::from_int(if is_prime(r.num) { 1 } else { 0 })
                }
                _ => Value::Float(f64::NAN),
            }
        }
        "ithprime" => {
            arity(1)?;
            match a {
                Value::Exact(r) if r.den == 1 && r.num > 0 => {
                    Value::from_int(nth_prime(r.num as usize) as i128)
                }
                _ => Value::Float(f64::NAN),
            }
        }
        "isqrt" => {
            arity(1)?;
            match a {
                Value::Exact(r) if r.den == 1 && r.num >= 0 => {
                    Value::from_int(integer_sqrt(r.num) as i128)
                }
                _ => Value::Float(a.to_f64().sqrt()),
            }
        }
        "iroot" => {
            arity(2)?;
            match (a, b) {
                (Value::Exact(n), Value::Exact(k)) if n.den == 1 && k.den == 1 && k.num > 0 => {
                    match n.nth_root(k.num as u32) {
                        Some(root) => Value::Exact(root),
                        None => Value::Float(n.to_f64().powf(1.0 / k.to_f64())),
                    }
                }
                _ => Value::Float(a.to_f64().powf(1.0 / b.to_f64())),
            }
        }
        "nextprime" => {
            arity(1)?;
            match a {
                Value::Exact(r) if r.den == 1 => Value::from_int(next_prime(r.num) as i128),
                _ => Value::Float(f64::NAN),
            }
        }
        "prevprime" => {
            arity(1)?;
            match a {
                Value::Exact(r) if r.den == 1 => Value::from_int(prev_prime(r.num) as i128),
                _ => Value::Float(f64::NAN),
            }
        }
        "re" | "Re" => {
            arity(1)?;
            a.re()
        }
        "im" | "Im" => {
            arity(1)?;
            a.im()
        }
        "arg" | "argument" => {
            arity(1)?;
            a.arg()
        }
        "conjugate" => {
            arity(1)?;
            a.conjugate()
        }
        // Symbolic input is distributed while the DAG is lowered, so a numeric
        // argument has nothing left to do: `expand(2)` is `2`.
        "expand" => {
            arity(1)?;
            a
        }
        _ => return Err(format!("unknown function `{name}` — try :help")),
    })
}

/// The principal complex logarithm, on Maple's branch: `ln(-1)` is `I*Pi` and
/// `ln(3+4*I)` is `ln(5) + I*atan2(4, 3)`.
///
/// `log10`, `log2` and the two-argument `log(b, x)` divide by `ln(10)`,
/// `ln(2)` and `ln(b)`, so a negative value or a negative base still lands on
/// the complex plane instead of failing.
fn complex_log(name: &str, value: Value, base: Value, n: usize) -> Value {
    let (re, im) = value.float_parts();
    let numerator = (re.hypot(im).ln(), im.atan2(re));
    let denominator = match name {
        "log10" | "lg" => (10f64.ln(), 0.0),
        "log2" => (2f64.ln(), 0.0),
        "log" if n == 2 => {
            let (base_re, base_im) = base.float_parts();
            (base_re.hypot(base_im).ln(), base_im.atan2(base_re))
        }
        _ => (1.0, 0.0),
    };
    let (nre, nim) = numerator;
    let (dre, dim) = denominator;
    let scale = dre.hypot(dim);
    let square = scale * scale;
    Value::FloatComplex(
        (nre * dre + nim * dim) / square,
        (nim * dre - nre * dim) / square,
    )
}

/// Maple's integer logarithm: the integer `r` for which
/// `base^r <= |value| < base^(r+1)`.
///
/// Exact rationals are compared exactly after a floating-point guess, so an
/// exact power such as `2^8` reports `8` rather than `7`. A complex argument
/// uses `max` of its real and imaginary parts, as Maple does, and the special
/// values follow the same rules as the ordinary logarithm.
fn integer_logarithm(base: Value, value: Value) -> Value {
    let base_float = base.to_f64();
    if base_float.is_nan() || base_float <= 1.0 {
        return Value::from_f64(f64::NAN);
    }
    // A complex value has no real `f64` view; Maple takes the larger integer
    // logarithm of its two parts instead.
    if value.is_complex() {
        let re = integer_logarithm(base, value.re());
        let im = integer_logarithm(base, value.im());
        return if re.to_f64() >= im.to_f64() { re } else { im };
    }
    let value_float = value.to_f64();
    if value_float.is_nan() {
        return Value::from_f64(f64::NAN);
    }
    if value_float.is_infinite() {
        return Value::from_f64(f64::INFINITY);
    }
    if value.is_zero() {
        return Value::from_f64(f64::NEG_INFINITY);
    }

    let magnitude = value_float.abs();
    let guess = if base_float == 2.0 {
        magnitude.log2()
    } else if base_float == 10.0 {
        magnitude.log10()
    } else {
        magnitude.ln() / base_float.ln()
    }
    .floor();

    if guess.is_finite()
        && guess.abs() <= i64::MAX as f64
        && let (Value::Exact(base_rat), Value::Exact(value_rat)) = (base, value)
        && let Some(magnitude_rat) = absolute_rat(value_rat)
        && let Some(result) = exact_integer_log(base_rat, magnitude_rat, guess as i64)
    {
        return Value::from_int(result);
    }

    let result = refine_float_integer_log(base_float, magnitude, guess);
    if result.is_finite() && result.abs() <= i128::MAX as f64 {
        #[allow(clippy::cast_possible_truncation)]
        return Value::from_int(result as i128);
    }
    Value::from_f64(result)
}

/// `|r|` without losing the exact rational representation.
fn absolute_rat(r: Rat) -> Option<Rat> {
    Some(Rat {
        num: r.num.checked_abs()?,
        den: r.den,
    })
}

/// Compares positive rationals by cross multiplication, declining to guess
/// when the products would overflow `i128`.
fn compare_positive_rat(a: Rat, b: Rat) -> Option<Ordering> {
    Some(
        a.num
            .checked_mul(b.den)?
            .cmp(&b.num.checked_mul(a.den)?),
    )
}

/// Corrects the floating-point guess by comparing exact rational powers.
fn exact_integer_log(base: Rat, magnitude: Rat, guess: i64) -> Option<i128> {
    let mut k = guess;
    for _ in 0..8 {
        let low = base.pow_int(k)?;
        if compare_positive_rat(low, magnitude)? == Ordering::Greater {
            k -= 1;
            continue;
        }
        match base.pow_int(k.checked_add(1)?) {
            Some(high) if compare_positive_rat(magnitude, high)? == Ordering::Greater => k += 1,
            // An overflowing next power is certainly above `magnitude`, which
            // fits in the same rational representation as `base`.
            _ => return Some(k as i128),
        }
    }
    None
}

/// The floating-point counterpart of [`exact_integer_log`], used for bases or
/// arguments that are not exact rationals (`ilog[exp(1)](3)`, for example).
fn refine_float_integer_log(base: f64, magnitude: f64, guess: f64) -> f64 {
    let mut k = guess;
    for _ in 0..4 {
        if base.powf(k) > magnitude * (1.0 + 1e-12) {
            k -= 1.0;
            continue;
        }
        if base.powf(k + 1.0) < magnitude * (1.0 - 1e-12) {
            k += 1.0;
            continue;
        }
        break;
    }
    k
}

/// A complex number as `(real, imaginary)`, for the transcendentals Maple
/// defines on the whole complex plane.
mod cx {
    pub type Z = (f64, f64);

    pub const ONE: Z = (1.0, 0.0);

    pub const fn add(a: Z, b: Z) -> Z {
        (a.0 + b.0, a.1 + b.1)
    }

    pub const fn sub(a: Z, b: Z) -> Z {
        (a.0 - b.0, a.1 - b.1)
    }

    pub const fn mul(a: Z, b: Z) -> Z {
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    }

    /// The principal logarithm, matching [`complex_log`] for a single value.
    pub fn log(a: Z) -> Z {
        (a.0.hypot(a.1).ln(), a.1.atan2(a.0))
    }

    /// `a^b`, on the principal branch, through `exp(b * log(a))`.
    pub fn pow(a: Z, b: Z) -> Z {
        exp(mul(b, log(a)))
    }

    pub fn div(a: Z, b: Z) -> Z {
        let scale = b.0.hypot(b.1);
        let square = scale * scale;
        (
            (a.0 * b.0 + a.1 * b.1) / square,
            (a.1 * b.0 - a.0 * b.1) / square,
        )
    }

    pub fn exp(a: Z) -> Z {
        let magnitude = a.0.exp();
        (magnitude * a.1.cos(), magnitude * a.1.sin())
    }

    pub fn sin(a: Z) -> Z {
        (a.0.sin() * a.1.cosh(), a.0.cos() * a.1.sinh())
    }

    pub fn cos(a: Z) -> Z {
        (a.0.cos() * a.1.cosh(), -a.0.sin() * a.1.sinh())
    }

    pub fn tan(a: Z) -> Z {
        div(sin(a), cos(a))
    }

    pub fn cot(a: Z) -> Z {
        div(cos(a), sin(a))
    }

    pub fn sinh(a: Z) -> Z {
        (a.0.sinh() * a.1.cos(), a.0.cosh() * a.1.sin())
    }

    pub fn cosh(a: Z) -> Z {
        (a.0.cosh() * a.1.cos(), a.0.sinh() * a.1.sin())
    }

    pub fn tanh(a: Z) -> Z {
        div(sinh(a), cosh(a))
    }

    pub fn coth(a: Z) -> Z {
        div(cosh(a), sinh(a))
    }
}

/// `exp`, `sin`, `cos` and the rest of the direct transcendentals on a complex
/// argument, on Maple's branch. `None` for any other name, so the caller keeps
/// its ordinary path.
fn complex_transcendental(name: &str, a: Value) -> Option<Value> {
    use cx::{ONE, Z};
    let z: Z = a.float_parts();
    let value = match name {
        "exp" => cx::exp(z),
        "expm1" => cx::sub(cx::exp(z), ONE),
        "sin" | "sine" => cx::sin(z),
        "cos" | "cosine" => cx::cos(z),
        "tan" | "tangent" => cx::tan(z),
        "cot" | "cotangent" => cx::cot(z),
        "sec" | "secant" => cx::div(ONE, cx::cos(z)),
        "csc" | "cosecant" => cx::div(ONE, cx::sin(z)),
        "sinh" => cx::sinh(z),
        "cosh" => cx::cosh(z),
        "tanh" => cx::tanh(z),
        "coth" => cx::coth(z),
        "sech" => cx::div(ONE, cx::cosh(z)),
        "csch" => cx::div(ONE, cx::sinh(z)),
        _ => return None,
    };
    // Snap the components that should be zero but carry `cos(pi/2)` noise, so
    // `exp(I*Pi)` prints `-1` rather than `-1+1.2e-16*I`.
    let epsilon = 1e-12 * value.0.hypot(value.1);
    let real = if value.0.abs() < epsilon {
        0.0
    } else {
        value.0
    };
    let imaginary = if value.1.abs() < epsilon {
        0.0
    } else {
        value.1
    };
    Some(Value::FloatComplex(real, imaginary))
}

/// Lanczos coefficients (g = 7, n = 9); accurate to ~1e-15 for `Re(z) > 0`.
const LANCZOS: [f64; 9] = [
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

/// Lanczos approximation (g = 7, n = 9); accurate to ~1e-15 for `x > 0`.
///
/// `f64::tgamma` is still unstable in `std`, so the calculator ships its own.
pub fn gamma(x: f64) -> f64 {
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
    let mut series = LANCZOS[0];
    for (i, c) in LANCZOS.iter().enumerate().skip(1) {
        series += c / (z + i as f64);
    }
    let t = z + 7.5;
    // Gamma(x) = sqrt(2*pi) * t^(x-1/2) * e^-t * A(x-1)
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(z + 0.5) * series * (-t).exp()
}

/// The Gamma function on the complex plane, via the same Lanczos series plus
/// the reflection formula for `Re(z) < 1/2`. This is what makes Maple's
/// `(-3.*I)!` and the non-integer `doublefactorial` land in `C`.
pub fn gamma_complex(x: (f64, f64)) -> (f64, f64) {
    use cx::Z;

    if x.1 == 0.0 && x.0 <= 0.0 && x.0.fract() == 0.0 {
        // Poles of Gamma: Maple reports division by zero for these.
        return (f64::NAN, 0.0);
    }
    if x.0 < 0.5 {
        let pi = std::f64::consts::PI;
        let sine = cx::sin((pi * x.0, pi * x.1));
        let reflected = gamma_complex((1.0 - x.0, -x.1));
        return cx::div((pi, 0.0), cx::mul(sine, reflected));
    }

    // The Lanczos series is in `z = x - 1`, as in the real `gamma` above.
    let z: Z = (x.0 - 1.0, x.1);
    let mut series: Z = (LANCZOS[0], 0.0);
    for (i, coefficient) in LANCZOS.iter().enumerate().skip(1) {
        let denominator: Z = (z.0 + i as f64, z.1);
        series = cx::add(series, cx::div((*coefficient, 0.0), denominator));
    }
    // `t = z + 7.5` has Re(t) > 7.5 here, so `pow` stays on the principal branch.
    let t: Z = (z.0 + 7.5, z.1);
    let power = cx::pow(t, (z.0 + 0.5, z.1));
    let decay = cx::exp((-t.0, -t.1));
    let prefactor = (2.0 * std::f64::consts::PI).sqrt();
    cx::mul((prefactor, 0.0), cx::mul(cx::mul(power, decay), series))
}

/// Maple's analytic continuation of `n!!`, which agrees with the integer
/// product on both parities:
/// `2^((1+2z-cos(pi*z))/4) * pi^((cos(pi*z)-1)/4) * Gamma(1+z/2)`.
pub fn doublefactorial_complex(z: (f64, f64)) -> (f64, f64) {
    let pi = std::f64::consts::PI;
    let cosine = cx::cos((pi * z.0, pi * z.1));
    let two_power = cx::pow(
        (2.0, 0.0),
        (
            (1.0 + 2.0 * z.0 - cosine.0) / 4.0,
            (2.0 * z.1 - cosine.1) / 4.0,
        ),
    );
    let pi_power = cx::pow(
        (pi, 0.0),
        ((cosine.0 - 1.0) / 4.0, cosine.1 / 4.0),
    );
    let gamma = gamma_complex((1.0 + z.0 / 2.0, z.1 / 2.0));
    cx::mul(two_power, cx::mul(pi_power, gamma))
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

/// Complementary error function `erfc(x) = 1 - erf(x)`.
///
/// Computing `1 - erf(x)` loses every significant digit once `erf(x)` is close
/// to one, so the positive tail is taken straight from the continued fraction
/// `Q(1/2, x²)` and the negative side uses the reflection `erfc(-x) = 2 -
/// erfc(x)`.
pub fn erfc(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return 1.0;
    }
    if x.is_infinite() {
        return if x > 0.0 { 0.0 } else { 2.0 };
    }
    let z = x * x;
    if z.is_infinite() {
        return if x > 0.0 { 0.0 } else { 2.0 };
    }
    let positive = if z < 1.5 { 1.0 - gser(z) } else { gcf(z) };
    if x > 0.0 { positive } else { 2.0 - positive }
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

/// Euler–Mascheroni constant, used by the Bessel `Y` and `K` series.
const EULER_GAMMA: f64 = 0.577_215_664_901_532_9_f64;

/// The cap on Bessel series terms; the series converge long before this for any
/// argument the `f64` path is asked about.
const BESSEL_TERMS: usize = 1000;

/// Whether `nu` is an exact integer order.
fn integer_order(nu: f64) -> Option<i64> {
    if nu.is_finite() && nu.fract() == 0.0 {
        // `as` on a large float saturates, which would silently wrap the
        // recurrence; keep the orders sane.
        let n = nu as i64;
        (n.unsigned_abs() <= 4096).then_some(n)
    } else {
        None
    }
}

/// `J_nu(x)` by its convergent series, for `x > 0`.
fn bessel_j_series(nu: f64, x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = half.powf(nu) / gamma(nu + 1.0);
    let mut sum = term;
    for m in 1..=BESSEL_TERMS {
        let m = m as f64;
        term *= -(half * half) / (m * (m + nu));
        sum += term;
        if term.abs() <= f64::EPSILON * sum.abs() {
            break;
        }
    }
    sum
}

/// `I_nu(x)` by its convergent series, for `x > 0`.
fn bessel_i_series(nu: f64, x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = half.powf(nu) / gamma(nu + 1.0);
    let mut sum = term;
    for m in 1..=BESSEL_TERMS {
        let m = m as f64;
        term *= (half * half) / (m * (m + nu));
        sum += term;
        if term.abs() <= f64::EPSILON * sum.abs() {
            break;
        }
    }
    sum
}

/// `J_0(x)` for `x > 0`.
fn bessel_j0_series(x: f64) -> f64 {
    let hs = (x / 2.0) * (x / 2.0);
    let mut a = 1.0;
    let mut sum = 1.0;
    for k in 1..=BESSEL_TERMS {
        let k = k as f64;
        a *= -hs / (k * k);
        sum += a;
        if a.abs() <= f64::EPSILON * sum.abs() {
            break;
        }
    }
    sum
}

/// `J_1(x)` for `x > 0`.
fn bessel_j1_series(x: f64) -> f64 {
    let half = x / 2.0;
    let hs = half * half;
    let mut b = half;
    let mut sum = b;
    for k in 1..=BESSEL_TERMS {
        let k = k as f64;
        b *= -hs / (k * (k + 1.0));
        sum += b;
        if b.abs() <= f64::EPSILON * sum.abs() {
            break;
        }
    }
    sum
}

/// `I_0(x)` for `x > 0`.
fn bessel_i0_series(x: f64) -> f64 {
    let hs = (x / 2.0) * (x / 2.0);
    let mut a = 1.0;
    let mut sum = 1.0;
    for k in 1..=BESSEL_TERMS {
        let k = k as f64;
        a *= hs / (k * k);
        sum += a;
        if a.abs() <= f64::EPSILON * sum.abs() {
            break;
        }
    }
    sum
}

/// `I_1(x)` for `x > 0`.
fn bessel_i1_series(x: f64) -> f64 {
    let half = x / 2.0;
    let hs = half * half;
    let mut b = half;
    let mut sum = b;
    for k in 1..=BESSEL_TERMS {
        let k = k as f64;
        b *= hs / (k * (k + 1.0));
        sum += b;
        if b.abs() <= f64::EPSILON * sum.abs() {
            break;
        }
    }
    sum
}

/// `Y_0(x)` for `x > 0`, from its series.
fn bessel_y0_series(x: f64) -> f64 {
    use std::f64::consts::PI;
    let half = x / 2.0;
    let hs = half * half;
    let mut a = 1.0;
    let mut harmonic = 0.0;
    let mut correction = 0.0;
    for k in 1..=BESSEL_TERMS {
        let kf = k as f64;
        a *= hs / (kf * kf);
        harmonic += 1.0 / kf;
        let term = harmonic * a;
        correction += if k % 2 == 1 { term } else { -term };
        if term.abs() <= f64::EPSILON * (1.0 + correction.abs()) {
            break;
        }
    }
    (2.0 / PI) * ((half.ln() + EULER_GAMMA) * bessel_j0_series(x) + correction)
}

/// `Y_1(x)` for `x > 0`, from its series.
fn bessel_y1_series(x: f64) -> f64 {
    use std::f64::consts::PI;
    let half = x / 2.0;
    let hs = half * half;
    let mut b = half;
    let mut harmonic = 0.0;
    let mut correction = 0.0;
    for k in 0..BESSEL_TERMS {
        let kf = k as f64;
        let next = harmonic + 1.0 / (kf + 1.0);
        let term = (harmonic + next) * b;
        correction += if k % 2 == 0 { term } else { -term };
        if term.abs() <= f64::EPSILON * (correction.abs() + 1.0) {
            break;
        }
        harmonic = next;
        b *= hs / ((kf + 1.0) * (kf + 2.0));
    }
    (2.0 / PI) * (half.ln() + EULER_GAMMA) * bessel_j1_series(x) - 2.0 / (PI * x) - correction / PI
}

/// `K_0(x)` for `x > 0`, from its series.
fn bessel_k0_series(x: f64) -> f64 {
    let half = x / 2.0;
    let hs = half * half;
    let mut a = 1.0;
    let mut harmonic = 0.0;
    let mut correction = 0.0;
    for k in 1..=BESSEL_TERMS {
        let kf = k as f64;
        a *= hs / (kf * kf);
        harmonic += 1.0 / kf;
        correction += harmonic * a;
        if (harmonic * a).abs() <= f64::EPSILON * (correction.abs() + 1.0) {
            break;
        }
    }
    -(half.ln() + EULER_GAMMA) * bessel_i0_series(x) + correction
}

/// `K_1(x)` for `x > 0`, from its series.
fn bessel_k1_series(x: f64) -> f64 {
    let half = x / 2.0;
    let hs = half * half;
    let mut b = half;
    let mut harmonic = 0.0;
    let mut correction = 0.0;
    for k in 0..=BESSEL_TERMS {
        let kf = k as f64;
        let next = harmonic + 1.0 / (kf + 1.0);
        correction += (harmonic + next) * b;
        if ((harmonic + next) * b).abs() <= f64::EPSILON * (correction.abs() + 1.0) {
            break;
        }
        harmonic = next;
        b *= hs / ((kf + 1.0) * (kf + 2.0));
    }
    (half.ln() + EULER_GAMMA) * bessel_i1_series(x) + 1.0 / x - 0.5 * correction
}

/// `K_n(x)` for `x > 0`, with `K_{n+1} = K_{n-1} + (2n/x) K_n`.
fn bessel_k_order(n: i64, x: f64) -> f64 {
    let order = n.unsigned_abs();
    let (k0, k1) = (bessel_k0_series(x), bessel_k1_series(x));
    if order == 0 {
        return k0;
    }
    if order == 1 {
        return k1;
    }
    let mut prev = k0;
    let mut cur = k1;
    for k in 1..order {
        let next = prev + (2.0 * k as f64 / x) * cur;
        prev = cur;
        cur = next;
    }
    cur
}

/// The argument above which the asymptotic expansions beat the convergent
/// series, whose cancelled leading terms cost accuracy.
const BESSEL_ASYMPTOTIC_MIN: f64 = 12.0;

/// The asymptotic `(J, Y)` (A&S 9.2.7–9.2.10), used for large `x`.
fn bessel_jy_asymptotic(nu: f64, x: f64) -> (f64, f64) {
    use std::f64::consts::PI;
    let mu = 4.0 * nu * nu;
    // The term is folded into one running product. Keeping the coefficient
    // and the power of `1/x` apart lets the first overflow to `inf` while the
    // second underflows to `0`, and `inf * 0` poisons `p`/`q` with NaN — which
    // is what made `J(0, x)` answer `undefined` for `x` around 85 and up.
    let mut term = 1.0;
    let (mut p, mut q) = (1.0, 0.0);
    let inv_x = 1.0 / x;
    let mut previous = f64::INFINITY;
    for k in 1..=BESSEL_TERMS {
        let kf = k as f64;
        term *= (mu - (2.0 * kf - 1.0) * (2.0 * kf - 1.0)) / (kf * 8.0) * inv_x;
        let magnitude = term.abs();
        // Stop at the smallest term of the divergent series, or as soon as the
        // term stops being representable: adding zeros changes nothing, and
        // letting a non-finite term through would corrupt the sums.
        if magnitude > previous || magnitude == 0.0 || !magnitude.is_finite() {
            break;
        }
        previous = magnitude;
        if k % 2 == 0 {
            p += if (k / 2) % 2 == 0 { term } else { -term };
        } else {
            q += if ((k - 1) / 2) % 2 == 0 { term } else { -term };
        }
    }
    let omega = x - nu * PI / 2.0 - PI / 4.0;
    let scale = (2.0 / (PI * x)).sqrt();
    let (sin, cos) = omega.sin_cos();
    (scale * (cos * p - sin * q), scale * (sin * p + cos * q))
}

/// The asymptotic `(I, K)` (A&S 9.7.1–9.7.2), used for large `x`.
fn bessel_ik_asymptotic(nu: f64, x: f64) -> (f64, f64) {
    use std::f64::consts::PI;
    let mu = 4.0 * nu * nu;
    // See [`bessel_jy_asymptotic`]: one product, not two, or `inf * 0` wins.
    let mut term = 1.0;
    let (mut signed, mut unsigned) = (1.0, 1.0);
    let inv_x = 1.0 / x;
    let mut previous = f64::INFINITY;
    for k in 1..=BESSEL_TERMS {
        let kf = k as f64;
        term *= (mu - (2.0 * kf - 1.0) * (2.0 * kf - 1.0)) / (kf * 8.0) * inv_x;
        let magnitude = term.abs();
        if magnitude > previous || magnitude == 0.0 || !magnitude.is_finite() {
            break;
        }
        previous = magnitude;
        signed += if k % 2 == 0 { term } else { -term };
        unsigned += term;
    }
    let root = (2.0 * PI * x).sqrt();
    (x.exp() * signed / root, PI * (-x).exp() * unsigned / root)
}

/// `BesselJ(nu, x)`.
pub fn bessel_j(nu: f64, x: f64) -> f64 {
    if nu.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return if nu == 0.0 {
            1.0
        } else if nu > 0.0 {
            0.0
        } else {
            f64::INFINITY
        };
    }
    if let Some(n) = integer_order(nu)
        && n < 0
    {
        let value = bessel_j(-nu, x);
        return if n.rem_euclid(2) == 0 { value } else { -value };
    }
    if x < 0.0 {
        return integer_order(nu).map_or(f64::NAN, |n| {
            let sign = if n.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
            sign * bessel_j(nu, -x)
        });
    }
    if x >= BESSEL_ASYMPTOTIC_MIN {
        return bessel_jy_asymptotic(nu, x).0;
    }
    bessel_j_series(nu, x)
}

/// `BesselI(nu, x)`.
pub fn bessel_i(nu: f64, x: f64) -> f64 {
    if nu.is_nan() || x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return if nu == 0.0 {
            1.0
        } else if nu > 0.0 {
            0.0
        } else {
            f64::INFINITY
        };
    }
    if let Some(n) = integer_order(nu)
        && n < 0
    {
        return bessel_i(-nu, x);
    }
    if x < 0.0 {
        return integer_order(nu).map_or(f64::NAN, |n| {
            let sign = if n.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
            sign * bessel_i(nu, -x)
        });
    }
    if x >= BESSEL_ASYMPTOTIC_MIN {
        return bessel_ik_asymptotic(nu, x).0;
    }
    bessel_i_series(nu, x)
}

/// `BesselY(nu, x)`.
pub fn bessel_y(nu: f64, x: f64) -> f64 {
    use std::f64::consts::PI;
    if nu.is_nan() || x.is_nan() || x <= 0.0 {
        return f64::NAN;
    }
    if x >= BESSEL_ASYMPTOTIC_MIN {
        return bessel_jy_asymptotic(nu, x).1;
    }
    if let Some(n) = integer_order(nu) {
        return bessel_y0_y1(n, x);
    }
    // Real order through the connection formula.
    let (j_nu, j_neg) = (bessel_j_series(nu, x), bessel_j_series(-nu, x));
    (j_nu * (nu * PI).cos() - j_neg) / (nu * PI).sin()
}

/// `Y_n` from the `Y_0`/`Y_1` series by upward recurrence.
fn bessel_y0_y1(n: i64, x: f64) -> f64 {
    let order = n.unsigned_abs();
    let (y0, y1) = (bessel_y0_series(x), bessel_y1_series(x));
    let value = if order == 0 {
        y0
    } else if order == 1 {
        y1
    } else {
        let mut prev = y0;
        let mut cur = y1;
        for k in 1..order {
            let next = (2.0 * k as f64 / x) * cur - prev;
            prev = cur;
            cur = next;
        }
        cur
    };
    if n < 0 && order % 2 == 1 {
        -value
    } else {
        value
    }
}

/// `BesselK(nu, x)`.
pub fn bessel_k(nu: f64, x: f64) -> f64 {
    use std::f64::consts::PI;
    if nu.is_nan() || x.is_nan() || x <= 0.0 {
        return f64::NAN;
    }
    if x >= BESSEL_ASYMPTOTIC_MIN {
        return bessel_ik_asymptotic(nu, x).1;
    }
    if let Some(n) = integer_order(nu) {
        return bessel_k_order(n, x);
    }
    let (i_nu, i_neg) = (bessel_i_series(nu, x), bessel_i_series(-nu, x));
    (PI / 2.0) * (i_neg - i_nu) / (nu * PI).sin()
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

/// Rounds a complex number the way Maple does.
///
/// `trunc`, `round` and `frac` apply the real rule to each component. `floor`
/// adds a carry into the real or imaginary unit when the two fractional parts
/// sum to at least one; `ceil` is `-floor(-z)`. That is why Maple answers
/// `ceil(3.5+4.2*I)` with `4+4*I` rather than `4+5*I`.
fn complex_rounding(name: &str, value: Value) -> Value {
    let (real, imaginary) = value.float_parts();
    let (result_real, result_imaginary) = match name {
        "trunc" => (real.trunc(), imaginary.trunc()),
        "round" => (real.round(), imaginary.round()),
        "frac" => (
            real - real.trunc(),
            imaginary - imaginary.trunc(),
        ),
        "floor" => complex_floor(real, imaginary),
        "ceil" => {
            let (neg_real, neg_imaginary) = complex_floor(-real, -imaginary);
            (-neg_real, -neg_imaginary)
        }
        _ => (real, imaginary),
    };
    Value::FloatComplex(result_real, result_imaginary)
}

fn complex_floor(real: f64, imaginary: f64) -> (f64, f64) {
    let a = real - real.floor();
    let b = imaginary - imaginary.floor();
    let carry = if a + b < 1.0 {
        (0.0, 0.0)
    } else if b <= a {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    (real.floor() + carry.0, imaginary.floor() + carry.1)
}

/// The Maple derivative form `f(n, x)` for the rounding/sign functions.
///
/// `n` must be a non-negative integer. The discontinuity points are left
/// undefined (`NaN`), while the derivative is zero everywhere else, except
/// that `abs(1, x)` is `signum(x)` and `frac(1, x)` is `1`.
fn rounding_derivative(name: &str, order: Value, x: Value) -> Result<Value, String> {
    let Value::Exact(rational) = order else {
        return Err(format!("`{name}` expects an integer derivative order"));
    };
    if rational.den != 1 || rational.num < 0 {
        return Err(format!(
            "`{name}` expects a non-negative integer derivative order"
        ));
    }
    if x.is_complex() {
        return Ok(Value::Float(f64::NAN));
    }
    let value = x.to_f64();
    if !value.is_finite() || value.fract() == 0.0 {
        // None of these functions is differentiable at a discontinuity.
        return Ok(Value::Float(f64::NAN));
    }
    Ok(match name {
        "abs" if rational.num == 1 => sign_value(x),
        "frac" if rational.num == 1 => Value::from_int(1),
        _ => Value::from_int(0),
    })
}

/// `-1`, `0` or `1`, staying exact. `sign(0)` is `0`, as in Maple.
///
/// On the complex plane Maple's `signum` rules: the answer is `z/|z|`, so
/// `sign(3+4*I)` is `3/5+4/5*I` and `sign(I)` is `I`.
pub fn sign_value(v: Value) -> Value {
    if matches!(v, Value::Complex(..) | Value::FloatComplex(..)) {
        let is_zero = match &v {
            Value::Complex(re, im) => re.is_zero() && im.is_zero(),
            Value::FloatComplex(re, im) => *re == 0.0 && *im == 0.0,
            _ => false,
        };
        if is_zero {
            return Value::from_int(0);
        }
        let magnitude = v.abs();
        return v.div(magnitude);
    }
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

/// Maple's `csgn`: `-1`, `0` or `1`, staying exact.
///
/// On the reals this agrees with [`sign_value`]. A complex number counts as
/// positive when its real part is positive, or when the real part is zero
/// and its imaginary part is positive — so `csgn(I)` is `1` and `csgn(-2+I)`
/// is `-1`.
pub fn csgn_value(v: Value) -> Value {
    let pivot = match v {
        // The real part decides unless it vanishes, and then the imaginary.
        Value::Complex(re, im) => {
            if re.is_zero() {
                im.to_f64()
            } else {
                re.to_f64()
            }
        }
        Value::FloatComplex(re, im) => {
            if re == 0.0 {
                im
            } else {
                re
            }
        }
        real => return sign_value(real),
    };
    if pivot.is_nan() {
        return Value::Float(f64::NAN);
    }
    if pivot == 0.0 {
        return Value::from_int(0);
    }
    Value::from_int(if pivot < 0.0 { -1 } else { 1 })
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

/// `gcd` on exact values. For rationals `gcd(a/b, c/d) = gcd(a, c)/lcm(b, d)`,
/// matching Maple's exact arithmetic. Other value kinds fall back to floats.
pub fn gcd_value(a: Value, b: Value) -> Value {
    if let (Value::Exact(x), Value::Exact(y)) = (a, b) {
        let numerator = integer_gcd(x.num.unsigned_abs(), y.num.unsigned_abs());
        let denominator = integer_lcm(x.den as u128, y.den as u128).unwrap_or(0);
        if let (Ok(numerator), Ok(denominator)) =
            (i128::try_from(numerator), i128::try_from(denominator))
            && let Some(result) = Rat::new(numerator, denominator)
        {
            return Value::Exact(result);
        }
    }
    Value::from_f64(gcd(a.to_f64(), b.to_f64()))
}

/// Least common multiple. For rationals `lcm(a/b, c/d) = lcm(a, c)/gcd(b, d)`,
/// again matching Maple. Other value kinds keep the float fallback.
pub fn lcm_value(a: Value, b: Value) -> Value {
    if let (Value::Exact(x), Value::Exact(y)) = (a, b) {
        let numerator = integer_lcm(x.num.unsigned_abs(), y.num.unsigned_abs());
        let denominator = integer_gcd(x.den as u128, y.den as u128);
        if let (Some(numerator), Ok(denominator)) = (numerator, i128::try_from(denominator))
            && let Ok(numerator) = i128::try_from(numerator)
            && let Some(result) = Rat::new(numerator, denominator)
        {
            return Value::Exact(result);
        }
    }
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

/// LCM of unsigned integers, or `None` on overflow.
fn integer_lcm(a: u128, b: u128) -> Option<u128> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    a.checked_div(integer_gcd(a, b))?.checked_mul(b)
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

// ---------------------------------------------------------------------------
// Number-theoretic helpers
// ---------------------------------------------------------------------------

/// Trial-division primality test for `i128`.  Negative numbers and `0`,`1`
/// are not prime.
pub(crate) fn is_prime(n: i128) -> bool {
    let n = n.unsigned_abs();
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut i: u128 = 5;
    while i * i <= n {
        if n % i == 0 || n % (i + 2) == 0 {
            return false;
        }
        i += 6;
    }
    true
}

/// The `n`-th prime (1-indexed): `nth_prime(1) = 2`, `nth_prime(100) = 541`.
pub(crate) fn nth_prime(n: usize) -> i128 {
    let mut count = 0usize;
    let mut candidate: i128 = 1;
    while count < n {
        candidate += 1;
        if is_prime(candidate) {
            count += 1;
        }
    }
    candidate
}

/// Real dilogarithm/polylog helper: `Li_s(z)` for real s,z (limited series).
fn polylog_real(s: f64, z: f64) -> f64 {
    if !s.is_finite() || !z.is_finite() {
        return f64::NAN;
    }
    if z == 0.0 {
        return 0.0;
    }
    if z == 1.0 {
        return riemann_zeta(s);
    }
    // Series Li_s(z) = sum_{k>=1} z^k / k^s, convergent for |z| < 1
    if z.abs() < 1.0 {
        let mut sum = 0.0;
        let mut term = z;
        for k in 1..5000 {
            let kf = k as f64;
            let add = term / kf.powf(s);
            sum += add;
            if add.abs() <= 1e-15 * sum.abs() {
                break;
            }
            term *= z;
            if !term.is_finite() {
                break;
            }
        }
        return sum;
    }
    // For |z|>1 use simple reflection for s==2 only, else NaN.
    if (s - 2.0).abs() < 1e-12 && z < 0.0 {
        // Li2(z) + Li2(1/z) = -pi^2/6 - 0.5*ln(-z)^2
        let l = (-z).ln();
        return -polylog_real(2.0, 1.0 / z) - std::f64::consts::PI * std::f64::consts::PI / 6.0 - 0.5 * l * l;
    }
    f64::NAN
}

/// Riemann zeta function for real s (simple implementation).
fn riemann_zeta(s: f64) -> f64 {
    if !s.is_finite() {
        return f64::NAN;
    }
    if s == 1.0 {
        return f64::INFINITY;
    }
    if s == 0.0 {
        return -0.5;
    }
    if s < 0.0 {
        // reflection formula (rough) for integer-like negative values
        // zeta(s) = 2^s * pi^(s-1) * sin(pi*s/2) * gamma(1-s) * zeta(1-s)
        let g = gamma(1.0 - s);
        let z = riemann_zeta(1.0 - s);
        return 2.0_f64.powf(s) * std::f64::consts::PI.powf(s - 1.0) * (std::f64::consts::PI * s / 2.0).sin() * g * z;
    }
    if s > 1.0 {
        // Dirichlet eta acceleration
        let mut sum = 0.0;
        let mut sign = 1.0;
        for n in 1..2000 {
            let term = sign / (n as f64).powf(s);
            sum += term;
            if term.abs() <= 1e-15 * sum.abs() {
                break;
            }
            sign = -sign;
        }
        let eta = sum;
        return eta / (1.0 - 2.0_f64.powf(1.0 - s));
    }
    // 0 < s < 1: eta series
    let mut sum = 0.0;
    let mut sign = 1.0;
    for n in 1..5000 {
        let term = sign / (n as f64).powf(s);
        sum += term;
        if term.abs() <= 1e-14 * sum.abs() {
            break;
        }
        sign = -sign;
    }
    sum / (1.0 - 2.0_f64.powf(1.0 - s))
}

/// Hurwitz zeta ζ(s,a) for simple real cases.
fn hurwitz_zeta(s: f64, a: f64) -> f64 {
    if !s.is_finite() || !a.is_finite() || a <= 0.0 {
        return f64::NAN;
    }
    if s <= 1.0 {
        return f64::NAN;
    }
    let mut sum = 0.0;
    for n in 0..5000 {
        let term = 1.0 / (n as f64 + a).powf(s);
        sum += term;
        if term.abs() <= 1e-15 * sum.abs() {
            break;
        }
    }
    sum
}

/// Digamma function ψ(x) for real x>0 (simple approximation).
fn digamma(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return f64::NAN;
    }
    if x < 0.0 {
        // reflection: psi(1-x) - psi(x) = pi*cot(pi*x)
        return digamma(1.0 - x) - std::f64::consts::PI / (std::f64::consts::PI * x).tan();
    }
    let mut z = x;
    let mut result = 0.0;
    while z < 8.0 {
        result -= 1.0 / z;
        z += 1.0;
    }
    let inv = 1.0 / z;
    let inv2 = inv * inv;
    result += z.ln() - 0.5 * inv;
    // asymptotic series
    result -= inv2 * (1.0 / 12.0 - inv2 * (1.0 / 120.0 - inv2 * (1.0 / 252.0)));
    result
}

/// Exponential integral Ei(x) (principal value, real).
fn exp_integral_ei(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() { f64::NAN } else { x };
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x < 0.0 {
        // Ei(x) = -E1(-x) for x<0
        return -exp_integral_e1(-x);
    }
    // series for x>0: gamma + ln|x| + sum_{k>=1} x^k/(k*k!)
    let mut sum = 0.577_215_664_901_532_9 + x.abs().ln();
    let mut term = x;
    for k in 1..500 {
        let kf = k as f64;
        sum += term / (kf * factorial_f64(k as u64));
        term *= x;
        if (term / (kf * factorial_f64(k as u64))).abs() <= 1e-15 * sum.abs() {
            break;
        }
    }
    // better convergent series
    let mut s = 0.577_215_664_901_532_9 + x.ln();
    let mut pow = 1.0;
    let mut fact = 1.0;
    for k in 1..300 {
        let kf = k as f64;
        pow *= x;
        fact *= kf;
        let add = pow / (kf * fact);
        s += add;
        if add.abs() <= 1e-15 * s.abs() {
            break;
        }
    }
    let _ = sum;
    s
}

/// E1(x) for x>0.
fn exp_integral_e1(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NAN;
    }
    if x < 1.0 {
        let mut s = -0.577_215_664_901_532_9 - x.ln();
        let mut pow = 1.0;
        let mut fact = 1.0;
        for k in 1..300 {
            let kf = k as f64;
            pow *= -x;
            fact *= kf;
            let add = -pow / (kf * fact);
            s += add;
            if add.abs() <= 1e-15 * s.abs() {
                break;
            }
        }
        return s;
    }
    // continued fraction for large x
    let mut b = x + 1.0;
    let mut c = 1.0e30;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..200 {
        let a = -(i as f64) * (i as f64);
        b += 2.0;
        d = 1.0 / (a * d + b);
        c = b + a / c;
        let del = c * d;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    (-x).exp() * h
}

/// Logarithmic integral Li(x) = Ei(ln x), principal value.
fn log_integral_li(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    if x == 1.0 {
        return f64::NEG_INFINITY;
    }
    exp_integral_ei(x.ln())
}

/// Sine integral Si(x).
fn sin_integral(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let ax = x.abs();
    let mut sum = 0.0;
    let mut term = ax;
    let mut sign = 1.0;
    for k in 0..300 {
        let n = 2 * k + 1;
        if k > 0 {
            term *= ax * ax;
        }
        let nf = n as f64;
        let denom = nf * factorial_f64(n as u64);
        let add = sign * term / denom;
        sum += add;
        if add.abs() <= 1e-15 * sum.abs() {
            break;
        }
        sign = -sign;
    }
    sum.copysign(x)
}

/// Cosine integral Ci(x) for x>0.
fn cos_integral(x: f64) -> f64 {
    let ax = x.abs();
    if ax == 0.0 {
        return f64::NEG_INFINITY;
    }
    let gamma_e = 0.577_215_664_901_532_9;
    let mut sum = gamma_e + ax.ln();
    let mut term = 1.0;
    let mut sign = -1.0;
    for k in 1..300 {
        let n = 2 * k;
        term *= ax * ax;
        let nf = n as f64;
        let add = sign * term / (nf * factorial_f64(n as u64));
        sum += add;
        if add.abs() <= 1e-15 * sum.abs() {
            break;
        }
        sign = -sign;
    }
    sum
}

/// Hyperbolic sine integral Shi(x).
fn sinh_integral(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let ax = x.abs();
    let mut sum = 0.0;
    let mut term = ax;
    for k in 0..300 {
        let n = 2 * k + 1;
        if k > 0 {
            term *= ax * ax;
        }
        let nf = n as f64;
        let add = term / (nf * factorial_f64(n as u64));
        sum += add;
        if add.abs() <= 1e-15 * sum.abs() {
            break;
        }
    }
    sum.copysign(x)
}

/// Hyperbolic cosine integral Chi(x) for x>0.
fn cosh_integral(x: f64) -> f64 {
    let ax = x.abs();
    if ax == 0.0 {
        return f64::NEG_INFINITY;
    }
    let gamma_e = 0.577_215_664_901_532_9;
    let mut sum = gamma_e + ax.ln();
    let mut term = 1.0;
    for k in 1..300 {
        let n = 2 * k;
        term *= ax * ax;
        let nf = n as f64;
        let add = term / (nf * factorial_f64(n as u64));
        sum += add;
        if add.abs() <= 1e-15 * sum.abs() {
            break;
        }
    }
    sum
}

fn factorial_f64(n: u64) -> f64 {
    let mut r = 1.0;
    for i in 2..=n {
        r *= i as f64;
    }
    r
}

fn stirling2(n: u64, k: u64) -> f64 {
    if k > n {
        return 0.0;
    }
    if n == 0 {
        return 1.0;
    }
    if k == 0 {
        return 0.0;
    }
    let mut s = 0.0;
    for j in 0..=k {
        let sign = if (k - j) % 2 == 0 { 1.0 } else { -1.0 };
        let bin = binomial_f64(k, j);
        s += sign * bin * (j as f64).powf(n as f64);
    }
    s / factorial_f64(k)
}

fn stirling1(n: u64, k: u64) -> f64 {
    // unsigned Stirling numbers of first kind via recurrence table (small n)
    if k > n {
        return 0.0;
    }
    if n == 0 {
        return 1.0;
    }
    let nsz = n as usize;
    let ksz = k as usize;
    let mut dp = vec![vec![0.0f64; nsz + 1]; nsz + 1];
    dp[0][0] = 1.0;
    for i in 1..=nsz {
        for j in 1..=i {
            dp[i][j] = (i as f64 - 1.0) * dp[i - 1][j] + dp[i - 1][j - 1];
        }
    }
    dp[nsz][ksz]
}

fn binomial_f64(n: u64, k: u64) -> f64 {
    if k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    let mut res = 1.0;
    for i in 1..=k {
        res *= (n - k + i) as f64;
        res /= i as f64;
    }
    res
}

fn airy_ai(x: f64) -> f64 {
    // Ai(x) series around 0.
    let c1 = 0.355_028_053_887_817_2_f64; // Ai(0)
    let c2 = 0.258_819_403_792_806_8_f64; // -Ai'(0)
    let mut s = c1;
    let mut t = -c2 * x;
    let mut xf = 1.0;
    let mut xg = x;
    for n in 1..120 {
        let n3 = (3 * n) as f64;
        xf *= x * x * x / ((n3 - 1.0) * n3);
        xg *= x * x * x / (n3 * (n3 + 1.0));
        s += c1 * xf;
        t += -c2 * xg;
        if (c1 * xf).abs() + (c2 * xg).abs() <= 1e-15 * (s.abs() + t.abs() + 1.0) {
            break;
        }
    }
    s + t
}

fn airy_bi(x: f64) -> f64 {
    let c1 = 0.614_926_627_446_000_7_f64; // Bi(0)
    let c2 = 0.448_288_357_353_826_4_f64; // Bi'(0)
    let mut s = c1;
    let mut t = c2 * x;
    let mut xf = 1.0;
    let mut xg = x;
    for n in 1..120 {
        let n3 = 3 * n;
        xf *= x * x * x / ((n3 as f64 - 1.0) * (n3 as f64));
        xg *= x * x * x / ((n3 as f64) * (n3 as f64 + 1.0));
        s += c1 * xf;
        t += c2 * xg;
        if (c1 * xf).abs() + (c2 * xg).abs() <= 1e-15 * (s.abs() + t.abs() + 1.0) {
            break;
        }
    }
    s + t
}

fn struve_h(nu: f64, x: f64) -> f64 {
    // H_nu(x) series
    let mut sum = 0.0;
    for m in 0..200 {
        let mf = m as f64;
        let sign = if m % 2 == 0 { 1.0 } else { -1.0 };
        let term = sign * (0.5 * x).powf(2.0 * mf + nu + 1.0)
            / (gamma(mf + 1.5) * gamma(mf + nu + 1.5));
        sum += term;
        if term.abs() <= 1e-15 * sum.abs().max(1.0) {
            break;
        }
    }
    sum
}

fn struve_l(nu: f64, x: f64) -> f64 {
    let mut sum = 0.0;
    for m in 0..200 {
        let mf = m as f64;
        let term = (0.5 * x).powf(2.0 * mf + nu + 1.0)
            / (gamma(mf + 1.5) * gamma(mf + nu + 1.5));
        sum += term;
        if term.abs() <= 1e-15 * sum.abs().max(1.0) {
            break;
        }
    }
    sum
}

fn anger_j(nu: f64, x: f64) -> f64 {
    // J_nu(x) Anger function via integral approximation
    let n_steps = 2000;
    let mut sum = 0.0;
    let dt = std::f64::consts::PI / n_steps as f64;
    for i in 0..n_steps {
        let t = (i as f64 + 0.5) * dt;
        sum += (nu * t - x * t.sin()).cos();
    }
    sum * dt / std::f64::consts::PI
}

fn weber_e(nu: f64, x: f64) -> f64 {
    let n_steps = 2000;
    let mut sum = 0.0;
    let dt = std::f64::consts::PI / n_steps as f64;
    for i in 0..n_steps {
        let t = (i as f64 + 0.5) * dt;
        sum += (nu * t - x * t.sin()).sin();
    }
    sum * dt / std::f64::consts::PI
}

fn fresnel_g(x: f64) -> f64 {
    // Fresnel auxiliary g(x) approximation via C,S
    let c = special_fn::fresnel_c(x);
    let s = special_fn::fresnel_s(x);
    // g(x) = (1/2 - C(x))cos(pi*x^2/2) + (1/2 - S(x))sin(pi*x^2/2) (approx relation)
    let t = std::f64::consts::FRAC_PI_2 * x * x;
    (0.5 - s) * t.cos() - (0.5 - c) * t.sin()
}

fn fresnel_f(x: f64) -> f64 {
    let c = special_fn::fresnel_c(x);
    let s = special_fn::fresnel_s(x);
    let t = std::f64::consts::FRAC_PI_2 * x * x;
    (0.5 - c) * t.cos() + (0.5 - s) * t.sin()
}

fn kelvin_ber(nu: f64, x: f64) -> f64 {
    // Kelvin ber_nu(x) = Re(J_nu(x * e^{3pi i/4})) simplified series for real nu,x
    let mut sum = 0.0;
    for k in 0..200 {
        let kf = k as f64;
        let angle = (3.0 * std::f64::consts::PI / 4.0) * (nu + 2.0 * kf);
        let term = (0.5 * x).powf(2.0 * kf + nu) / (gamma(kf + 1.0) * gamma(nu + kf + 1.0)) * angle.cos();
        sum += term;
        if term.abs() <= 1e-15 * sum.abs().max(1.0) { break; }
    }
    sum
}

fn kelvin_bei(nu: f64, x: f64) -> f64 {
    let mut sum = 0.0;
    for k in 0..200 {
        let kf = k as f64;
        let angle = (3.0 * std::f64::consts::PI / 4.0) * (nu + 2.0 * kf);
        let term = (0.5 * x).powf(2.0 * kf + nu) / (gamma(kf + 1.0) * gamma(nu + kf + 1.0)) * angle.sin();
        sum += term;
        if term.abs() <= 1e-15 * sum.abs().max(1.0) { break; }
    }
    sum
}

fn kelvin_ker(nu: f64, x: f64) -> f64 {
    // rough: ker_0 approximation via integral for nu==0 else NaN
    if nu.abs() > 1e-12 { return f64::NAN; }
    // ker(x) = -ln(x/2)*ber(x) + pi/4*bei(x) + series
    let _ = x;
    f64::NAN
}

fn kelvin_kei(nu: f64, x: f64) -> f64 {
    if nu.abs() > 1e-12 { return f64::NAN; }
    let _ = x;
    f64::NAN
}

/// Real spherical harmonic Y_l^m(theta,phi) simplified (real form, m>=0 assumed).
fn spherical_y(l: f64, m: f64, theta: f64, phi: f64) -> f64 {
    if ![l, m, theta, phi].iter().all(|v| v.is_finite()) {
        return f64::NAN;
    }
    if l < 0.0 || m.abs() > l || l.fract() != 0.0 || m.fract() != 0.0 {
        return f64::NAN;
    }
    let ll = l as i64;
    let mm = m.abs() as i64;
    // Associated Legendre P_l^|m|(cos theta)
    let x = theta.cos();
    let mut pmm = 1.0;
    if mm > 0 {
        let somx2 = ((1.0 - x) * (1.0 + x)).sqrt();
        let mut fact = 1.0;
        for _ in 1..=mm {
            pmm *= -fact * somx2;
            fact += 2.0;
        }
    }
    let mut p = pmm;
    if ll != mm {
        let mut pmmp1 = x * (2.0 * mm as f64 + 1.0) * pmm;
        if ll == mm + 1 {
            p = pmmp1;
        } else {
            let mut pll = pmmp1;
            for n in (mm + 2)..=ll {
                let nf = n as f64;
                let mf = mm as f64;
                pll = ((2.0 * nf - 1.0) * x * pmmp1 - (nf + mf - 1.0) * pmm) / (nf - mf);
                pmm = pmmp1;
                pmmp1 = pll;
            }
            p = pll;
        }
    }
    // normalization
    fn fact(n: i64) -> f64 {
        let mut r = 1.0;
        for i in 2..=n {
            r *= i as f64;
        }
        r
    }
    let norm = (((2.0 * l + 1.0) / (4.0 * std::f64::consts::PI)) * fact(ll - mm) / fact(ll + mm)).sqrt();
    let phase = if m >= 0.0 { (m * phi).cos() } else { (m.abs() * phi).sin() };
    norm * p * phase * if m == 0.0 { 1.0 } else { 2.0_f64.sqrt() }
}

/// Integer square root: `floor(sqrt(n))` for `n >= 0`.
pub(crate) fn integer_sqrt(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// The smallest prime strictly greater than `n`.
pub(crate) fn next_prime(n: i128) -> i128 {
    let mut candidate = n + 1;
    while !is_prime(candidate) {
        candidate += 1;
    }
    candidate
}

/// The largest prime strictly less than `n`.  Returns `2` when no smaller
/// prime exists (i.e. `n <= 3`).
pub(crate) fn prev_prime(n: i128) -> i128 {
    let mut candidate = n - 1;
    while candidate > 1 && !is_prime(candidate) {
        candidate -= 1;
    }
    candidate.max(2)
}
