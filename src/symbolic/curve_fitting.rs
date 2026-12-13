//! Curve fitting and interpolation commands.

use crate::dag::symbol::OpKind;
use crate::symbolic::numerical::{
    as_list, build_list, build_polynomial, evaluate_at, free_variables, number, solve_linear,
    substitute, value_from_f64, variable,
};
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

/// Elements of a list-like term (`list`, `set`, `exprseq`, or `Vector`).
fn sequence(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, elems)
            if name == "list" || name == "set" || name == "exprseq" || name == "Vector" =>
        {
            Some(elems)
        }
        _ => None,
    }
}

/// Rows of tabular data: a list of rows or a `Matrix` of row `Vector`s.
fn data_rows(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, rows) if name == "Matrix" => Some(rows),
        _ => as_list(term),
    }
}

/// A one-dimensional column of numbers: a list/`Vector`, or a single-column `Matrix`.
fn number_column(term: &Term) -> Option<Vec<f64>> {
    if let Some(items) = sequence(term) {
        return items.iter().map(number).collect();
    }
    let mut values = Vec::new();
    for row in data_rows(term)? {
        let [item] = sequence(row)? else {
            return None;
        };
        values.push(number(item)?);
    }
    if values.is_empty() {
        return None;
    }
    Some(values)
}

