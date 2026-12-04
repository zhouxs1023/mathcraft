#![allow(missing_docs)]
//! Differential-equation helpers: `pdsolve`, `pdetest`, and the DEtools /
//! PDEtools command family.
//!
//! The module works on the same lowered [`Term`] tree as the rest of the
//! symbolic layer, so equations, derivatives of unknown functions, and free
//! parameters are still visible when a command runs.  Every command is
//! deliberately conservative: an input outside the implemented family returns
//! `None`, which leaves the original call unevaluated instead of inventing an
//! answer.

use crate::dag::symbol::OpKind;
use crate::symbolic::calculus::integrate_wrt;
use crate::symbolic::diff::mentions;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Dispatch entry used by the package registry (and directly by the main
/// command dispatcher for top-level names).
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "pdsolve" => pdsolve(children),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Small term helpers
// ---------------------------------------------------------------------------

fn int(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

fn add(terms: Vec<Term>) -> Term {
    crate::symbolic::diff::add(terms)
}

fn negate(term: Term) -> Term {
    crate::symbolic::diff::negate(term)
}

fn sub(left: Term, right: Term) -> Term {
    add(vec![left, negate(right)])
}

fn mul(terms: Vec<Term>) -> Term {
    match terms.len() {
        0 => int(1),
        1 => terms.into_iter().next().unwrap_or_else(|| int(1)),
        _ => Term::Op(OpKind::Mul, terms),
    }
}

fn div(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Div, vec![left, right])
}

fn equation(left: Term, right: Term) -> Term {
    Term::Call("eq".to_owned(), vec![left, right])
}

fn list(items: Vec<Term>) -> Term {
    Term::Call("list".to_owned(), items)
}

fn set(items: Vec<Term>) -> Term {
    Term::Call("set".to_owned(), items)
}

fn symbol(name: impl Into<String>) -> Term {
    Term::Var(name.into())
}

fn dep_call(name: &str, variables: &[String]) -> Term {
    Term::Call(
        name.to_owned(),
        variables.iter().map(|v| symbol(v.clone())).collect(),
    )
}

fn signed_terms(term: &Term, sign: i32, out: &mut Vec<(i32, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for argument in args {
                signed_terms(argument, sign, out);
            }
        }
        Term::Op(OpKind::Sub, args) if !args.is_empty() => {
            for (index, argument) in args.iter().enumerate() {
                let piece_sign = if index == 0 { sign } else { -sign };
                signed_terms(argument, piece_sign, out);
            }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            signed_terms(&args[0], -sign, out);
        }
        _ => out.push((sign, term.clone())),
    }
}

fn sign_term(sign: i32, term: Term) -> Term {
    if sign < 0 { negate(term) } else { term }
}

/// Replace every occurrence of the symbol `name` with `value`.
#[allow(dead_code)]
fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter().map(|arg| substitute(arg, name, value)).collect(),
        ),
        Term::Call(function, args) => Term::Call(
            function.clone(),
            args.iter().map(|arg| substitute(arg, name, value)).collect(),
        ),
        _ => term.clone(),
    }
}

/// Put a small expression into the normal form used by the rest of the
/// calculator, so characteristic combinations print as `x+y` rather than
/// `-(-1*y+-1*x)`.
fn tidy(term: &Term) -> Term {
    let expanded = crate::symbolic::expand::expand(term);
    let normalized = crate::symbolic::normal::normal(&expanded);
    crate::symbolic::identity::simplify(&normalized)
}

fn is_zero(term: &Term) -> bool {
    matches!(term, Term::Num(value) if value.is_zero())
        || matches!(collapse(term), Ok(Some(value)) if value.is_zero())
        || crate::symbolic::render::render(term, 10) == "0"
}

fn is_constant_outside(term: &Term, variables: &[String]) -> bool {
    variables.iter().all(|variable| !mentions(term, variable))
}

/// Split `lhs = rhs` into its sides; a bare expression is treated as `expr = 0`.
fn equation_sides(term: &Term) -> (Term, Term) {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            (args[0].clone(), args[1].clone())
        }
        _ => (term.clone(), int(0)),
    }
}

/// Read `f(x, y, ...)` as a dependent function and its independent variables.
fn dependent_function(term: &Term) -> Option<(String, Vec<String>)> {
    match term {
        Term::Call(name, args) if !args.is_empty() => {
            let mut variables = Vec::with_capacity(args.len());
            for argument in args {
                let Term::Var(variable) = argument else {
                    return None;
                };
                variables.push(variable.clone());
            }
            Some((name.clone(), variables))
        }
        _ => None,
    }
}

