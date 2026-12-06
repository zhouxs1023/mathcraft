//! Shared helpers for the numerical approximation commands.

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::types::predicate;
use crate::symbolic::value::{Rat, Value};

/// Evaluates a term to a single value, or `None` when it still has a free
/// symbol or does not collapse to a number.
pub fn value_of(term: &Term) -> Option<Value> {
    collapse(term).ok().flatten()
}

/// Evaluates a term to a real `f64`.
pub fn number(term: &Term) -> Option<f64> {
    let value = value_of(term)?;
    if value.is_complex() {
        return None;
    }
    let value = value.to_f64();
    value.is_finite().then_some(value)
}

/// A plain variable name, when `term` is one.
pub fn variable(term: &Term) -> Option<&str> {
    match term {
        Term::Var(name) => Some(name),
        _ => None,
    }
}

/// The entries of a list, set or expression sequence.
pub fn as_list(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" || name == "exprseq" => Some(args),
        _ => None,
    }
}

/// Replaces every occurrence of `name` in `term` with `value`.
pub fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, args) => Term::Op(*op, substitute_all(args, name, value)),
        Term::Call(func, args) => Term::Call(func.clone(), substitute_all(args, name, value)),
        _ => term.clone(),
    }
}

fn substitute_all(terms: &[Term], name: &str, value: &Term) -> Vec<Term> {
    terms.iter().map(|term| substitute(term, name, value)).collect()
}

/// Evaluates `term` with `name` replaced by the real number `x`.
pub fn evaluate_at(term: &Term, name: &str, x: f64) -> Option<f64> {
    let substituted = substitute(term, name, &Term::Num(Value::Float(x)));
    number(&substituted)
}

/// Reads an interval written as `a..b` or `x=a..b`.
pub fn interval(term: &Term) -> Option<(f64, f64)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name == "eq" && args.len() == 2 {
        return interval(&args[1]);
    }
    if name != ".." || args.len() != 2 {
        return None;
    }
    let low = number(&args[0])?;
    let high = number(&args[1])?;
    Some((low.min(high), low.max(high)))
}

/// Reads `x=a..b`, returning the variable and the real interval.
pub fn variable_interval(term: &Term) -> Option<(String, f64, f64)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let variable = variable(&args[0])?;
    let (low, high) = interval(&args[1])?;
    Some((variable.to_owned(), low, high))
}

/// Builds a `list(...)` term.
pub fn build_list(items: Vec<Term>) -> Term {
    Term::Call("list".to_owned(), items)
}

/// Builds the polynomial `coeffs[0] + coeffs[1]*var + ...`.
pub fn build_polynomial(coeffs: &[Value], variable: &str) -> Term {
    let terms: Vec<Term> = coeffs
        .iter()
        .enumerate()
        .filter(|(_, coefficient)| !coefficient.is_zero())
        .map(|(degree, coefficient)| {
            let power = match degree {
                0 => return Term::Num(*coefficient),
                1 => Term::Var(variable.to_owned()),
                degree => Term::Op(
                    OpKind::Pow,
                    vec![
                        Term::Var(variable.to_owned()),
                        Term::Num(Value::from_int(i128::try_from(degree).unwrap_or(i128::MAX))),
                    ],
                ),
            };
            if *coefficient == Value::from_int(1) {
                power
            } else {
                Term::Op(OpKind::Mul, vec![Term::Num(*coefficient), power])
            }
        })
        .collect();
    let sum = match terms.as_slice() {
        [] => Term::Num(Value::from_int(0)),
        [single] => single.clone(),
        _ => Term::Op(OpKind::Add, terms),
    };
    crate::symbolic::identity::simplify(&sum)
}

/// Converts a float to an exact rational when a faithful small fraction exists.
pub fn value_from_f64(x: f64) -> Value {
    rationalize(x).map_or_else(|| Value::Float(x), Value::Exact)
}

/// Rationalizes a float with a default denominator bound.
pub fn rationalize(x: f64) -> Option<Rat> {
    rationalize_with(x, 1_000_000)
}

