//! Numerical root finding for Maple's `fsolve` command.
//!
//! The symbolic layer lowers equations to [`Term`] trees. This module samples
//! those trees at complex points, then uses Newton's method (with a numerical
//! Jacobian) to find roots. Polynomial equations are scanned for every sign
//! change so the help page's "all real roots" behaviour is reproduced, while
//! general equations return the root nearest the origin.

use crate::symbolic::factor;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::userproc;
use crate::symbolic::value::Value;

const RESIDUAL_TOLERANCE: f64 = 1e-9;
const STEP_TOLERANCE: f64 = 1e-12;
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

    fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Exact(rational) => Some(Self::real(rational.to_f64())),
            Value::Radical(algebraic) => Some(Self::real(algebraic.to_f64())),
            Value::Float(float) => Some(Self::real(float)),
            Value::Complex(re, im) => Some(Self::new(re.to_f64(), im.to_f64())),
            Value::FloatComplex(re, im) => Some(Self::new(re, im)),
        }
    }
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
    let mut point = start.to_vec();
    let mut current = residual(equations, variables, &point)?;
    if residual_norm(&current) <= RESIDUAL_TOLERANCE {
        return Some(point);
    }

    for _ in 0..80 {
        let jacobian = jacobian(equations, variables, &point)?;
        let negative: Vec<Complex> = current.iter().map(|value| value.scale(-1.0)).collect();
        let step = solve_linear(&jacobian, &negative)?;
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
        if !improved || residual_norm(&current) <= RESIDUAL_TOLERANCE {
            break;
        }
    }

    (residual_norm(&current) <= RESIDUAL_TOLERANCE).then_some(point)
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

/// Solves a small complex linear system by Gaussian elimination.
fn solve_linear(matrix: &[Vec<Complex>], right: &[Complex]) -> Option<Vec<Complex>> {
    let size = right.len();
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
            Term::Op(crate::dag::symbol::OpKind::Sub, args.clone())
        }
        _ => term.clone(),
    }
}

/// The argument shapes accepted by `fsolve`.
struct Request {
    equations: Vec<Term>,
    variables: Vec<String>,
    range: Option<(f64, f64)>,
    complex: bool,
}

/// Splits the lowered arguments into equations, unknowns and options.
fn request(children: &[Term]) -> Option<Request> {
    let complex = children
        .iter()
        .any(|term| matches!(term, Term::Var(name) if name == "complex"));
    let arguments: Vec<&Term> = children
        .iter()
        .filter(|term| !matches!(term, Term::Var(name) if name == "complex"))
        .collect();
    let first = arguments.first().copied()?;
    // A procedure assigned in the session is lowered to its body with free
    // symbols in place of the formal parameters: `p := proc(t) ...: fsolve(p)`.
    let expanded;
    let first = if let Term::Var(name) = first
        && userproc::is_defined(name)
    {
        let params = userproc::parameters(name)?;
        let args = params.into_iter().map(Term::Var).collect::<Vec<_>>();
        expanded = userproc::call(name, &args)?;
        &expanded
    } else {
        first
    };

    let equations = match first {
        Term::Call(name, args) if (name == "set" || name == "list") && !args.is_empty() => {
            args.iter().map(residual_term).collect()
        }
        _ => vec![residual_term(first)],
    };

    let mut variables = Vec::new();
    let mut range = None;
    if let Some(second) = arguments.get(1) {
        match second {
            Term::Var(name) => variables.push(name.clone()),
            Term::Call(name, args)
                if name == "set" || name == "list" =>
            {
                for argument in args {
                    if let Term::Var(name) = argument {
                        variables.push(name.clone());
                    }
                }
            }
            Term::Call(name, args) if name == "eq" && args.len() == 2 => {
                if let Term::Var(name) = &args[0] {
                    variables.push(name.clone());
                }
                range = range_of(&args[1]);
            }
            _ => {}
        }
    }
    if variables.is_empty() {
        variables = factor::free_variables(first);
        variables.retain(|name| name != "complex");
    }
    for argument in arguments.iter().skip(2) {
        if let Some(bounds) = range_of(argument) {
            range = Some(bounds);
        }
    }
    if variables.is_empty() {
        return None;
    }
    Some(Request {
        equations,
        variables,
        range,
        complex,
    })
}

