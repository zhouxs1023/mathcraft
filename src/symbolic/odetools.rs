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
use crate::symbolic::diff::{derivative, mentions};
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Dispatch entry used by the package registry (and directly by the main
/// command dispatcher for top-level names).
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "pdsolve" => pdsolve(children),
        "initialcondition" => initialcondition(children),
        "pdetest" => pdetest(children),
        "odetest" => odetest(children),
        "dchange" => dchange(children),
        "separability" => separability(children),
        "odeadvisor" => odeadvisor(children),
        "symgen" => symgen(children),
        "intfactor" => intfactor(children),
        "reduceOrder" | "reduce_order" => reduce_order(children),
        "ODEInvariants" => ode_invariants(children),
        "ConservedCurrents" => conserved_currents(children),
        "ConservedCurrentTest" => conserved_current_test(children),
        "DEplot" => deplot(children),
        "DEplot3d" => deplot3d(children),
        "dfieldplot" => dfieldplot(children),
        "phaseportrait" => phaseportrait(children),
        "PDEplot" => pdeplot(children),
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
    crate::symbolic::diff::mul(terms)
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

/// Remove `expand`/`collect` markers at every level.  `tidy` can leave a
/// marker around the argument of an unknown, e.g. `y(expand(x))`, which hides
/// the variable from the ODE shape checks.
fn clear_markers(term: &Term) -> Term {
    let stripped = crate::symbolic::expand::strip_markers(term.clone());
    match stripped {
        Term::Op(op, args) => Term::Op(op, args.iter().map(clear_markers).collect()),
        Term::Call(name, args) => {
            Term::Call(name, args.iter().map(clear_markers).collect())
        }
        other => other,
    }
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
// Shared ODE shape helpers
// ---------------------------------------------------------------------------

/// Read an ODE together with its optional dependent-function argument.
fn ode_function_variable(
    ode: &Term,
    dependency: Option<&Term>,
) -> Option<(String, String)> {
    if let Some(dependency) = dependency {
        let (function, variables) = dependent_function(dependency)?;
        if variables.len() != 1 {
            return None;
        }
        return Some((function, variables[0].clone()));
    }
    ode_function_and_variable(ode)
}

/// Find a derivative of a single-variable unknown, `diff(y(x), x, ...)`, and
/// return its function name and independent variable.
fn ode_function_and_variable(term: &Term) -> Option<(String, String)> {
    match term {
        Term::Call(name, args) if name == "diff" && args.len() >= 2 => {
            if let Term::Call(dep, dep_args) = &args[0] {
                if dep_args.len() == 1 {
                    if let Term::Var(variable) = &dep_args[0] {
                        if args[1..]
                            .iter()
                            .all(|argument| matches!(argument, Term::Var(name) if name.as_str() == variable))
                        {
                            return Some((dep.clone(), variable.clone()));
                        }
                    }
                }
            }
            args.iter().find_map(ode_function_and_variable)
        }
        Term::Call(_, args) | Term::Op(_, args) => {
            args.iter().find_map(ode_function_and_variable)
        }
        _ => None,
    }
}

/// If `term` is `y^(k)(x)` (or the bare `y(x)` when `k = 0`), return `k`.
fn derivative_order_of_call(term: &Term, function: &str, variable: &str) -> Option<usize> {
    match term {
        Term::Call(name, args) if name == "diff" && args.len() >= 2 => {
            let Term::Call(dep, dep_args) = &args[0] else {
                return None;
            };
            if dep != function || dep_args.len() != 1 {
                return None;
            }
            let Term::Var(actual) = &dep_args[0] else {
                return None;
            };
            if actual.as_str() != variable
                || !args[1..]
                    .iter()
                    .all(|argument| matches!(argument, Term::Var(name) if name.as_str() == variable))
            {
                return None;
            }
            Some(args.len() - 1)
        }
        Term::Call(name, args) if name == function && args.len() == 1 => {
            matches!(&args[0], Term::Var(actual) if actual.as_str() == variable).then_some(0)
        }
        _ => None,
    }
}

/// Highest derivative order of `function` appearing anywhere in `term`.
fn ode_order(term: &Term, function: &str, variable: &str) -> Option<usize> {
    match term {
        Term::Call(name, args) if name == "diff" => {
            if let Some(order) = derivative_order_of_call(term, function, variable) {
                return Some(order);
            }
            args.iter()
                .filter_map(|argument| ode_order(argument, function, variable))
                .max()
        }
        Term::Call(_, args) | Term::Op(_, args) => args
            .iter()
            .filter_map(|argument| ode_order(argument, function, variable))
            .max(),
        _ => None,
    }
}

/// Whether the independent variable appears explicitly, ignoring the argument
/// of the unknown and the differentiation variables.  This is what makes
/// `y'(x) = y(x)` count as autonomous even though the symbol `x` is present.
fn mentions_independent(term: &Term, function: &str, variable: &str) -> bool {
    match term {
        Term::Call(name, args) if name == "diff" && !args.is_empty() => {
            let derivative_of_unknown = matches!(&args[0], Term::Call(dep, _) if dep == function)
                && args[1..]
                    .iter()
                    .all(|argument| matches!(argument, Term::Var(name) if name.as_str() == variable));
            if derivative_of_unknown {
                false
            } else {
                args.iter()
                    .any(|argument| mentions_independent(argument, function, variable))
            }
        }
        Term::Call(name, args) if name == function && args.len() == 1 => match &args[0] {
            Term::Var(actual) => actual.as_str() != variable,
            other => mentions_independent(other, function, variable),
        },
        Term::Var(name) => name.as_str() == variable,
        Term::Call(_, args) | Term::Op(_, args) => args
            .iter()
            .any(|argument| mentions_independent(argument, function, variable)),
        _ => false,
    }
}

/// Whether `function` or a derivative of order below `order` appears.
fn mentions_dependent_below(
    term: &Term,
    function: &str,
    variable: &str,
    order: usize,
) -> bool {
    match term {
        Term::Call(name, args) if name == "diff" => {
            if let Some(found) = derivative_order_of_call(term, function, variable) {
                return found < order;
            }
            args.iter()
                .any(|argument| mentions_dependent_below(argument, function, variable, order))
        }
        Term::Call(name, args) if name == function && args.len() == 1 => {
            order > 0 && matches!(&args[0], Term::Var(actual) if actual.as_str() == variable)
        }
        Term::Call(_, args) | Term::Op(_, args) => args
            .iter()
            .any(|argument| mentions_dependent_below(argument, function, variable, order)),
        _ => false,
    }
}

/// Split a term into `(derivative order, coefficient)` when it is linear in the
/// unknown, or into `(0, term)` when it does not mention the unknown at all.
fn linear_term(term: &Term, function: &str, variable: &str) -> Option<(usize, Term)> {
    if let Some(order) = derivative_order_of_call(term, function, variable) {
        return Some((order, int(1)));
    }
    match term {
        Term::Op(OpKind::Mul, factors) => {
            let mut order = None;
            let mut coefficient = Vec::new();
            for factor in factors {
                if contains_dependent(factor, function) {
                    if order.is_some() {
                        return None;
                    }
                    order = Some(derivative_order_of_call(factor, function, variable)?);
                } else {
                    coefficient.push(factor.clone());
                }
            }
            Some((order?, mul(coefficient)))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if contains_dependent(&args[1], function) {
                return None;
            }
            let (order, coefficient) = linear_term(&args[0], function, variable)?;
            Some((order, div(coefficient, args[1].clone())))
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let (order, coefficient) = linear_term(&args[0], function, variable)?;
            Some((order, negate(coefficient)))
        }
        _ if !contains_dependent(term, function) => Some((0, term.clone())),
        _ => None,
    }
}

/// Coefficients `c_0, ..., c_n` and the forcing `g` of
/// `c_n y^(n) + ... + c_0 y + g = 0`, with every `c_k` and `g` free of the
/// unknown.  Returns `None` as soon as a nonlinear occurrence of the unknown is
/// found.
fn linear_ode_coefficients(
    expression: &Term,
    function: &str,
    variable: &str,
) -> Option<(Vec<Term>, Term)> {
    let mut pieces = Vec::new();
    signed_terms(expression, 1, &mut pieces);

    let mut coefficients: Vec<Term> = Vec::new();
    let mut forcing = Vec::new();
    for (sign, piece) in pieces {
        if !contains_dependent(&piece, function) {
            forcing.push(sign_term(sign, piece));
            continue;
        }
        let (order, coefficient) = linear_term(&piece, function, variable)?;
        let coefficient = sign_term(sign, coefficient);
        if coefficients.len() <= order {
            coefficients.resize(order + 1, int(0));
        }
        coefficients[order] = add(vec![coefficients[order].clone(), coefficient]);
    }

    while coefficients.len() > 1 && is_zero(coefficients.last()?) {
        coefficients.pop();
    }
    if coefficients.is_empty() || is_zero(coefficients.last()?) {
        return None;
    }
    Some((coefficients, add(forcing)))
}

/// Degree of `term` as a polynomial in the unknown; `None` for nonlinear
/// constructs such as `sin(y)` or negative powers.
fn term_degree(term: &Term, function: &str, variable: &str) -> Option<usize> {
    if !contains_dependent(term, function) {
        return Some(0);
    }
    if let Some(order) = derivative_order_of_call(term, function, variable) {
        return if order == 0 { Some(1) } else { None };
    }
    match term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = args.first()?;
            let exponent = args.get(1)?;
            if derivative_order_of_call(base, function, variable)? != 0 {
                return None;
            }
            if let Term::Num(Value::Exact(rational)) = exponent {
                if rational.den == 1 && rational.num >= 0 {
                    return Some(rational.num as usize);
                }
            }
            None
        }
        Term::Op(OpKind::Mul, factors) => {
            let mut total = 0;
            for factor in factors {
                total += term_degree(factor, function, variable)?;
            }
            Some(total)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if contains_dependent(args.get(1)?, function) {
                return None;
            }
            term_degree(args.first()?, function, variable)
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            term_degree(args.first()?, function, variable)
        }
        _ => None,
    }
}

