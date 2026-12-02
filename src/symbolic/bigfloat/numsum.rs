//! Numeric summation for the arbitrary-precision `evalf` path.
//!
//! Maple's `Sum` stays inert until `evalf` asks for a number. The binder is
//! read structurally here and its variable is bound to a decimal or complex
//! value, so a summation point never passes through an `f64`.

use bigdecimal::num_traits::{One, ToPrimitive, Zero};
use bigdecimal::BigDecimal;

use super::{Bindings, Calc, Cx, HpError, cos, eval, pi, sin};
use crate::dag::symbol::OpKind;
use crate::symbolic::factor;
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Rat;

/// A small integer as a decimal coefficient.
fn integer(value: i128) -> BigDecimal {
    BigDecimal::from(value)
}

/// Handles `Sum(f, x=a..b)`, `sum(...)`, and summation over `RootOf` roots.
///
/// `None` leaves other calls and malformed forms to the ordinary dispatcher.
pub(super) fn summation(
    name: &str,
    args: &[Term],
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Option<Result<Cx, HpError>> {
    if name != "Sum" && name != "sum" {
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
    let bound = &eq_args[1];

    if let Term::Call(range, bounds) = bound
        && range == ".."
        && bounds.len() == 2
    {
        return Some(range_sum(
            integrand,
            variable,
            &bounds[0],
            &bounds[1],
            calc,
            bindings,
        ));
    }
    if let Term::Call(root_name, root_args) = bound
        && root_name == "RootOf"
    {
        return Some(root_sum(integrand, variable, root_args, calc, bindings));
    }
    None
}

fn range_sum(
    integrand: &Term,
    variable: &str,
    lower: &Term,
    upper: &Term,
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Result<Cx, HpError> {
    let start = integer_endpoint(eval(lower, calc, bindings)?)?;
    if is_infinity(upper) {
        let exponent = series_exponent(integrand, variable).ok_or(HpError::Unsupported)?;
        return p_series(integrand, variable, start, exponent, calc, bindings);
    }
    let stop = integer_endpoint(eval(upper, calc, bindings)?)?;
    if stop < start {
        return Ok(Cx::zero());
    }
    if stop - start > 100_000 {
        return Err(HpError::Unsupported);
    }

    let mut point_bindings = bindings.to_vec();
    point_bindings.push((variable.to_owned(), Cx::zero()));
    let mut total = Cx::zero();
    for n in start..=stop {
        if let Some(last) = point_bindings.last_mut() {
            last.1 = Cx::real(integer(n));
        }
        total = calc.cx_add(&total, &eval(integrand, calc, &point_bindings)?);
    }
    Ok(total)
}

fn integer_endpoint(value: Cx) -> Result<i128, HpError> {
    if !value.is_real() {
        return Err(HpError::Unsupported);
    }
    value.re.to_i128().ok_or(HpError::Unsupported)
}

fn is_infinity(term: &Term) -> bool {
    match term {
        Term::Const(name) => name.eq_ignore_ascii_case("infinity"),
        Term::Var(name) => name.eq_ignore_ascii_case("infinity"),
        Term::Num(crate::symbolic::value::Value::Float(value)) => value.is_infinite(),
        _ => false,
    }
}

/// The exponent `p` when the integrand has shape `1/x^p` or `x^(-p)`.
fn series_exponent(integrand: &Term, variable: &str) -> Option<i64> {
    match integrand {
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if is_one(&args[0]) {
                denominator_exponent(&args[1], variable)
            } else {
                None
            }
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let is_variable = args[0] == Term::Var(variable.to_owned());
            match exact_integer(&args[1]) {
                Some(exponent) if is_variable && exponent < 0 => Some(-exponent),
                _ => None,
            }
        }
        _ => None,
    }
}

fn denominator_exponent(term: &Term, variable: &str) -> Option<i64> {
    match term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            (args[0] == Term::Var(variable.to_owned()))
                .then(|| exact_integer(&args[1]))
                .flatten()
                .filter(|exponent| *exponent > 0)
        }
        Term::Var(name) if name == variable => Some(1),
        _ => None,
    }
}

fn exact_integer(term: &Term) -> Option<i64> {
    match term {
        Term::Num(crate::symbolic::value::Value::Exact(r)) if r.den == 1 => {
            i64::try_from(r.num).ok()
        }
        _ => None,
    }
}

fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(crate::symbolic::value::Value::Exact(r)) if r.num == 1 && r.den == 1)
}

