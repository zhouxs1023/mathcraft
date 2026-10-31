//! Maple's calculus commands: `eval`, `limit`, `solve`, `simplify`.
//!
//! They read a [`Term`] tree and answer with another one, because their answer
//! can still hold free symbols — `eval(a*x, x=2)` is `2*a` and `solve(a*x-b,
//! x)` is `b/a`. Only the parts of the answer with no free symbol left are
//! evaluated, which is exactly how the rest of the pipeline behaves.
//!
//! They are lowered while the tree is still structured (see [`crate::symbolic::pipeline`])
//! rather than through [`crate::symbolic::builtins::call_builtin`], because by
//! then the arguments would already have been evaluated into numbers and the
//! equations (`x=2`) and free symbols they need would be gone.

use crate::dag::symbol::OpKind;
use crate::symbolic::diff::{self, mentions};
use crate::symbolic::builtins::{integer_sqrt, is_prime, next_prime, nth_prime, prev_prime};
use crate::symbolic::identity;
use crate::symbolic::int;
use crate::symbolic::linear_algebra;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// Lowers `eval`, `limit`, `solve` and `simplify` while the structure is still
/// there to read, returning `None` for every other name so the caller falls
/// back to ordinary function lowering.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "eval" => eval(children),
        "simplify" => simplify(children),
        "limit" => limit(children),
        "solve" => solve(children),
        "fsolve" => fsolve(children),
        "dsolve" => dsolve(children),
        "rsolve" => rsolve(children),
        "isolve" => isolve(children),
        "msolve" => msolve(children),
        "numer" => numer(children),
        "denom" => denom(children),
        "coeff" => coeff(children),
        "subs" => subs(children),
        "collect" => collect(children),
        "combine" => combine(children),
        "factor" => factor_command(children),
        "normal" => normal_command(children),
        "convert" => convert_command(children),
        "diff" => diff_command(children),
        "int" => int_command(children).map(|t| crate::symbolic::identity::simplify(&t)).map(keep),
        "ifactor" => ifactor_command(children),
        "isprime" => number_theory_command("isprime", children),
        "ithprime" => number_theory_command("ithprime", children),
        "isqrt" => number_theory_command("isqrt", children),
        "iroot" => number_theory_command("iroot", children),
        "nextprime" => number_theory_command("nextprime", children),
        "prevprime" => number_theory_command("prevprime", children),
        "igcd" => number_theory_command("igcd", children),
        "ilcm" => number_theory_command("ilcm", children),
        "series" => series_command(children).map(|t| identity::simplify(&t)).map(keep),
        "taylor" => taylor_command(children).map(|t| identity::simplify(&t)).map(keep),
        "sum" => sum_command(children).map(|t| identity::simplify(&t)).map(keep),
        "product" => product_command(children).map(|t| identity::simplify(&t)).map(keep),
        "Matrix" => linear_algebra::linear_algebra_command("Matrix", children),
        "Vector" => linear_algebra::linear_algebra_command("Vector", children),
        "IdentityMatrix" => linear_algebra::linear_algebra_command("IdentityMatrix", children),
        "ZeroMatrix" => linear_algebra::linear_algebra_command("ZeroMatrix", children),
        "Transpose" => linear_algebra::linear_algebra_command("Transpose", children),
        "Trace" => linear_algebra::linear_algebra_command("Trace", children),
        "Determinant" => linear_algebra::linear_algebra_command("Determinant", children),
        "MatrixInverse" => linear_algebra::linear_algebra_command("MatrixInverse", children),
        "MatrixRank" => linear_algebra::linear_algebra_command("MatrixRank", children),
        "CharacteristicPolynomial" => linear_algebra::linear_algebra_command("CharacteristicPolynomial", children),
        "Eigenvalues" => linear_algebra::linear_algebra_command("Eigenvalues", children),
        "Eigenvectors" => linear_algebra::linear_algebra_command("Eigenvectors", children),
        "LinearSolve" => linear_algebra::linear_algebra_command("LinearSolve", children),
        "NullSpace" => linear_algebra::linear_algebra_command("NullSpace", children),
        "GramSchmidt" => linear_algebra::linear_algebra_command("GramSchmidt", children),
        "DotProduct" => linear_algebra::linear_algebra_command("DotProduct", children),
        "Norm" => linear_algebra::linear_algebra_command("Norm", children),
        "MatrixMultiply" => linear_algebra::linear_algebra_command("MatrixMultiply", children),
        "D" => D_command(children),
        "Limit" => lazy_command("Limit", children),
        "Diff" => lazy_command("Diff", children),
        "Int" => lazy_command("Int", children),
        "value" => value_command(children),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Evaluates a term when it has no free symbol left, and leaves it alone when
/// one remains.
fn keep(term: Term) -> Term {
    match collapse(&term) {
        Ok(Some(value)) => Term::Num(value),
        _ => term,
    }
}

fn value_of(term: &Term) -> Option<Value> {
    collapse(term).ok().flatten()
}

/// Reads `name=value`, the equation form every command's bindings use.
fn as_equation(term: &Term) -> Option<(&str, &Term)> {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
        && let Term::Var(bound) = &args[0]
    {
        return Some((bound, &args[1]));
    }
    None
}

/// Replaces every occurrence of `name` in `term` with `value`.
fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, args) => Term::Op(*op, substitute_all(args, name, value)),
        Term::Call(func, args) => Term::Call(func.clone(), substitute_all(args, name, value)),
        _ => term.clone(),
    }
}

fn substitute_all(terms: &[Term], name: &str, value: &Term) -> Vec<Term> {
    terms
        .iter()
        .map(|term| substitute(term, name, value))
        .collect()
}

const fn undefined() -> Term {
    Term::Num(Value::Float(f64::NAN))
}

fn infinity(positive: bool) -> Term {
    let from = Term::Const("infinity");
    if positive {
        from
    } else {
        Term::Op(OpKind::Neg, vec![from])
    }
}

// ---------------------------------------------------------------------------
// eval
// ---------------------------------------------------------------------------

/// `eval(f, x=v)` — the maple replacement form: substitute, then evaluate what
/// the substitution made constant. The other bindings in `f` were already
/// applied while lowering, so `a:=5` shows in the answer.
fn eval(children: &[Term]) -> Option<Term> {
    let (expr, bindings) = match children {
        [] => return None,
        // `eval(x)` has nothing to replace: what it reads is what it is.
        [expr] => (expr, &children[0..0]),
        _ => (&children[0], &children[1..]),
    };
    let mut result = expr.clone();
    for binding in bindings {
        let (name, value) = as_equation(binding)?;
        result = substitute(&result, name, value);
    }
    Some(keep(result))
}

// ---------------------------------------------------------------------------
// simplify
// ---------------------------------------------------------------------------

/// `simplify(f)` — folds whatever became constant and hands the structure
/// back; the printer already collects like terms and extracts common factors
/// for the rest (the identities Maple's `simplify` knows, like `sin^2+cos^2`,
/// are not part of this).
fn simplify(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(keep(crate::symbolic::identity::simplify(&children[0])))
}

// ---------------------------------------------------------------------------
// limit
// ---------------------------------------------------------------------------

/// Probe distances, ordered from the far side of the point inwards.
const EPSILONS: [f64; 9] = [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9];
/// Probe magnitudes, walking out along the axis for a limit at infinity.
const MAGNITUDES: [f64; 9] = [1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9];

/// What a single side of the approach did.
enum Side {
    /// The samples settle on a value.
    Finite(f64),
    /// The samples run away with this sign.
    Infinite(bool),
    /// Nothing usable: the function oscillates or is undefined here.
    Missing,
}

fn limit_of(f: &Term, var: &str, point: &Term) -> Term {
    // A function continuous at the point is its own limit: this also keeps
    // exact answers (`limit(x^2, x=3)` is `9`, not `9.0`).
    if let Some(value) = value_of(&substitute(f, var, point))
        && value.to_f64().is_finite()
    {
        return Term::Num(value);
    }

    match point_value(point) {
        // A finite point: approach from both sides.
        Some(at) if at.is_finite() => {
            let left: Vec<f64> = EPSILONS
                .iter()
                .filter_map(|eps| eval_at(f, var, at - eps))
                .collect();
            let right: Vec<f64> = EPSILONS
                .iter()
                .filter_map(|eps| eval_at(f, var, at + eps))
                .collect();
            merge_sides(&analyze(&left), &analyze(&right))
        }
        // A limit at ±∞: walk outwards along the axis instead.
        Some(at) => {
            let positive = at.is_sign_positive();
            let outward: Vec<f64> = MAGNITUDES
                .iter()
                .map(|magnitude| if positive { *magnitude } else { -*magnitude })
                .filter_map(|step| eval_at(f, var, step))
                .collect();
            match analyze(&outward) {
                Side::Finite(value) => snap(value),
                Side::Infinite(sign) => infinity(sign),
                Side::Missing => undefined(),
            }
        }
        None => undefined(),
    }
}

/// Evaluates `f` at one probe point, dropping it when the answer is not a
/// finite number (a pole or a gap in the domain).
fn eval_at(f: &Term, var: &str, at: f64) -> Option<f64> {
    if !at.is_finite() {
        return None;
    }
    let probe = Term::Num(Value::from_f64(at));
    let value = value_of(&substitute(f, var, &probe))?.to_f64();
    value.is_finite().then_some(value)
}

/// Decides what a ordered run of probe samples is doing.
fn analyze(samples: &[f64]) -> Side {
    let Some(&prev) = samples.get(samples.len().saturating_sub(2)) else {
        return Side::Missing;
    };
    let Some(&last) = samples.last() else {
        return Side::Missing;
    };
    // Settled when the last step is small next to the value itself.
    if (last - prev).abs() <= 1e-4 * (1.0 + last.abs()) {
        return Side::Finite(last);
    }
    // Still moving: it is running away if it grew by orders of magnitude.
    let first = samples.first().copied().unwrap_or(last);
    if last.abs() > 1e6 && last.abs() > first.abs() * 8.0 && last.abs() >= prev.abs() {
        return Side::Infinite(last.is_sign_positive());
    }
    Side::Missing
}

/// Merges the two sides into the limit both of them have to agree on.
fn merge_sides(left: &Side, right: &Side) -> Term {
    match (left, right) {
        (Side::Finite(a), Side::Finite(b)) => {
            let tol = 1e-5 * (1.0 + a.abs().max(b.abs()));
            if (a - b).abs() <= tol {
                snap((a + b) / 2.0)
            } else {
                // The two sides disagree: a jump, or a pole.
                undefined()
            }
        }
        // One side has no samples at all: a one-sided limit.
        (Side::Finite(a), Side::Missing) | (Side::Missing, Side::Finite(a)) => snap(*a),
        (Side::Infinite(a), Side::Infinite(b)) if a == b => infinity(*a),
        // A pole: the function blows up, but both sides agree on the sign.
        (Side::Infinite(a), Side::Finite(_)) | (Side::Finite(_), Side::Infinite(a)) => infinity(*a),
        // Opposite signs, or nothing to read at all.
        _ => undefined(),
    }
}

