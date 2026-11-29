//! Numerical derivatives for the arbitrary-precision `evalf` path.
//!
//! `fdiff` samples the function at symmetrically placed points and combines
//! them with finite-difference weights. Everything stays in [`BigDecimal`]:
//! the evaluation points are bound through [`Bindings`] before the term is
//! evaluated, so a derivative never loses digits by passing through an `f64`.
//!
//! The step is one unit in the last place of an `n`-digit float, `h =
//! 10^(1-n)`: points for an odd derivative are at `x ± h/2`, `x ± 3h/2`, …,
//! and points for an even derivative at `x`, `x ± h`, `x ± 2h`, …. An `m`-th
//! order stencil works at `(m+1)·n + 1` digits; `workprec = w` adds twice the
//! rounded `n·(w-1)` digits. These are the precision choices behind the help
//! page's large-value example, including its initially inaccurate result.

use bigdecimal::num_bigint::BigInt;
use bigdecimal::num_traits::One;
use bigdecimal::BigDecimal;

use super::{eval, Bindings, Calc, Cx, HpError, GUARD, MAX_DIGITS};
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

/// Evaluates the canonical `__fdiff` term produced by `calculus::fdiff_command`.
///
/// `None` means the term is not a canonical numerical derivative and should be
/// handled by the ordinary dispatcher.
pub(super) fn derivative(args: &[Term], outer: &Calc) -> Option<Result<Cx, HpError>> {
    let [expression, Term::Call(variable_name, variable_terms), Term::Call(binding_name, binding_terms), workprec, _] =
        args
    else {
        return None;
    };
    if variable_name != "list" || binding_name != "list" {
        return None;
    }

    let result = (|| -> Result<Cx, HpError> {
        let mut variables = Vec::new();
        for term in variable_terms {
            let Term::Var(name) = term else {
                return Err(HpError::Unsupported);
            };
            variables.push(name.clone());
        }
        if variables.is_empty() {
            return Err(HpError::Unsupported);
        }

        let guard = usize::try_from(GUARD).unwrap_or(usize::MAX);
        let output_digits = usize::try_from(outer.precision)
            .unwrap_or(usize::MAX)
            .saturating_sub(guard)
            .max(1);

        // Repeated differentiation variables are one stencil of the combined
        // order, not several independent shifts of the same point.
        let mut orders: Vec<(String, usize)> = Vec::new();
        for variable in variables {
            if let Some(entry) = orders.iter_mut().find(|(name, _)| name == &variable) {
                entry.1 = entry.1.saturating_add(1);
            } else {
                orders.push((variable, 1));
            }
        }
        let total_order: usize = orders.iter().map(|(_, order)| *order).sum();

        // The step is one unit in the last place of an `n`-digit number, so
        // each derivative order loses almost `n` digits when nearby sampled
        // values are subtracted. Maple therefore evaluates the function at
        // `(m+1)·n + 1` digits for an `m`-th derivative. `workprec = w` adds
        // twice the rounded `n·(w-1)` extra digits, as in the help page's
        // large-value example.
        let extra = workprec_extra_digits(workprec, output_digits)?;
        // The extra digits are bucketed to an even increment: the help page's
        // 1, 3 and 5 extra digits raise the working precision by 2, 4 and 6.
        let extra = extra.saturating_add(1) / 2 * 2;
        let working_digits = output_digits
            .saturating_mul(total_order.saturating_add(1))
            .saturating_add(1)
            .saturating_add(extra)
            .max(1)
            .min(MAX_DIGITS);
        let calc = Calc::new(
            u64::try_from(working_digits).unwrap_or(u64::MAX),
            working_digits,
        );

        // Evaluate the point values at the working precision, never through a
        // literal `Value::Float`.
        let mut bindings: Vec<(String, Cx)> = Vec::new();
        for term in binding_terms {
            let Term::Call(name, pair) = term else {
                return Err(HpError::Unsupported);
            };
            if name != "eq" || pair.len() != 2 {
                return Err(HpError::Unsupported);
            }
            let Term::Var(variable) = &pair[0] else {
                return Err(HpError::Unsupported);
            };
            bindings.push((variable.clone(), eval(&pair[1], &calc, &[])?));
        }

        let exponent = i64::try_from(output_digits.saturating_sub(1)).unwrap_or(i64::MAX);
        let h = BigDecimal::new(BigInt::one(), exponent);
        let half_step = calc.div(&h, &BigDecimal::from(2));
        let stencils: Vec<Vec<(BigDecimal, BigDecimal)>> = orders
            .iter()
            .map(|(_, order)| stencil(*order, &half_step, &calc))
            .collect();

        let mut indices = Vec::with_capacity(orders.len());
        for (name, _) in &orders {
            let index = bindings
                .iter()
                .position(|(bound, _)| bound == name)
                .ok_or(HpError::Unsupported)?;
            indices.push(index);
        }

        let mut total = Cx::zero();
        accumulate(
            0,
            &stencils,
            &indices,
            &bindings,
            expression,
            &calc,
            BigDecimal::one(),
            &mut total,
        )?;

        // Each stencil divides by `h^order`; as `h` is a power of ten the
        // reciprocal is an exact decimal scale.
        let power = exponent
            .checked_mul(i64::try_from(total_order).unwrap_or(i64::MAX))
            .unwrap_or(i64::MAX);
        let reciprocal_h = BigDecimal::new(BigInt::one(), -power);
        Ok(calc.cx_scale(&reciprocal_h, &total))
    })();
    Some(result)
}