/// Highest polynomial degree in the unknown after expanding `term`.
fn degree_in_function(term: &Term, function: &str, variable: &str) -> Option<usize> {
    let expanded = clear_markers(&crate::symbolic::expand::expand(term));
    let mut pieces = Vec::new();
    signed_terms(&expanded, 1, &mut pieces);
    let mut degree = 0;
    for (_, piece) in pieces {
        degree = degree.max(term_degree(&piece, function, variable)?);
    }
    Some(degree)
}

/// Split `term` into multiplicative factors, turning `a/b` into `a * (1/b)`.
fn flatten_multiplicative(term: &Term, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Mul, factors) => {
            for factor in factors {
                flatten_multiplicative(factor, out);
            }
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            flatten_multiplicative(&args[0], out);
            let mut denominator = Vec::new();
            flatten_multiplicative(&args[1], &mut denominator);
            for factor in denominator {
                out.push(div(int(1), factor));
            }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            out.push(int(-1));
            flatten_multiplicative(&args[0], out);
        }
        _ => out.push(term.clone()),
    }
}

/// If `term = f(x) * g(y)`, return `g(y)`.  A factor that mixes the independent
/// variable with the unknown stops the search.
fn separable_function_factor(term: &Term, function: &str, variable: &str) -> Option<Term> {
    let factored = crate::symbolic::factor::factor(term);
    let mut factors = Vec::new();
    flatten_multiplicative(&factored, &mut factors);

    let mut dependent = Vec::new();
    for factor in factors {
        if contains_dependent(&factor, function) {
            if mentions_independent(&factor, function, variable) {
                return None;
            }
            dependent.push(factor);
        }
    }
    if dependent.is_empty() {
        None
    } else {
        Some(mul(dependent))
    }
}

/// Replace `y(x)` by a plain symbol so ordinary partial differentiation can be
/// used for exactness tests.  A derivative of the unknown aborts the rewrite.
fn dependent_as_variable(term: &Term, function: &str, variable: &str) -> Option<Term> {
    match term {
        Term::Call(name, args) if name == function && args.len() == 1 => {
            if matches!(&args[0], Term::Var(actual) if actual.as_str() == variable) {
                Some(symbol("_ode_y"))
            } else {
                Some(Term::Call(
                    name.clone(),
                    args.iter()
                        .map(|argument| dependent_as_variable(argument, function, variable))
                        .collect::<Option<Vec<_>>>()?,
                ))
            }
        }
        Term::Call(name, args) if name == "diff" => {
            if matches!(&args[0], Term::Call(dep, _) if dep == function) {
                None
            } else {
                Some(Term::Call(
                    name.clone(),
                    args.iter()
                        .map(|argument| dependent_as_variable(argument, function, variable))
                        .collect::<Option<Vec<_>>>()?,
                ))
            }
        }
        Term::Call(name, args) => Some(Term::Call(
            name.clone(),
            args.iter()
                .map(|argument| dependent_as_variable(argument, function, variable))
                .collect::<Option<Vec<_>>>()?,
        )),
        Term::Op(op, args) => Some(Term::Op(
            *op,
            args.iter()
                .map(|argument| dependent_as_variable(argument, function, variable))
                .collect::<Option<Vec<_>>>()?,
        )),
        _ => Some(term.clone()),
    }
}