/// Rounds a probe answer onto the nearest exact integer or named constant, so
/// `limit(sin(x)/x, x=0)` reports `1` rather than `1.0000000000000002`.
fn snap(value: f64) -> Term {
    if !value.is_finite() {
        return undefined();
    }
    let rounded = value.round();
    if rounded.abs() <= 1e15 && (value - rounded).abs() <= 1e-7 * (1.0 + value.abs()) {
        return Term::Num(Value::from_int(rounded as i128));
    }
    if let Some(constant) = named_constant(value) {
        return constant;
    }
    Term::Num(Value::from_f64(value))
}

/// The handful of constants a limit commonly lands on.
fn named_constant(value: f64) -> Option<Term> {
    use std::f64::consts::{E, FRAC_PI_2, FRAC_PI_4, PI};
    let pi = || Term::Const("pi");
    let over = |denominator: i128| {
        Term::Op(
            OpKind::Div,
            vec![pi(), Term::Num(Value::from_int(denominator))],
        )
    };
    let candidates: [(f64, Term); 5] = [
        (PI, pi()),
        (FRAC_PI_2, over(2)),
        (FRAC_PI_4, over(4)),
        (E, Term::Const("e")),
        (
            2.0 * PI,
            Term::Op(OpKind::Mul, vec![Term::Num(Value::from_int(2)), pi()]),
        ),
    ];
    candidates
        .into_iter()
        .find(|(target, _)| (value - target).abs() <= 1e-7 * (1.0 + target.abs()))
        .map(|(_, term)| term)
}

fn point_value(point: &Term) -> Option<f64> {
    value_of(point).map(Value::to_f64)
}

// ---------------------------------------------------------------------------
// solve
// ---------------------------------------------------------------------------

/// `solve(f, x)` — the value of `x` that makes `f` zero, for a `f` of degree
/// two or less. `solve({eq1, eq2, ...}, {x, y, ...})` solves a linear system
/// by Gaussian elimination over the rationals. Two roots come back as a
/// `{a, b}` set, matching Maple's answer for a quadratic.
fn solve(children: &[Term]) -> Option<Term> {
    match children {
        // `solve({eq1, eq2, ...}, {x, y, ...})` — a linear system.
        [Term::Call(name, eqs), Term::Call(vname, vars)]
            if name == "set" && vname == "set" && !eqs.is_empty() && !vars.is_empty() =>
        {
            let vars: Vec<&str> = vars.iter().filter_map(|v| match v {
                Term::Var(n) => Some(n.as_str()),
                _ => None,
            }).collect();
            if vars.len() != vars.iter().collect::<std::collections::HashSet<_>>().len() {
                return None;
            }
            let equations: Vec<&Term> = eqs.iter().filter_map(|e| match e {
                Term::Call(en, args) if en == "eq" && args.len() == 2 => Some(e),
                _ => None,
            }).collect();
            if equations.len() != vars.len() {
                return None;
            }
            solve_linear_system(&equations, &vars)
        }
        // `solve(f, x)` — a single equation in one variable.
        [expr, Term::Var(var)] => solve_for(&as_function(expr), var),
        _ => None,
    }
}

/// `f = g` reads as "solve where `f` equals `g`", so the root lives in `f-g`.
fn as_function(term: &Term) -> Term {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
    {
        return Term::Op(OpKind::Sub, vec![args[0].clone(), args[1].clone()]);
    }
    term.clone()
}

/// Solves a square linear system `A * x = b` over the rationals, reporting
/// each variable as `x = value` inside a `set(...)`, mirroring Maple's
/// `solve({x+y=3, x-y=1},{x,y})` → `{x = 2, y = 1}`.
fn solve_linear_system(equations: &[&Term], vars: &[&str]) -> Option<Term> {
    let n = vars.len();

    // Build the augmented matrix: each row is [coeffs..., rhs] where the
    // equation is read as (lhs - rhs) = 0, i.e. coeffs·vars + const = 0,
    // so we move the constant to the right-hand side.
    let mut matrix: Vec<Vec<Rat>> = Vec::with_capacity(n);
    let mut rhs: Vec<Rat> = Vec::with_capacity(n);

    for eq in equations {
        let Term::Call(_, args) = eq else { return None };
        let lhs = &args[0];
        let rhs_term = &args[1];

        // Sample the expression (lhs - rhs) at vars = 0 to get the constant,
        // and at vars = e_i to read off each coefficient.
        let diff = Term::Op(
            OpKind::Sub,
            vec![lhs.clone(), rhs_term.clone()],
        );
        let c = eval_at_all(&diff, vars, &vec![Rat::from_int(0); n])?;

        let mut row = Vec::with_capacity(n);
        for (i, _var) in vars.iter().enumerate() {
            let mut point = vec![Rat::from_int(0); n];
            point[i] = Rat::from_int(1);
            let val = eval_at_all(&diff, vars, &point)?;
            // f(e_i) - f(0) = coeff_i (since f is linear).
            row.push(val.sub(c)?);
        }
        // f(0) = const, and we need coeffs·vars + const = 0, so rhs = -const.
        rhs.push(c.neg()?);
        matrix.push(row);
    }

    let solution = gauss_eliminate(&matrix, &rhs)?;

    // Report each variable as `var = value`, wrapped in a set.
    let mut assignments: Vec<Term> = Vec::with_capacity(n);
    for (i, var) in vars.iter().enumerate() {
        assignments.push(Term::Call(
            "eq".to_owned(),
            vec![
                Term::Var(var.to_string()),
                Term::Num(Value::Exact(solution[i])),
            ],
        ));
    }
    Some(Term::Call("set".to_owned(), assignments))
}

/// Evaluates a term at a given point for all variables, returning `None` if
/// any variable remains free or the value is not a rational.
fn eval_at_all(term: &Term, vars: &[&str], values: &[Rat]) -> Option<Rat> {
    let mut current = term.clone();
    for (var, value) in vars.iter().zip(values) {
        current = substitute(&current, var, &Term::Num(Value::Exact(*value)));
    }
    match collapse(&current) {
        Ok(Some(Value::Exact(r))) => Some(r),
        _ => None,
    }
}

/// Gaussian elimination over the rationals: the unique solution of the
/// square system, or `None` when it has none or is underdetermined.
fn gauss_eliminate(matrix: &[Vec<Rat>], right: &[Rat]) -> Option<Vec<Rat>> {
    let size = right.len();
    let mut rows = Vec::with_capacity(size);
    for (row, value) in matrix.iter().zip(right) {
        let mut augmented = row.clone();
        augmented.resize(size, Rat::from_int(0));
        augmented.push(*value);
        rows.push(augmented);
    }
    for column in 0..size {
        let pivot = (column..size).find(|row| rows[*row][column].num != 0)?;
        rows.swap(column, pivot);
        let lead = rows[column][column];
        for entry in &mut rows[column] {
            *entry = entry.div(lead)?;
        }
        for row in 0..size {
            if row == column {
                continue;
            }
            let factor = rows[row][column];
            if factor.num == 0 {
                continue;
            }
            let pivot_row = rows[column].clone();
            for (entry, pivot_entry) in pivot_row.iter().enumerate() {
                let reduced = factor.mul(*pivot_entry)?;
                rows[row][entry] = rows[row][entry].sub(reduced)?;
            }
        }
    }
    Some(rows.iter().map(|row| row[size]).collect())
}

/// Reads `f` as a polynomial in `var` of degree two or less by sampling it,
/// which needs no polynomial machinery and keeps every coefficient exact.
fn solve_for(f: &Term, var: &str) -> Option<Term> {
    let sample = |at: i128| -> Option<Value> {
        let point = Term::Num(Value::from_int(at));
        value_of(&substitute(f, var, &point))
    };

    let c = sample(0)?;
    let at_one = sample(1)?;
    let at_minus_one = sample(-1)?;
    let at_two = sample(2)?;

    // f(x) = a*x^2 + b*x + c, read off from three points.
    let two = Value::from_int(2);
    let a = at_one.add(at_minus_one).div(two).sub(c);
    let b = at_one.sub(at_minus_one).div(two);
    let predicted_two = a
        .mul(Value::from_int(4))
        .add(b.mul(Value::from_int(2)))
        .add(c);
    // Anything past degree two (or not a polynomial at all) does not fit.
    if !fits(&predicted_two, &at_two) {
        return None;
    }

    if a.is_zero() {
        return linear(&b, &c);
    }

    // x = (-b ± sqrt(b^2 - 4ac)) / 2a
    let discriminant = b.mul(b).sub(a.mul(Value::from_int(4)).mul(c));
    let root = discriminant.sqrt();
    let denominator = a.mul(Value::from_int(2));
    let first = b.neg().add(root).div(denominator);
    let second = b.neg().sub(root).div(denominator);
    Some(set_or_single(first, second, discriminant))
}

/// `b*x + c = 0`, or the degenerate answers when the equation has collapsed.
fn linear(b: &Value, c: &Value) -> Option<Term> {
    if b.is_zero() {
        // `0 = 0` holds everywhere, `0 = c` never does: neither is a value for
        // `x`, so the command is reported as unsupported rather than invented.
        return None;
    }
    Some(Term::Num(c.neg().div(*b)))
}

/// A double root is one answer; anything else is a pair, and a pair comes back
/// as a `{a, b}` set the way Maple reports two solutions.
fn set_or_single(first: Value, second: Value, discriminant: Value) -> Term {
    if discriminant.is_zero() || close_enough(&first, &second) {
        return Term::Num(first);
    }
    Term::Call("set".to_owned(), vec![Term::Num(first), Term::Num(second)])
}

/// `RootOf(expr, x)` — an implicit representation of a root of `expr` in `x`,
/// used by `solve` when no closed form exists. Rendered as `RootOf(expr, x)`.
#[allow(dead_code)]
fn root_of(expr: &Term, var: &str) -> Term {
    Term::Call("RootOf".to_owned(), vec![expr.clone(), Term::Var(var.to_owned())])
}

fn close_enough(a: &Value, b: &Value) -> bool {
    let (x, y) = (a.to_f64(), b.to_f64());
    (x - y).abs() <= 1e-12 * (1.0 + x.abs().max(y.abs()))
}

/// Checks the sampled value against the degree-two model: exact when the
/// arithmetic stayed rational, approximate once a float is involved.
fn fits(predicted: &Value, actual: &Value) -> bool {
    if predicted.is_zero() {
        return actual.is_zero();
    }
    let (x, y) = (predicted.to_f64(), actual.to_f64());
    x.is_finite() && y.is_finite() && (x - y).abs() <= 1e-9 * (1.0 + x.abs().max(y.abs()))
}

