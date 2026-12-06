//! Numerical approximation commands (`numapprox`).

use crate::dag::symbol::OpKind;
use crate::symbolic::numerical::{
    as_list, build_list, build_polynomial, evaluate_at, free_variables, interval, number,
    rationalize_with, solve_linear, value_from_f64, value_of, variable, variable_interval,
};
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::{Rat, Value};

fn domain(expression: &Term, term: &Term) -> Option<(String, f64, f64)> {
    if let Some(found) = variable_interval(term) {
        return Some(found);
    }
    let (low, high) = interval(term)?;
    let variables = free_variables(expression);
    let [variable] = variables.as_slice() else {
        return None;
    };
    Some((variable.clone(), low, high))
}

fn expansion_point(term: &Term) -> Option<(String, f64)> {
    if let Some((variable, low, _)) = variable_interval(term) {
        return Some((variable, low));
    }
    if let Term::Call(eq, pair) = term
        && eq == "eq"
        && pair.len() == 2
    {
        let variable = variable(&pair[0])?.to_owned();
        let center = number(&pair[1])?;
        return Some((variable, center));
    }
    Some((variable(term)?.to_owned(), 0.0))
}

fn build_shifted_polynomial(coeffs: &[f64], variable: &str, center: f64) -> Term {
    let base = if center == 0.0 {
        Term::Var(variable.to_owned())
    } else {
        Term::Op(
            OpKind::Sub,
            vec![
                Term::Var(variable.to_owned()),
                Term::Num(Value::from_f64(center)),
            ],
        )
    };
    let mut terms = Vec::new();
    for (degree, &coefficient) in coeffs.iter().enumerate() {
        if coefficient.abs() < 1e-14 {
            continue;
        }
        let power = match degree {
            0 => Term::Num(Value::from_int(1)),
            1 => base.clone(),
            _ => Term::Op(
                OpKind::Pow,
                vec![
                    base.clone(),
                    Term::Num(Value::from_int(i128::try_from(degree).unwrap_or(i128::MAX))),
                ],
            ),
        };
        let value = value_from_f64(coefficient);
        if value == Value::from_int(1) {
            terms.push(power);
        } else {
            terms.push(Term::Op(OpKind::Mul, vec![Term::Num(value), power]));
        }
    }
    let sum = match terms.as_slice() {
        [] => Term::Num(Value::from_int(0)),
        [single] => single.clone(),
        _ => Term::Op(OpKind::Add, terms),
    };
    crate::symbolic::identity::simplify(&crate::symbolic::expand::expand(&sum))
}

fn chebyshev_coefficients(
    expression: &Term,
    variable: &str,
    low: f64,
    high: f64,
    nodes: usize,
) -> Option<Vec<f64>> {
    let nodes = nodes.max(2);
    let mut coefficients = vec![0.0; nodes];
    for (k, coefficient) in coefficients.iter_mut().enumerate() {
        let mut sum = 0.0;
        for j in 0..nodes {
            let theta = std::f64::consts::PI * (j as f64 + 0.5) / nodes as f64;
            let cosine = theta.cos();
            let x = 0.5 * ((high - low) * cosine + (high + low));
            let value = evaluate_at(expression, variable, x)?;
            sum += value * (k as f64 * theta).cos();
        }
        *coefficient = 2.0 * sum / nodes as f64;
    }
    if let Some(first) = coefficients.first_mut() {
        *first *= 0.5;
    }
    Some(coefficients)
}

fn chebyshev_to_polynomial(
    coefficients: &[f64],
    degree: usize,
    low: f64,
    high: f64,
) -> Vec<f64> {
    let mut in_t = vec![0.0; degree + 1];
    let mut previous = vec![1.0];
    let mut current = vec![0.0, 1.0];
    for k in 0..=degree {
        let tk = if k == 0 { vec![1.0] } else { current.clone() };
        for (j, coefficient) in tk.iter().enumerate() {
            if j <= degree {
                in_t[j] += coefficients.get(k).copied().unwrap_or(0.0) * coefficient;
            }
        }
        if k >= 1 {
            let mut next = vec![0.0; current.len() + 1];
            for (j, coefficient) in current.iter().enumerate() {
                next[j + 1] += 2.0 * coefficient;
            }
            for (j, coefficient) in previous.iter().enumerate() {
                next[j] -= coefficient;
            }
            previous = current;
            current = next;
        }
    }

    let alpha = 2.0 / (high - low);
    let beta = -(high + low) / (high - low);
    let mut result = vec![0.0; degree + 1];
    let mut binomial = vec![0.0; degree + 2];
    binomial[0] = 1.0;
    for (j, &coefficient) in in_t.iter().enumerate() {
        if coefficient == 0.0 {
            continue;
        }
        for (l, &choose) in binomial.iter().enumerate().take(j + 1) {
            result[l] += coefficient * choose * alpha.powi(l as i32) * beta.powi((j - l) as i32);
        }
        for index in (1..=j + 1).rev() {
            binomial[index] += binomial[index - 1];
        }
    }
    result
}