/// Exactness of `m(x, y) + n(x, y) y' = 0`.
fn is_exact_ode(m: &Term, n: &Term, function: &str, variable: &str) -> Option<bool> {
    let m = dependent_as_variable(m, function, variable)?;
    let n = dependent_as_variable(n, function, variable)?;
    let m_y = derivative(&m, "_ode_y")?;
    let n_x = derivative(&n, variable)?;
    Some(is_zero(&tidy(&sub(m_y, n_x))))
}

// ---------------------------------------------------------------------------
// odeadvisor
// ---------------------------------------------------------------------------

/// `odeadvisor(ODE, y(x))` — classify an ODE into the supported textbook
/// families and return a list of type labels.
fn odeadvisor(children: &[Term]) -> Option<Term> {
    let (ode, dependency) = match children {
        [ode] => (ode, None),
        [ode, dependency] => (ode, Some(dependency)),
        _ => return None,
    };
    let (function, variable) = ode_function_variable(ode, dependency)?;
    let (lhs, rhs) = equation_sides(ode);
    let expression = sub(lhs, rhs);
    let order = ode_order(&expression, &function, &variable)?;
    if order == 0 {
        return None;
    }

    let mut labels = Vec::new();
    labels.push(symbol(match order {
        1 => "_1st_order",
        2 => "_2nd_order",
        3 => "_3rd_order",
        _ => "_high_order",
    }));

    let linear = linear_ode_coefficients(&expression, &function, &variable);

    if order == 1 {
        if let Some((coefficients, forcing)) = &linear {
            if coefficients.len() >= 2 && !is_zero(&coefficients[1]) {
                let unknown = dep_call(&function, &[variable.clone()]);
                let numerator = add(vec![
                    mul(vec![coefficients[0].clone(), unknown]),
                    forcing.clone(),
                ]);
                let rhs = clear_markers(&tidy(&div(
                    negate(numerator),
                    coefficients[1].clone(),
                )));

                let m = add(vec![
                    mul(vec![coefficients[0].clone(), dep_call(&function, &[variable.clone()])]),
                    forcing.clone(),
                ]);
                if contains_dependent(&rhs, &function)
                    && is_exact_ode(&m, &coefficients[1], &function, &variable).unwrap_or(false)
                {
                    labels.push(symbol("_exact"));
                }

                if !contains_dependent(&rhs, &function) {
                    labels.push(symbol("_quadrature"));
                } else {
                    if separable_function_factor(&rhs, &function, &variable).is_some() {
                        labels.push(symbol("_separable"));
                    }
                    if let Some(degree) = degree_in_function(&rhs, &function, &variable) {
                        match degree {
                            1 => labels.push(symbol("_linear")),
                            2 => labels.push(symbol("_Riccati")),
                            3 => labels.push(symbol("_Abel")),
                            _ => {}
                        }
                    }
                }
            }
        }
        return Some(list(labels));
    }

    if let Some((coefficients, forcing)) = &linear {
        labels.push(symbol("_linear"));
        if coefficients
            .iter()
            .all(|coefficient| !mentions(coefficient, &variable))
            && !mentions(forcing, &variable)
        {
            labels.push(symbol("_const_coeff"));
        }
        if order == 2 && !mentions_dependent_below(&expression, &function, &variable, 2) {
            labels.push(symbol("_missing"));
            labels.push(symbol("_y"));
        }
        if !mentions_independent(&expression, &function, &variable) {
            labels.push(symbol("_missing"));
            labels.push(symbol("_x"));
        }
        let pivots = coefficients.len();
        if coefficients[..pivots - 1]
            .iter()
            .all(is_zero)
        {
            let candidate = tidy(&div(negate(forcing.clone()), coefficients[pivots - 1].clone()));
            if !contains_dependent(&candidate, &function) {
                labels.push(symbol("_quadrature"));
            }
        }
    }

    Some(list(labels))
}

// ---------------------------------------------------------------------------
// symgen
// ---------------------------------------------------------------------------

/// Split `p(x)*y + q(x)` into `(p, q)`, or return `None` when the unknown
/// occurs nonlinearly.
fn split_affine_in_function(
    term: &Term,
    function: &str,
    variable: &str,
) -> Option<(Term, Term)> {
    let mut pieces = Vec::new();
    signed_terms(term, 1, &mut pieces);
    let mut dependent = Vec::new();
    let mut independent = Vec::new();
    for (sign, piece) in pieces {
        if contains_dependent(&piece, function) {
            let (order, coefficient) = linear_term(&piece, function, variable)?;
            if order != 0 {
                return None;
            }
            dependent.push(sign_term(sign, coefficient));
        } else {
            independent.push(sign_term(sign, piece));
        }
    }
    Some((add(dependent), add(independent)))
}