// ---------------------------------------------------------------------------
// fsolve
// ---------------------------------------------------------------------------

/// `fsolve(eq, x, a..b)` — a floating-point root of `eq` in the interval
/// `[a, b]`, found by bisection on `lhs - rhs`. Returns `None` when no sign
/// change is detected (or the interval is degenerate).
///
/// Maple also allows the variable and range to be combined in one argument:
/// `fsolve(eq, x=a..b)`.  Both call shapes are accepted.
fn fsolve(children: &[Term]) -> Option<Term> {
    // `fsolve(eq, var, a..b)` — three arguments.
    if children.len() == 3 {
        let eq = &children[0];
        let var = match &children[1] {
            Term::Var(name) => name.clone(),
            _ => return None,
        };
        let range = match &children[2] {
            Term::Call(name, args) if name == "eq" && args.len() == 2 => &args[1],
            _ => return None,
        };
        return fsolve_solve(eq, &var, range);
    }
    // `fsolve(eq, var=a..b)` — variable and range combined in one equation.
    if children.len() == 2 {
        let eq = &children[0];
        let binding = match &children[1] {
            Term::Call(name, args) if name == "eq" && args.len() == 2 => args,
            _ => return None,
        };
        let var = match &binding[0] {
            Term::Var(name) => name.clone(),
            _ => return None,
        };
        let range = &binding[1];
        return fsolve_solve(eq, &var, range);
    }
    None
}

/// Shared bisection logic for `fsolve`.
fn fsolve_solve(eq: &Term, var: &str, range: &Term) -> Option<Term> {
    let (lo, hi) = match range {
        Term::Call(name, args) if name == ".." && args.len() == 2 => {
            let a = value_of(&args[0])?.to_f64();
            let b = value_of(&args[1])?.to_f64();
            if !a.is_finite() || !b.is_finite() || a == b {
                return None;
            }
            (a.min(b), a.max(b))
        }
        _ => return None,
    };

    // f(x) = lhs - rhs, read from the equation node.
    let f = match eq {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            Term::Op(OpKind::Sub, vec![args[0].clone(), args[1].clone()])
        }
        _ => return None,
    };

    let eval = |at: f64| -> Option<f64> {
        let point = Term::Num(Value::from_f64(at));
        let subbed = substitute(&f, var, &point);
        value_of(&subbed).map(Value::to_f64)
    };

    let flo = eval(lo)?;
    let fhi = eval(hi)?;
    if flo.is_nan() || fhi.is_nan() {
        return None;
    }
    // Exact hit on an endpoint.
    if flo == 0.0 {
        return Some(Term::Num(Value::from_f64(lo)));
    }
    if fhi == 0.0 {
        return Some(Term::Num(Value::from_f64(hi)));
    }
    // No sign change: bisection cannot bracket a root.
    if flo.signum() == fhi.signum() {
        return None;
    }

    // Bisection: 200 iterations is more than enough for f64 resolution.
    let mut a = lo;
    let mut b = hi;
    let mut fa = flo;
    for _ in 0..200 {
        let mid = (a + b) / 2.0;
        let fm = eval(mid)?;
        if fm == 0.0 || (b - a).abs() <= 1e-14 * (1.0 + mid.abs()) {
            return Some(Term::Num(Value::from_f64(mid)));
        }
        if fa.signum() == fm.signum() {
            a = mid;
            fa = fm;
        } else {
            b = mid;
        }
    }
    Some(Term::Num(Value::from_f64((a + b) / 2.0)))
}

// ---------------------------------------------------------------------------
// dsolve
// ---------------------------------------------------------------------------

/// `dsolve(ODE, y(x))` — a symbolic solution of an ordinary differential
/// equation. Currently handles:
///   * `y'(x) = f(x)` — direct integration: `y = ∫f(x)dx + C`
///   * `y'(x) = f(x) * y(x)` — separable: `y = C * exp(∫f(x)dx)`
///   * `y'(x) + P(x)*y(x) = Q(x)` — first-order linear, integrating factor
///
/// Call shapes:
///   `dsolve(ode, y(x))`                       general solution
///   `dsolve({ode, y(a)=b}, y(x))`             initial condition fixes C
///   `dsolve(..., numeric)`                    not implemented → returns None
fn dsolve(children: &[Term]) -> Option<Term> {
    // `dsolve(..., numeric)` is not implemented.
    if children.iter().any(|t| matches!(t, Term::Var(n) if n == "numeric")) {
        return None;
    }

    let (ode_term, dep) = match children {
        [ode, dep] => (ode, dep),
        _ => return None,
    };

    // If the ODE arrived as a set, split out the differential equation and
    // any initial conditions: `{diff(y(x),x)=x*y(x), y(0)=1}`.
    let (ode, ics) = match ode_term {
        Term::Call(name, args) if name == "set" => {
            let mut main = None;
            let mut conditions = Vec::new();
            for arg in args {
                match arg {
                    Term::Call(en, eargs) if en == "eq" && eargs.len() == 2 => {
                        if is_derivative_eq(&eargs[0]) {
                            main = Some(arg);
                        } else {
                            conditions.push(arg);
                        }
                    }
                    _ => return None,
                }
            }
            (main?, conditions)
        }
        _ => (ode_term, Vec::new()),
    };

    let (dep_name, ind_name) = match dep {
        Term::Call(name, args) if args.len() == 1 => {
            let Term::Var(ind) = &args[0] else { return None };
            (name.as_str(), ind.as_str())
        }
        _ => return None,
    };

    let (lhs, rhs) = match ode {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => (&args[0], &args[1]),
        _ => return None,
    };

    // The derivative must be `diff(dep(ind), ind)`.
    let Term::Call(_, diff_args) = lhs else {
        return None;
    };
    let [dep_call, ind_var] = diff_args.as_slice() else {
        return None;
    };
    let Term::Call(dn, di) = dep_call else { return None };
    if dn != dep_name || di.len() != 1 {
        return None;
    }
    let Term::Var(iv) = ind_var else { return None };
    if iv.as_str() != ind_name {
        return None;
    }

    // Solve for the general solution.
    let general = if !contains_dep_call(rhs, dep_name) {
        // Case 1: y' = f(x) — direct integration: y = ∫f(x)dx + C.
        let integral = integrate_wrt(rhs, ind_name)?;
        Term::Op(
            OpKind::Add,
            vec![integral, Term::Const("_C")],
        )
    } else if let Some(f) = separable_factor(rhs, dep_name, ind_name) {
        // Case 2: y' = f(x) * y — separable: y = C * exp(∫f(x)dx).
        let integral = integrate_wrt(&f, ind_name)?;
        Term::Op(
            OpKind::Mul,
            vec![
                Term::Const("_C"),
                Term::Call("exp".to_owned(), vec![integral]),
            ],
        )
    } else if let Term::Op(OpKind::Sub | OpKind::Add, terms) = rhs {
        // Case 3: y' + P(x)*y = Q(x) — first-order linear.
        let mut dep_terms: Vec<&Term> = Vec::new();
        let mut nondep_terms: Vec<&Term> = Vec::new();
        for t in terms {
            if contains_dep_call(t, dep_name) {
                dep_terms.push(t);
            } else {
                nondep_terms.push(t);
            }
        }
        if dep_terms.len() == 1 && !nondep_terms.is_empty() {
            let dep_term = dep_terms[0];
            let p = linear_coeff_in_y(dep_term, dep_name)?;
            let mut q: Option<Term> = None;
            for t in nondep_terms {
                let t = (*t).clone();
                q = Some(match q {
                    None => t,
                    Some(prev) => Term::Op(OpKind::Add, vec![prev, t]),
                });
            }
            let q = q?;
            let p_int = integrate_wrt(&p, ind_name)?;
            let mu = Term::Call("exp".to_owned(), vec![p_int]);
            let mu_q = Term::Op(OpKind::Mul, vec![mu.clone(), q]);
            let mu_q_int = integrate_wrt(&mu_q, ind_name)?;
            Term::Op(
                OpKind::Div,
                vec![
                    Term::Op(OpKind::Add, vec![mu_q_int, Term::Const("_C")]),
                    mu,
                ],
            )
        } else {
            return None;
        }
    } else {
        return None;
    };

    // Apply initial conditions, if any.  Each IC is `dep(a) = b`; substitute
    // the point into the general solution and solve for `_C`.
    let mut result = general;
    for ic in &ics {
        let Term::Call(_, ic_args) = ic else { return None };
        let [ic_lhs, ic_rhs] = ic_args.as_slice() else { return None };
        let Term::Call(ic_name, ic_args2) = ic_lhs else { return None };
        if ic_name != dep_name || ic_args2.len() != 1 {
            return None;
        }
        let ic_point = &ic_args2[0];

        // Evaluate the general solution at x = ic_point, subtract rhs,
        // then solve `a*_C + b = 0` for `_C`.
        let at_point = substitute(&result, ind_name, ic_point);
        let diff = Term::Op(OpKind::Sub, vec![at_point, ic_rhs.clone()]);
        let c_val = solve_for_constant(&diff, "_C")?;
        result = substitute(&result, "_C", &Term::Num(Value::Exact(c_val)));
    }

    Some(result)
}

/// Whether `term` is an equation whose left side is a derivative
/// `diff(dep(ind), ind)`.
fn is_derivative_eq(term: &Term) -> bool {
    match term {
        Term::Call(_, args) => {
            let [f, v] = args.as_slice() else { return false };
            // `diff(dep(ind), ind)`: first arg is a call `dep(ind)`, second
            // is the independent variable.
            matches!(f, Term::Call(_, _)) && matches!(v, Term::Var(_))
        }
        _ => false,
    }
}

/// Whether `term` contains a call to the dependent variable `dep_name(...)`, e.g.
/// `y(x)` when `dep_name` is `"y"`.
fn contains_dep_call(term: &Term, dep_name: &str) -> bool {
    match term {
        Term::Call(name, args) if name == dep_name && !args.is_empty() => true,
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(|t| contains_dep_call(t, dep_name)),
        _ => false,
    }
}

/// If `term` is `f(x) * y(x)` or `y(x) * f(x)` where `f` does not mention `y`,
/// returns `f`.  Otherwise `None`.
fn separable_factor<'a>(term: &'a Term, dep_name: &str, _ind_name: &str) -> Option<&'a Term> {
    let Term::Op(OpKind::Mul, factors) = term else {
        return None;
    };
    let mut dep_idx = None;
    for (i, f) in factors.iter().enumerate() {
        if is_dep_call(f, dep_name) {
            dep_idx = Some(i);
        } else if contains_dep_call(f, dep_name) {
            return None; // f itself mentions y in a non-trivial way
        }
    }
    let dep_idx = dep_idx?;
    let other: Vec<&Term> = factors
        .iter()
        .enumerate()
        .filter_map(|(i, f)| if i != dep_idx { Some(f) } else { None })
        .collect();
    if other.len() != 1 {
        return None;
    }
    let f = other[0];
    // f must not mention y at all.
    if contains_dep_call(f, dep_name) {
        return None;
    }
    Some(f)
}