fn taylor_coefficients(
    expression: &Term,
    variable: &str,
    center: f64,
    degree: usize,
) -> Option<Vec<f64>> {
    let mut coefficients = Vec::with_capacity(degree + 1);
    let mut current = expression.clone();
    let mut factorial = 1.0_f64;
    for k in 0..=degree {
        if k > 0 {
            current = crate::symbolic::diff::derivative(&current, variable)?;
            factorial *= k as f64;
        }
        let value = evaluate_at(&current, variable, center)?;
        coefficients.push(value / factorial);
    }
    Some(coefficients)
}

fn degrees(term: &Term) -> Option<(usize, usize)> {
    let [first, second] = as_list(term)? else {
        return None;
    };
    Some((usize_of(first)?, usize_of(second)?))
}

fn usize_of(term: &Term) -> Option<usize> {
    let value = number(term)?;
    if value < 0.0 || value.fract().abs() > 0.0 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let value = value as usize;
    Some(value)
}

/// `pade(expr, x=a, [m,n])` — the [m/n] Padé approximant.
pub fn pade_command(children: &[Term]) -> Option<Term> {
    let [expression, point, rest @ ..] = children else {
        return None;
    };
    let (variable, center) = expansion_point(point)?;
    let (m, n) = match rest {
        [term] => degrees(term)?,
        [first, second] => (usize_of(first)?, usize_of(second)?),
        _ => return None,
    };
    if m + n > 48 {
        return None;
    }
    let series = taylor_coefficients(expression, &variable, center, m + n)?;
    let coefficient = |index: isize| -> f64 {
        usize::try_from(index)
            .ok()
            .and_then(|index| series.get(index).copied())
            .unwrap_or(0.0)
    };

    let mut denominator = vec![0.0; n + 1];
    denominator[0] = 1.0;
    if n > 0 {
        let mut matrix = vec![vec![0.0; n]; n];
        let mut rhs = vec![0.0; n];
        for row in 0..n {
            let k = m + 1 + row;
            for column in 0..n {
                matrix[row][column] = coefficient(k as isize - (column as isize + 1));
            }
            rhs[row] = -coefficient(k as isize);
        }
        let solution = solve_linear(&matrix, &rhs)?;
        denominator[1..].copy_from_slice(&solution);
    }

    let mut numerator = vec![0.0; m + 1];
    for (k, value) in numerator.iter_mut().enumerate() {
        let mut sum = 0.0;
        for j in 0..=n.min(k) {
            sum += denominator[j] * coefficient(k as isize - j as isize);
        }
        *value = sum;
    }

    let numerator_term = build_shifted_polynomial(&numerator, &variable, center);
    let denominator_term = build_shifted_polynomial(&denominator, &variable, center);
    if denominator_term == Term::Num(Value::from_int(1)) {
        return Some(numerator_term);
    }
    let quotient = Term::Op(OpKind::Div, vec![numerator_term, denominator_term]);
    Some(crate::symbolic::identity::simplify(
        &crate::symbolic::normal::normal(&quotient),
    ))
}

/// `chebyshev(expr, x=a..b[, epsilon])` — Chebyshev polynomial approximation.
pub fn chebyshev_command(children: &[Term]) -> Option<Term> {
    let [expression, domain_term, rest @ ..] = children else {
        return None;
    };
    let (variable, low, high) = domain(expression, domain_term)?;
    if !(high > low) {
        return None;
    }
    let epsilon = match rest {
        [] => 10_f64.powi(-(i32::try_from(crate::symbolic::bigfloat::default_digits()).ok()?)),
        [term] => number(term)?.abs(),
        _ => return None,
    };
    let nodes = 64;
    let coefficients = chebyshev_coefficients(expression, &variable, low, high, nodes)?;
    let mut degree = 0;
    for (k, coefficient) in coefficients.iter().enumerate().take(nodes - 1) {
        if coefficient.abs() > epsilon {
            degree = k;
        }
    }
    let polynomial = chebyshev_to_polynomial(&coefficients, degree, low, high);
    Some(build_polynomial(
        &polynomial
            .iter()
            .map(|&coefficient| value_from_f64(coefficient))
            .collect::<Vec<_>>(),
        &variable,
    ))
}