/// `symgen(ODE, y(x))` — return a list of infinitesimal pairs `[xi, eta]`
/// admitted by an ODE in a supported family.
fn symgen(children: &[Term]) -> Option<Term> {
    let (ode, dependency) = match children {
        [ode] => (ode, None),
        [ode, dependency] => (ode, Some(dependency)),
        _ => return None,
    };
    let (function, variable) = ode_function_variable(ode, dependency)?;
    let (lhs, rhs) = equation_sides(ode);
    let expression = sub(lhs, rhs);
    let order = ode_order(&expression, &function, &variable)?;
    if order == 0 {
        return None;
    }

    let mut generators = Vec::new();
    if order == 1 {
        // An autonomous equation is invariant under translations in x.
        if !mentions_independent(&expression, &function, &variable) {
            generators.push(list(vec![int(1), int(0)]));
        }
        if let Some((coefficients, forcing)) =
            linear_ode_coefficients(&expression, &function, &variable)
        {
            if coefficients.len() >= 2 && !is_zero(&coefficients[1]) {
                let unknown = dep_call(&function, &[variable.clone()]);
                let numerator = add(vec![
                    mul(vec![coefficients[0].clone(), unknown.clone()]),
                    forcing.clone(),
                ]);
                let slope =
                    clear_markers(&tidy(&div(negate(numerator), coefficients[1].clone())));
                if !contains_dependent(&slope, &function) {
                    // y' = f(x): translation in y.
                    generators.push(list(vec![int(0), int(1)]));
                } else if let Some((_, constant)) =
                    split_affine_in_function(&slope, &function, &variable)
                {
                    // Homogeneous linear: scaling in y.
                    if is_zero(&constant) {
                        generators.push(list(vec![int(0), unknown]));
                    }
                }
            }
        }
    } else if let Some((coefficients, forcing)) =
        linear_ode_coefficients(&expression, &function, &variable)
    {
        let leading = coefficients.last()?;
        if !is_zero(leading) && is_zero(&forcing) {
            // Scaling in y for any linear homogeneous equation.
            generators.push(list(vec![
                int(0),
                dep_call(&function, &[variable.clone()]),
            ]));
            // Missing y: translation in y.
            if coefficients.first().is_none_or(is_zero) {
                generators.push(list(vec![int(0), int(1)]));
            }
            // Constant coefficients: translation in x.
            if coefficients
                .iter()
                .all(|coefficient| !mentions(coefficient, &variable))
            {
                generators.push(list(vec![int(1), int(0)]));
            }
        }
    }

    Some(list(generators))
}

// ---------------------------------------------------------------------------
// intfactor
// ---------------------------------------------------------------------------

/// Whether a first derivative of the unknown appears anywhere in `term`.
fn contains_first_derivative(term: &Term, function: &str, variable: &str) -> bool {
    match term {
        Term::Call(name, args) if name == "diff" => {
            if let Some(order) = derivative_order_of_call(term, function, variable) {
                return order >= 1;
            }
            args.iter()
                .any(|argument| contains_first_derivative(argument, function, variable))
        }
        Term::Call(_, args) | Term::Op(_, args) => args
            .iter()
            .any(|argument| contains_first_derivative(argument, function, variable)),
        _ => false,
    }
}

/// Write a first-order expression as `D(x) y' + R(x, y)`, returning `(D, R)`.
fn isolate_derivative_part(
    expression: &Term,
    function: &str,
    variable: &str,
) -> Option<(Term, Term)> {
    let mut pieces = Vec::new();
    signed_terms(expression, 1, &mut pieces);

    let mut coefficient = None;
    let mut remainder = Vec::new();
    for (sign, piece) in pieces {
        let derivative_term = match linear_term(&piece, function, variable) {
            Some((1, value)) => Some(value),
            _ => None,
        };
        if let Some(value) = derivative_term {
            if coefficient.is_some() {
                return None;
            }
            coefficient = Some(sign_term(sign, value));
        } else {
            if contains_first_derivative(&piece, function, variable) {
                return None;
            }
            remainder.push(sign_term(sign, piece));
        }
    }
    Some((coefficient?, add(remainder)))
}

/// `intfactor(ODE, y(x))` — an integrating factor for a supported first-order
/// ODE: `exp(int(P, x))` for linear equations and `1/(g(y) D(x))` for
/// separable ones.
fn intfactor(children: &[Term]) -> Option<Term> {
    let (ode, dependency) = match children {
        [ode] => (ode, None),
        [ode, dependency] => (ode, Some(dependency)),
        _ => return None,
    };
    let (function, variable) = ode_function_variable(ode, dependency)?;
    let (lhs, rhs) = equation_sides(ode);
    let expression = sub(lhs, rhs);
    if ode_order(&expression, &function, &variable)? != 1 {
        return None;
    }

    if let Some((coefficients, forcing)) =
        linear_ode_coefficients(&expression, &function, &variable)
    {
        if coefficients.len() >= 2 && !is_zero(&coefficients[1]) {
            let unknown = dep_call(&function, &[variable.clone()]);
            let linear = add(vec![
                mul(vec![coefficients[0].clone(), unknown]),
                forcing,
            ]);
            if let Some((coefficient, _)) =
                split_affine_in_function(&linear, &function, &variable)
            {
                let p = div(coefficient, coefficients[1].clone());
                let integral = integrate_wrt(&p, &variable)?;
                return Some(tidy(&Term::Call("exp".to_owned(), vec![integral])));
            }
        }
    }

    let (derivative_coefficient, remainder) =
        isolate_derivative_part(&expression, &function, &variable)?;
    let rhs = div(negate(remainder), derivative_coefficient.clone());
    let factor = separable_function_factor(&rhs, &function, &variable)?;
    Some(tidy(&div(
        int(1),
        mul(vec![factor, derivative_coefficient]),
    )))
}

// ---------------------------------------------------------------------------
// reduceOrder
// ---------------------------------------------------------------------------

/// `reduceOrder(ODE, y(x)=known)` — reduce a second-order linear ODE by one
/// order using a known solution.  With `y = known * v` and `v' = _v`, the
/// returned equation is the first-order ODE satisfied by `_v(x)`.
fn reduce_order(children: &[Term]) -> Option<Term> {
    let [ode, solution] = children else {
        return None;
    };
    let (function, variable) = ode_function_variable(ode, None)?;
    let (lhs, rhs) = equation_sides(ode);
    let expression = sub(lhs, rhs);
    if ode_order(&expression, &function, &variable)? != 2 {
        return None;
    }
    let (coefficients, _forcing) = linear_ode_coefficients(&expression, &function, &variable)?;
    if coefficients.len() != 3 || is_zero(&coefficients[2]) {
        return None;
    }
    let leading = coefficients[2].clone();
    let damping = div(coefficients[1].clone(), leading);

    let (solution_lhs, solution_rhs) = equation_sides(solution);
    let (solution_function, solution_variables) = dependent_function(&solution_lhs)?;
    if solution_function != function
        || solution_variables.len() != 1
        || solution_variables[0] != variable
    {
        return None;
    }
    let known = solution_rhs;
    let known_derivative = derivative(&known, &variable)?;

    let coefficient = add(vec![
        div(mul(vec![int(2), known_derivative]), known),
        damping,
    ]);
    let reduced_unknown = Term::Call("_v".to_owned(), vec![symbol(variable.clone())]);
    let reduced_derivative = Term::Call(
        "diff".to_owned(),
        vec![reduced_unknown.clone(), symbol(variable.clone())],
    );
    let reduced_left = tidy(&add(vec![
        reduced_derivative,
        mul(vec![coefficient, reduced_unknown]),
    ]));
    Some(equation(reduced_left, int(0)))
}