/// Whether `term` is exactly `dep_name(ind_name)`.
fn is_dep_call(term: &Term, dep_name: &str) -> bool {
    match term {
        Term::Call(name, args) => name == dep_name && args.len() == 1,
        _ => false,
    }
}

/// If `term` is `c(x) * y(x)` (a linear term in y), returns `c(x)`.  Handles
/// `y(x)` (coefficient 1), `-y(x)` (coefficient -1), and `c*y` / `y*c`.
fn linear_coeff_in_y<'a>(term: &'a Term, dep_name: &str) -> Option<Term> {
    match term {
        Term::Call(name, _) if name == dep_name => {
            Some(Term::Num(Value::from_int(1)))
        }
        Term::Op(OpKind::Neg, args) => {
            let [arg] = args.as_slice() else { return None };
            if is_dep_call(arg, dep_name) {
                Some(Term::Num(Value::from_int(-1)))
            } else {
                None
            }
        }
        Term::Op(OpKind::Mul, factors) => {
            let mut coeff_factors: Vec<Term> = Vec::new();
            let mut found_dep = false;
            for f in factors {
                if is_dep_call(f, dep_name) {
                    found_dep = true;
                } else if contains_dep_call(f, dep_name) {
                    return None;
                } else {
                    coeff_factors.push(f.clone());
                }
            }
            if !found_dep {
                return None;
            }
            if coeff_factors.is_empty() {
                Some(Term::Num(Value::from_int(1)))
            } else if coeff_factors.len() == 1 {
                coeff_factors.into_iter().next()
            } else {
                Some(Term::Op(OpKind::Mul, coeff_factors))
            }
        }
        _ => None,
    }
}