/// Whole extra working digits requested by `workprec = w`, namely the nearest
/// integer to `digits·(w-1)`. The help page describes `1.1`, `1.3` and `1.5`
/// as adding 1, 3 and 5 digits at `Digits = 10`. Exact rational options stay
/// exact; a float option is already approximate and only needs a float round.
fn workprec_extra_digits(term: &Term, digits: usize) -> Result<usize, HpError> {
    match term {
        Term::Num(Value::Exact(r)) if r.den > 0 && r.num > r.den => {
            let count = i128::try_from(digits).map_err(|_| HpError::Unsupported)?;
            let numerator = (r.num - r.den)
                .checked_mul(count)
                .and_then(|value| value.checked_add(r.den / 2))
                .ok_or(HpError::Unsupported)?;
            usize::try_from(numerator / r.den).map_err(|_| HpError::Unsupported)
        }
        Term::Num(Value::Float(n)) if n.is_finite() && *n > 1.0 => {
            let extra = ((*n - 1.0) * digits as f64).round();
            if extra < 0.0 || extra > usize::MAX as f64 {
                return Err(HpError::Unsupported);
            }
            Ok(extra as usize)
        }
        // The default and any implicit `workprec = 1` add nothing.
        Term::Num(_) => Ok(0),
        _ => Err(HpError::Unsupported),
    }
}

/// The symmetric stencil for one derivative order. The weight at offset
/// `j·(h/2)` is `(-1)^((m-j)/2)·C(m, (m-j)/2)`, with `j = -m, -m+2, …, m`.
fn stencil(order: usize, half_step: &BigDecimal, calc: &Calc) -> Vec<(BigDecimal, BigDecimal)> {
    let mut result = Vec::with_capacity(order + 1);
    for k in 0..=order {
        let offset_index = 2 * k as i64 - i64::try_from(order).unwrap_or(i64::MAX);
        let offset = calc.mul(half_step, &BigDecimal::from(offset_index));
        let mut coefficient: u128 = 1;
        for i in 0..k {
            let factor = u128::try_from(order - i).unwrap_or(u128::MAX);
            let divisor = u128::try_from(i + 1).unwrap_or(u128::MAX);
            coefficient = coefficient.saturating_mul(factor) / divisor.max(1);
        }
        let signed = if (order - k) % 2 == 0 {
            BigDecimal::from(coefficient)
        } else {
            -BigDecimal::from(coefficient)
        };
        result.push((offset, signed));
    }
    result
}

#[allow(clippy::too_many_arguments)]
fn accumulate(
    depth: usize,
    stencils: &[Vec<(BigDecimal, BigDecimal)>],
    indices: &[usize],
    bindings: Bindings<'_>,
    expression: &Term,
    calc: &Calc,
    coefficient: BigDecimal,
    total: &mut Cx,
) -> Result<(), HpError> {
    if depth == stencils.len() {
        let value = eval(expression, calc, bindings)?;
        *total = calc.cx_add(total, &calc.cx_scale(&coefficient, &value));
        return Ok(());
    }
    let index = indices[depth];
    let original = bindings[index].1.clone();
    let mut point_bindings = bindings.to_vec();
    for (offset, weight) in &stencils[depth] {
        point_bindings[index].1 =
            calc.cx_add(&original, &Cx::real(offset.clone()));
        accumulate(
            depth + 1,
            stencils,
            indices,
            &point_bindings,
            expression,
            calc,
            calc.mul(&coefficient, weight),
            total,
        )?;
    }
    Ok(())
}