// ---------------------------------------------------------------------------
// ODEInvariants
// ---------------------------------------------------------------------------

/// `ODEInvariants(ODE, y(x))` — the relative invariant (Wilczynski/Laguerre
/// form) of a third-order linear ODE.
///
/// For `y''' = c2 y'' + c1 y' + c0 y` the invariant is
/// `2 c0 + (2/3) c1 c2 + (4/27) c2^3 + c2''/3 - c1' - (2/3) c2' c2`.
fn ode_invariants(children: &[Term]) -> Option<Term> {
    let (ode, dependency) = match children {
        [ode] => (ode, None),
        [ode, dependency] => (ode, Some(dependency)),
        _ => return None,
    };
    let (function, variable) = ode_function_variable(ode, dependency)?;
    let (lhs, rhs) = equation_sides(ode);
    let expression = sub(lhs, rhs);
    if ode_order(&expression, &function, &variable)? != 3 {
        return None;
    }
    let (coefficients, _forcing) = linear_ode_coefficients(&expression, &function, &variable)?;
    if coefficients.len() != 4 || is_zero(&coefficients[3]) {
        return None;
    }
    let leading = coefficients[3].clone();
    let c2 = negate(div(coefficients[2].clone(), leading.clone()));
    let c1 = negate(div(coefficients[1].clone(), leading.clone()));
    let c0 = negate(div(coefficients[0].clone(), leading));

    let c1_prime = derivative(&c1, &variable)?;
    let c2_prime = derivative(&c2, &variable)?;
    let c2_second = derivative(&c2_prime, &variable)?;
    let c2_cubed = Term::Op(OpKind::Pow, vec![c2.clone(), int(3)]);

    let invariant = add(vec![
        mul(vec![int(2), c0]),
        div(mul(vec![int(2), c1, c2.clone()]), int(3)),
        div(mul(vec![int(4), c2_cubed]), int(27)),
        div(c2_second, int(3)),
        negate(c1_prime),
        negate(div(mul(vec![int(2), c2_prime, c2]), int(3))),
    ]);
    Some(list(vec![tidy(&invariant)]))
}


// ---------------------------------------------------------------------------
// ConservedCurrents / ConservedCurrentTest
// ---------------------------------------------------------------------------

/// Coefficients of a constant-coefficient first-order transport equation
/// `sum a_i f_{x_i} = 0`.
fn constant_transport_coefficients(
    expression: &Term,
    function: &str,
    variables: &[String],
) -> Option<Vec<Term>> {
    let mut pieces = Vec::new();
    signed_terms(expression, 1, &mut pieces);

    let mut coefficients = vec![int(0); variables.len()];
    for (sign, piece) in pieces {
        let Some((index, coefficient)) =
            first_derivative_coefficient(&piece, function, variables)
        else {
            if contains_dependent(&piece, function) || !is_zero(&piece) {
                return None;
            }
            continue;
        };
        if contains_dependent(&coefficient, function)
            || !is_constant_outside(&coefficient, variables)
        {
            return None;
        }
        coefficients[index] = add(vec![
            coefficients[index].clone(),
            sign_term(sign, coefficient),
        ]);
    }
    if coefficients.iter().all(is_zero) {
        return None;
    }
    Some(coefficients)
}

/// `ConservedCurrents(PDE, f(x, y, ...))` — conserved currents for a constant
/// coefficient transport equation, where the current is `[a1 f, ..., an f]`.
fn conserved_currents(children: &[Term]) -> Option<Term> {
    let [pde, dependency] = children else {
        return None;
    };
    let (function, variables) = dependent_function(dependency)?;
    if variables.len() < 2 {
        return None;
    }
    let equations = flatten_equations(pde);
    if equations.len() != 1 {
        return None;
    }
    let (lhs, rhs) = equation_sides(equations[0]);
    let expression = sub(lhs, rhs);
    let coefficients = constant_transport_coefficients(&expression, &function, &variables)?;
    let unknown = dep_call(&function, &variables);
    let current = coefficients
        .into_iter()
        .map(|coefficient| mul(vec![coefficient, unknown.clone()]))
        .collect();
    Some(list(vec![list(current)]))
}

/// `ConservedCurrentTest(J, PDE, f(...))` — return `0` when `J` is a conserved
/// current for the PDE, otherwise the divergence residual.
fn conserved_current_test(children: &[Term]) -> Option<Term> {
    let [current, pde, dependency] = children else {
        return None;
    };
    let (_function, variables) = dependent_function(dependency)?;
    let components = match current {
        Term::Call(kind, items) if kind == "list" || kind == "set" => items.clone(),
        other if variables.len() == 1 => vec![other.clone()],
        _ => return None,
    };
    if components.len() != variables.len() {
        return None;
    }

    let mut divergence = int(0);
    for (component, variable) in components.iter().zip(&variables) {
        divergence = add(vec![
            divergence,
            Term::Call(
                "diff".to_owned(),
                vec![component.clone(), symbol(variable.clone())],
            ),
        ]);
    }
    let divergence = tidy(&divergence);
    if is_zero(&divergence) {
        return Some(int(0));
    }
    for equation in flatten_equations(pde) {
        let (lhs, rhs) = equation_sides(equation);
        let residual = sub(lhs, rhs);
        if is_zero(&tidy(&sub(divergence.clone(), residual.clone())))
            || is_zero(&tidy(&sub(divergence.clone(), negate(residual))))
        {
            return Some(int(0));
        }
    }
    Some(divergence)
}

// ---------------------------------------------------------------------------
// Plotting commands
// ---------------------------------------------------------------------------

/// Whether `term` contains a derivative call anywhere.
fn contains_diff_call(term: &Term) -> bool {
    match term {
        Term::Call(name, args) => name == "diff" || args.iter().any(contains_diff_call),
        Term::Op(_, args) => args.iter().any(contains_diff_call),
        _ => false,
    }
}

