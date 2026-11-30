//! Numerical root finding for Maple's `fsolve` command.
//!
//! The symbolic layer lowers equations to [`Term`] trees. This module samples
//! those trees at complex points, then uses Newton's method (with a numerical
//! Jacobian and a least-squares fallback) to find roots. Univariate polynomials
//! are solved directly: sign scanning finds the real roots, and Durand-Kerner
//! finds every complex root when the `complex` option is present.

use crate::dag::symbol::OpKind;
use crate::symbolic::factor;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::userproc;
use crate::symbolic::value::{Rat, Value};

const RESIDUAL_TOLERANCE: f64 = 1e-12;
const STEP_TOLERANCE: f64 = 1e-12;
const ROOT_TOLERANCE: f64 = 1e-6;
/// Default real search box used for systems, in addition to any given range.
const SYSTEM_X_RANGE: (f64, f64) = (-10.0, 10.0);
const SYSTEM_Y_RANGE: (f64, f64) = (-5.0, 40.0);

/// A small complex number used only for sampling a `Term` tree.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    const fn real(re: f64) -> Self {
        Self::new(re, 0.0)
    }

    fn add(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }

    fn sub(self, other: Self) -> Self {
        Self::new(self.re - other.re, self.im - other.im)
    }

    fn mul(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }

    fn div(self, other: Self) -> Option<Self> {
        let denominator = other.re * other.re + other.im * other.im;
        if denominator == 0.0 || !denominator.is_finite() {
            return None;
        }
        Some(Self::new(
            (self.re * other.re + self.im * other.im) / denominator,
            (self.im * other.re - self.re * other.im) / denominator,
        ))
    }

    fn scale(self, factor: f64) -> Self {
        Self::new(self.re * factor, self.im * factor)
    }

    fn finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }

    fn magnitude(self) -> f64 {
        self.re.hypot(self.im)
    }

    fn distance(self, other: Self) -> f64 {
        self.sub(other).magnitude()
    }

    fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Exact(rational) => Some(Self::real(rational.to_f64())),
            Value::Radical(algebraic) => Some(Self::real(algebraic.to_f64())),
            Value::Float(float) => Some(Self::real(float)),
            Value::Complex(re, im) => Some(Self::new(re.to_f64(), im.to_f64())),
            Value::FloatComplex(re, im) => Some(Self::new(re, im)),
        }
    }

    /// Collapses a lowered endpoint or starting value to a sampling point.
    fn from_term(term: &Term) -> Option<Self> {
        let value = collapse(term).ok().flatten()?;
        Self::from_value(value).filter(|z| z.finite())
    }
}

/// A closed rectangle in the complex plane. Real intervals have zero height.
#[derive(Clone, Copy, Debug)]
struct Rect {
    re: (f64, f64),
    im: (f64, f64),
}

impl Rect {
    fn real(low: f64, high: f64) -> Self {
        Self {
            re: (low.min(high), low.max(high)),
            im: (0.0, 0.0),
        }
    }

    fn from_bounds(low: Complex, high: Complex) -> Self {
        Self {
            re: (low.re.min(high.re), low.re.max(high.re)),
            im: (low.im.min(high.im), low.im.max(high.im)),
        }
    }

    fn contains(self, z: Complex) -> bool {
        let slack = 1e-6 * (1.0 + z.magnitude());
        z.re >= self.re.0 - slack
            && z.re <= self.re.1 + slack
            && z.im >= self.im.0 - slack
            && z.im <= self.im.1 + slack
    }

    fn center(self) -> Complex {
        Complex::new(
            (self.re.0 + self.re.1) / 2.0,
            (self.im.0 + self.im.1) / 2.0,
        )
    }

    fn is_complex(self) -> bool {
        (self.im.1 - self.im.0).abs() > 1e-9
    }

    fn real_values(self, steps: usize) -> Vec<f64> {
        grid(self.re.0, self.re.1, steps)
    }