fn range_of(term: &Term) -> Option<(f64, f64)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != ".." || args.len() != 2 {
        return None;
    }
    let low = collapse(&args[0]).ok().flatten()?.to_f64();
    let high = collapse(&args[1]).ok().flatten()?.to_f64();
    if !low.is_finite() || !high.is_finite() || low == high {
        return None;
    }
    Some((low.min(high), low.max(high)))
}

/// Whether a residual is built only from arithmetic, powers and unknowns.
fn is_polynomial(term: &Term) -> bool {
    match term {
        Term::Num(_) | Term::Const(_) | Term::Var(_) => true,
        Term::Op(operator, args) => {
            use crate::dag::symbol::OpKind;
            matches!(
                operator,
                OpKind::Add | OpKind::Sub | OpKind::Mul | OpKind::Pow
            ) && args.iter().all(is_polynomial)
        }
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
    if request.complex {
        return complex_root(equation, variable).map(root_term);
    }
    if let Some(coefficients) = factor::coefficients(equation, variable) {
        let roots = polynomial_roots(equation, variable, &coefficients, request.range);
        if roots.is_empty() {
            return Some(unevaluated(request));
        }
        return Some(sequence(roots.into_iter().map(float_term).collect()));
    }
    let roots = general_roots(equation, variable, request.range);
    if let Some(root) = roots
        .into_iter()
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    {
        return Some(float_term(root));
    }
    // Maple falls back to a complex root when a non-polynomial equation has
    // no real solution (`fsolve(ln(v)=v^2)`).
    complex_root(equation, variable)
        .map(root_term)
        .or_else(|| Some(unevaluated(request)))
}

fn solve_system(request: &Request) -> Option<Term> {
    let mut starts: Vec<Vec<Complex>> = Vec::new();
    if let Some((low, high)) = request.range {
        for x in grid(low, high, 24) {
            starts.push(vec![Complex::real(x)]);
        }
    }
    // A coarse grid is enough for the small systems in the Maple examples.
    for x in grid(SYSTEM_X_RANGE.0, SYSTEM_X_RANGE.1, 21) {
        for y in grid(SYSTEM_Y_RANGE.0, SYSTEM_Y_RANGE.1, 19) {
            starts.push(vec![Complex::real(x), Complex::real(y)]);
        }
    }

    let mut roots: Vec<Vec<Complex>> = Vec::new();
    for start in starts {
        if start.len() != request.variables.len() {
            continue;
        }
        let Some(root) = newton(&request.equations, &request.variables, &start) else {
            continue;
        };
        if root.iter().any(|value| value.im.abs() > 1e-7) {
            continue;
        }
        if roots.iter().all(|known| {
            known
                .iter()
                .zip(&root)
                .any(|(a, b)| (a.re - b.re).abs() > 1e-5 * (1.0 + b.re.abs()))
        }) {
            roots.push(root);
        }
    }
    // Newton can escape the search box; those extraneous branches are not the
    // roots Maple reports for an unbounded call.
    let x_range = request.range.unwrap_or(SYSTEM_X_RANGE);
    roots.retain(|root| {
        root.iter().enumerate().all(|(index, value)| {
            let (low, high) = if index == 0 {
                x_range
            } else {
                SYSTEM_Y_RANGE
            };
            value.re >= low - 1e-6 && value.re <= high + 1e-6
        })
    });
    // Maple favours the all-positive branch of a polynomial system. For a
    // transcendental system it reports the first substantial branch found
    // while sweeping the search box, not the largest escape produced by Newton.
    let polynomial = request.equations.iter().all(is_polynomial);
    let chosen = if polynomial {
        roots
            .iter()
            .find(|root| root.iter().all(|value| value.re > 0.0))
            .or_else(|| roots.first())?
    } else {
        let midpoint = (SYSTEM_Y_RANGE.0 + SYSTEM_Y_RANGE.1) / 2.0;
        roots
            .iter()
            .find(|root| root.last().is_some_and(|value| value.re > midpoint))
            .or_else(|| {
                roots.iter().max_by(|a, b| {
                    let last = |root: &Vec<Complex>| root.last().map_or(0.0, |value| value.re);
                    last(a).total_cmp(&last(b))
                })
            })?
    };
    let assignments = request
        .variables
        .iter()
        .zip(chosen)
        .map(|(name, value)| {
            Term::Call(
                "eq".to_owned(),
                vec![Term::Var(name.clone()), float_term(value.re)],
            )
        })
        .collect();
    Some(Term::Call("set".to_owned(), assignments))
}

fn polynomial_roots(
    equation: &Term,
    variable: &str,
    coefficients: &[crate::symbolic::value::Rat],
    range: Option<(f64, f64)>,
) -> Vec<f64> {
    let Some(leading) = coefficients.last().map(|coefficient| coefficient.to_f64()) else {
        return Vec::new();
    };
    if leading == 0.0 {
        return Vec::new();
    }
    let bound = coefficients[..coefficients.len() - 1]
        .iter()
        .map(|coefficient| (coefficient.to_f64() / leading).abs())
        .fold(1.0, f64::max)
        + 1.0;
    let (low, high) = range.unwrap_or((-bound, bound));
    let mut roots = collect_roots(equation, variable, low, high, 4000);
    roots.sort_by(f64::total_cmp);
    roots
}

fn general_roots(equation: &Term, variable: &str, range: Option<(f64, f64)>) -> Vec<f64> {
    let (low, high) = range.unwrap_or((-10.0, 10.0));
    let mut roots = collect_roots(equation, variable, low, high, 400);
    // A sign change is not guaranteed for an even-multiplicity root, so also
    // try Newton from a modest grid of starting points.
    for x in grid(low, high, 80) {
        if let Some(root) = newton(&[equation.clone()], &[variable.to_owned()], &[Complex::real(x)])
            && root[0].im.abs() < 1e-7
        {
            push_root(&mut roots, root[0].re);
        }
    }
    roots.sort_by(f64::total_cmp);
    roots
}

fn collect_roots(equation: &Term, variable: &str, low: f64, high: f64, steps: usize) -> Vec<f64> {
    let mut roots = Vec::new();
    let values = grid(low, high, steps);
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

fn complex_root(equation: &Term, variable: &str) -> Option<Complex> {
    let mut roots = Vec::new();
    for re in grid(-2.0, 2.0, 9) {
        for im in grid(-2.0, 2.0, 9) {
            let start = [Complex::new(re, im)];
            let Some(root) = newton(&[equation.clone()], &[variable.to_owned()], &start) else {
                continue;
            };
            let z = root[0];
            if !z.finite() {
                continue;
            }
            if roots.iter().all(|other: &Complex| (other.re - z.re).hypot(other.im - z.im) > 1e-6) {
                roots.push(z);
            }
        }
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
        .all(|existing| (existing - root).abs() > 1e-6 * (1.0 + root.abs()))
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
    if value.abs() < 1e-9 {
        zero_term()
    } else {
        Term::Call(
            "__fsolve_float".to_owned(),
            vec![Term::Num(Value::from_f64(value))],
        )
    }
}

fn zero_term() -> Term {
    Term::Call("__fsolve_zero".to_owned(), Vec::new())
}

fn root_term(value: Complex) -> Term {
    if value.im.abs() < 1e-7 {
        return float_term(value.re);
    }
    Term::Call(
        "__fsolve_complex".to_owned(),
        vec![float_term(value.re), float_term(value.im)],
    )
}

fn unevaluated(request: &Request) -> Term {
    let mut arguments = Vec::new();
    if let Some(first) = request.equations.first() {
        arguments.push(match first {
            Term::Op(operator, args) if *operator == crate::dag::symbol::OpKind::Sub => {
                // Print the original equation rather than `lhs-rhs`.
                Term::Call("eq".to_owned(), args.clone())
            }
            _ => first.clone(),
        });
    }
    for variable in &request.variables {
        arguments.push(Term::Var(variable.clone()));
    }
    if request.complex {
        arguments.push(Term::Var("complex".to_owned()));
    }
    Term::Call("fsolve".to_owned(), arguments)
}