/// Sums `n^(-p)` from `start` to infinity.
///
/// `p = 2` is the frequently requested `zeta(2)`, which is computed from
/// `pi^2/6` so the answer stays accurate at any precision. Other exponents use
/// a finite prefix plus the Euler–Maclaurin tail, whose Bernoulli terms are
/// evaluated at the working precision.
fn p_series(
    integrand: &Term,
    variable: &str,
    start: i128,
    exponent: i64,
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Result<Cx, HpError> {
    if exponent < 2 {
        return Err(HpError::Unsupported);
    }
    let one = BigDecimal::one();
    if exponent == 2 {
        let pi = pi(calc);
        let mut value = calc.div(&calc.mul(&pi, &pi), &integer(6));
        for n in 1..start {
            value = calc.sub(&value, &calc.div(&one, &calc.mul(&integer(n), &integer(n))));
        }
        return Ok(Cx::real(value));
    }

    let cutoff = start.max(1000);
    let mut point_bindings = bindings.to_vec();
    point_bindings.push((variable.to_owned(), Cx::zero()));
    let mut total = Cx::zero();
    for n in start..cutoff {
        if let Some(last) = point_bindings.last_mut() {
            last.1 = Cx::real(integer(n));
        }
        total = calc.cx_add(&total, &eval(integrand, calc, &point_bindings)?);
    }
    let tail = euler_maclaurin_tail(cutoff, exponent, calc);
    Ok(calc.cx_add(&total, &Cx::real(tail)))
}

/// The Euler–Maclaurin approximation to `sum(n^(-exponent), n=cutoff..infinity)`.
fn euler_maclaurin_tail(cutoff: i128, exponent: i64, calc: &Calc) -> BigDecimal {
    let one = BigDecimal::one();
    let n = integer(cutoff);
    let power = usize::try_from(exponent).unwrap_or(usize::MAX);
    let denominator = integer(i128::try_from(power - 1).unwrap_or(i128::MAX));
    let integral = calc.div(&one, &calc.mul(&power_decimal(&n, power - 1, calc), &denominator));
    let leading = calc.div(
        &one,
        &calc.mul(&integer(2), &power_decimal(&n, power, calc)),
    );
    let mut tail = calc.add(&integral, &leading);

    for k in 1_usize..=6 {
        let derivative_order: usize = 2 * k - 1;
        let mut rising = BigDecimal::one();
        for offset in 0..derivative_order {
            let factor = i128::from(exponent) + i128::try_from(offset).unwrap_or(i128::MAX);
            rising = calc.mul(&rising, &integer(factor));
        }
        let mut factorial = BigDecimal::one();
        for factor in 1..=derivative_order + 1 {
            let factor = i128::try_from(factor).unwrap_or(i128::MAX);
            factorial = calc.mul(&factorial, &integer(factor));
        }
        let coefficient = calc.div(&rising, &factorial);
        let term = calc.mul(
            &calc.mul(&bernoulli(k, calc), &coefficient),
            &calc.div(
                &one,
                &power_decimal(&n, power + derivative_order, calc),
            ),
        );
        tail = calc.add(&tail, &term);
    }
    tail
}

/// `B_{2k}` for the first six even Bernoulli numbers, including the sign.
fn bernoulli(k: usize, calc: &Calc) -> BigDecimal {
    let one = BigDecimal::one();
    match k {
        1 => calc.div(&one, &integer(6)),
        2 => -calc.div(&one, &integer(30)),
        3 => calc.div(&one, &integer(42)),
        4 => -calc.div(&one, &integer(30)),
        5 => calc.div(&integer(5), &integer(66)),
        6 => -calc.div(&integer(691), &integer(2730)),
        _ => BigDecimal::zero(),
    }
}

fn power_decimal(base: &BigDecimal, exponent: usize, calc: &Calc) -> BigDecimal {
    let mut result = BigDecimal::one();
    for _ in 0..exponent {
        result = calc.mul(&result, base);
    }
    result
}

/// Sums the integrand over every root of the defining `RootOf` polynomial.
fn root_sum(
    integrand: &Term,
    variable: &str,
    root_args: &[Term],
    calc: &Calc,
    bindings: Bindings<'_>,
) -> Result<Cx, HpError> {
    let polynomial = root_args.first().ok_or(HpError::Unsupported)?;
    let polynomial_variable = root_variable(root_args).ok_or(HpError::Unsupported)?;
    let coefficients =
        factor::coefficients(polynomial, &polynomial_variable).ok_or(HpError::Unsupported)?;
    let roots = durand_kerner(&coefficients, calc)?;

    let mut point_bindings = bindings.to_vec();
    point_bindings.push((variable.to_owned(), Cx::zero()));
    let mut total = Cx::zero();
    for root in roots {
        if let Some(last) = point_bindings.last_mut() {
            last.1 = root;
        }
        total = calc.cx_add(&total, &eval(integrand, calc, &point_bindings)?);
    }
    Ok(total)
}

/// The numeric value of `RootOf(p, x)`.
///
/// The default root is the one with the largest real part, with ties broken by
/// the largest imaginary part, so `RootOf(x^2-2)` is the positive square root
/// and `RootOf(x^3-2)` is the real cube root.
pub(super) fn root_of_value(root_args: &[Term], calc: &Calc) -> Option<Result<Cx, HpError>> {
    let polynomial = root_args.first()?;
    let variable = root_variable(root_args)?;
    let coefficients = factor::coefficients(polynomial, &variable)?;
    Some(durand_kerner(&coefficients, calc).map(default_root))
}

fn default_root(mut roots: Vec<Cx>) -> Cx {
    roots.sort_by(|left, right| {
        left.re
            .cmp(&right.re)
            .then_with(|| left.im.cmp(&right.im))
    });
    roots.pop().unwrap_or_else(Cx::zero)
}

/// The polynomial variable of a `RootOf`: the explicit second argument, `_Z`
/// when present, or the first variable in the polynomial.
fn root_variable(root_args: &[Term]) -> Option<String> {
    let polynomial = root_args.first()?;
    root_args
        .get(1)
        .and_then(|term| match term {
            Term::Var(name) => Some(name.clone()),
            _ => None,
        })
        .or_else(|| mentions_variable(polynomial, "_Z").then(|| "_Z".to_owned()))
        .or_else(|| first_variable(polynomial))
}

fn mentions_variable(term: &Term, variable: &str) -> bool {
    match term {
        Term::Var(name) => name == variable,
        Term::Num(_) | Term::Const(_) => false,
        Term::Op(_, args) | Term::Call(_, args) => args
            .iter()
            .any(|arg| mentions_variable(arg, variable)),
    }
}

fn first_variable(term: &Term) -> Option<String> {
    match term {
        Term::Var(name) => Some(name.clone()),
        Term::Num(_) | Term::Const(_) => None,
        Term::Op(_, args) | Term::Call(_, args) => args.iter().find_map(first_variable),
    }
}

/// All roots of a square-free polynomial by concurrently corrected guesses.
///
/// Durand–Kerner needs only polynomial evaluation and complex arithmetic, so
/// the roots stay at the same precision as every other `evalf` calculation.
fn durand_kerner(coefficients: &[Rat], calc: &Calc) -> Result<Vec<Cx>, HpError> {
    let degree = coefficients.len().saturating_sub(1);
    if degree == 0 || degree > 12 {
        return Err(HpError::Unsupported);
    }
    let leading = rational_cx(coefficients.last().ok_or(HpError::Unsupported)?, calc);
    let angle_step = calc.div(&calc.mul(&integer(2), &pi(calc)), &integer(i128::try_from(degree).unwrap_or(1)));
    let radius = calc.div(&integer(2), &integer(5));

    let mut roots = Vec::with_capacity(degree);
    for k in 0..degree {
        let angle = calc.mul(&angle_step, &integer(i128::try_from(k).unwrap_or(0)));
        roots.push(Cx {
            re: calc.mul(&radius, &cos(&angle, calc)),
            im: calc.mul(&radius, &sin(&angle, calc)),
        });
    }

    for _ in 0..200 {
        let mut next = roots.clone();
        let mut largest = BigDecimal::zero();
        for (index, root) in roots.iter().enumerate() {
            let value = polynomial_value(root, coefficients, calc);
            let mut denominator = leading.clone();
            for (other_index, other) in roots.iter().enumerate() {
                if other_index != index {
                    denominator = calc.cx_mul(&denominator, &calc.cx_sub(root, other));
                }
            }
            let correction = calc
                .cx_div(&value, &denominator)
                .ok_or(HpError::Undefined)?;
            let updated = calc.cx_sub(root, &correction);
            let change = calc.cx_sub(&updated, root);
            let magnitude = change.re.abs().max(change.im.abs());
            if magnitude > largest {
                largest = magnitude;
            }
            next[index] = updated;
        }
        roots = next;
        if largest <= calc.epsilon() {
            break;
        }
    }
    Ok(roots)
}

fn rational_cx(value: &Rat, calc: &Calc) -> Cx {
    Cx::real(calc.div(&integer(value.num), &integer(value.den)))
}

fn polynomial_value(z: &Cx, coefficients: &[Rat], calc: &Calc) -> Cx {
    let mut value = Cx::zero();
    for coefficient in coefficients.iter().rev() {
        value = calc.cx_add(&calc.cx_mul(z, &value), &rational_cx(coefficient, calc));
    }
    value
}