/// If `term` is `diff(f(vars), v, ...)`, return the differentiated variable
/// index and its order.  Every derivative argument must name the same
/// independent variable, and `f` must be applied to exactly `variables`.
fn partial_derivative(term: &Term, function: &str, variables: &[String]) -> Option<(usize, usize)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "diff" || args.len() < 2 {
        return None;
    }
    let Term::Call(dep_name, dep_args) = &args[0] else {
        return None;
    };
    if dep_name != function || dep_args.len() != variables.len() {
        return None;
    }
    for (argument, expected) in dep_args.iter().zip(variables) {
        let Term::Var(actual) = argument else {
            return None;
        };
        if actual != expected {
            return None;
        }
    }
    let Term::Var(first) = &args[1] else {
        return None;
    };
    let index = variables.iter().position(|v| v == first)?;
    for argument in &args[2..] {
        let Term::Var(variable) = argument else {
            return None;
        };
        if variable != first {
            return None;
        }
    }
    Some((index, args.len() - 1))
}

/// If `term` is `c * diff(f(vars), v)` with `c` free of the dependent function,
/// return `(variable index, c)`.
fn first_derivative_coefficient(
    term: &Term,
    function: &str,
    variables: &[String],
) -> Option<(usize, Term)> {
    if let Some((index, 1)) = partial_derivative(term, function, variables) {
        return Some((index, int(1)));
    }
    match term {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let (index, coefficient) =
                first_derivative_coefficient(&args[0], function, variables)?;
            Some((index, negate(coefficient)))
        }
        Term::Op(OpKind::Mul, factors) => {
            let mut found = None;
            let mut coefficient = Vec::new();
            for factor in factors {
                if let Some((index, 1)) = partial_derivative(factor, function, variables) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(index);
                } else if contains_dependent(factor, function) {
                    return None;
                } else {
                    coefficient.push(factor.clone());
                }
            }
            Some((found?, mul(coefficient)))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if let Some((index, 1)) = partial_derivative(&args[0], function, variables) {
                if !contains_dependent(&args[1], function) {
                    return Some((index, div(int(1), args[1].clone())));
                }
            }
            None
        }
        _ => None,
    }
}

fn contains_dependent(term: &Term, function: &str) -> bool {
    match term {
        Term::Call(name, args) if name == function => true,
        Term::Call(_, args) | Term::Op(_, args) => {
            args.iter().any(|arg| contains_dependent(arg, function))
        }
        _ => false,
    }
}

/// Build the arbitrary-function constants of integration for repeated
/// integration with respect to `variables[index]`.
fn arbitrary_function(order: usize, variables: &[String], index: usize) -> Term {
    let mut arguments = Vec::with_capacity(variables.len().saturating_sub(1));
    for (position, variable) in variables.iter().enumerate() {
        if position != index {
            arguments.push(symbol(variable.clone()));
        }
    }
    Term::Call(format!("_F{order}"), arguments)
}

// ---------------------------------------------------------------------------
// pdsolve
// ---------------------------------------------------------------------------

/// `pdsolve(PDE, f(x, y, ...))` — exact solutions for a small but useful set of
/// first-order PDE families:
///
///   * a single partial derivative, `diff(f(...), v) = g`, integrated directly;
///   * a constant-coefficient transport equation, `a*f_x + b*f_y + ... = 0`,
///     solved by the method of characteristics;
///
/// Repeated differentiation with respect to one variable is integrated as many
/// times as needed, adding arbitrary functions of the remaining variables.
fn pdsolve(children: &[Term]) -> Option<Term> {
    let (pde, dependency): (&Term, Term) = match children {
        [pde, dependency, rest @ ..] => {
            // Options such as HINT=... are accepted only when they do not
            // change the answer we can justify.
            if rest
                .iter()
                .any(|option| !matches!(option, Term::Var(_) | Term::Call(_, _)))
            {
                return None;
            }
            if !rest.is_empty() {
                let supported = rest.iter().all(|option| match option {
                    Term::Var(name) => name == "INTEGRATE" || name == "build",
                    Term::Call(name, args) => {
                        matches!(name.as_str(), "eq" | "HINT")
                            && args.iter().all(|arg| {
                                matches!(arg, Term::Var(_) | Term::Const(_) | Term::Num(_))
                            })
                    }
                    _ => false,
                });
                if !supported {
                    return None;
                }
            }
            (pde, dependency.clone())
        }
        [pde] => {
            // Infer the differentiated function from the PDE.
            (pde, first_dependency(pde)?)
        }
        _ => return None,
    };

    let (function, variables) = dependent_function(&dependency)?;
    if variables.len() < 2 {
        return None;
    }
    let (lhs, rhs) = equation_sides(pde);
    let expression = sub(lhs, rhs);

    if let Some(solution) = solve_single_derivative(&expression, &function, &variables) {
        return Some(equation(dep_call(&function, &variables), solution));
    }
    if let Some(solution) = solve_constant_transport(&expression, &function, &variables) {
        return Some(equation(dep_call(&function, &variables), solution));
    }
    None
}