fn paired_points(data: &Term) -> Option<(Vec<f64>, Vec<f64>)> {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for row in data_rows(data)? {
        let [x, y] = sequence(row)? else {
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
        let xs = number_column(first)?;
        let ys = number_column(second)?;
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

fn curve_expression(children: &[Term]) -> Option<Term> {
    for child in children {
        if let Term::Call(name, pair) = child
            && name == "eq"
            && pair.len() == 2
            && matches!(&pair[0], Term::Var(name) if name == "curve")
        {
            return Some(pair[1].clone());
        }
    }
    None
}

fn basis_parameters(curve: &Term, variable_name: &str) -> Vec<String> {
    let mut names = free_variables(curve);
    names.retain(|name| name != variable_name);
    names.sort();
    names.dedup();
    names
}

fn least_squares_fit(
    xs: &[f64],
    ys: &[f64],
    variable_name: &str,
    curve: &Term,
) -> Option<Term> {
    let parameters = basis_parameters(curve, variable_name);
    let basis: Vec<Term> = if parameters.is_empty() {
        vec![Term::Num(Value::from_int(1)), Term::Var(variable_name.to_owned())]
    } else {
        parameters
            .iter()
            .map(|name| {
                let mut probe = curve.clone();
                for other in &parameters {
                    let value = if other == name {
                        Term::Num(Value::from_int(1))
                    } else {
                        Term::Num(Value::from_int(0))
                    };
                    probe = substitute(&probe, other, &value);
                }
                // Remove any constant offset by subtracting value at parameter-zero baseline.
                // For linear-in-parameters curves this gives the coefficient basis.
                let mut zeroed = curve.clone();
                for other in &parameters {
                    zeroed = substitute(&zeroed, other, &Term::Num(Value::from_int(0)));
                }
                let basis_term = Term::Op(OpKind::Sub, vec![probe, zeroed]);
                crate::symbolic::identity::simplify(&basis_term)
            })
            .collect()
    };

    let m = basis.len();
    let mut matrix = vec![vec![0.0; m]; m];
    let mut rhs = vec![0.0; m];
    for (index, &x) in xs.iter().enumerate() {
        let mut values = Vec::with_capacity(m);
        for term in &basis {
            values.push(evaluate_at(term, variable_name, x)?);
        }
        let y = ys[index];
        for row in 0..m {
            rhs[row] += values[row] * y;
            for col in 0..m {
                matrix[row][col] += values[row] * values[col];
            }
        }
    }
    let solution = solve_linear(&matrix, &rhs)?;

    if parameters.is_empty() {
        // Default linear fit: a + b*x, basis was [1, x]
        if solution.len() != 2 {
            return None;
        }
        return Some(polynomial_from_floats(&solution, variable_name));
    }

    let mut result = curve.clone();
    for (name, coefficient) in parameters.iter().zip(solution.iter()) {
        result = substitute(&result, name, &Term::Num(value_from_f64(*coefficient)));
    }
    Some(crate::symbolic::identity::simplify(&crate::symbolic::expand::expand(&result)))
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

fn cubic_term(coefficients: [f64; 4], x0: f64, variable_name: &str) -> Term {
    let base = Term::Op(
        OpKind::Sub,
        vec![
            Term::Var(variable_name.to_owned()),
            Term::Num(value_from_f64(x0)),
        ],
    );
    let mut terms = Vec::new();
    for (power, coefficient) in coefficients.into_iter().enumerate() {
        if coefficient.abs() < 1e-14 {
            continue;
        }
        let monomial = match power {
            0 => Term::Num(value_from_f64(coefficient)),
            1 => {
                let value = value_from_f64(coefficient);
                if value == Value::from_int(1) {
                    base.clone()
                } else {
                    Term::Op(OpKind::Mul, vec![Term::Num(value), base.clone()])
                }
            }
            _ => {
                let power_term = Term::Op(
                    OpKind::Pow,
                    vec![
                        base.clone(),
                        Term::Num(Value::from_int(i128::try_from(power).unwrap_or(i128::MAX))),
                    ],
                );
                let value = value_from_f64(coefficient);
                if value == Value::from_int(1) {
                    power_term
                } else {
                    Term::Op(OpKind::Mul, vec![Term::Num(value), power_term])
                }
            }
        };
        terms.push(monomial);
    }
    let sum = match terms.as_slice() {
        [] => Term::Num(Value::from_int(0)),
        [single] => single.clone(),
        _ => Term::Op(OpKind::Add, terms),
    };
    crate::symbolic::identity::simplify(&crate::symbolic::expand::expand(&sum))
}

/// `LeastSquares(data, x [, options])` — least-squares fit.
/// Supports default linear fit and explicit `curve=...` with linear parameters.
pub fn least_squares_command(children: &[Term]) -> Option<Term> {
    let [first, second, rest @ ..] = children else {
        return None;
    };
    let variable_name = variable(second)?.to_owned();
    let (xs, ys) = read_points(first, None)?;
    let curve = curve_expression(rest).unwrap_or_else(|| {
        Term::Op(
            OpKind::Add,
            vec![
                Term::Var("a".to_owned()),
                Term::Op(
                    OpKind::Mul,
                    vec![Term::Var("b".to_owned()), Term::Var(variable_name.clone())],
                ),
            ],
        )
    });
    least_squares_fit(&xs, &ys, &variable_name, &curve)
}

/// `Fit(curve, xdata, ydata, var)` or `Fit(curve, xydata, var)` — fit an explicit curve model.
pub fn fit_command(children: &[Term]) -> Option<Term> {
    match children {
        [curve, xy, var_term] => {
            let variable_name = variable(var_term)?.to_owned();
            let (xs, ys) = read_points(xy, None)?;
            least_squares_fit(&xs, &ys, &variable_name, curve)
        }
        [curve, xdata, ydata, var_term] => {
            let variable_name = variable(var_term)?.to_owned();
            let (xs, ys) = read_points(xdata, Some(ydata))?;
            least_squares_fit(&xs, &ys, &variable_name, curve)
        }
        // Options (output/weights/summarize/initialvalues) are not supported.
        _ => None,
    }
}

/// `Spline(data, x [, degree=3])` — natural cubic spline interpolation.
pub fn spline_command(children: &[Term]) -> Option<Term> {
    let (data, var_term, degree) = match children {
        [data, var_term] => (data, var_term, 3_usize),
        [data, var_term, opt] => {
            let degree = if let Term::Call(name, pair) = opt
                && name == "eq"
                && pair.len() == 2
                && matches!(&pair[0], Term::Var(name) if name == "degree" || name == "d")
            {
                let value = number(&pair[1])?;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    value as usize
                }
            } else {
                let value = number(opt)?;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    value as usize
                }
            };
            (data, var_term, degree)
        }
        _ => return None,
    };
    if degree != 3 {
        return None;
    }
    let variable_name = variable(var_term)?.to_owned();
    let (xs, ys) = paired_points(data)?;
    let n = xs.len();
    if ys.len() != n || n < 2 {
        return None;
    }
    for window in xs.windows(2) {
        if !(window[1] > window[0]) {
            return None;
        }
    }
    if n == 2 {
        let slope = (ys[1] - ys[0]) / (xs[1] - xs[0]);
        return Some(cubic_term([ys[0], slope, 0.0, 0.0], xs[0], &variable_name));
    }

    let segments = n - 1;
    let mut matrix = vec![vec![0.0; n]; n];
    let mut rhs = vec![0.0; n];
    matrix[0][0] = 1.0;
    matrix[n - 1][n - 1] = 1.0;
    for i in 1..(n - 1) {
        let h_prev = xs[i] - xs[i - 1];
        let h_next = xs[i + 1] - xs[i];
        matrix[i][i - 1] = h_prev;
        matrix[i][i] = 2.0 * (h_prev + h_next);
        matrix[i][i + 1] = h_next;
        rhs[i] = 6.0 * ((ys[i + 1] - ys[i]) / h_next - (ys[i] - ys[i - 1]) / h_prev);
    }
    let second = solve_linear(&matrix, &rhs)?;

    let mut pieces = Vec::new();
    for i in 0..segments {
        let h = xs[i + 1] - xs[i];
        let a = ys[i];
        let b = (ys[i + 1] - ys[i]) / h - h * (2.0 * second[i] + second[i + 1]) / 6.0;
        let c = second[i] / 2.0;
        let d = (second[i + 1] - second[i]) / (6.0 * h);
        let poly = cubic_term([a, b, c, d], xs[i], &variable_name);
        let condition = if i + 1 == segments {
            Term::Call(
                "le".to_owned(),
                vec![Term::Var(variable_name.clone()), Term::Num(value_from_f64(xs[i + 1]))],
            )
        } else {
            Term::Call(
                "lt".to_owned(),
                vec![Term::Var(variable_name.clone()), Term::Num(value_from_f64(xs[i + 1]))],
            )
        };
        pieces.push(build_list(vec![condition, poly]));
    }
    Some(Term::Call("piecewise".to_owned(), pieces))
}

/// Dispatcher for the `CurveFitting` package.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "PolynomialInterpolation" => polynomial_interpolation_command(children),
        "Interpolation" => interpolation_command(children),
        "Spline" => spline_command(children),
        "LeastSquares" => least_squares_command(children),
        "Fit" => fit_command(children),
        _ => None,
    }
}