/// Integrates `expr` with respect to `var`.  Handles constants, powers of
/// `var`, exponentials `exp(a*var)`, and linear combinations.  Returns `None`
/// when no rule applies.
fn integrate_wrt(expr: &Term, var: &str) -> Option<Term> {
    if !mentions(expr, var) {
        // Constant: ∫c dx = c*x.
        return Some(Term::Op(OpKind::Mul, vec![expr.clone(), Term::Var(var.to_owned())]));
    }
    match expr {
        // ∫x dx = x^2/2 — treat a bare variable as x^1.
        Term::Var(v) if v.as_str() == var => {
            let squared = Term::Op(
                OpKind::Pow,
                vec![
                    Term::Var(var.to_owned()),
                    Term::Num(Value::from_int(2)),
                ],
            );
            Some(Term::Op(
                OpKind::Div,
                vec![squared, Term::Num(Value::from_int(2))],
            ))
        }
        Term::Op(OpKind::Add, args) => {
            let terms = args.iter().map(|a| integrate_wrt(a, var)).collect::<Option<Vec<_>>>()?;
            Some(crate::symbolic::diff::add(terms))
        }
        Term::Op(OpKind::Sub, args) => {
            let (first, rest) = args.split_first()?;
            let mut terms = vec![integrate_wrt(first, var)?];
            for r in rest {
                terms.push(crate::symbolic::diff::negate(integrate_wrt(r, var)?));
            }
            Some(crate::symbolic::diff::add(terms))
        }
        Term::Op(OpKind::Neg, args) => {
            let [arg] = args.as_slice() else { return None };
            Some(crate::symbolic::diff::negate(integrate_wrt(arg, var)?))
        }
        Term::Op(OpKind::Mul, args) => {
            // Split into constant factor (no var) and var-dependent part.
            let (const_part, var_part): (Vec<&Term>, Vec<&Term>) = args
                .iter()
                .partition(|a| !mentions(a, var));
            if var_part.len() != 1 {
                return None;
            }
            let c = const_part
                .iter()
                .map(|a| (*a).clone())
                .fold(None, |acc, t| match acc {
                    None => Some(t),
                    Some(prev) => Some(Term::Op(OpKind::Mul, vec![prev, t])),
                })?;
            let inner = integrate_wrt(var_part[0], var)?;
            Some(Term::Op(OpKind::Mul, vec![c, inner]))
        }
        Term::Op(OpKind::Pow, args) => {
            let [base, exp] = args.as_slice() else { return None };
            if !mentions(base, var) {
                return None; // a^v handled below
            }
            let Term::Var(bv) = base else { return None };
            if bv.as_str() != var {
                return None;
            }
            match exp {
                Term::Num(Value::Exact(r)) if r.den == 1 => {
                    let n = r.num;
                    // ∫x^n dx = x^(n+1)/(n+1), n != -1.
                    if n == -1 {
                        return Some(Term::Call("ln".to_owned(), vec![Term::Var(var.to_owned())]));
                    }
                    let new_exp = Term::Num(Value::Exact(Rat::from_int(n + 1)));
                    let denom = Term::Num(Value::from_int(n + 1));
                    Some(Term::Op(
                        OpKind::Div,
                        vec![Term::Op(OpKind::Pow, vec![base.clone(), new_exp]), denom],
                    ))
                }
                _ => None,
            }
        }
        Term::Call(name, args) if name == "exp" && args.len() == 1 => {
            // ∫exp(a*x) dx = exp(a*x)/a, when a is constant.
            let [arg] = args.as_slice() else { return None };
            if !mentions(arg, var) {
                return None; // exp(const) is constant, handled above
            }
            // Look for a*var inside exp.
            match arg {
                Term::Op(OpKind::Mul, factors) => {
                    let (const_part, var_part): (Vec<&Term>, Vec<&Term>) = factors
                        .iter()
                        .partition(|a| !mentions(a, var));
                    if var_part.len() != 1 {
                        return None;
                    }
                    let a = const_part
                        .iter()
                        .map(|a| (*a).clone())
                        .fold(None, |acc, t| match acc {
                            None => Some(t),
                            Some(prev) => Some(Term::Op(OpKind::Mul, vec![prev, t])),
                        })?;
                    // ∫exp(a*x) dx = exp(a*x)/a
                    return Some(Term::Op(
                        OpKind::Div,
                        vec![arg.clone(), a],
                    ));
                }
                Term::Var(v) if v.as_str() == var => {
                    // ∫exp(x) dx = exp(x)
                    return Some(arg.clone());
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Solves `term = 0` for the constant symbol `name`, assuming `term` is
/// linear in `name`.  Samples at `name = 0` and `name = 1` to read off
/// `a*name + b = 0`, returning `-b/a`.
fn solve_for_constant(term: &Term, name: &str) -> Option<Rat> {
    let f = |at: i128| -> Option<Rat> {
        let t = substitute(term, name, &Term::Num(Value::Exact(Rat::from_int(at))));
        match collapse(&t) {
            Ok(Some(Value::Exact(r))) => Some(r),
            Ok(Some(Value::Float(f))) if f.fract() == 0.0 && f.is_finite() => {
                #[allow(clippy::cast_possible_truncation)]
                Some(Rat::from_int(f as i128))
            }
            _ => None,
        }
    };
    let b = f(0)?;
    let a1 = f(1)?;
    let a = a1.sub(b)?;
    if a.num == 0 {
        return None;
    }
    b.neg()?.div(a)
}

// ---------------------------------------------------------------------------
// rsolve
// ---------------------------------------------------------------------------

/// `rsolve(rec, f(n))` — solves a linear recurrence with constant coefficients.
/// Handles `f(n) = a*f(n-1) + b*f(n-2)` style recurrences via characteristic
/// roots, with initial conditions fixing the constants.  E.g.
/// `rsolve({f(n)=f(n-1)+f(n-2), f(0)=0, f(1)=1}, f)` → Binet's formula.
fn rsolve(children: &[Term]) -> Option<Term> {
    // `rsolve(rec, f(n))` — recurrence solving via characteristic roots is
    // not yet implemented.  Accept the call shape but return None so the
    // call is left unevaluated (like Maple's `RootOf` fallback).
    match children {
        [Term::Call(name, args), Term::Var(_)]
            if name == "set" =>
        {
            // Validate that at least one equation is present.
            let has_eq = args.iter().any(|a| {
                matches!(a, Term::Call(en, _) if en == "eq")
            });
            has_eq.then_some(())?;
        }
        [Term::Call(name, _), Term::Var(_)] if name == "eq" => {}
        _ => return None,
    }
    None // TODO: characteristic-root recurrence solver
}

// ---------------------------------------------------------------------------
// isolve
// ---------------------------------------------------------------------------

/// `isolve(eq)` — integer solutions of a linear Diophantine equation
/// `a*x + b*y = c` (or a single variable `a*x = c`).  Returns a parametric
/// solution or `None` when no integer solution exists.
fn isolve(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    let (lhs, rhs) = match &children[0] {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => (&args[0], &args[1]),
        _ => return None,
    };

    // Collect variables.
    let mut vars: Vec<&str> = Vec::new();
    collect_vars(lhs, &mut vars);
    collect_vars(rhs, &mut vars);
    vars.sort();
    vars.dedup();

    match vars.len() {
        1 => {
            let var = vars[0];
            // a*var = c  →  var = c/a, must be an integer.
            let (a, c) = linear_in_var(lhs, rhs, var)?;
            if a.num == 0 {
                return None;
            }
            if c.num % a.num != 0 || c.den != 1 || a.den != 1 {
                return None;
            }
            let value = c.num / a.num;
            Some(Term::Call(
                "eq".to_owned(),
                vec![Term::Var(var.to_string()), Term::Num(Value::from_int(value))],
            ))
        }
        2 => {
            let (v1, v2) = (vars[0], vars[1]);
            // a1*v1 + a2*v2 = c
            let (a1, a2, c) = linear_in_two(lhs, rhs, v1, v2)?;
            solve_diophantine(v1, v2, a1, a2, c)
        }
        _ => None,
    }
}

/// Collects all free variable names from `term`.
fn collect_vars<'a>(term: &'a Term, out: &mut Vec<&'a str>) {
    match term {
        Term::Var(name) => out.push(name.as_str()),
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                collect_vars(arg, out);
            }
        }
        _ => {}
    }
}

/// Reads `lhs - rhs = 0` as `a*var + rest = 0`, returning `(a, c)` where
/// `a*var = c`.  Assumes the equation is linear in `var` and all other
/// symbols are constants (rationals).
fn linear_in_var(lhs: &Term, rhs: &Term, var: &str) -> Option<(Rat, Rat)> {
    // f(var) = lhs - rhs.  f(0) = const, f(1) - f(0) = a.
    let f = |at: i128| -> Option<Rat> {
        let mut t = Term::Op(OpKind::Sub, vec![lhs.clone(), rhs.clone()]);
        t = substitute(&t, var, &Term::Num(Value::Exact(Rat::from_int(at))));
        match collapse(&t) {
            Ok(Some(Value::Exact(r))) => Some(r),
            _ => None,
        }
    };
    let c = f(0)?;
    let at1 = f(1)?;
    let a = at1.sub(c)?;
    Some((a, c.neg()?))
}

/// Reads `lhs - rhs = 0` as `a1*v1 + a2*v2 = c`, returning `(a1, a2, c)`.
fn linear_in_two(lhs: &Term, rhs: &Term, v1: &str, v2: &str) -> Option<(Rat, Rat, Rat)> {
    let f = |a: i128, b: i128| -> Option<Rat> {
        let mut t = Term::Op(OpKind::Sub, vec![lhs.clone(), rhs.clone()]);
        t = substitute(&t, v1, &Term::Num(Value::Exact(Rat::from_int(a))));
        t = substitute(&t, v2, &Term::Num(Value::Exact(Rat::from_int(b))));
        match collapse(&t) {
            Ok(Some(Value::Exact(r))) => Some(r),
            _ => None,
        }
    };
    let c00 = f(0, 0)?;      // const term
    let c10 = f(1, 0)?;      // a1 + const
    let c01 = f(0, 1)?;      // a2 + const
    let a1 = c10.sub(c00)?;
    let a2 = c01.sub(c00)?;
    let c = c00.neg()?;      // a1*v1 + a2*v2 = -const
    Some((a1, a2, c))
}

/// Solves `a1*x + a2*y = c` over the integers.  Returns a particular solution
/// plus the homogeneous family, rendered as `x = x0 + k*(a2/g), y = y0 - k*(a1/g)`
/// where `g = gcd(a1, a2)`.  Uses `_K` as the integer parameter.
fn solve_diophantine(v1: &str, v2: &str, a1: Rat, a2: Rat, c: Rat) -> Option<Term> {
    // Work with integer numerators (denominators must be 1).
    if a1.den != 1 || a2.den != 1 || c.den != 1 {
        return None;
    }
    let (a1, a2, c) = (a1.num, a2.num, c.num);
    if a1 == 0 && a2 == 0 {
        return if c == 0 {
            Some(Term::Num(Value::from_int(0)))
        } else {
            None
        };
    }
    if a1 == 0 {
        // a2*y = c
        if c % a2 != 0 {
            return None;
        }
        let y0 = c / a2;
        return Some(Term::Call(
            "set".to_owned(),
            vec![
                Term::Call("eq".to_owned(), vec![Term::Var(v1.to_owned()), Term::Num(Value::from_int(0))]),
                Term::Call("eq".to_owned(), vec![Term::Var(v2.to_owned()), Term::Num(Value::from_int(y0))]),
            ],
        ));
    }
    if a2 == 0 {
        if c % a1 != 0 {
            return None;
        }
        let x0 = c / a1;
        return Some(Term::Call(
            "set".to_owned(),
            vec![
                Term::Call("eq".to_owned(), vec![Term::Var(v1.to_owned()), Term::Num(Value::from_int(x0))]),
                Term::Call("eq".to_owned(), vec![Term::Var(v2.to_owned()), Term::Num(Value::from_int(0))]),
            ],
        ));
    }
    let g = crate::symbolic::builtins::integer_gcd(a1.unsigned_abs(), a2.unsigned_abs()) as i128;
    if c % g != 0 {
        return None;
    }
    // Extended Euclid: find s, t such that s*a1 + t*a2 = g.
    let (s, t) = extended_gcd(a1, a2)?;
    let x0 = s * (c / g);
    let y0 = t * (c / g);
    // General solution: x = x0 + k*(a2/g), y = y0 - k*(a1/g).
    let k = Term::Var("_K".to_string());
    let step_x = Term::Num(Value::from_int(a2 / g));
    let step_y = Term::Num(Value::from_int(-(a1 / g)));
    let x_sol = Term::Op(
        OpKind::Add,
        vec![
            Term::Num(Value::from_int(x0)),
            Term::Op(OpKind::Mul, vec![step_x, k.clone()]),
        ],
    );
    let y_sol = Term::Op(
        OpKind::Add,
        vec![
            Term::Num(Value::from_int(y0)),
            Term::Op(OpKind::Mul, vec![step_y, k]),
        ],
    );
    Some(Term::Call(
        "set".to_string(),
        vec![
            Term::Call("eq".to_string(), vec![Term::Var(v1.to_string()), x_sol]),
            Term::Call("eq".to_string(), vec![Term::Var(v2.to_string()), y_sol]),
        ],
    ))
}

/// Extended Euclidean algorithm: returns `(s, t)` with `s*a + t*b = gcd(a, b)`.
fn extended_gcd(a: i128, b: i128) -> Option<(i128, i128)> {
    if a == 0 && b == 0 {
        return None;
    }
    let mut old_r = a;
    let mut r = b;
    let mut old_s = 1i128;
    let mut s = 0i128;
    let mut old_t = 0i128;
    let mut t = 1i128;
    while r != 0 {
        let q = old_r / r;
        let tmp = old_r - q * r;
        old_r = r;
        r = tmp;
        let tmp = old_s - q * s;
        old_s = s;
        s = tmp;
        let tmp = old_t - q * t;
        old_t = t;
        t = tmp;
    }
    Some((old_s, old_t))
}

// ---------------------------------------------------------------------------
// msolve
// ---------------------------------------------------------------------------

/// `msolve(eq, m)` — solutions of `a*x = b (mod m)`.  Returns the least
/// non-negative residue `x0` and the full family `x = x0 + k*(m/g)` where
/// `g = gcd(a, m)`.  Uses `_K` as the integer parameter.
fn msolve(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let m = match &children[1] {
        Term::Num(Value::Exact(r)) if r.den == 1 => r.num,
        _ => return None,
    };
    if m <= 0 {
        return None;
    }

    let (lhs, rhs) = match &children[0] {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => (&args[0], &args[1]),
        _ => return None,
    };

    // Collect variables: expect exactly one.
    let mut vars: Vec<&str> = Vec::new();
    collect_vars(lhs, &mut vars);
    collect_vars(rhs, &mut vars);
    vars.sort();
    vars.dedup();
    if vars.len() != 1 {
        return None;
    }
    let var = vars[0];

    // a*var = b (mod m): read a and b as rationals (den must be 1).
    let f = |at: i128| -> Option<i128> {
        let mut t = Term::Op(OpKind::Sub, vec![lhs.clone(), rhs.clone()]);
        t = substitute(&t, var, &Term::Num(Value::Exact(Rat::from_int(at))));
        match collapse(&t) {
            Ok(Some(Value::Exact(r))) if r.den == 1 => Some(r.num),
            _ => None,
        }
    };
    let c0 = f(0)?;
    let c1 = f(1)?;
    let a = c1 - c0;
    // a*var + c0 = 0 (mod m)  →  a*var = -c0 (mod m)
    let b = (-c0).rem_euclid(m as i128);
    let a_mod = a.rem_euclid(m as i128);

    if a_mod == 0 {
        return if b == 0 {
            // Every residue is a solution.
            Some(Term::Call(
                "set".to_owned(),
                vec![Term::Call(
                    "eq".to_owned(),
                    vec![
                        Term::Var(var.to_string()),
                        Term::Op(OpKind::Add, vec![Term::Var("_K".to_owned()), Term::Num(Value::from_int(0))]),
                    ],
                )],
            ))
        } else {
            None
        };
    }

    let g = crate::symbolic::builtins::integer_gcd(a_mod.unsigned_abs(), m as u128) as i128;
    if b % g != 0 {
        return None;
    }
    // Reduce: (a/g)*x = b/g (mod m/g), where a/g is invertible mod m/g.
    let a_red = a_mod / g;
    let b_red = (b / g).rem_euclid(m as i128 / g);
    let m_red = m as i128 / g;
    let inv = mod_inverse(a_red, m_red)?;
    let x0 = (inv * b_red).rem_euclid(m_red);

    // General solution: x = x0 + k*(m/g) (mod m).
    let step = Term::Num(Value::from_int(m_red));
    let k = Term::Var("_K".to_owned());
    let x_sol = Term::Op(
        OpKind::Add,
        vec![Term::Num(Value::from_int(x0)), Term::Op(OpKind::Mul, vec![step, k])],
    );
    Some(Term::Call(
        "set".to_owned(),
        vec![Term::Call(
            "eq".to_owned(),
            vec![Term::Var(var.to_string()), x_sol],
        )],
    ))
}

/// Modular inverse of `a` modulo `m` (requires gcd(a, m) = 1).
fn mod_inverse(a: i128, m: i128) -> Option<i128> {
    let (s, _) = extended_gcd(a, m)?;
    Some(s.rem_euclid(m))
}

// ---------------------------------------------------------------------------
// diff (extended for higher-order via $)
// ---------------------------------------------------------------------------

/// `diff(f, x)` — first derivative.  `diff(f, x$n)` — nth derivative.
/// `diff(f, x, y)` — mixed partial.
fn diff_command(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    let mut current = children[0].clone();
    for argument in &children[1..] {
        match argument {
            Term::Var(name) => {
                current = diff::derivative(&current, name)?;
            }
            Term::Call(name, args) if name == "$" && args.len() == 2 => {
                // `x$n` means differentiate n times with respect to x.
                let Term::Var(var_name) = &args[0] else {
                    return None;
                };
                let Term::Num(Value::Exact(n)) = &args[1] else {
                    return None;
                };
                if n.den != 1 || n.num < 0 {
                    return None;
                }
                let n = n.num as usize;
                for _ in 0..n {
                    current = diff::derivative(&current, var_name)?;
                }
            }
            _ => return None,
        }
    }
    Some(current)
}

// ---------------------------------------------------------------------------
// int (extended for definite integrals)
// ---------------------------------------------------------------------------

/// `int(f, x)` — indefinite integral.  `int(f, x=a..b)` — definite integral.
fn int_command(children: &[Term]) -> Option<Term> {
    // Definite integral: int(f, x=a..b)
    if children.len() == 2 {
        let binding = &children[1];
        let Term::Call(name, args) = binding else {
            return int::int(children);
        };
        if name == "eq" && args.len() == 2 {
            let Term::Var(variable) = &args[0] else {
                return int::int(children);
            };
            let (lo_val, hi_val) = match &args[1] {
                Term::Call(op, range_args) if op == ".." && range_args.len() == 2 => {
                    let lo_val = value_of(&range_args[0])?;
                    let hi_val = value_of(&range_args[1])?;
                    (lo_val, hi_val)
                }
                _ => return int::int(children),
            };
            let expr = &children[0];
            // Compute the antiderivative F(x), then F(b) - F(a).
            let antideriv = int::int(&[expr.clone(), Term::Var(variable.to_owned())])?;
            let f_hi = substitute(&antideriv, variable, &Term::Num(hi_val));
            let f_lo = substitute(&antideriv, variable, &Term::Num(lo_val));
            let v_hi = value_of(&f_hi)?;
            let v_lo = value_of(&f_lo)?;
            return Some(Term::Num(v_hi.sub(v_lo)));
        }
        return int::int(children);
    }
    None
}

// ---------------------------------------------------------------------------
// limit (extended for directional limits)
// ---------------------------------------------------------------------------

/// `limit(f, x=a)` — two-sided limit.
/// `limit(f, x=a, right)` — right-hand limit.
/// `limit(f, x=a, left)` — left-hand limit.
fn limit(children: &[Term]) -> Option<Term> {
    match children {
        [f, binding] => {
            let (name, point) = as_equation(binding)?;
            Some(limit_of(f, name, point))
        }
        [f, binding, Term::Var(direction)] => {
            let (name, point) = as_equation(binding)?;
            let side = match direction.as_str() {
                "right" => LimitSide::Right,
                "left" => LimitSide::Left,
                _ => return None,
            };
            Some(limit_of_one_sided(f, name, point, side))
        }
        _ => None,
    }
}

enum LimitSide {
    Left,
    Right,
}

/// One-sided limit: probe from only the specified side.
fn limit_of_one_sided(f: &Term, var: &str, point: &Term, side: LimitSide) -> Term {
    // Try direct substitution first.
    if let Some(value) = value_of(&substitute(f, var, point))
        && value.to_f64().is_finite()
    {
        return Term::Num(value);
    }

    match point_value(point) {
        Some(at) if at.is_finite() => {
            let samples: Vec<f64> = match side {
                LimitSide::Right => EPSILONS
                    .iter()
                    .filter_map(|eps| eval_at(f, var, at + eps))
                    .collect(),
                LimitSide::Left => EPSILONS
                    .iter()
                    .filter_map(|eps| eval_at(f, var, at - eps))
                    .collect(),
            };
            match analyze(&samples) {
                Side::Finite(value) => snap(value),
                Side::Infinite(sign) => infinity(sign),
                Side::Missing => undefined(),
            }
        }
        Some(at) => {
            // Limit at infinity with a direction doesn't change much.
            let positive = at.is_sign_positive();
            let outward: Vec<f64> = MAGNITUDES
                .iter()
                .map(|magnitude| if positive { *magnitude } else { -*magnitude })
                .filter_map(|step| eval_at(f, var, step))
                .collect();
            match analyze(&outward) {
                Side::Finite(value) => snap(value),
                Side::Infinite(sign) => infinity(sign),
                Side::Missing => undefined(),
            }
        }
        None => undefined(),
    }
}

// ---------------------------------------------------------------------------
// series / taylor
// ---------------------------------------------------------------------------

/// `series(f, x=a, n)` — Taylor series expansion of `f` around `x=a` to order
/// `n-1`: Σ f^(k)(a)/k! * (x-a)^k for k = 0..n-1.
fn series_command(children: &[Term]) -> Option<Term> {
    let (f, var, point, order) = parse_series_args(children)?;
    let mut sum = Term::Num(Value::from_int(0));
    let mut current = f.clone();
    let mut factorial_i128: i128 = 1;
    let mut power = Term::Num(Value::from_int(1)); // (x-a)^0
    let var_term = Term::Var(var.to_owned());
    let point_is_zero = matches!(point, Term::Num(Value::Exact(n)) if n.num == 0)
        || matches!(point, Term::Num(Value::Float(f)) if *f == 0.0);
    // When the expansion point is 0, (x-0) should just be x.
    let delta = if point_is_zero {
        var_term.clone()
    } else {
        Term::Op(OpKind::Sub, vec![var_term.clone(), point.clone()])
    };
    for k in 0..order {
        if k > 0 {
            // current = f^(k)(x)
            current = diff::derivative(&current, &var)?;
            factorial_i128 *= k as i128;
            // power = (x-a)^k
            power = Term::Op(
                OpKind::Mul,
                vec![power, delta.clone()],
            );
        }
        // term = f^(k)(a) / k! * (x-a)^k
        let f_at_a = substitute(&current, &var, point);
        // Try exact evaluation; if f^(k)(a) is transcendental (e.g. sin(1)),
        // keep it symbolic rather than converting to a float.  When k! = 1
        // there is nothing to divide, so skip the division node entirely.
        let coeff = if factorial_i128 == 1 {
            match collapse(&f_at_a) {
                Ok(Some(Value::Exact(r))) => Term::Num(Value::Exact(r)),
                Ok(Some(Value::Float(f))) if f == 0.0 => Term::Num(Value::from_int(0)),
                Ok(Some(Value::Float(f))) if f.fract() == 0.0 => {
                    #[allow(clippy::cast_possible_truncation)]
                    Term::Num(Value::from_int(f as i128))
                }
                _ => f_at_a,
            }
        } else {
            match collapse(&f_at_a) {
                Ok(Some(Value::Exact(r))) => {
                    match r.div(Rat::from_int(factorial_i128)) {
                        Some(c) => Term::Num(Value::Exact(c)),
                        None => Term::Op(
                            OpKind::Div,
                            vec![Term::Num(Value::Exact(r)), Term::Num(Value::from_int(factorial_i128))],
                        ),
                    }
                }
                Ok(Some(Value::Float(f))) if f == 0.0 => Term::Num(Value::from_int(0)),
                Ok(Some(Value::Float(f))) if f.fract() == 0.0 => {
                    #[allow(clippy::cast_possible_truncation)]
                    let n = f as i128;
                    let exact_n = Value::Exact(Rat::from_int(n));
                    let exact_fact = Value::Exact(Rat::from_int(factorial_i128));
                    Term::Num(exact_n.div(exact_fact))
                }
                _ => Term::Op(
                    OpKind::Div,
                    vec![f_at_a, Term::Num(Value::from_int(factorial_i128))],
                ),
            }
        };
        // If the coefficient is negative, pull the minus sign out as a
        // subtraction so the output reads `(x-1)^2 - sin(1)/2*(x-1)^2`
        // instead of `(x-1)^2*-sin(1)/2`.
        let coeff_is_negative = match &coeff {
            Term::Op(OpKind::Neg, _) => true,
            Term::Op(OpKind::Div, args) => match args.as_slice() {
                [num, _] => matches!(num, Term::Op(OpKind::Neg, _)),
                _ => false,
            },
            Term::Num(Value::Exact(r)) => r.num < 0,
            Term::Num(Value::Float(f)) => *f < 0.0,
            _ => false,
        };
        let abs_coeff = if coeff_is_negative {
            match &coeff {
                Term::Op(OpKind::Neg, arg) => match arg.as_slice() {
                    [inner] => inner.clone(),
                    _ => coeff.clone(),
                },
                Term::Op(OpKind::Div, args) => match args.as_slice() {
                    [num, den] => match num {
                        Term::Op(OpKind::Neg, inner) => match inner.as_slice() {
                            [inn] => Term::Op(
                                OpKind::Div,
                                vec![inn.clone(), den.clone()],
                            ),
                            _ => coeff.clone(),
                        },
                        _ => coeff.clone(),
                    },
                    _ => coeff.clone(),
                },
                Term::Num(Value::Exact(r)) => {
                    Term::Num(Value::Exact(Rat { num: -r.num, den: r.den }))
                }
                Term::Num(Value::Float(f)) => Term::Num(Value::from_f64(-(*f))),
                _ => coeff.clone(),
            }
        } else {
            coeff.clone()
        };
        let term = Term::Op(
            OpKind::Mul,
            vec![abs_coeff, power.clone()],
        );
        if coeff_is_negative {
            sum = Term::Op(OpKind::Sub, vec![sum, term]);
        } else {
            sum = Term::Op(OpKind::Add, vec![sum, term]);
        }
    }
    Some(sum)
}

/// `taylor(f, x=a, n)` — same as `series` (Taylor is the standard series).
fn taylor_command(children: &[Term]) -> Option<Term> {
    series_command(children)
}

/// Parse `series(f, x=a, n)` or `taylor(f, x=a, n)` arguments.
fn parse_series_args(children: &[Term]) -> Option<(&Term, &str, &Term, usize)> {
    if children.len() != 3 {
        return None;
    }
    let f = &children[0];
    let (var, point) = match &children[1] {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            let Term::Var(v) = &args[0] else {
                return None;
            };
            (v.as_str(), &args[1])
        }
        _ => return None,
    };
    let Term::Num(Value::Exact(n)) = &children[2] else {
        return None;
    };
    if n.den != 1 || n.num < 1 {
        return None;
    }
    Some((f, var, point, n.num as usize))
}

// ---------------------------------------------------------------------------
// sum / product
// ---------------------------------------------------------------------------

/// `sum(f, i=m..n)` — symbolic summation.
/// Handles simple polynomial sums with numeric or symbolic bounds.
fn sum_command(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let f = &children[0];
    let binding = &children[1];
    let Term::Call(name, args) = binding else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let Term::Var(variable) = &args[0] else {
        return None;
    };
    let (lo, hi) = match &args[1] {
        Term::Call(op, range_args) if op == ".." && range_args.len() == 2 => {
            (&range_args[0], &range_args[1])
        }
        _ => return None,
    };

    // Build symbolic terms for bounds, whether numeric or symbolic.
    let lo_term = match lo {
        Term::Num(Value::Exact(n)) if n.den == 1 => Term::Num(Value::from_int(n.num)),
        _ => lo.clone(),
    };
    let hi_term = match hi {
        Term::Num(Value::Exact(n)) if n.den == 1 => Term::Num(Value::from_int(n.num)),
        _ => hi.clone(),
    };

    // Helper: sum from 1 to N of var^p
    let sum_1_to_n = |p: i128, n_term: &Term| -> Option<Term> {
        match p {
            1 => sum_formula_linear_symbolic(n_term),
            2 => sum_formula_square_symbolic(n_term),
            3 => sum_formula_cube_symbolic(n_term),
            _ => None,
        }
    };

    // Simple cases: sum of powers of i from lo to hi.
    if is_power_of_var(f, variable) {
        let p = power_of_var(f, variable)?;
        let sum_hi = sum_1_to_n(p, &hi_term)?;
        // When lo == 1, sum(i^p, i=1..hi) already gives the full answer;
        // no need to subtract sum(i^p, i=1..lo-1) = sum(i^p, i=1..0).
        let lo_is_one = matches!(lo, Term::Num(Value::Exact(n)) if n.num == 1 && n.den == 1);
        if lo_is_one {
            return Some(sum_hi);
        }
        // sum(i^p, i=lo..hi) = sum(i^p, i=1..hi) - sum(i^p, i=1..lo-1)
        let lo_minus_1 = Term::Op(
            OpKind::Sub,
            vec![lo_term.clone(), Term::Num(Value::from_int(1))],
        );
        let sum_lo_minus_1 = sum_1_to_n(p, &lo_minus_1)?;
        return Some(Term::Op(
            OpKind::Sub,
            vec![sum_hi, sum_lo_minus_1],
        ));
    }

    // sum of a constant c from lo to hi = c * (hi - lo + 1)
    if !diff::mentions(f, variable) {
        // When both bounds are numeric, precompute the count.
        let count = match (lo, hi) {
            (Term::Num(Value::Exact(l)), Term::Num(Value::Exact(h)))
                if l.den == 1 && h.den == 1 =>
            {
                Term::Num(Value::from_int(h.num - l.num + 1))
            }
            _ => Term::Op(
                OpKind::Add,
                vec![
                    Term::Op(
                        OpKind::Sub,
                        vec![hi_term.clone(), lo_term.clone()],
                    ),
                    Term::Num(Value::from_int(1)),
                ],
            ),
        };
        return Some(Term::Op(
            OpKind::Mul,
            vec![f.clone(), count],
        ));
    }

    None
}

/// `product(f, i=m..n)` — symbolic product.
fn product_command(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let f = &children[0];
    let binding = &children[1];
    let Term::Call(name, args) = binding else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let Term::Var(variable) = &args[0] else {
        return None;
    };
    let hi = match &args[1] {
        Term::Call(op, range_args) if op == ".." && range_args.len() == 2 => {
            &range_args[1]
        }
        _ => return None,
    };

    // product(k, k=1..n) = n!  (works for numeric or symbolic n)
    if is_power_of_var(f, variable) {
        let p = power_of_var(f, variable)?;
        if p == 1 {
            let hi_term = match hi {
                Term::Num(Value::Exact(n)) if n.den == 1 => Term::Num(Value::from_int(n.num)),
                _ => hi.clone(),
            };
            return Some(Term::Call("factorial".to_owned(), vec![hi_term]));
        }
    }

    // product of a constant c, k=1..n = c^n
    if !diff::mentions(f, variable) {
        let n_term = match hi {
            Term::Num(Value::Exact(n)) if n.den == 1 => Term::Num(Value::from_int(n.num)),
            _ => hi.clone(),
        };
        return Some(Term::Op(
            OpKind::Pow,
            vec![f.clone(), n_term],
        ));
    }

    None
}

/// sum(i, i=1..n) = n*(n+1)/2
fn sum_formula_linear_symbolic(n: &Term) -> Option<Term> {
    let n_plus_1 = Term::Op(
        OpKind::Add,
        vec![n.clone(), Term::Num(Value::from_int(1))],
    );
    let product = Term::Op(OpKind::Mul, vec![n.clone(), n_plus_1]);
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(2))],
    ))
}

