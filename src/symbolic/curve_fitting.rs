//! Curve fitting and interpolation commands.

use crate::symbolic::numerical::{as_list, build_polynomial, number, value_from_f64, variable};
use crate::symbolic::pipeline::Term;

fn paired_points(data: &Term) -> Option<(Vec<f64>, Vec<f64>)> {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for row in as_list(data)? {
        let [x, y] = as_list(row)? else {
            return None;
        };
        xs.push(number(x)?);
        ys.push(number(y)?);
    }
    if xs.len() < 2 {
        return None;
    }
    Some((xs, ys))
}

fn read_points(first: &Term, second: Option<&Term>) -> Option<(Vec<f64>, Vec<f64>)> {
    if let Some(second) = second {
        let xs: Vec<f64> = as_list(first)?.iter().map(number).collect::<Option<_>>()?;
        let ys: Vec<f64> = as_list(second)?.iter().map(number).collect::<Option<_>>()?;
        if xs.len() < 2 || xs.len() != ys.len() {
            return None;
        }
        return Some((xs, ys));
    }
    paired_points(first)
}

fn interpolation_coefficients(xs: &[f64], ys: &[f64]) -> Option<Vec<f64>> {
    let n = xs.len();
    let mut differences = ys.to_vec();
    for order in 1..n {
        for index in (order..n).rev() {
            let denominator = xs[index] - xs[index - order];
            if denominator.abs() < 1e-15 {
                return None;
            }
            differences[index] = (differences[index] - differences[index - 1]) / denominator;
        }
    }
    let mut coefficients = vec![0.0];
    let mut basis = vec![1.0];
    for (index, &difference) in differences.iter().enumerate() {
        while coefficients.len() < basis.len() {
            coefficients.push(0.0);
        }
        for (degree, &value) in basis.iter().enumerate() {
            coefficients[degree] += difference * value;
        }
        let mut next = vec![0.0; basis.len() + 1];
        for (degree, &value) in basis.iter().enumerate() {
            next[degree + 1] += value;
            next[degree] -= value * xs[index];
        }
        basis = next;
    }
    Some(coefficients)
}

fn polynomial_from_floats(coefficients: &[f64], variable: &str) -> Term {
    build_polynomial(
        &coefficients.iter().map(|&coefficient| value_from_f64(coefficient)).collect::<Vec<_>>(),
        variable,
    )
}

/// `PolynomialInterpolation(data, x)` or `(xdata, ydata, x)`.
pub fn polynomial_interpolation_command(children: &[Term]) -> Option<Term> {
    let (xs, ys, variable_name) = match children {
        [data, var_term] => {
            let variable_name = variable(var_term)?.to_owned();
            let (xs, ys) = read_points(data, None)?;
            (xs, ys, variable_name)
        }
        [first, second, var_term] => {
            let variable_name = variable(var_term)?.to_owned();
            let (xs, ys) = read_points(first, Some(second))?;
            (xs, ys, variable_name)
        }
        _ => return None,
    };
    let coefficients = interpolation_coefficients(&xs, &ys)?;
    Some(polynomial_from_floats(&coefficients, &variable_name))
}

/// `Interpolation(...)` — alias for polynomial interpolation.
pub fn interpolation_command(children: &[Term]) -> Option<Term> {
    polynomial_interpolation_command(children)
}

/// Dispatcher for the `CurveFitting` package.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "PolynomialInterpolation" => polynomial_interpolation_command(children),
        "Interpolation" => interpolation_command(children),
        _ => None,
    }
}