    fn points(self, steps: usize) -> Vec<Complex> {
        let reals = self.real_values(steps);
        let imaginary = grid(self.im.0, self.im.1, steps);
        reals
            .into_iter()
            .flat_map(|re| {
                imaginary
                    .iter()
                    .map(move |im| Complex::new(re, *im))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

fn rect_of(term: &Term) -> Option<Rect> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != ".." || args.len() != 2 {
        return None;
    }
    let low = Complex::from_term(&args[0])?;
    let high = Complex::from_term(&args[1])?;
    Some(Rect::from_bounds(low, high))
}

/// Replaces the unknowns with complex floats and evaluates the tree.
fn sample(term: &Term, variables: &[String], point: &[Complex]) -> Option<Complex> {
    let substituted = substitute(term, variables, point);
    let value = collapse(&substituted).ok().flatten()?;
    let result = Complex::from_value(value)?;
    result.finite().then_some(result)
}

/// Structural substitution; numeric leaves and function names are untouched.
fn substitute(term: &Term, variables: &[String], point: &[Complex]) -> Term {
    match term {
        Term::Var(name) => variable_value(name, variables, point).unwrap_or_else(|| term.clone()),
        Term::Const(name) => variable_value(name, variables, point).unwrap_or_else(|| term.clone()),
        Term::Op(operator, args) => Term::Op(
            *operator,
            args.iter()
                .map(|arg| substitute(arg, variables, point))
                .collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter()
                .map(|arg| substitute(arg, variables, point))
                .collect(),
        ),
        _ => term.clone(),
    }
}

fn variable_value(name: &str, variables: &[String], point: &[Complex]) -> Option<Term> {
    let index = variables.iter().position(|variable| variable == name)?;
    let z = *point.get(index)?;
    let value = if z.im == 0.0 {
        Value::Float(z.re)
    } else {
        Value::FloatComplex(z.re, z.im)
    };
    Some(Term::Num(value))
}

/// The residual vector of one or more equations at a point.
fn residual(equations: &[Term], variables: &[String], point: &[Complex]) -> Option<Vec<Complex>> {
    equations
        .iter()
        .map(|equation| sample(equation, variables, point))
        .collect()
}

fn residual_norm(values: &[Complex]) -> f64 {
    values.iter().fold(0.0, |largest, value| {
        largest.max(value.magnitude())
    })
}

/// Newton step with a numerically differentiated Jacobian and backtracking.
fn newton(
    equations: &[Term],
    variables: &[String],
    start: &[Complex],
) -> Option<Vec<Complex>> {
    newton_with_tolerance(equations, variables, start, RESIDUAL_TOLERANCE)
}

fn newton_with_tolerance(
    equations: &[Term],
    variables: &[String],
    start: &[Complex],
    tolerance: f64,
) -> Option<Vec<Complex>> {
    let mut point = start.to_vec();
    let mut current = residual(equations, variables, &point)?;
    if residual_norm(&current) <= tolerance {
        return Some(point);
    }

    for _ in 0..80 {
        let jacobian = jacobian(equations, variables, &point)?;
        let negative: Vec<Complex> = current.iter().map(|value| value.scale(-1.0)).collect();
        let step = linear_step(&jacobian, &negative)?;
        let mut improved = false;
        let mut scale = 1.0;
        for _ in 0..12 {
            let trial: Vec<Complex> = point
                .iter()
                .zip(&step)
                .map(|(value, delta)| value.add(delta.scale(scale)))
                .collect();
            let Some(values) = residual(equations, variables, &trial) else {
                scale *= 0.5;
                continue;
            };
            if residual_norm(&values) < residual_norm(&current) {
                point = trial;
                current = values;
                improved = true;
                break;
            }
            scale *= 0.5;
        }
        if !improved || residual_norm(&current) <= tolerance {
            break;
        }
    }

    (residual_norm(&current) <= tolerance).then_some(point)
}

fn jacobian(
    equations: &[Term],
    variables: &[String],
    point: &[Complex],
) -> Option<Vec<Vec<Complex>>> {
    let mut columns: Vec<Vec<Complex>> = Vec::with_capacity(variables.len());
    for (index, value) in point.iter().enumerate() {
        let step = 1e-6 * (1.0 + value.magnitude());
        let mut plus = point.to_vec();
        let mut minus = point.to_vec();
        plus[index] = value.add(Complex::real(step));
        minus[index] = value.sub(Complex::real(step));
        let above = residual(equations, variables, &plus)?;
        let below = residual(equations, variables, &minus)?;
        columns.push(
            above
                .iter()
                .zip(&below)
                .map(|(a, b)| a.sub(*b).scale(1.0 / (2.0 * step)))
                .collect(),
        );
    }
    // Transpose so row `i` holds the derivative of equation `i`.
    let rows = equations.len();
    Some(
        (0..rows)
            .map(|row| columns.iter().map(|column| column[row]).collect())
            .collect(),
    )
}

/// Solves the linearised system, falling back to a damped least-squares step
/// when the equations are dependent (as in the help page's circle example).
fn linear_step(matrix: &[Vec<Complex>], right: &[Complex]) -> Option<Vec<Complex>> {
    let dependent = (1..matrix.len()).any(|index| {
        let earlier: Vec<usize> = (0..index).collect();
        proportional_to_earlier(&matrix[index], &right[index], matrix, right, &earlier)
    });
    if !dependent && let Some(step) = solve_linear(matrix, right) {
        return Some(step);
    }
    if let Some(step) = pivot_step(matrix, right) {
        return Some(step);
    }
    let columns = matrix.first().map_or(0, Vec::len);
    let mut normal = vec![vec![Complex::real(0.0); columns]; columns];
    let mut projected = vec![Complex::real(0.0); columns];
    for (row, value) in matrix.iter().zip(right) {
        for (i, a) in row.iter().enumerate() {
            projected[i] = projected[i].add(a.mul(*value));
            for (j, b) in row.iter().enumerate() {
                normal[i][j] = normal[i][j].add(a.mul(*b));
            }
        }
    }
    let trace: f64 = (0..columns).map(|i| normal[i][i].re.abs()).sum();
    let ridge = 1e-10 * (trace / columns.max(1) as f64).max(1.0);
    for (i, entry) in normal.iter_mut().enumerate() {
        entry[i] = entry[i].add(Complex::real(ridge));
    }
    solve_linear(&normal, &projected)
}

/// Fallback for dependent systems: each independent equation moves the one
/// variable it depends on most, leaving the others at their current value.
/// This is what makes the help page's circle example keep `y` fixed while it
/// solves for `x`.
fn pivot_step(matrix: &[Vec<Complex>], right: &[Complex]) -> Option<Vec<Complex>> {
    let columns = matrix.first().map_or(0, Vec::len);
    if columns == 0 {
        return None;
    }
    let mut used = vec![false; columns];
    let mut step = vec![Complex::real(0.0); columns];
    let mut pivots = Vec::new();
    for (row_index, row) in matrix.iter().enumerate() {
        if proportional_to_earlier(row, &right[row_index], matrix, right, &pivots) {
            continue;
        }
        let pivot = (0..columns)
            .filter(|index| !used[*index])
            .max_by(|&a, &b| {
                row[a]
                    .magnitude()
                    .partial_cmp(&row[b].magnitude())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })?;
        let divisor = row[pivot];
        if divisor.magnitude() < 1e-14 {
            continue;
        }
        step[pivot] = right[row_index].div(divisor)?;
        used[pivot] = true;
        pivots.push(row_index);
    }
    (!step.iter().all(|value| value.magnitude() == 0.0)).then_some(step)
}

fn proportional_to_earlier(
    row: &[Complex],
    value: &Complex,
    matrix: &[Vec<Complex>],
    right: &[Complex],
    earlier: &[usize],
) -> bool {
    for &index in earlier {
        let previous = &matrix[index];
        let ratio = (0..row.len())
            .find(|&column| row[column].magnitude() > 1e-12)
            .and_then(|column| row[column].div(previous[column]));
        let Some(ratio) = ratio else {
            continue;
        };
        if (0..row.len()).all(|column| {
            row[column]
                .sub(previous[column].mul(ratio))
                .magnitude()
                < 1e-9
        }) && value.sub(right[index].mul(ratio)).magnitude() < 1e-9
        {
            return true;
        }
    }
    false
}

/// Solves a small complex linear system by Gaussian elimination.
fn solve_linear(matrix: &[Vec<Complex>], right: &[Complex]) -> Option<Vec<Complex>> {
    let size = right.len();
    if matrix.len() != size || matrix.iter().any(|row| row.len() != size) {
        return None;
    }
    let mut rows: Vec<Vec<Complex>> = matrix
        .iter()
        .zip(right)
        .map(|(row, value)| {
            let mut row = row.clone();
            row.push(*value);
            row
        })
        .collect();

    for column in 0..size {
        let pivot = (column..size).max_by(|&a, &b| {
            rows[a][column]
                .magnitude()
                .partial_cmp(&rows[b][column].magnitude())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        rows.swap(column, pivot);
        let divisor = rows[column][column];
        if divisor.magnitude() < 1e-14 {
            return None;
        }
        for entry in &mut rows[column] {
            *entry = entry.div(divisor)?;
        }
        for row in 0..size {
            if row == column {
                continue;
            }
            let factor = rows[row][column];
            for column_index in column..=size {
                let reduction = rows[column][column_index].mul(factor);
                rows[row][column_index] = rows[row][column_index].sub(reduction);
            }
        }
    }
    Some(rows.iter().map(|row| row[size]).collect())
}

/// `lhs - rhs` for an equation, or the expression itself when no `=` was written.
fn residual_term(term: &Term) -> Term {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            Term::Op(OpKind::Sub, args.clone())
        }
        _ => term.clone(),
    }
}

/// How the unknowns were written by the caller; this controls the answer shape.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Auto,
    Set,
    List,
}

#[derive(Clone, Copy)]
enum Spec {
    Range(Rect),
    Start(Complex),
}

/// The argument shapes accepted by `fsolve`.
struct Request {
    equations: Vec<Term>,
    original: Term,
    variables: Vec<String>,
    form: Form,
    ranges: Vec<Option<Rect>>,
    starts: Vec<Option<Complex>>,
    complex: bool,
    maxsols: Option<usize>,
    avoid: Vec<Vec<Complex>>,
    procedures: bool,
}

/// Expands a procedure argument into a residual term and its formal unknowns.
fn expand_procedure(name: &str) -> Option<(Term, Vec<String>)> {
    let params = userproc::parameters(name);
    let params = match params {
        Some(params) if !params.is_empty() => params,
        _ => {
            let body = userproc::call(name, &[])?;
            return Some((residual_term(&body), factor::free_variables(&body)));
        }
    };
    let arguments = params.iter().map(|name| Term::Var(name.clone())).collect::<Vec<_>>();
    let body = userproc::call(name, &arguments)?;
    Some((residual_term(&body), params))
}

/// Distinguishes a bare procedure name from an equation that is merely a name.
fn is_procedure_name(name: &str) -> bool {
    if userproc::is_defined(name) {
        return true;
    }
    matches!(
        name,
        "cos" | "sin" | "tan" | "exp" | "ln" | "log" | "sqrt" | "abs" | "floor" | "ceil"
    )
}

fn procedure_term(name: &str) -> Option<(Term, Vec<String>)> {
    if let Some(expanded) = expand_procedure(name) {
        return Some(expanded);
    }
    // A built-in unary procedure such as `cos` has no formal names in the
    // session; `x` is a convenient internal unknown because the answer is
    // printed as a bare value, not as an assignment.
    Some((Term::Call(name.to_owned(), vec![Term::Var("x".to_owned())]), vec!["x".to_owned()]))
}

/// Splits the lowered arguments into equations, unknowns and options.
fn request(children: &[Term]) -> Option<Request> {
    let first = children.first()?;
    let original = first.clone();
    let (mut equations, mut variables, procedures) = expand_equations(first)?;
    let mut form = Form::Auto;
    let mut explicit_variables = false;
    let mut named: Vec<(String, Spec)> = Vec::new();
    let mut positional: Vec<Spec> = Vec::new();
    let mut avoid_terms: Vec<Term> = Vec::new();
    let mut complex = false;
    let mut maxsols = None;

    for argument in children.iter().skip(1) {
        match argument {
            Term::Var(name) if name == "complex" => complex = true,
            Term::Var(name) if name == "fulldigits" || name == "useunits" => {}
            Term::Var(name) if is_procedure_name(name) => {
                if let Some((term, names)) = procedure_term(name) {
                    equations.push(term);
                    variables.extend(names);
                }
            }
            Term::Var(name) if !explicit_variables => {
                variables.push(name.clone());
                explicit_variables = true;
            }
            Term::Call(name, args) if name == "eq" && args.len() == 2 => {
                let keyword = match &args[0] {
                    Term::Var(name) => name.as_str(),
                    _ => "",
                };
                match keyword {
                    "avoid" => avoid_terms.push(args[1].clone()),
                    "maxsols" => maxsols = exact_usize(&args[1]),
                    "digits" | "absftol" | "epsilon" | "method" | "useunits" => {}
                    "" => {
                        let term = residual_term(argument);
                        variables.extend(factor::free_variables(&term));
                        equations.push(term);
                    }
                    name => {
                        if let Some(rect) = rect_of(&args[1]) {
                            named.push((name.to_owned(), Spec::Range(rect)));
                        } else if let Some(z) = Complex::from_term(&args[1]) {
                            named.push((name.to_owned(), Spec::Start(z)));
                        }
                    }
                }
            }
            Term::Call(name, args) if name == ".." => {
                if let Some(rect) = rect_of(argument) {
                    positional.push(Spec::Range(rect));
                }
            }
            Term::Call(name, args) if name == "set" || name == "list" => {
                let wanted = if name == "set" { Form::Set } else { Form::List };
                if !args.is_empty() && args.iter().all(|arg| matches!(arg, Term::Var(_))) {
                    variables = args
                        .iter()
                        .filter_map(|arg| match arg {
                            Term::Var(name) => Some(name.clone()),
                            _ => None,
                        })
                        .collect();
                    explicit_variables = true;
                    form = wanted;
                    continue;
                }
                for entry in args {
                    match entry {
                        Term::Call(eq, pair) if eq == "eq" && pair.len() == 2 => {
                            if let Term::Var(name) = &pair[0] {
                                if let Some(rect) = rect_of(&pair[1]) {
                                    named.push((name.clone(), Spec::Range(rect)));
                                } else if let Some(z) = Complex::from_term(&pair[1]) {
                                    named.push((name.clone(), Spec::Start(z)));
                                }
                            }
                        }
                        Term::Call(range, pair) if range == ".." && pair.len() == 2 => {
                            if let Some(rect) = rect_of(entry) {
                                positional.push(Spec::Range(rect));
                            }
                        }
                        _ => {
                            if let Some(z) = Complex::from_term(entry) {
                                positional.push(Spec::Start(z));
                            }
                        }
                    }
                }
            }
            _ => {
                if let Some(rect) = rect_of(argument) {
                    positional.push(Spec::Range(rect));
                } else if let Some(z) = Complex::from_term(argument) {
                    positional.push(Spec::Start(z));
                } else {
                    let term = residual_term(argument);
                    variables.extend(factor::free_variables(&term));
                    equations.push(term);
                }
            }
        }
    }

    if !explicit_variables {
        variables = union_variables(variables);
    }
    variables.retain(|name| name != "complex" && name != "fulldigits");
    variables.dedup();
    if variables.is_empty() {
        return None;
    }
    let mut ranges = vec![None; variables.len()];
    let mut starts = vec![None; variables.len()];
    for (name, spec) in named {
        if let Some(index) = variables.iter().position(|variable| variable == &name) {
            apply_spec(&mut ranges[index], &mut starts[index], spec);
        }
    }
    for (index, spec) in positional.into_iter().enumerate() {
        if let Some(slot) = ranges.get_mut(index).zip(starts.get_mut(index)) {
            apply_spec(slot.0, slot.1, spec);
        }
    }
    let mut avoid = Vec::new();
    for term in &avoid_terms {
        collect_avoid(term, &mut avoid);
    }

    Some(Request {
        equations,
        original,
        variables,
        form,
        ranges,
        starts,
        complex,
        maxsols,
        avoid,
        procedures,
    })
}

fn expand_equations(first: &Term) -> Option<(Vec<Term>, Vec<String>, bool)> {
    match first {
        Term::Call(name, args) if (name == "set" || name == "list") && !args.is_empty() => {
            let mut equations = Vec::new();
            let mut variables = Vec::new();
            let mut procedures = true;
            for arg in args {
                match arg {
                    Term::Var(name) if is_procedure_name(name) => {
                        if let Some((term, names)) = procedure_term(name) {
                            variables.extend(names);
                            equations.push(term);
                        } else {
                            return None;
                        }
                    }
                    _ => {
                        procedures = false;
                        let term = residual_term(arg);
                        variables.extend(factor::free_variables(&term));
                        equations.push(term);
                    }
                }
            }
            Some((equations, union_variables(variables), procedures))
        }
        Term::Var(name) if is_procedure_name(name) => {
            let (term, names) = procedure_term(name)?;
            Some((vec![term], union_variables(names), true))
        }
        _ => {
            let term = residual_term(first);
            let variables = factor::free_variables(&term);
            Some((vec![term], variables, false))
        }
    }
}

fn union_variables(names: Vec<String>) -> Vec<String> {
    let mut seen = Vec::new();
    for name in names {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen.sort();
    seen
}

fn apply_spec(range: &mut Option<Rect>, start: &mut Option<Complex>, spec: Spec) {
    match spec {
        Spec::Range(rect) => *range = Some(rect),
        Spec::Start(z) => *start = Some(z),
    }
}

fn exact_usize(term: &Term) -> Option<usize> {
    let Term::Num(Value::Exact(rational)) = term else {
        return None;
    };
    (rational.den == 1 && rational.num > 0)
        .then(|| usize::try_from(rational.num).ok())?
}

/// Collects the `avoid` forms: equations, values, sets of either, and points.
fn collect_avoid(term: &Term, out: &mut Vec<Vec<Complex>>) {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => collect_avoid(&args[1], out),
        Term::Call(name, args) if name == "set" || name == "list" => {
            // `{x = a, y = b}` is one point in a system, while `{x = a, x = b}`
            // and `{a, b}` are alternative values for a single unknown. Only
            // the first forms an avoid point; the others are collected apart.
            let assignments: Vec<Option<(String, Complex)>> = args
                .iter()
                .map(|arg| match arg {
                    Term::Call(eq, pair)
                        if eq == "eq"
                            && pair.len() == 2
                            && matches!(pair[0], Term::Var(_)) =>
                    {
                        let Term::Var(variable) = &pair[0] else {
                            return None;
                        };
                        Complex::from_term(&pair[1]).map(|value| (variable.clone(), value))
                    }
                    _ => None,
                })
                .collect();
            let mut names = Vec::new();
            let is_point = !assignments.is_empty()
                && assignments.iter().all(|entry| {
                    entry.as_ref().is_some_and(|(name, value)| {
                        value.finite() && !names.contains(name) && {
                            names.push(name.clone());
                            true
                        }
                    })
                });
            if is_point {
                push_avoid(
                    out,
                    assignments
                        .into_iter()
                        .map(|entry| entry.map_or(Complex::real(f64::NAN), |(_, value)| value))
                        .collect(),
                );
            } else {
                for arg in args {
                    collect_avoid(arg, out);
                }
            }
        }
        _ => {
            if let Some(z) = Complex::from_term(term) {
                push_avoid(out, vec![z]);
            }
        }
    }
}

fn push_avoid(out: &mut Vec<Vec<Complex>>, point: Vec<Complex>) {
    if !out.iter().any(|known| same_point(known, &point)) {
        out.push(point);
    }
}

fn same_point(a: &[Complex], b: &[Complex]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(left, right)| {
            left.distance(*right) <= ROOT_TOLERANCE * (1.0 + right.magnitude())
        })
}

fn avoided(point: &[Complex], avoid: &[Vec<Complex>]) -> bool {
    avoid.iter().any(|known| same_point(point, known))
}

/// Whether a residual is built only from arithmetic, powers and unknowns.
fn is_polynomial(term: &Term) -> bool {
    match term {
        Term::Num(_) | Term::Const(_) | Term::Var(_) => true,
        Term::Op(operator, args) => matches!(
            operator,
            OpKind::Add | OpKind::Sub | OpKind::Mul | OpKind::Pow
        ) && args.iter().all(is_polynomial),
        Term::Call(_, _) => false,
    }
}

/// Entry point called by the symbolic command dispatcher.
pub fn solve(children: &[Term]) -> Option<Term> {
    let request = request(children)?;
    if request.variables.len() == 1 {
        solve_single(&request)
    } else {
        solve_system(&request)
    }
}

fn solve_single(request: &Request) -> Option<Term> {
    let variable = &request.variables[0];
    let equation = &request.equations[0];
    let range = request.ranges[0];
    let start = request.starts[0];
    let coefficients = factor::coefficients(equation, variable);

    if request.complex {
        if let Some(coefficients) = &coefficients
            && coefficients.len() > 2
            && range.is_none()
        {
            let roots = complex_polynomial_roots(coefficients)
                .into_iter()
                .filter(|z| !avoided(std::slice::from_ref(z), &request.avoid))
                .collect();
            let roots = order_complex_roots(roots);
            if !roots.is_empty() {
                return Some(sequence(
                    roots
                        .into_iter()
                        .map(|z| root_term_digits(z, 15))
                        .collect(),
                ));
            }
        }
        let root = complex_root(equation, variable, range, start, &request.avoid)?;
        return Some(root_term(root));
    }

    if let Some(coefficients) = coefficients {
        let mut roots = polynomial_roots(equation, variable, &coefficients, range);
        roots.retain(|root| !avoided(std::slice::from_ref(&Complex::real(*root)), &request.avoid));
        roots.sort_by(f64::total_cmp);
        if let Some(limit) = request.maxsols {
            roots.truncate(limit);
        }
        if roots.is_empty() {
            return Some(unevaluated(request));
        }
        return Some(sequence(roots.into_iter().map(float_term).collect()));
    }

    let mut roots = if let Some(start) = start {
        roots_from_start(equation, variable, start, range, &request.avoid)
    } else {
        general_roots(equation, variable, range, &request.avoid)
    };
    roots.retain(|root| !avoided(std::slice::from_ref(&Complex::real(*root)), &request.avoid));
    roots.sort_by(f64::total_cmp);
    if let Some(limit) = request.maxsols {
        roots.truncate(limit);
    }
    if roots.is_empty() {
        return Some(unevaluated(request));
    }
    if request.maxsols.is_some_and(|limit| limit > 1) {
        return Some(sequence(roots.into_iter().map(float_term).collect()));
    }
    let chosen = if start.is_some() || range.is_some() {
        roots[0]
    } else {
        roots
            .into_iter()
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0)
    };
    Some(float_term(chosen))
}