/// Whether `term` contains a range `a..b` anywhere.
fn contains_range(term: &Term) -> bool {
    match term {
        Term::Call(name, args) if name == ".." && args.len() == 2 => true,
        Term::Call(_, args) | Term::Op(_, args) => args.iter().any(contains_range),
        _ => false,
    }
}

/// Build an inert `PLOT(...)` descriptor.  The calculator is text-only, so the
/// command validates the plotting call and keeps its arguments inside a plot
/// structure instead of trying to render anything.
fn plot_structure(name: &str, children: &[Term], minimum: usize) -> Option<Term> {
    if children.len() < minimum {
        return None;
    }
    if !contains_diff_call(&children[0]) {
        return None;
    }
    if !children.iter().any(contains_range) {
        return None;
    }
    Some(Term::Call(
        "PLOT".to_owned(),
        vec![Term::Call(format!("{name}_data"), children.to_vec())],
    ))
}

/// Build an inert three-dimensional plot descriptor.
fn plot3d_structure(name: &str, children: &[Term], minimum: usize) -> Option<Term> {
    if children.len() < minimum {
        return None;
    }
    if !contains_diff_call(&children[0]) {
        return None;
    }
    if !children.iter().any(contains_range) {
        return None;
    }
    Some(Term::Call(
        "PLOT3D".to_owned(),
        vec![Term::Call(format!("{name}_data"), children.to_vec())],
    ))
}

fn deplot(children: &[Term]) -> Option<Term> {
    plot_structure("DEplot", children, 3)
}

fn deplot3d(children: &[Term]) -> Option<Term> {
    plot3d_structure("DEplot3d", children, 3)
}

fn dfieldplot(children: &[Term]) -> Option<Term> {
    plot_structure("dfieldplot", children, 3)
}

fn phaseportrait(children: &[Term]) -> Option<Term> {
    plot_structure("phaseportrait", children, 3)
}