/// Rationalizes a float using continued fractions with a denominator bound.
pub fn rationalize_with(x: f64, max_denominator: i128) -> Option<Rat> {
    const TOLERANCE: f64 = 1e-11;
    if max_denominator < 1 || !x.is_finite() {
        return None;
    }
    if x == x.trunc() {
        return Rat::new(x as i128, 1);
    }
    let mut current = x;
    let mut h_previous = 0_i128;
    let mut h = 1_i128;
    let mut k_previous = 1_i128;
    let mut k = 0_i128;
    for _ in 0..64 {
        let whole = current.floor();
        if !whole.is_finite() || whole.abs() > i128::MAX as f64 {
            return None;
        }
        let whole = whole as i128;
        let h_next = whole.checked_mul(h)?.checked_add(h_previous)?;
        let k_next = whole.checked_mul(k)?.checked_add(k_previous)?;
        if k_next == 0 || k_next.abs() > max_denominator {
            return None;
        }
        let candidate = Rat::new(h_next, k_next)?;
        if (candidate.to_f64() - x).abs() <= TOLERANCE * x.abs().max(1.0) {
            return Some(candidate);
        }
        let remainder = current - whole as f64;
        if remainder.abs() < f64::EPSILON {
            return None;
        }
        current = 1.0 / remainder;
        h_previous = h;
        h = h_next;
        k_previous = k;
        k = k_next;
    }
    None
}