/// `minimax(expr, x=a..b, [m,n])` — near-minimax polynomial approximation.
///
/// Only polynomial degree `[m,0]` is supported (Chebyshev truncation).
pub fn minimax_command(children: &[Term]) -> Option<Term> {
    let [expression, domain_term, degree_term] = children else {
        return None;
    };
    let (variable, low, high) = domain(expression, domain_term)?;
    if !(high > low) {
        return None;
    }
    let (m, n) = degrees(degree_term)?;
    if n != 0 || m > 63 {
        return None;
    }
    let coefficients = chebyshev_coefficients(expression, &variable, low, high, 64)?;
    let polynomial = chebyshev_to_polynomial(&coefficients, m, low, high);
    Some(build_polynomial(
        &polynomial
            .iter()
            .map(|&coefficient| value_from_f64(coefficient))
            .collect::<Vec<_>>(),
        &variable,
    ))
}

/// `rational(x[, maxden])` — convert a float to a simple exact fraction.
pub fn rational_command(children: &[Term]) -> Option<Term> {
    let [expression, rest @ ..] = children else {
        return None;
    };
    let max_denominator = match rest {
        [] => 1_000_000,
        [term] => {
            let value = number(term)?;
            if !(value >= 1.0) {
                return None;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let value = value as i128;
            value
        }
        _ => return None,
    };
    let value = value_of(expression)?;
    let rational = match value {
        Value::Exact(rational) => rational,
        Value::Radical(algebraic) => rationalize_with(algebraic.to_f64(), max_denominator)?,
        Value::Float(float) => rationalize_with(float, max_denominator)?,
        _ => return None,
    };
    Some(Term::Num(Value::Exact(rational)))
}

fn float_continued_fraction(x: f64, limit: usize) -> Vec<i128> {
    let mut terms = Vec::new();
    let mut current = x;
    for _ in 0..limit.min(64) {
        if !current.is_finite() {
            break;
        }
        let whole = current.floor();
        if whole.abs() > i128::MAX as f64 {
            break;
        }
        #[allow(clippy::cast_possible_truncation)]
        terms.push(whole as i128);
        let remainder = current - whole;
        if remainder.abs() < 1e-13 {
            break;
        }
        current = 1.0 / remainder;
    }
    terms
}

fn rational_continued_fraction(rational: Rat, limit: usize) -> Vec<i128> {
    let mut numerator = rational.num;
    let mut denominator = rational.den;
    if denominator < 0 {
        numerator = -numerator;
        denominator = -denominator;
    }
    let mut terms = Vec::new();
    while denominator != 0 && terms.len() < limit {
        let whole = numerator.div_euclid(denominator);
        terms.push(whole);
        let remainder = numerator - whole * denominator;
        numerator = denominator;
        denominator = remainder;
    }
    terms
}

/// `continued_fraction(x[, n])` — simple continued-fraction terms.
pub fn continued_fraction_command(children: &[Term]) -> Option<Term> {
    let [expression, rest @ ..] = children else {
        return None;
    };
    let limit = match rest {
        [] => usize::MAX,
        [term] => usize_of(term)?,
        _ => return None,
    };
    if limit == 0 {
        return Some(build_list(Vec::new()));
    }
    let value = value_of(expression)?;
    let terms = match value {
        Value::Exact(rational) => rational_continued_fraction(rational, limit),
        Value::Radical(algebraic) => float_continued_fraction(algebraic.to_f64(), limit),
        Value::Float(float) => float_continued_fraction(float, limit),
        _ => return None,
    };
    Some(build_list(
        terms.into_iter().map(|term| Term::Num(Value::from_int(term))).collect(),
    ))
}

/// Dispatcher for `numapprox`.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "chebyshev" => chebyshev_command(children),
        "pade" => pade_command(children),
        "minimax" => minimax_command(children),
        "rational" => rational_command(children),
        "continued_fraction" => continued_fraction_command(children),
        _ => None,
    }
}
