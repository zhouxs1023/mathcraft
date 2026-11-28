//! Numeric definite integration for the arbitrary-precision `evalf` path.
//!
//! Maple keeps `Int(f, x=a..b)` inert until `evalf` asks for a number. The
//! binder is read structurally here and its variable is bound to a decimal
//! node value, so the integrand never has to pass through an `f64`.

use bigdecimal::num_traits::{One, Zero};
use bigdecimal::BigDecimal;

use super::{Bindings, Calc, Cx, HpError, cos, cosh, eval, pi, sinh};
use crate::symbolic::pipeline::Term;

/// A small integer as a decimal coefficient.
fn integer(value: usize) -> BigDecimal {
    BigDecimal::from(i64::try_from(value).unwrap_or(i64::MAX))
}

/// Handles `Int(f, x=a..b)` and the leftover `int(f, x=a..b)`.
///
/// `None` leaves other calls and malformed forms to the ordinary dispatcher.
pub(super) fn integral(
    name: &str,
    args: &[Term],
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Option<Result<Cx, HpError>> {
    if name != "Int" && name != "int" {
        return None;
    }
    let [integrand, binding] = args else {
        return None;
    };
    let Term::Call(eq, eq_args) = binding else {
        return None;
    };
    if eq != "eq" || eq_args.len() != 2 {
        return None;
    }
    let Term::Var(variable) = &eq_args[0] else {
        return None;
    };
    let Term::Call(range, bounds) = &eq_args[1] else {
        return None;
    };
    if range != ".." || bounds.len() != 2 {
        return None;
    }

    Some(run(
        integrand,
        variable,
        &bounds[0],
        &bounds[1],
        calc,
        bindings,
    ))
}

fn run(
    integrand: &Term,
    variable: &str,
    lower: &Term,
    upper: &Term,
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Result<Cx, HpError> {
    let start = real_endpoint(eval(lower, calc, bindings)?)?;
    let stop = real_endpoint(eval(upper, calc, bindings)?)?;
    if start == stop {
        return Ok(Cx::zero());
    }
    let reversed = start > stop;
    let (a, b) = if reversed {
        (stop, start)
    } else {
        (start, stop)
    };

    let value = if endpoint_is_singular(integrand, variable, &a, calc, bindings)
        || endpoint_is_singular(integrand, variable, &b, calc, bindings)
    {
        tanh_sinh(&a, &b, integrand, variable, calc, bindings)?
    } else {
        gauss_legendre(&a, &b, integrand, variable, calc, bindings)?
    };
    Ok(if reversed {
        calc.cx_neg(&value)
    } else {
        value
    })
}

fn real_endpoint(value: Cx) -> Result<BigDecimal, HpError> {
    if !value.is_real() {
        return Err(HpError::Unsupported);
    }
    Ok(if value.re.is_zero() {
        BigDecimal::zero()
    } else {
        value.re
    })
}

/// Whether the integrand cannot be evaluated at an endpoint.
///
/// An algebraic singularity such as `1/sqrt(x)` makes fixed-order Gauss nodes
/// converge far too slowly; those integrals use the double-exponential rule.
fn endpoint_is_singular(
    integrand: &Term,
    variable: &str,
    endpoint: &BigDecimal,
    calc: &Calc,
    bindings: Bindings<'_>,
) -> bool {
    let mut point_bindings = bindings.to_vec();
    point_bindings.push((variable.to_owned(), Cx::real(endpoint.clone())));
    eval(integrand, calc, &point_bindings).is_err()
}

/// Gauss–Legendre quadrature on `[a, b]`.
///
/// The nodes and weights are computed once at the working precision, then a
/// handful of integrand evaluations reach the digits the caller will see.
/// That is much cheaper than refining a trapezoidal rule at every digit.
fn gauss_legendre(
    a: &BigDecimal,
    b: &BigDecimal,
    integrand: &Term,
    variable: &str,
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Result<Cx, HpError> {
    let two = BigDecimal::from(2);
    let half = calc.div(&calc.sub(b, a), &two);
    let middle = calc.div(&calc.add(a, b), &two);
    let order = if calc.precision <= 43 { 16 } else if calc.precision <= 75 { 32 } else { 64 };

    let mut point_bindings = bindings.to_vec();
    point_bindings.push((variable.to_owned(), Cx::zero()));
    let mut total = Cx::zero();

    for (root, weight) in nodes(order, calc) {
        let symmetric = if root.is_zero() {
            vec![(root, weight)]
        } else {
            vec![(root.clone(), weight.clone()), (-root, weight)]
        };
        for (x, w) in symmetric {
            let mapped = calc.add(&middle, &calc.mul(&half, &x));
            if let Some(last) = point_bindings.last_mut() {
                last.1 = Cx::real(mapped);
            }
            let value = eval(integrand, calc, &point_bindings)?;
            total = calc.cx_add(&total, &calc.cx_scale(&calc.mul(&half, &w), &value));
        }
    }
    Ok(total)
}

/// Double-exponential quadrature for integrals with an endpoint singularity.
///
/// The substitution `x = (a+b)/2 + (b-a)/2 * tanh(pi/2 * sinh(t))` clusters
/// nodes exponentially close to both endpoints, where integrable algebraic
/// singularities live. The Jacobian supplies its own weight, so no symbolic
/// rewriting of the integrand is needed.
fn tanh_sinh(
    a: &BigDecimal,
    b: &BigDecimal,
    integrand: &Term,
    variable: &str,
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Result<Cx, HpError> {
    let two = BigDecimal::from(2);
    let half = calc.div(&calc.sub(b, a), &two);
    let middle = calc.div(&calc.add(a, b), &two);
    let (denominator, range) = if calc.precision <= 43 {
        (4, 16)
    } else if calc.precision <= 75 {
        (8, 32)
    } else {
        (16, 64)
    };
    let step = calc.div(&BigDecimal::one(), &integer(denominator));
    let pi_over_two = calc.div(&pi(calc), &two);

    let mut point_bindings = bindings.to_vec();
    point_bindings.push((variable.to_owned(), Cx::zero()));
    let mut total = Cx::zero();

    for k in -(range as isize)..=range as isize {
        let magnitude = calc.mul(&step, &integer(k.unsigned_abs() as usize));
        let t = if k < 0 { -magnitude } else { magnitude };
        let u = calc.mul(&pi_over_two, &sinh(&t, calc));
        let inner_sinh = sinh(&u, calc);
        let inner_cosh = cosh(&u, calc);
        let mapped = calc.add(
            &middle,
            &calc.mul(&half, &calc.div(&inner_sinh, &inner_cosh)),
        );
        if mapped <= *a || mapped >= *b {
            continue;
        }
        let weight = calc.mul(
            &half,
            &calc.div(
                &calc.mul(&pi_over_two, &cosh(&t, calc)),
                &calc.mul(&inner_cosh, &inner_cosh),
            ),
        );
        if let Some(last) = point_bindings.last_mut() {
            last.1 = Cx::real(mapped);
        }
        let value = eval(integrand, calc, &point_bindings)?;
        total = calc.cx_add(&total, &calc.cx_scale(&weight, &value));
    }
    Ok(calc.cx_scale(&step, &total))
}

/// Positive roots of `P_order` and their Gauss–Legendre weights.
///
/// Newton's method starts from the standard cosine approximation; the
/// recurrence for Legendre polynomials and its derivative need only `+`, `-`,
/// `*`, `/` at the working precision.
fn nodes(order: usize, calc: &Calc) -> Vec<(BigDecimal, BigDecimal)> {
    let mut result = Vec::with_capacity(order / 2 + 1);
    let pi = pi(calc);
    let n = integer(order);
    for k in 1..=order.div_ceil(2) {
        let index = integer(k);
        let numerator = calc.sub(
            &index,
            &calc.div(&BigDecimal::one(), &BigDecimal::from(4)),
        );
        let denominator = calc.add(&n, &calc.div(&BigDecimal::one(), &BigDecimal::from(2)));
        let mut root = cos(&calc.div(&calc.mul(&pi, &numerator), &denominator), calc);

        for _ in 0..24 {
            let delta = correction(order, &root, calc);
            root = calc.sub(&root, &delta);
            if delta.abs() <= calc.epsilon() {
                break;
            }
        }
        let weight = weight(order, &root, calc);
        result.push((root, weight));
    }
    result
}

/// Newton correction `P_n(x) / P_n'(x)`.
fn correction(order: usize, x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let value = legendre(order, x, calc);
    let previous = legendre(order - 1, x, calc);
    let numerator = calc.sub(&calc.mul(x, &value), &previous);
    let denominator = calc.sub(&calc.mul(x, x), &BigDecimal::one());
    let derivative = calc.div(
        &calc.mul(&integer(order), &numerator),
        &denominator,
    );
    calc.div(&value, &derivative)
}

/// `2 / ((1 - x^2) * P_n'(x)^2)`.
fn weight(order: usize, x: &BigDecimal, calc: &Calc) -> BigDecimal {
    let value = legendre(order, x, calc);
    let previous = legendre(order - 1, x, calc);
    let numerator = calc.sub(&calc.mul(x, &value), &previous);
    let denominator = calc.sub(&calc.mul(x, x), &BigDecimal::one());
    let derivative = calc.div(
        &calc.mul(&integer(order), &numerator),
        &denominator,
    );
    calc.div(
        &BigDecimal::from(2),
        &calc.mul(
            &calc.sub(&BigDecimal::one(), &calc.mul(x, x)),
            &calc.mul(&derivative, &derivative),
        ),
    )
}

/// The Legendre polynomial `P_n(x)`, lowest terms first.
fn legendre(order: usize, x: &BigDecimal, calc: &Calc) -> BigDecimal {
    if order == 0 {
        return BigDecimal::one();
    }
    let mut previous = BigDecimal::one();
    let mut current = x.clone();
    for k in 1..order {
        let coefficient = calc.mul(&integer(2 * k + 1), x);
        let next = calc.div(
            &calc.sub(
                &calc.mul(&coefficient, &current),
                &calc.mul(&integer(k), &previous),
            ),
            &integer(k + 1),
        );
        previous = current;
        current = next;
    }
    current
}