/// The first differentiated function call appearing in `term`, cloned so it can
/// be used as the inferred dependency argument.
fn first_dependency(term: &Term) -> Option<Term> {
    match term {
        Term::Call(name, args) if name == "diff" && !args.is_empty() => {
            if matches!(&args[0], Term::Call(inner, _) if inner != "diff") {
                return args.first().cloned();
            }
            None
        }
        Term::Call(_, args) | Term::Op(_, args) => args.iter().find_map(first_dependency),
        _ => None,
    }
}

fn solve_single_derivative(
    expression: &Term,
    function: &str,
    variables: &[String],
) -> Option<Term> {
    let mut pieces = Vec::new();
    signed_terms(expression, 1, &mut pieces);

    let mut derivative: Option<(i32, usize, usize)> = None;
    let mut remainder = Vec::new();
    for (sign, term) in pieces {
        if let Some((index, order)) = partial_derivative(&term, function, variables) {
            if derivative.is_some() {
                return None;
            }
            derivative = Some((sign, index, order));
        } else if contains_dependent(&term, function) {
            return None;
        } else {
            remainder.push(sign_term(sign, term));
        }
    }
    let (sign, index, order) = derivative?;
    if order == 0 {
        return None;
    }

    // expression = sign*D^order(f) + remainder = 0  =>  D^order(f) = rhs.
    let remainder = add(remainder);
    let rhs = if sign > 0 {
        negate(remainder)
    } else {
        remainder
    };

    let mut integral = rhs;
    for _ in 0..order {
        integral = integrate_wrt(&integral, &variables[index])?;
    }
    let mut result = integral;
    for power in 1..=order {
        let arbitrary = arbitrary_function(power, variables, index);
        let exponent = order - power;
        let term = if exponent == 0 {
            arbitrary
        } else {
            mul(vec![
                arbitrary,
                Term::Op(OpKind::Pow, vec![symbol(variables[index].clone()), int(exponent as i128)]),
            ])
        };
        result = add(vec![result, term]);
    }
    Some(result)
}

fn solve_constant_transport(
    expression: &Term,
    function: &str,
    variables: &[String],
) -> Option<Term> {
    let mut pieces = Vec::new();
    signed_terms(expression, 1, &mut pieces);

    let mut coefficients = vec![int(0); variables.len()];
    for (sign, term) in pieces {
        let Some((index, coefficient)) = first_derivative_coefficient(&term, function, variables)
        else {
            return None;
        };
        if !is_constant_outside(&coefficient, variables)
            || contains_dependent(&coefficient, function)
        {
            return None;
        }
        let coefficient = sign_term(sign, coefficient);
        coefficients[index] = add(vec![coefficients[index].clone(), coefficient]);
    }

    let pivot = coefficients.iter().position(|coefficient| !is_zero(coefficient))?;
    let pivot_coefficient = coefficients[pivot].clone();
    let mut arguments = Vec::new();
    for (index, coefficient) in coefficients.iter().enumerate() {
        if index == pivot || is_zero(coefficient) {
            continue;
        }
        // characteristic combination: a_j*x_pivot - a_pivot*x_j
        let mut combination = sub(
            mul(vec![
                coefficient.clone(),
                symbol(variables[pivot].clone()),
            ]),
            mul(vec![
                pivot_coefficient.clone(),
                symbol(variables[index].clone()),
            ]),
        );
        if let Term::Num(value) = coefficient
            && value.to_f64() < 0.0
        {
            combination = negate(combination);
        }
        arguments.push(tidy(&combination));
    }
    if arguments.is_empty() {
        return None;
    }
    Some(Term::Call("_F1".to_owned(), arguments))
}

// Keep the helper reachable for later commands without exposing it beyond this
// module yet.
#[allow(dead_code)]
fn _unused_list(items: Vec<Term>) -> Term {
    list(items)
}

#[allow(dead_code)]
fn _unused_set(items: Vec<Term>) -> Term {
    set(items)
}