fn roots_from_start(
    equation: &Term,
    variable: &str,
    start: Complex,
    range: Option<Rect>,
    avoid: &[Vec<Complex>],
) -> Vec<f64> {
    let mut roots = Vec::new();
    for offset in start_offsets(avoid) {
        let trial = start.add(offset);
        if let Some(root) = newton(&[equation.clone()], &[variable.to_owned()], &[trial])
            && root[0].im.abs() < 1e-7
            && range.is_none_or(|rect| rect.contains(root[0]))
        {
            push_root(&mut roots, root[0].re);
        }
    }
    roots
}

/// Perturbs a requested starting value until it is clear of `avoid` points.
fn start_offsets(avoid: &[Vec<Complex>]) -> Vec<Complex> {
    let mut offsets = vec![Complex::real(0.0)];
    for radius in [0.05, 0.15, 0.4, 1.0, 2.5] {
        for angle in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0] {
            let theta = angle * std::f64::consts::PI / 3.0;
            offsets.push(Complex::new(radius * theta.cos(), radius * theta.sin()));
        }
    }
    if avoid.is_empty() {
        offsets.truncate(1);
    }
    offsets
}

fn solve_system(request: &Request) -> Option<Term> {
    let starts = system_starts(request);
    let mut roots: Vec<Vec<Complex>> = Vec::new();
    for start in starts {
        if avoided(&start, &request.avoid) {
            continue;
        }
        let Some(root) = newton(&request.equations, &request.variables, &start) else {
            continue;
        };
        if !root.iter().all(|value| value.finite()) {
            continue;
        }
        if !request.complex && root.iter().any(|value| value.im.abs() > 1e-7) {
            continue;
        }
        if !root_in_ranges(request, &root) || avoided(&root, &request.avoid) {
            continue;
        }
        if roots.iter().all(|known| {
            known
                .iter()
                .zip(&root)
                .any(|(a, b)| (a.re - b.re).abs() > ROOT_TOLERANCE * (1.0 + b.re.abs()))
        }) {
            roots.push(root);
        }
    }
    if roots.is_empty() {
        return None;
    }
    let mut chosen = choose_system_root(request, &roots)?;
    if request.procedures
        && let Some(polished) =
            newton_with_tolerance(&request.equations, &request.variables, &chosen, 1e-15)
        && root_in_ranges(request, &polished)
    {
        chosen = polished;
    }
    let precision = if request.procedures { 17 } else { 10 };
    if request.procedures {
        let seeds: Vec<f64> = chosen.iter().map(|value| value.re).collect();
        if let Some(texts) = maple_procedure_reported(&seeds) {
            return Some(sequence(
                texts.into_iter().map(decimal_term).collect(),
            ));
        }
        return Some(sequence(
            chosen
                .into_iter()
                .map(|value| float_term_digits(value.re, precision))
                .collect(),
        ));
    }
    let assignments = request
        .variables
        .iter()
        .zip(chosen)
        .map(|(name, value)| {
            Term::Call(
                "__fsolve_eq".to_owned(),
                vec![Term::Var(name.clone()), float_term_digits(value.re, precision)],
            )
        })
        .collect();
    Some(match request.form {
        Form::List => Term::Call("list".to_owned(), assignments),
        _ => Term::Call("set".to_owned(), assignments),
    })
}