/// sum(i^2, i=1..n) = n*(n+1)*(2n+1)/6
fn sum_formula_square_symbolic(n: &Term) -> Option<Term> {
    let n_plus_1 = Term::Op(
        OpKind::Add,
        vec![n.clone(), Term::Num(Value::from_int(1))],
    );
    let two_n = Term::Op(
        OpKind::Mul,
        vec![Term::Num(Value::from_int(2)), n.clone()],
    );
    let two_n_plus_1 = Term::Op(
        OpKind::Add,
        vec![two_n, Term::Num(Value::from_int(1))],
    );
    // Use nested binary multiplication so collapse() can fold it (collapse only
    // handles binary Mul/Add nodes).
    let product = Term::Op(
        OpKind::Mul,
        vec![
            Term::Op(OpKind::Mul, vec![n.clone(), n_plus_1]),
            two_n_plus_1,
        ],
    );
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(6))],
    ))
}

/// sum(i^3, i=1..n) = (n*(n+1)/2)^2
fn sum_formula_cube_symbolic(n: &Term) -> Option<Term> {
    let linear = sum_formula_linear_symbolic(n)?;
    Some(Term::Op(OpKind::Pow, vec![linear, Term::Num(Value::from_int(2))]))
}

// ---------------------------------------------------------------------------
// Non-symbolic sum formula helpers (kept for internal numeric evaluation)
// ---------------------------------------------------------------------------

