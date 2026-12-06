//! Numerical approximation commands (`numapprox`).

use crate::symbolic::numerical::{
    build_polynomial, evaluate_at, free_variables, interval, number, value_from_f64,
    variable_interval,
};
use crate::symbolic::pipeline::Term;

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

/// Dispatcher for `numapprox`.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "chebyshev" => chebyshev_command(children),
        _ => None,
    }
}