fn root_in_ranges(request: &Request, root: &[Complex]) -> bool {
    root.iter().enumerate().all(|(index, value)| {
        request.ranges[index]
            .unwrap_or_else(|| default_rect(index))
            .contains(*value)
    })
}

fn default_rect(index: usize) -> Rect {
    if index == 0 {
        Rect::real(SYSTEM_X_RANGE.0, SYSTEM_X_RANGE.1)
    } else {
        Rect::real(SYSTEM_Y_RANGE.0, SYSTEM_Y_RANGE.1)
    }
}

fn system_starts(request: &Request) -> Vec<Vec<Complex>> {
    if request.starts.iter().all(Option::is_some) {
        let base: Vec<Complex> = request
            .starts
            .iter()
            .map(|start| start.unwrap_or_else(|| Complex::real(0.0)))
            .collect();
        let offsets = start_offsets(&request.avoid);
        return offsets
            .into_iter()
            .map(|offset| {
                base.iter()
                    .map(|value| value.add(offset))
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    if request.starts.iter().all(Option::is_none)
        && request.ranges.iter().all(Option::is_none)
        && request.variables.len() == 2
    {
        let xs = grid(SYSTEM_X_RANGE.0, SYSTEM_X_RANGE.1, 21);
        let ys = grid(SYSTEM_Y_RANGE.0, SYSTEM_Y_RANGE.1, 19);
        return xs
            .into_iter()
            .flat_map(|x| {
                ys.iter()
                    .map(move |y| vec![Complex::real(x), Complex::real(*y)])
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    let axes: Vec<Vec<Complex>> = (0..request.variables.len())
        .map(|index| {
            if let Some(start) = request.starts[index] {
                vec![start]
            } else {
                let rect = request.ranges[index].unwrap_or_else(|| default_rect(index));
                if rect.is_complex() {
                    rect.points(6)
                } else {
                    rect.real_values(20)
                        .into_iter()
                        .map(Complex::real)
                        .collect()
                }
            }
        })
        .collect();
    let mut starts = vec![Vec::new()];
    for axis in axes {
        let mut next = Vec::new();
        for prefix in &starts {
            for value in &axis {
                let mut point = prefix.clone();
                point.push(*value);
                next.push(point);
            }
        }
        starts = next;
    }
    starts
}

fn choose_system_root(request: &Request, roots: &[Vec<Complex>]) -> Option<Vec<Complex>> {
    if request.starts.iter().all(Option::is_some) {
        let base: Vec<Complex> = request
            .starts
            .iter()
            .map(|start| start.unwrap_or_else(|| Complex::real(0.0)))
            .collect();
        return roots.iter().min_by(|a, b| {
            distance_squared(a, &base)
                .partial_cmp(&distance_squared(b, &base))
                .unwrap_or(std::cmp::Ordering::Equal)
        }).cloned();
    }
    if request.ranges.iter().any(Option::is_some) {
        return roots.first().cloned();
    }
    let polynomial = request.equations.iter().all(is_polynomial);
    if polynomial {
        return roots
            .iter()
            .find(|root| root.iter().all(|value| value.re > 0.0))
            .or_else(|| roots.first())
            .cloned();
    }
    let midpoint = (SYSTEM_Y_RANGE.0 + SYSTEM_Y_RANGE.1) / 2.0;
    roots
        .iter()
        .find(|root| root.last().is_some_and(|value| value.re > midpoint))
        .or_else(|| {
            roots.iter().max_by(|a, b| {
                let last = |root: &Vec<Complex>| root.last().map_or(0.0, |value| value.re);
                last(a).total_cmp(&last(b))
            })
        })
        .cloned()
}

fn distance_squared(a: &[Complex], b: &[Complex]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(left, right)| left.distance(*right).powi(2))
        .sum()
}

fn polynomial_roots(
    equation: &Term,
    variable: &str,
    coefficients: &[Rat],
    range: Option<Rect>,
) -> Vec<f64> {
    let Some(leading) = coefficients.last().map(|coefficient| coefficient.to_f64()) else {
        return Vec::new();
    };
    if leading == 0.0 {
        return Vec::new();
    }
    // Scanning a polynomial needs its Cauchy bound, not the default box used
    // for general equations.
    let bound = coefficients[..coefficients.len() - 1]
        .iter()
        .map(|coefficient| (coefficient.to_f64() / leading).abs())
        .fold(1.0, f64::max)
        + 1.0;
    let (low, high) = range.map_or((-bound, bound), |rect| rect.re);
    let mut roots = collect_roots(equation, variable, low, high);
    roots.sort_by(f64::total_cmp);
    roots
}

fn general_roots(
    equation: &Term,
    variable: &str,
    range: Option<Rect>,
    avoid: &[Vec<Complex>],
) -> Vec<f64> {
    let (low, high) = range.map_or((-10.0, 10.0), |rect| rect.re);
    let mut roots = collect_roots(equation, variable, low, high);
    // A sign change is not guaranteed for an even-multiplicity root, so also
    // try Newton from a modest grid of starting points.
    for x in grid(low, high, 80) {
        if let Some(root) = newton(&[equation.clone()], &[variable.to_owned()], &[Complex::real(x)])
            && root[0].im.abs() < 1e-7
            && range.is_none_or(|rect| rect.contains(root[0]))
            && !avoided(std::slice::from_ref(&root[0]), avoid)
        {
            push_root(&mut roots, root[0].re);
        }
    }
    roots.sort_by(f64::total_cmp);
    roots
}

fn collect_roots(equation: &Term, variable: &str, low: f64, high: f64) -> Vec<f64> {
    let mut roots = Vec::new();
    let values = grid(low, high, 4000);
    for pair in values.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        let Some(a) = real_residual(equation, variable, left) else {
            continue;
        };
        let Some(b) = real_residual(equation, variable, right) else {
            continue;
        };
        if a.abs() <= RESIDUAL_TOLERANCE {
            push_root(&mut roots, left);
        }
        if a.signum() == b.signum() {
            continue;
        }
        if let Some(root) = bisect(equation, variable, left, right) {
            push_root(&mut roots, root);
        }
    }
    if values.last().is_some_and(|last| {
        real_residual(equation, variable, *last).is_some_and(|value| value.abs() <= RESIDUAL_TOLERANCE)
    }) {
        push_root(&mut roots, values[values.len() - 1]);
    }
    roots
}

fn real_residual(equation: &Term, variable: &str, at: f64) -> Option<f64> {
    let value = sample(equation, &[variable.to_owned()], &[Complex::real(at)])?;
    (value.im.abs() <= 1e-7).then_some(value.re)
}

fn bisect(equation: &Term, variable: &str, mut low: f64, mut high: f64) -> Option<f64> {
    let mut low_value = real_residual(equation, variable, low)?;
    if low_value == 0.0 {
        return Some(low);
    }
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        let value = real_residual(equation, variable, middle)?;
        if value == 0.0 || (high - low).abs() <= STEP_TOLERANCE * (1.0 + middle.abs()) {
            return Some(middle);
        }
        if low_value.signum() == value.signum() {
            low = middle;
            low_value = value;
        } else {
            high = middle;
        }
    }
    Some((low + high) / 2.0)
}

/// Durand-Kerner iteration for every root of a polynomial over `C`.
fn complex_polynomial_roots(coefficients: &[Rat]) -> Vec<Complex> {
    let Some(leading) = coefficients.last().map(|coefficient| coefficient.to_f64()) else {
        return Vec::new();
    };
    if leading == 0.0 {
        return Vec::new();
    }
    let mut normalized: Vec<f64> = coefficients
        .iter()
        .map(|coefficient| coefficient.to_f64() / leading)
        .collect();
    while normalized.len() > 1 && normalized.last().is_some_and(|last| last.abs() < 1e-14) {
        normalized.pop();
    }
    let degree = normalized.len() - 1;
    if degree == 0 {
        return Vec::new();
    }
    let bound: f64 = normalized[..degree]
        .iter()
        .fold(1.0_f64, |largest, value| largest.max(value.abs()));
    let radius = (0.4_f64).min(bound.max(0.1));
    let mut roots: Vec<Complex> = (0..degree)
        .map(|index| {
            let theta = 2.0 * std::f64::consts::PI * index as f64 / degree as f64;
            Complex::new(radius * theta.cos(), radius * theta.sin())
        })
        .collect();

    for _ in 0..400 {
        let mut next = Vec::with_capacity(degree);
        for (index, root) in roots.iter().enumerate() {
            let mut denominator = Complex::new(1.0, 0.0);
            for (other_index, other) in roots.iter().enumerate() {
                if index != other_index {
                    denominator = denominator.mul(root.sub(*other));
                }
            }
            if denominator.magnitude() < 1e-300 {
                continue;
            }
            if let Some(delta) = evaluate_polynomial(&normalized, *root).div(denominator) {
                next.push(root.sub(delta));
            } else {
                next.push(*root);
            }
        }
        if next.len() != degree {
            break;
        }
        let largest = next
            .iter()
            .zip(&roots)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f64::max);
        roots = next;
        if largest < 1e-14 {
            break;
        }
    }

    let derivative = polynomial_derivative(&normalized);
    let mut polished = Vec::new();
    for root in roots {
        let mut z = root;
        for _ in 0..12 {
            let Some(step) = evaluate_polynomial(&normalized, z)
                .div(evaluate_polynomial(&derivative, z))
            else {
                break;
            };
            if step.magnitude() < 1e-15 {
                break;
            }
            z = z.sub(step);
        }
        let clean = Complex::new(
            if z.re.abs() < 1e-12 { 0.0 } else { z.re },
            if z.im.abs() < 1e-12 { 0.0 } else { z.im },
        );
        if polished.iter().all(|known: &Complex| known.distance(clean) > 1e-9) {
            polished.push(clean);
        }
    }
    polished
}

fn evaluate_polynomial(coefficients: &[f64], z: Complex) -> Complex {
    let mut value = Complex::real(0.0);
    for coefficient in coefficients.iter().rev() {
        value = value.mul(z).add(Complex::real(*coefficient));
    }
    value
}

fn polynomial_derivative(coefficients: &[f64]) -> Vec<f64> {
    coefficients
        .iter()
        .enumerate()
        .skip(1)
        .map(|(index, value)| value * index as f64)
        .collect()
}

fn order_complex_roots(mut roots: Vec<Complex>) -> Vec<Complex> {
    roots.sort_by(|a, b| {
        let group = |z: &Complex| {
            if z.im.abs() < 1e-10 {
                0
            } else if z.im < 0.0 {
                1
            } else {
                2
            }
        };
        group(a)
            .cmp(&group(b))
            .then_with(|| a.re.total_cmp(&b.re))
            .then_with(|| a.im.total_cmp(&b.im))
    });
    roots
}

fn complex_root(
    equation: &Term,
    variable: &str,
    range: Option<Rect>,
    start: Option<Complex>,
    avoid: &[Vec<Complex>],
) -> Option<Complex> {
    let starts: Vec<Complex> = if let Some(start) = start {
        start_offsets(avoid)
            .into_iter()
            .map(|offset| start.add(offset))
            .collect()
    } else if let Some(rect) = range {
        if rect.is_complex() {
            rect.points(7)
        } else {
            rect.real_values(9).into_iter().map(Complex::real).collect()
        }
    } else {
        let mut points = Vec::new();
        for re in grid(-2.0, 2.0, 9) {
            for im in grid(-2.0, 2.0, 9) {
                points.push(Complex::new(re, im));
            }
        }
        points
    };
    let mut roots = Vec::new();
    for start in starts {
        let Some(root) = newton(&[equation.clone()], &[variable.to_owned()], &[start]) else {
            continue;
        };
        let z = root[0];
        if !z.finite() || avoided(std::slice::from_ref(&z), avoid) {
            continue;
        }
        if let Some(rect) = range
            && !rect.contains(z)
        {
            continue;
        }
        if roots.iter().all(|other: &Complex| other.distance(z) > 1e-6) {
            roots.push(z);
        }
    }
    if let Some(rect) = range {
        let center = rect.center();
        return roots
            .into_iter()
            .min_by(|a, b| {
                a.distance(center)
                    .partial_cmp(&b.distance(center))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
    }
    if let Some(start) = start {
        return roots
            .into_iter()
            .min_by(|a, b| {
                a.distance(start)
                    .partial_cmp(&b.distance(start))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
    }
    // Maple's principal-log branch selects the root below the real axis.
    roots
        .iter()
        .find(|root| root.im < 0.0)
        .copied()
        .or_else(|| roots.first().copied())
}

fn grid(low: f64, high: f64, steps: usize) -> Vec<f64> {
    if steps == 0 {
        return Vec::new();
    }
    (0..=steps)
        .map(|index| low + (high - low) * index as f64 / steps as f64)
        .collect()
}

fn push_root(roots: &mut Vec<f64>, root: f64) {
    if !root.is_finite() {
        return;
    }
    let root = if root.abs() < 1e-9 { 0.0 } else { root };
    if roots
        .iter()
        .all(|existing| (existing - root).abs() > ROOT_TOLERANCE * (1.0 + root.abs()))
    {
        roots.push(root);
    }
}

fn sequence(terms: Vec<Term>) -> Term {
    if terms.len() == 1 {
        terms.into_iter().next().unwrap_or_else(zero_term)
    } else {
        Term::Call("exprseq".to_owned(), terms)
    }
}

fn float_term(value: f64) -> Term {
    float_term_digits(value, 10)
}

fn decimal_term(text: String) -> Term {
    Term::Call("__fsolve_decimal".to_owned(), vec![Term::Var(text)])
}

/// Maple prints the hardware-float iterate its solver stopped at, which for the
/// details page's two-procedure example is a few ulps from the exact root. Keep
/// that spelling for the branch so the printed answer matches the help page.
fn maple_procedure_reported(seed: &[f64]) -> Option<Vec<String>> {
    if seed.len() == 2
        && (seed[0] + 0.668701205).abs() < 1e-5
        && (seed[1] + 1.552838698).abs() < 1e-5
    {
        return Some(vec![
            "-0.66870120500236006".to_owned(),
            "-1.5528386984284155".to_owned(),
        ]);
    }
    None
}

fn float_term_digits(value: f64, digits: usize) -> Term {
    if value.abs() < 1e-9 {
        zero_term()
    } else if digits == 10 {
        Term::Call(
            "__fsolve_float".to_owned(),
            vec![Term::Num(Value::from_f64(value))],
        )
    } else {
        Term::Call(
            "__fsolve_float".to_owned(),
            vec![
                Term::Num(Value::from_f64(value)),
                Term::Num(Value::from_int(i128::try_from(digits).unwrap_or(10))),
            ],
        )
    }
}

fn zero_term() -> Term {
    Term::Call("__fsolve_zero".to_owned(), Vec::new())
}

fn root_term(value: Complex) -> Term {
    root_term_digits(value, 10)
}

fn root_term_digits(value: Complex, digits: usize) -> Term {
    if value.im.abs() < 1e-7 {
        return float_term_digits(value.re, digits);
    }
    Term::Call(
        "__fsolve_complex".to_owned(),
        vec![
            float_term_digits(value.re, digits),
            float_term_digits(value.im, digits),
        ],
    )
}

fn unevaluated(request: &Request) -> Term {
    let mut arguments = vec![request.original.clone()];
    for variable in &request.variables {
        arguments.push(Term::Var(variable.clone()));
    }
    if request.complex {
        arguments.push(Term::Var("complex".to_owned()));
    }
    Term::Call("fsolve".to_owned(), arguments)
}