#[allow(dead_code)]
/// sum(i, i=1..n) = n*(n+1)/2
fn sum_formula_linear(n: i128) -> Option<Term> {
    let n_term = Term::Num(Value::from_int(n));
    let n_plus_1 = Term::Num(Value::from_int(n + 1));
    let product = Term::Op(OpKind::Mul, vec![n_term, n_plus_1]);
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(2))],
    ))
}

#[allow(dead_code)]
/// sum(i^2, i=1..n) = n*(n+1)*(2n+1)/6
fn sum_formula_square(n: i128) -> Option<Term> {
    let n_term = Term::Num(Value::from_int(n));
    let n_plus_1 = Term::Num(Value::from_int(n + 1));
    let two_n_plus_1 = Term::Num(Value::from_int(2 * n + 1));
    let product = Term::Op(
        OpKind::Mul,
        vec![n_term, n_plus_1, two_n_plus_1],
    );
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(6))],
    ))
}

#[allow(dead_code)]
/// sum(i^3, i=1..n) = (n*(n+1)/2)^2
fn sum_formula_cube(n: i128) -> Option<Term> {
    let linear = sum_formula_linear(n)?;
    Some(Term::Op(OpKind::Pow, vec![linear, Term::Num(Value::from_int(2))]))
}

/// Check if `term` is `var^p` for some power p.
fn is_power_of_var(term: &Term, var: &str) -> bool {
    match term {
        Term::Op(OpKind::Pow, args) => {
            let [base, exp] = args.as_slice() else {
                return false;
            };
            let _ = exp;
            matches!(base, Term::Var(b) if b == var)
        }
        Term::Var(v) if v == var => true,
        _ => false,
    }
}