/// Solves a dense linear system by Gaussian elimination with partial pivoting.
pub fn solve_linear(matrix: &[Vec<f64>], rhs: &[f64]) -> Option<Vec<f64>> {
    let n = rhs.len();
    if matrix.len() != n || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut augmented: Vec<Vec<f64>> = matrix
        .iter()
        .zip(rhs)
        .map(|(row, value)| {
            let mut row = row.clone();
            row.push(*value);
            row
        })
        .collect();
    for column in 0..n {
        let pivot = (column..n).max_by(|&a, &b| {
            augmented[a][column]
                .abs()
                .partial_cmp(&augmented[b][column].abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if augmented[pivot][column].abs() < 1e-14 {
            return None;
        }
        augmented.swap(column, pivot);
        let scale = augmented[column][column];
        for value in &mut augmented[column][column..=n] {
            *value /= scale;
        }
        for row in 0..n {
            if row == column {
                continue;
            }
            let factor = augmented[row][column];
            if factor == 0.0 {
                continue;
            }
            for index in column..=n {
                augmented[row][index] -= factor * augmented[column][index];
            }
        }
    }
    Some(augmented.iter().map(|row| row[n]).collect())
}

/// Returns the sorted, deduplicated free variable names of a term.
pub fn free_variables(term: &Term) -> Vec<String> {
    let mut names = Vec::new();
    collect_free_variables(term, &mut names);
    names.sort();
    names.dedup();
    names
}

fn collect_free_variables(term: &Term, names: &mut Vec<String>) {
    match term {
        Term::Var(name) => names.push(name.clone()),
        Term::Op(_, args) | Term::Call(_, args) => {
            for argument in args {
                collect_free_variables(argument, names);
            }
        }
        Term::Num(_) | Term::Const(_) => {}
    }
}

fn discontinuity_domain(expression: &Term, domain: &Term) -> Option<(String, f64, f64)> {
    if let Some((variable, low, high)) = variable_interval(domain) {
        return Some((variable, low, high));
    }
    let (low, high) = interval(domain)?;
    let variables = free_variables(expression);
    let [variable] = variables.as_slice() else {
        return None;
    };
    Some((variable.clone(), low, high))
}

/// Rounds `x` to `digits` significant decimal figures.
fn round_significant(x: f64, digits: usize) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let digits = digits.clamp(1, 17) as i32;
    let exponent = x.abs().log10().floor() as i32;
    let scale = 10_f64.powi(digits - 1 - exponent);
    let rounded = (x * scale).round() / scale;
    if rounded.is_finite() { rounded } else { x }
}

fn normalize_floats(term: &Term, digits: usize, epsilon: f64) -> Term {
    match term {
        Term::Num(Value::Float(value)) => {
            if value.abs() < epsilon {
                Term::Num(Value::Float(0.0))
            } else {
                Term::Num(Value::Float(round_significant(*value, digits)))
            }
        }
        Term::Num(Value::FloatComplex(re, im)) => {
            let re = if re.abs() < epsilon { 0.0 } else { round_significant(*re, digits) };
            let im = if im.abs() < epsilon { 0.0 } else { round_significant(*im, digits) };
            Term::Num(Value::FloatComplex(re, im))
        }
        Term::Num(_) => term.clone(),
        Term::Const(name) => Term::Const(*name),
        Term::Var(name) => Term::Var(name.clone()),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter()
                .map(|argument| normalize_floats(argument, digits, epsilon))
                .collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter()
                .map(|argument| normalize_floats(argument, digits, epsilon))
                .collect(),
        ),
    }
}

/// `fnormal(e[, digits[, epsilon]])` removes tiny floating-point noise.
pub fn fnormal_command(children: &[Term]) -> Option<Term> {
    if !(1..=3).contains(&children.len()) {
        return None;
    }
    let expression = &children[0];
    let digits = match children.get(1) {
        None => crate::symbolic::bigfloat::default_digits(),
        Some(term) => {
            let value = number(term)?;
            if !(value >= 1.0) {
                return None;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let digits = value as usize;
            if digits > 100_000 {
                return None;
            }
            digits
        }
    };
    let epsilon = match children.get(2) {
        None => 10_f64.powi(2 - i32::try_from(digits).ok()?),
        Some(term) => number(term)?.abs(),
    };
    Some(normalize_floats(expression, digits, epsilon))
}

/// Numerically locates discontinuities of an expression over a real interval.
pub fn fdiscont_command(children: &[Term]) -> Option<Term> {
    if !(2..=5).contains(&children.len()) {
        return None;
    }
    let expression = &children[0];
    let (variable, low, high) = discontinuity_domain(expression, &children[1])?;
    if !(high > low) {
        return None;
    }
    let mut resolution = 0.001_f64;
    let mut bins = 21_usize;
    let mut newton = false;
    let mut with_points = false;
    for child in &children[2..] {
        if let Term::Call(eq, pair) = child
            && eq == "eq"
            && pair.len() == 2
        {
            let Term::Var(name) = &pair[0] else {
                return None;
            };
            match name.as_str() {
                "bins" => {
                    let value = number(&pair[1])?;
                    if value < 3.0 {
                        return None;
                    }
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    {
                        bins = value as usize;
                    }
                }
                "newton" => newton = predicate(&pair[1])?,
                "pts" => with_points = predicate(&pair[1])?,
                "number" | "order" => {}
                _ => return None,
            }
            continue;
        }
        let value = number(child)?;
        if !(value > 0.0) {
            return None;
        }
        resolution = value;
    }

    let width = high - low;
    let bins = bins.max(3);
    let step = width / (bins - 1) as f64;
    let mesh: Vec<f64> = (0..bins).map(|i| low + step * i as f64).collect();
    let values: Vec<Option<f64>> = mesh
        .iter()
        .map(|&x| evaluate_at(expression, &variable, x))
        .collect();
    let scale = values
        .iter()
        .flatten()
        .filter(|value| value.is_finite())
        .fold(0.0_f64, |largest, value| largest.max(value.abs()))
        .max(1.0);

    let mut features: Vec<(f64, f64)> = Vec::new();
    for i in 0..bins - 1 {
        let left = mesh[i];
        let right = mesh[i + 1];
        let flagged = match (values[i], values[i + 1]) {
            (None, _) | (_, None) => true,
            (Some(a), Some(b)) => {
                if !a.is_finite() || !b.is_finite() {
                    true
                } else {
                    let jump = (b - a).abs();
                    let local = a.abs().max(b.abs()).max(1.0);
                    jump > 1e4 * local
                        || (a.is_sign_negative() != b.is_sign_negative()
                            && jump > 100.0 * scale
                            && local > 10.0 * scale)
                }
            }
        };
        if !flagged {
            continue;
        }
        if let Some(last) = features.last_mut()
            && left <= last.1 + step * 0.5
        {
            last.1 = right;
            continue;
        }
        features.push((left, right));
    }

    let mut items = Vec::new();
    for (left, right) in &features {
        let center = 0.5 * (left + right);
        if newton {
            items.push(Term::Num(Value::Float(center)));
            continue;
        }
        let half = resolution.max(right - left) / 2.0;
        let low_edge = (center - half).max(low);
        let high_edge = (center + half).min(high);
        items.push(Term::Call(
            "..".to_owned(),
            vec![Term::Num(Value::Float(low_edge)), Term::Num(Value::Float(high_edge))],
        ));
    }
    if with_points {
        let coordinates = mesh.iter().map(|&x| Term::Num(Value::Float(x))).collect();
        return Some(build_list(vec![build_list(items), build_list(coordinates)]));
    }
    Some(Term::Call("exprseq".to_owned(), items))
}