fn pdeplot(children: &[Term]) -> Option<Term> {
    plot3d_structure("PDEplot", children, 3)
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

// ---------------------------------------------------------------------------
// initialcondition
// ---------------------------------------------------------------------------

/// `initialcondition[f](eqns...)` — collect the given equations and append one
/// initial-condition equation.  With no derivative of `f` in the input the new
/// equation is `f(0) = a0`; when derivatives appear the added equation is the
/// inert first-derivative condition `fdiff(f(x), x = 0) = 0`, matching the
/// documented behaviour of the Maple command.
fn initialcondition(children: &[Term]) -> Option<Term> {
    let (name, equations) = match children.split_first()? {
        (Term::Var(name), rest) if !rest.is_empty() => (Some(name.clone()), rest),
        _ => (None, children),
    };

    let mut given = Vec::new();
    for argument in equations {
        match argument {
            Term::Call(kind, items) if kind == "set" || kind == "list" => {
                given.extend(items.iter().cloned());
            }
            other => given.push(other.clone()),
        }
    }
    if given.is_empty() {
        return None;
    }

    let (function, variables) = match name {
        Some(name) => {
            let variables = given
                .iter()
                .find_map(|equation| dependent_variables(equation, &name))
                .unwrap_or_else(|| vec!["x".to_owned()]);
            (name, variables)
        }
        None => {
            // No indexed function name: use the only differentiated function
            // in the input, if there is one; otherwise Maple's generated
            // `f0`.
            match first_dependency(&set(given.clone()))
                .and_then(|dependency| dependent_function(&dependency))
            {
                Some((name, variables)) => (name, variables),
                None => ("f0".to_owned(), vec!["x".to_owned()]),
            }
        }
    };

    let has_derivative = given
        .iter()
        .any(|equation| contains_function_derivative(equation, &function));
    let condition = if has_derivative {
        let dependent = dep_call(&function, &variables);
        let evaluation = equation(symbol(variables[0].clone()), int(0));
        equation(
            Term::Call("fdiff".to_owned(), vec![dependent, evaluation]),
            int(0),
        )
    } else {
        equation(
            Term::Call(function.clone(), vec![int(0)]),
            symbol("a0"),
        )
    };

    let mut result = given;
    result.push(condition);
    Some(set(result))
}

/// The first call of `function` in `term`, returning its independent variables.
fn dependent_variables(term: &Term, function: &str) -> Option<Vec<String>> {
    match term {
        Term::Call(name, args) if name == function && !args.is_empty() => {
            let mut variables = Vec::with_capacity(args.len());
            for argument in args {
                let Term::Var(variable) = argument else {
                    return None;
                };
                variables.push(variable.clone());
            }
            Some(variables)
        }
        Term::Call(_, args) | Term::Op(_, args) => args
            .iter()
            .find_map(|argument| dependent_variables(argument, function)),
        _ => None,
    }
}

fn contains_function_derivative(term: &Term, function: &str) -> bool {
    match term {
        Term::Call(name, args) if name == "diff" => {
            args.first()
                .is_some_and(|argument| contains_dependent(argument, function))
                || args
                    .iter()
                    .any(|argument| contains_function_derivative(argument, function))
        }
        Term::Call(_, args) | Term::Op(_, args) => args
            .iter()
            .any(|argument| contains_function_derivative(argument, function)),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// pdetest
// ---------------------------------------------------------------------------

struct Solution {
    function: String,
    variables: Vec<String>,
    value: Term,
}

/// `pdetest(sol, PDE)` — substitute `sol` into each equation of `PDE` and
/// return `0` when every residual vanishes.  A single equation returns a single
/// residual; a system returns a list of residuals.
fn pdetest(children: &[Term]) -> Option<Term> {
    let [solution, pde] = children else {
        return None;
    };
    let solutions = solution_map(solution)?;
    if solutions.is_empty() {
        return None;
    }
    let equations = flatten_equations(pde);
    if equations.is_empty() {
        return None;
    }
    let mut residuals = Vec::with_capacity(equations.len());
    for equation_term in equations {
        let (lhs, rhs) = equation_sides(equation_term);
        let expression = sub(lhs, rhs);
        let substituted = substitute_solutions(&expression, &solutions)?;
        residuals.push(tidy(&substituted));
    }
    if residuals.len() == 1 {
        residuals.into_iter().next()
    } else {
        Some(list(residuals))
    }
}

// ---------------------------------------------------------------------------
// odetest
// ---------------------------------------------------------------------------

/// `odetest(sol, ODE)` / `odetest(sol, ODE, y(x))` — verify an ODE solution.
///
/// This is the ODE analogue of `pdetest`: substitute `sol` into the ODE and
/// return `0` when the residual simplifies to zero. Extra arguments (such as
/// the dependent variable) are accepted but not required; unknown forms stay
/// unevaluated.
fn odetest(children: &[Term]) -> Option<Term> {
    let (solution, ode) = match children {
        [solution, ode] => (solution, ode),
        [solution, ode, _rest @ ..] => (solution, ode),
        _ => return None,
    };
    // Reuse pdetest logic: it works on ODEs as a special case (1 indep var).
    let result = pdetest(&[solution.clone(), ode.clone()])?;
    if is_zero(&result) {
        Some(int(0))
    } else {
        Some(result)
    }
}

fn flatten_equations(term: &Term) -> Vec<&Term> {
    match term {
        Term::Call(kind, items) if kind == "set" || kind == "list" => {
            items.iter().collect()
        }
        other => vec![other],
    }
}

fn solution_map(term: &Term) -> Option<Vec<Solution>> {
    let mut solutions = Vec::new();
    for item in flatten_equations(term) {
        let (lhs, rhs) = equation_sides(item);
        let (function, variables) = dependent_function(&lhs)?;
        solutions.push(Solution {
            function,
            variables,
            value: rhs,
        });
    }
    Some(solutions)
}

fn substitute_solutions(term: &Term, solutions: &[Solution]) -> Option<Term> {
    match term {
        Term::Call(name, args) if name == "diff" && !args.is_empty() => {
            let Term::Call(function, variables) = &args[0] else {
                return substitute_children(term, solutions);
            };
            let names = variables
                .iter()
                .map(|variable| match variable {
                    Term::Var(name) => Some(name.clone()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>();
            let Some(names) = names else {
                return substitute_children(term, solutions);
            };
            let solution = solutions.iter().find(|solution| {
                solution.function == *function && solution.variables == names
            });
            let Some(solution) = solution else {
                return substitute_children(term, solutions);
            };
            let mut value = solution.value.clone();
            for variable in &args[1..] {
                let Term::Var(variable) = variable else {
                    return None;
                };
                value = crate::symbolic::diff::derivative(&value, variable)?;
            }
            Some(value)
        }
        Term::Call(name, args) => {
            if let Some(solution) = solutions.iter().find(|solution| {
                solution.function == *name
                    && args.len() == solution.variables.len()
                    && args.iter().zip(&solution.variables).all(|(argument, variable)| {
                        matches!(argument, Term::Var(name) if name == variable)
                    })
            }) {
                return Some(solution.value.clone());
            }
            substitute_children(term, solutions)
        }
        _ => substitute_children(term, solutions),
    }
}

fn substitute_children(term: &Term, solutions: &[Solution]) -> Option<Term> {
    match term {
        Term::Op(op, args) => Some(Term::Op(
            *op,
            args.iter()
                .map(|argument| substitute_solutions(argument, solutions))
                .collect::<Option<Vec<_>>>()?,
        )),
        Term::Call(name, args) => Some(Term::Call(
            name.clone(),
            args.iter()
                .map(|argument| substitute_solutions(argument, solutions))
                .collect::<Option<Vec<_>>>()?,
        )),
        _ => Some(term.clone()),
    }
}

// ---------------------------------------------------------------------------
// dchange
// ---------------------------------------------------------------------------

/// `dchange(tr, expr)` — simultaneous change of variables in an algebraic
/// expression.  `tr` is a set or list of equations `old = new`.
///
/// Only derivative-free expressions are transformed: a correct chain rule for
/// partial derivatives needs the full transformation machinery, so a
/// derivative anywhere in `expr` leaves the command unevaluated rather than
/// returning an untransformed derivative.
fn dchange(children: &[Term]) -> Option<Term> {
    let [transformations, expression] = children else {
        return None;
    };
    if contains_diff(expression) {
        return None;
    }
    let mut replacements: Vec<(String, Term)> = Vec::new();
    for transformation in flatten_equations(transformations) {
        let (lhs, rhs) = equation_sides(transformation);
        let Term::Var(name) = lhs else {
            return None;
        };
        replacements.push((name, rhs));
    }
    if replacements.is_empty() {
        return None;
    }
    let substituted = substitute_variables(expression, &replacements);
    Some(tidy(&substituted))
}

fn contains_diff(term: &Term) -> bool {
    match term {
        Term::Call(name, args) => {
            name == "diff" || args.iter().any(contains_diff)
        }
        Term::Op(_, args) => args.iter().any(contains_diff),
        _ => false,
    }
}

/// Replace variables in one simultaneous pass, so a replacement expression
/// that mentions another old variable is not rewritten again.
fn substitute_variables(term: &Term, replacements: &[(String, Term)]) -> Term {
    match term {
        Term::Var(name) => replacements
            .iter()
            .find(|(old, _)| old == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| term.clone()),
        Term::Const(name) => replacements
            .iter()
            .find(|(old, _)| old == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| term.clone()),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter()
                .map(|argument| substitute_variables(argument, replacements))
                .collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter()
                .map(|argument| substitute_variables(argument, replacements))
                .collect(),
        ),
        _ => term.clone(),
    }
}

// ---------------------------------------------------------------------------
// separability
// ---------------------------------------------------------------------------

/// `separability(PDE, F(x,y,...))` / `separability(PDE, F(x,y,...), '*')` —
/// check whether the PDE is additive or multiplicative separable.
///
/// The separability condition is that the mixed derivative of the "separable
/// piece" with respect to every pair of independent variables is identically
/// zero.  For sum separability, the piece is the PDE written in terms of
/// `S = f1(x1)+f2(x2)+...`; for product separability it is the logarithmic
/// derivative `diff(PDE, xi)/(...)` pattern, which reduces to the same mixed-
/// derivative test on `S = log F`.  We implement the direct test: rewrite
/// derivatives of `F` as derivatives of the corresponding single-variable
/// component and require every cross term to vanish.
///
/// Returning `0` means the condition is satisfied.  Anything else stays
/// unevaluated when the PDE is outside the supported polynomial-in-derivatives
/// family, rather than producing an unreliable answer.
fn separability(children: &[Term]) -> Option<Term> {
    let (pde, dependency, mode) = match children {
        [pde, dependency] => (pde, dependency, SeparabilityMode::Sum),
        [pde, dependency, Term::Var(mode)] if mode == "*" || mode == "product" => {
            (pde, dependency, SeparabilityMode::Product)
        }
        _ => return None,
    };
    let (function, variables) = dependent_function(dependency)?;
    if variables.len() < 2 {
        return None;
    }
    let (lhs, rhs) = equation_sides(pde);
    let expression = sub(lhs, rhs);
    let separated = match mode {
        SeparabilityMode::Sum => separable_form(&expression, &function, &variables, mode)?,
        SeparabilityMode::Product => product_form(&expression, &function, &variables)?,
    };
    // Distribute products so every additive piece is visible.  Deliberately do
    // not fold the pieces into one fraction: a quotient such as `f''/f` depends
    // on just one variable, but a common denominator would mix them all and
    // hide that structure.
    let separated =
        crate::symbolic::expand::strip_markers(crate::symbolic::expand::expand(&separated));

    // Flatten additive terms.  A term that mentions more than one independent
    // variable is an obstruction to separation.
    let mut pieces = Vec::new();
    signed_terms(&separated, 1, &mut pieces);

    let mut residuals = Vec::new();
    for (sign, piece) in pieces {
        let mentioned = variables
            .iter()
            .filter(|variable| mentions(&piece, variable))
            .count();
        if mentioned > 1 {
            residuals.push(tidy(&sign_term(sign, piece)));
        }
    }
    if residuals.is_empty() {
        Some(int(0))
    } else if residuals.len() == 1 {
        residuals.into_iter().next()
    } else {
        Some(list(residuals))
    }
}

/// Rewrite the PDE as `PDE / (F1*...*Fn)` for product separability.  Additive
/// pieces that do not mention the dependent function still have to be divided
/// by the product, exactly as the differential equation would be.
fn product_form(expression: &Term, function: &str, variables: &[String]) -> Option<Term> {
    let product = mul((0..variables.len()).map(|index| component(index, variables)).collect());
    let mut pieces = Vec::new();
    signed_terms(expression, 1, &mut pieces);
    let mut result = Vec::new();
    for (sign, piece) in pieces {
        let transformed = if contains_dependent(&piece, function) {
            separable_form(&piece, function, variables, SeparabilityMode::Product)?
        } else {
            div(piece, product.clone())
        };
        result.push(sign_term(sign, transformed));
    }
    Some(add(result))
}

fn component(index: usize, variables: &[String]) -> Term {
    Term::Call(
        format!("_F{}", index + 1),
        vec![symbol(variables[index].clone())],
    )
}

fn component_derivative(index: usize, order: usize, variables: &[String]) -> Term {
    let base = component(index, variables);
    if order == 0 {
        return base;
    }
    let mut args = Vec::with_capacity(1 + order);
    args.push(base);
    for _ in 0..order {
        args.push(symbol(variables[index].clone()));
    }
    Term::Call("diff".to_owned(), args)
}

#[derive(Clone, Copy)]
enum SeparabilityMode {
    Sum,
    Product,
}

/// Rewrite `F(vars)` and its derivatives into a separated form where each
/// independent variable contributes only through its own component function.
///
/// In sum mode `F = f1(x1)+...+fn(xn)`, so a pure derivative of `F` becomes a
/// derivative of the corresponding component and a mixed derivative vanishes.
/// In product mode `F = f1(x1)*...*fn(xn)` and the expression has already been
/// divided by the product, so `F` becomes `1` and each derivative contributes a
/// logarithmic derivative `f_i^(k)/f_i`.
fn separable_form(
    term: &Term,
    function: &str,
    variables: &[String],
    mode: SeparabilityMode,
) -> Option<Term> {
    match term {
        Term::Call(name, args) if name == "diff" && args.len() >= 2 => {
            if let Some(counts) = derivative_counts(term, function, variables) {
                return Some(match mode {
                    SeparabilityMode::Sum => {
                        let [(index, order)] = counts.as_slice() else {
                            // Mixed partials of a sum-separable function are zero.
                            return Some(int(0));
                        };
                        component_derivative(*index, *order, variables)
                    }
                    SeparabilityMode::Product => mul(
                        counts
                            .iter()
                            .map(|(index, order)| {
                                div(
                                    component_derivative(*index, *order, variables),
                                    component(*index, variables),
                                )
                            })
                            .collect(),
                    ),
                });
            }
            substitute_separable_children(term, function, variables, mode)
        }
        Term::Call(name, args) if name == function => {
            let names = args
                .iter()
                .map(|argument| match argument {
                    Term::Var(name) => Some(name.clone()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>();
            let Some(names) = names else {
                return substitute_separable_children(term, function, variables, mode);
            };
            if names != variables {
                return substitute_separable_children(term, function, variables, mode);
            }
            Some(match mode {
                SeparabilityMode::Sum => add(
                    (0..variables.len())
                        .map(|index| component(index, variables))
                        .collect(),
                ),
                SeparabilityMode::Product => int(1),
            })
        }
        _ => substitute_separable_children(term, function, variables, mode),
    }
}

/// For `diff(F(vars), v1, ..., vk)` return how many times each independent
/// variable is differentiated, in first-appearance order.
fn derivative_counts(
    term: &Term,
    function: &str,
    variables: &[String],
) -> Option<Vec<(usize, usize)>> {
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
    let mut counts: Vec<(usize, usize)> = Vec::new();
    for argument in &args[1..] {
        let Term::Var(variable) = argument else {
            return None;
        };
        let index = variables.iter().position(|expected| expected == variable)?;
        match counts.iter_mut().find(|(seen, _)| *seen == index) {
            Some((_, order)) => *order += 1,
            None => counts.push((index, 1)),
        }
    }
    if counts.is_empty() { None } else { Some(counts) }
}

fn substitute_separable_children(
    term: &Term,
    function: &str,
    variables: &[String],
    mode: SeparabilityMode,
) -> Option<Term> {
    match term {
        Term::Op(op, args) => Some(Term::Op(
            *op,
            args.iter()
                .map(|argument| separable_form(argument, function, variables, mode))
                .collect::<Option<Vec<_>>>()?,
        )),
        Term::Call(name, args) => Some(Term::Call(
            name.clone(),
            args.iter()
                .map(|argument| separable_form(argument, function, variables, mode))
                .collect::<Option<Vec<_>>>()?,
        )),
        _ => Some(term.clone()),
    }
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