/// Return the power p if `term` is `var^p` or `var`.
fn power_of_var(term: &Term, var: &str) -> Option<i128> {
    match term {
        Term::Op(OpKind::Pow, args) => {
            let [base, exp] = args.as_slice() else {
                return None;
            };
            if let Term::Var(b) = base {
                if b == var {
                    if let Term::Num(Value::Exact(e)) = exp {
                        return Some(e.num);
                    }
                }
            }
            None
        }
        Term::Var(v) if v == var => Some(1),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// D operator
// ---------------------------------------------------------------------------

/// `D(f)` — differential operator.  `D(sin)` is `cos`, `D(exp)` is `exp`,
/// `D(f)(x)` applies the operator to `x`.
#[allow(non_snake_case)]
fn D_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    let f = &children[0];
    match f {
        Term::Var(name) => match name.as_str() {
            "sin" => Some(Term::Var("cos".to_owned())),
            "cos" => Some(Term::Op(OpKind::Neg, vec![Term::Var("sin".to_owned())])),
            "exp" => Some(Term::Var("exp".to_owned())),
            "tan" => Some(Term::Call(
                "sec".to_owned(),
                vec![Term::Var("tan".to_owned())],
            )),
            _ => None,
        },
        Term::Call(name, args) if name == "sin" && args.len() == 1 => {
            // D(sin(x)) = cos(x)
            Some(Term::Call("cos".to_owned(), args.clone()))
        }
        Term::Call(name, args) if name == "cos" && args.len() == 1 => {
            // D(cos(x)) = -sin(x)
            Some(Term::Op(
                OpKind::Neg,
                vec![Term::Call("sin".to_owned(), args.clone())],
            ))
        }
        Term::Call(name, args) if name == "exp" && args.len() == 1 => {
            // D(exp(x)) = exp(x)
            Some(Term::Call("exp".to_owned(), args.clone()))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Lazy forms: Limit, Diff, Int
// ---------------------------------------------------------------------------

/// `Limit(f, x=a)`, `Diff(f, x)`, `Int(f, x)` — lazy (unevaluated) forms.
/// Stored as-is; `value()` triggers computation.
fn lazy_command(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}

/// `value(expr)` — forces evaluation of lazy forms.
fn value_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    let term = &children[0];
    match term {
        Term::Call(name, args) if name == "Limit" => {
            // value(Limit(f, x=a)) -> compute limit(f, x=a)
            command("limit", args)
        }
        Term::Call(name, args) if name == "Diff" => {
            // value(Diff(f, x)) -> compute diff(f, x)
            command("diff", args)
        }
        Term::Call(name, args) if name == "Int" => {
            // value(Int(f, x)) -> compute int(f, x)
            command("int", args)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// numer / denom / coeff / subs
// ---------------------------------------------------------------------------

/// `numer(expr)` — the numerator of a rational expression. `numer(a/b)` is `a`;
/// anything else comes back unchanged (`numer(5)` is `5`, `numer(x)` is `x`).
fn numer(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    match &children[0] {
        Term::Op(OpKind::Div, args) if args.len() == 2 => Some(args[0].clone()),
        term => Some(term.clone()),
    }
}

/// `denom(expr)` — the denominator of a rational expression. `denom(a/b)` is
/// `b`; anything else has denominator `1` (`denom(5)` is `1`, `denom(x)` is `1`).
fn denom(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    match &children[0] {
        Term::Op(OpKind::Div, args) if args.len() == 2 => Some(args[1].clone()),
        _ => Some(Term::Num(Value::from_int(1))),
    }
}

/// `coeff(p, x, n)` — the coefficient of `x^n` in `p`, for `p` up to degree two.
/// `coeff(a*x^2 + b*x + c, x, 2)` is `a`; `coeff(3*x, x, 1)` is `3`.
fn coeff(children: &[Term]) -> Option<Term> {
    if children.len() != 3 {
        return None;
    }
    let p = &children[0];
    let x = match &children[1] {
        Term::Var(name) => name.clone(),
        _ => return None,
    };
    let n = match &children[2] {
        Term::Num(Value::Exact(r)) => i64::try_from(r.num).ok()?,
        _ => return None,
    };
    Some(coeff_of(p, &x, n))
}

/// `coeff(p, x, n)` for a single term or a sum of terms.
fn coeff_of(p: &Term, x: &str, n: i64) -> Term {
    // Sum: add up the coefficient from each summand.
    if let Term::Op(OpKind::Add, terms) = p {
        let mut result: Option<Term> = None;
        for term in terms {
            let c = coeff_value(term, x, n);
            if is_zero_term(&c) {
                continue;
            }
            result = Some(match result {
                None => c,
                Some(prev) => Term::Op(OpKind::Add, vec![prev, c]),
            });
        }
        return result.unwrap_or(Term::Num(Value::from_int(0)));
    }
    coeff_value(p, x, n)
}

/// The coefficient of `x^n` in a single term `p`.
fn coeff_value(p: &Term, x: &str, n: i64) -> Term {
    // A nested sum (the parser builds these left-associatively): recurse.
    if matches!(p, Term::Op(OpKind::Add, _)) {
        return coeff_of(p, x, n);
    }
    // c * x^n: gather every factor that isn't x^n as the coefficient.
    if let Term::Op(OpKind::Mul, factors) = p {
        let mut coeff_factors: Vec<Term> = Vec::new();
        let mut found_power = false;
        for factor in factors {
            match factor {
                Term::Var(v) if v == x => {
                    if n == 1 {
                        found_power = true;
                    } else {
                        return Term::Num(Value::from_int(0));
                    }
                }
                Term::Op(OpKind::Pow, pow_args) if pow_args.len() == 2 => {
                    if let Term::Var(v) = &pow_args[0] {
                        if v == x {
                            if let Term::Num(Value::Exact(r)) = &pow_args[1] {
                                if let Ok(exp) = i64::try_from(r.num) {
                                    if exp == n {
                                        found_power = true;
                                    } else {
                                        return Term::Num(Value::from_int(0));
                                    }
                                } else {
                                    return Term::Num(Value::from_int(0));
                                }
                            } else {
                                return Term::Num(Value::from_int(0));
                            }
                        } else {
                            coeff_factors.push(factor.clone());
                        }
                    } else {
                        coeff_factors.push(factor.clone());
                    }
                }
                _ => {
                    coeff_factors.push(factor.clone());
                }
            }
        }
        // After processing all factors, check if we found x^n.
        if !found_power {
            return Term::Num(Value::from_int(0));
        }
        if coeff_factors.is_empty() {
            return Term::Num(Value::from_int(1));
        }
        if coeff_factors.len() == 1 {
            return coeff_factors.into_iter().next().unwrap();
        }
        return Term::Op(OpKind::Mul, coeff_factors);
    }
    // x^n itself.
    if let Term::Op(OpKind::Pow, pow_args) = p
        && pow_args.len() == 2
        && let Term::Var(v) = &pow_args[0]
        && v == x
        && let Term::Num(Value::Exact(r)) = &pow_args[1]
        && let Ok(exp) = i64::try_from(r.num)
        && exp == n
    {
        return Term::Num(Value::from_int(1));
    }
    // x itself.
    if let Term::Var(v) = p {
        if v == x {
            // x is x^1.
            if n == 1 {
                return Term::Num(Value::from_int(1));
            }
            // x is not x^n for n != 1.
            return Term::Num(Value::from_int(0));
        }
        // Other variable: constant with respect to x.
        if n == 0 {
            return p.clone();
        }
        return Term::Num(Value::from_int(0));
    }
    // Constant term (no x).
    if n == 0 {
        return p.clone();
    }
    Term::Num(Value::from_int(0))
}

/// `true` when `term` is the number zero.
const fn is_zero_term(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(r)) if r.num == 0)
}

/// `subs(x=val, expr)` — substitute `val` for `x` in `expr`, written in Maple's
/// equation form: `subs(x=2, x^2+1)` is `5`.
fn subs(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let binding = &children[0];
    let expr = &children[1];
    let (name, value) = match binding {
        Term::Call(bname, args) if bname == "eq" && args.len() == 2 => {
            if let Term::Var(bound) = &args[0] {
                (bound, &args[1])
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(keep(substitute(expr, name, value)))
}

// ---------------------------------------------------------------------------
// collect
// ---------------------------------------------------------------------------

/// `collect(p, x)` — `p` gathered by powers of `x`, with the coefficients of
/// each power added together: `collect(x^2+a*x+x, x)` is `x^2+(a+1)*x`.
fn collect(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let Term::Var(var) = &children[1] else {
        return None;
    };
    Some(crate::symbolic::collect::collect(&children[0], var))
}

// ---------------------------------------------------------------------------
// combine
// ---------------------------------------------------------------------------

/// `combine(f)` — folds sums of logarithms, products of exponentials, and
/// products of sines and cosines back together.
fn combine(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(crate::symbolic::combine::combine(&children[0]))
}

// ---------------------------------------------------------------------------
// factor
// ---------------------------------------------------------------------------

/// `factor(p)` — writes `p` as a product of factors, picking out common
/// monomial content, rational roots and the square and cube identities.
fn factor_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(crate::symbolic::factor::factor(&children[0]))
}

// ---------------------------------------------------------------------------
// normal
// ---------------------------------------------------------------------------

/// `normal(f)` — one fraction in lowest terms, numerator and denominator
/// expanded.
fn normal_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(crate::symbolic::normal::normal(&children[0]))
}

// ---------------------------------------------------------------------------
// convert
// ---------------------------------------------------------------------------

/// `convert(expr, form[, var])` — rewrites `expr` into `form`, the way
/// Maple's `convert` does.
fn convert_command(children: &[Term]) -> Option<Term> {
    if !(2..=3).contains(&children.len()) {
        return None;
    }
    let Term::Var(form) = &children[1] else {
        return None;
    };
    let variable = match children.get(2) {
        Some(Term::Var(name)) => Some(name.as_str()),
        _ => None,
    };
    Some(crate::symbolic::convert::convert(
        &children[0],
        form,
        variable,
    ))
}

// ---------------------------------------------------------------------------
// ifactor
// ---------------------------------------------------------------------------

/// `ifactor(n)` — integer factorization.  Returns a product of prime powers,
/// e.g. `ifactor(360)` is `2^3*3^2*5`.  Negative arguments are negated first
/// and the sign is carried as a leading `-1` factor.
fn ifactor_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    let n = match &children[0] {
        Term::Num(Value::Exact(r)) if r.den == 1 => r.num,
        // Unary negation: `-12` parses as `-(12)`, not `(-12)`.
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            match &args[0] {
                Term::Num(Value::Exact(r)) if r.den == 1 => -r.num,
                _ => return None,
            }
        }
        _ => return None,
    };

    if n == 0 {
        return Some(Term::Num(Value::from_int(0)));
    }
    if n == 1 || n == -1 {
        return Some(Term::Num(Value::from_int(n)));
    }

    let mut factors: Vec<(i128, i128)> = Vec::new();
    let mut remaining = n.unsigned_abs();

    // Factor out 2.
    let mut e2 = 0;
    while remaining % 2 == 0 {
        e2 += 1;
        remaining /= 2;
    }
    if e2 > 0 {
        factors.push((2, e2));
    }

    // Factor out odd primes.
    let mut p: u128 = 3;
    while p * p <= remaining {
        let mut e = 0;
        while remaining % p == 0 {
            e += 1;
            remaining /= p;
        }
        if e > 0 {
            factors.push((p as i128, e));
        }
        p += 2;
    }
    if remaining > 1 {
        factors.push((remaining as i128, 1));
    }

    // Build the product of prime powers as a display string so that the
    // printer's constant-folding (`simplify`) does not collapse it back to n.
    let mut parts: Vec<String> = Vec::with_capacity(factors.len());
    for (prime, exp) in factors {
        if exp == 1 {
            parts.push(prime.to_string());
        } else {
            parts.push(format!("{}^{}", prime, exp));
        }
    }
    let factored = if n < 0 {
        format!("-1*{}", parts.join("*"))
    } else {
        parts.join("*")
    };

    Some(Term::Var(factored))
}

// ---------------------------------------------------------------------------
// number theory (top-level command dispatch)
// ---------------------------------------------------------------------------

/// `isprime(n)`, `ithprime(n)`, `isqrt(n)`, `iroot(n,k)`, `nextprime(n)`,
/// `prevprime(n)`, `igcd(a,b)`, `ilcm(a,b)` — number-theoretic commands that
/// work on exact integer arguments and return exact integer results.
fn number_theory_command(name: &str, children: &[Term]) -> Option<Term> {
    // Extract all arguments as exact integers.
    let args: Vec<Value> = children
        .iter()
        .filter_map(|t| collapse(t).ok().flatten())
        .collect();
    if args.len() != children.len() {
        return None;
    }

    match name {
        "isprime" => {
            let [Value::Exact(r)] = args.as_slice() else { return None };
            if r.den == 1 {
                Some(Term::Num(Value::from_int(if is_prime(r.num) {
                    1
                } else {
                    0
                })))
            } else {
                None
            }
        }
        "ithprime" => {
            let [Value::Exact(r)] = args.as_slice() else { return None };
            if r.den == 1 && r.num > 0 {
                Some(Term::Num(Value::from_int(
                    nth_prime(r.num as usize) as i128,
                )))
            } else {
                None
            }
        }
        "isqrt" => {
            let [Value::Exact(r)] = args.as_slice() else { return None };
            if r.den == 1 && r.num >= 0 {
                Some(Term::Num(Value::from_int(
                    integer_sqrt(r.num) as i128,
                )))
            } else {
                None
            }
        }
        "iroot" => {
            let [Value::Exact(n), Value::Exact(k)] = args.as_slice() else {
                return None;
            };
            if n.den == 1 && k.den == 1 && k.num > 0 {
                let k = k.num as u32;
                // Exact integer k-th root if it exists; otherwise floor via
                // floating-point approximation (correct for small integers).
                if let Some(root) = n.nth_root(k) {
                    Some(Term::Num(Value::Exact(root)))
                } else if n.num >= 0 {
                    let root = (n.to_f64()).powf(1.0 / k as f64).floor() as i128;
                    Some(Term::Num(Value::from_int(root)))
                } else {
                    // Odd root of negative number: -((-n)^(1/k))
                    let pos = (n.num.abs() as f64).powf(1.0 / k as f64).floor() as i128;
                    Some(Term::Num(Value::from_int(-pos)))
                }
            } else {
                None
            }
        }
        "nextprime" => {
            let [Value::Exact(r)] = args.as_slice() else { return None };
            if r.den == 1 {
                Some(Term::Num(Value::from_int(
                    next_prime(r.num) as i128,
                )))
            } else {
                None
            }
        }
        "prevprime" => {
            let [Value::Exact(r)] = args.as_slice() else { return None };
            if r.den == 1 {
                Some(Term::Num(Value::from_int(
                    prev_prime(r.num) as i128,
                )))
            } else {
                None
            }
        }
        "igcd" => {
            let [Value::Exact(a), Value::Exact(b)] = args.as_slice() else {
                return None;
            };
            if a.den == 1 && b.den == 1 {
                Some(Term::Num(crate::symbolic::builtins::gcd_value(
                    Value::Exact(*a),
                    Value::Exact(*b),
                )))
            } else {
                None
            }
        }
        "ilcm" => {
            let [Value::Exact(a), Value::Exact(b)] = args.as_slice() else {
                return None;
            };
            if a.den == 1 && b.den == 1 {
                Some(Term::Num(crate::symbolic::builtins::lcm_value(
                    Value::Exact(*a),
                    Value::Exact(*b),
                )))
            } else {
                None
            }
        }
        _ => None,
    }
}
