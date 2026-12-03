//! Maple's VectorCalculus commands.
//!
//! The wired surface works on Maple's `Vector` representation
//! (`Term::Call("Vector", ...)`) and on plain lists, and keeps every component
//! symbolic. Differentiation reuses [`crate::symbolic::diff`], so a field that
//! `diff` cannot differentiate leaves the whole command inert rather than
//! returning a partially differentiated vector.

use crate::dag::symbol::OpKind;
use crate::symbolic::diff;
use crate::symbolic::identity;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Lowers the VectorCalculus names implemented by this module. Returns `None`
/// for any other name so the caller falls back to ordinary function lowering.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Gradient" => gradient(children),
        "Divergence" => divergence(children),
        "Curl" => curl(children),
        "Laplacian" => laplacian(children),
        "DirectionalDiff" => directional_diff(children),
        "evalVF" => eval_vf(children),
        "CrossProduct" => cross_product(children),
        "PathInt" => path_int(children),
        "LineIntegral" => line_integral(children),
        "SurfaceIntegral" => surface_integral(children),
        "Flux" => flux(children),
        _ => None,
    }
}

/// `Gradient(f, [x, y, ...])` — the gradient of a scalar field.
fn gradient(children: &[Term]) -> Option<Term> {
    let [field, variables] = children else {
        return None;
    };
    let variables = variable_list(variables)?;
    let components = variables
        .iter()
        .map(|variable| diff::derivative(field, variable).map(|term| identity::simplify(&term)))
        .collect::<Option<Vec<_>>>()?;
    Some(build_vector(components))
}

/// `Divergence(F, [x, y, ...])` — the divergence of a vector field.
fn divergence(children: &[Term]) -> Option<Term> {
    let [field, variables] = children else {
        return None;
    };
    let components = vector_components(field)?;
    let variables = variable_list(variables)?;
    if components.len() != variables.len() || components.is_empty() {
        return None;
    }
    let terms = components
        .iter()
        .zip(&variables)
        .map(|(component, variable)| {
            diff::derivative(component, variable).map(|term| identity::simplify(&term))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(identity::simplify(&sum(terms)))
}

/// `Curl(F, [x, y, z])` — the curl of a three-dimensional vector field. A
/// two-dimensional field returns the scalar curl `dF2/dx - dF1/dy`.
fn curl(children: &[Term]) -> Option<Term> {
    let [field, variables] = children else {
        return None;
    };
    let components = vector_components(field)?;
    let variables = variable_list(variables)?;
    if components.len() != variables.len() || components.len() < 2 {
        return None;
    }
    let partial = |component: &Term, variable: &str| {
        diff::derivative(component, variable).map(|term| identity::simplify(&term))
    };
    if variables.len() == 2 {
        let dz_dx = partial(&components[1], variables[0])?;
        let dy_dy = partial(&components[0], variables[1])?;
        return Some(fold(difference(dz_dx, dy_dy)));
    }
    if variables.len() != 3 {
        return None;
    }
    let [x, y, z] = [variables[0], variables[1], variables[2]];
    let [p, q, r] = [&components[0], &components[1], &components[2]];
    let curl_x = difference(partial(r, y)?, partial(q, z)?);
    let curl_y = difference(partial(p, z)?, partial(r, x)?);
    let curl_z = difference(partial(q, x)?, partial(p, y)?);
    Some(build_vector(vec![
        fold(curl_x),
        fold(curl_y),
        fold(curl_z),
    ]))
}

/// `Laplacian(f, [x, y, ...])` — the sum of the second partial derivatives.
fn laplacian(children: &[Term]) -> Option<Term> {
    let [field, variables] = children else {
        return None;
    };
    let variables = variable_list(variables)?;
    if variables.is_empty() {
        return None;
    }
    let terms = variables
        .iter()
        .map(|variable| {
            diff::derivative(field, variable)
                .and_then(|first| diff::derivative(&first, variable))
                .map(|second| fold(second))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(fold(sum(terms)))
}

/// `DirectionalDiff(f, v, [x, y, ...])` — the derivative of a scalar field
/// along `v`. Maple normalizes the direction for scalar fields.
fn directional_diff(children: &[Term]) -> Option<Term> {
    let [field, direction, variables] = children else {
        return None;
    };
    let direction = vector_components(direction)?;
    let variables = variable_list(variables)?;
    if direction.len() != variables.len() || direction.is_empty() {
        return None;
    }
    let terms = direction
        .iter()
        .zip(&variables)
        .map(|(component, variable)| {
            diff::derivative(field, variable).map(|derivative| {
                Term::Op(OpKind::Mul, vec![component.clone(), derivative])
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let numerator = fold(sum(terms));
    let squares = direction
        .iter()
        .map(|component| Term::Op(OpKind::Pow, vec![
            component.clone(),
            Term::Num(Value::from_int(2)),
        ]))
        .collect();
    let norm = fold(Term::Call("sqrt".to_owned(), vec![sum(squares)]));
    if is_one(&norm) {
        return Some(numerator);
    }
    Some(fold(Term::Op(OpKind::Div, vec![numerator, norm])))
}

/// `evalVF(F, [x=a, y=b, ...])` evaluates a field at the given bindings.
/// `evalVF(F, [a, b, ...], [x, y, ...])` pairs point components with variables.
fn eval_vf(children: &[Term]) -> Option<Term> {
    let [field, first, rest @ ..] = children else {
        return None;
    };
    let bindings = match rest {
        [] => equations(first)?,
        [variables] => {
            let values = vector_components(first)?;
            let variables = variable_list(variables)?;
            if values.len() != variables.len() {
                return None;
            }
            variables
                .into_iter()
                .zip(values.iter())
                .map(|(variable, value)| (variable.to_owned(), value.clone()))
                .collect()
        }
        _ => return None,
    };
    let evaluate = |term: &Term| {
        let mut result = term.clone();
        for (variable, value) in &bindings {
            result = substitute(&result, variable, value);
        }
        fold(result)
    };
    Some(match vector_components(field) {
        Some(components) => build_vector(components.iter().map(evaluate).collect()),
        None => evaluate(field),
    })
}

/// `CrossProduct(u, v)` — the three-dimensional cross product of two vectors.
fn cross_product(children: &[Term]) -> Option<Term> {
    let [left, right] = children else {
        return None;
    };
    let left = vector_components(left)?;
    let right = vector_components(right)?;
    Some(build_vector(cross_terms(left, right)?))
}

/// The components of `left × right` for two three-component vectors.
fn cross_terms(left: &[Term], right: &[Term]) -> Option<Vec<Term>> {
    if left.len() != 3 || right.len() != 3 {
        return None;
    }
    let product = |a: &Term, b: &Term| Term::Op(OpKind::Mul, vec![a.clone(), b.clone()]);
    let x = difference(product(&left[1], &right[2]), product(&left[2], &right[1]));
    let y = difference(product(&left[2], &right[0]), product(&left[0], &right[2]));
    let z = difference(product(&left[0], &right[1]), product(&left[1], &right[0]));
    Some(vec![fold(x), fold(y), fold(z)])
}

/// `SurfaceIntegral(f, [x(u,v), y(u,v), z(u,v)], [u, v], u=a..b, v=c..d)`
/// integrates a scalar field over an explicitly parameterized surface.
fn surface_integral(children: &[Term]) -> Option<Term> {
    let [field, surface, variables, u_binding, v_binding] = children else {
        return None;
    };
    let surface = vector_components(surface)?;
    let variables = variable_list(variables)?;
    if surface.len() != 3 || variables.len() != 2 {
        return None;
    }
    let u = range_variable(u_binding)?;
    let v = range_variable(v_binding)?;
    if u != variables[0] || v != variables[1] {
        return None;
    }
    let pairs = variables
        .iter()
        .zip(surface)
        .map(|(variable, component)| (*variable, component.clone()))
        .collect::<Vec<_>>();
    let tangent_u = surface
        .iter()
        .map(|component| diff::derivative(component, u))
        .collect::<Option<Vec<_>>>()?;
    let tangent_v = surface
        .iter()
        .map(|component| diff::derivative(component, v))
        .collect::<Option<Vec<_>>>()?;
    let normal = cross_terms(&tangent_u, &tangent_v)?;
    let magnitude = fold(Term::Call(
        "sqrt".to_owned(),
        vec![sum(normal.iter().map(square).collect())],
    ));
    let integrand = fold(Term::Op(OpKind::Mul, vec![
        substitute_many(field, &pairs),
        magnitude,
    ]));
    let inner = integrate_over(&integrand, v_binding)?;
    Some(fold(integrate_over(&fold(inner), u_binding)?))
}

/// `Flux(F, ...)` — flux across a parameterized surface or a plane curve.
///
/// `Flux(F, [x(u,v), y(u,v), z(u,v)], [u, v], u=a..b, v=c..d)` integrates
/// `F · (r_u × r_v)` over a surface. `Flux(F, [x(t), y(t)], [x, y], t=a..b)`
/// integrates the planar flux `F1 y' - F2 x'` along a curve.
fn flux(children: &[Term]) -> Option<Term> {
    match children {
        [field, surface, variables, u_binding, v_binding] => {
            let field = vector_components(field)?;
            let surface = vector_components(surface)?;
            let variables = variable_list(variables)?;
            if field.len() != 3 || surface.len() != 3 || variables.len() != 2 {
                return None;
            }
            let u = range_variable(u_binding)?;
            let v = range_variable(v_binding)?;
            if u != variables[0] || v != variables[1] {
                return None;
            }
            let pairs = variables
                .iter()
                .zip(surface)
                .map(|(variable, component)| (*variable, component.clone()))
                .collect::<Vec<_>>();
            let tangent_u = surface
                .iter()
                .map(|component| diff::derivative(component, u))
                .collect::<Option<Vec<_>>>()?;
            let tangent_v = surface
                .iter()
                .map(|component| diff::derivative(component, v))
                .collect::<Option<Vec<_>>>()?;
            let normal = cross_terms(&tangent_u, &tangent_v)?;
            let terms = field
                .iter()
                .zip(&normal)
                .map(|(component, normal)| {
                    Term::Op(OpKind::Mul, vec![
                        substitute_many(component, &pairs),
                        normal.clone(),
                    ])
                })
                .collect();
            let inner = integrate_over(&fold(sum(terms)), v_binding)?;
            Some(fold(integrate_over(&fold(inner), u_binding)?))
        }
        [field, curve, variables, binding] => {
            let field = vector_components(field)?;
            let curve = vector_components(curve)?;
            let variables = variable_list(variables)?;
            if field.len() != 2 || curve.len() != 2 || variables.len() != 2 {
                return None;
            }
            let parameter = range_variable(binding)?;
            let pairs = variables
                .iter()
                .zip(curve)
                .map(|(variable, component)| (*variable, component.clone()))
                .collect::<Vec<_>>();
            let dx = diff::derivative(&curve[0], parameter)?;
            let dy = diff::derivative(&curve[1], parameter)?;
            let p = substitute_many(&field[0], &pairs);
            let q = substitute_many(&field[1], &pairs);
            let integrand = fold(difference(
                Term::Op(OpKind::Mul, vec![p, dy]),
                Term::Op(OpKind::Mul, vec![q, dx]),
            ));
            Some(fold(integrate_over(&integrand, binding)?))
        }
        _ => None,
    }
}

/// `PathInt(f, [x(t), y(t), ...], [x, y, ...], t=a..b)` — the scalar path
/// integral `∫ f ds` over an explicitly parameterized curve.
fn path_int(children: &[Term]) -> Option<Term> {
    let [field, curve, variables, binding] = children else {
        return None;
    };
    let curve = vector_components(curve)?;
    let variables = variable_list(variables)?;
    if curve.len() != variables.len() || curve.is_empty() {
        return None;
    }
    let parameter = range_variable(binding)?;
    let pairs = variables
        .iter()
        .zip(curve)
        .map(|(variable, component)| (*variable, component.clone()))
        .collect::<Vec<_>>();
    let substituted = substitute_many(field, &pairs);
    let derivatives = curve
        .iter()
        .map(|component| diff::derivative(component, parameter))
        .collect::<Option<Vec<_>>>()?;
    let speed = fold(Term::Call(
        "sqrt".to_owned(),
        vec![sum(derivatives.iter().map(square).collect())],
    ));
    let integrand = fold(Term::Op(OpKind::Mul, vec![substituted, speed]));
    Some(fold(integrate_over(&integrand, binding)?))
}

/// `LineIntegral(F, [x(t), y(t), ...], [x, y, ...], t=a..b)` — the tangential
/// line integral `∫ F · dr` over an explicitly parameterized curve.
fn line_integral(children: &[Term]) -> Option<Term> {
    let [field, curve, variables, binding] = children else {
        return None;
    };
    let field = vector_components(field)?;
    let curve = vector_components(curve)?;
    let variables = variable_list(variables)?;
    if field.len() != curve.len() || curve.len() != variables.len() || curve.is_empty() {
        return None;
    }
    let parameter = range_variable(binding)?;
    let pairs = variables
        .iter()
        .zip(curve)
        .map(|(variable, component)| (*variable, component.clone()))
        .collect::<Vec<_>>();
    let derivatives = curve
        .iter()
        .map(|component| diff::derivative(component, parameter))
        .collect::<Option<Vec<_>>>()?;
    let terms = field
        .iter()
        .zip(&derivatives)
        .map(|(component, derivative)| {
            Term::Op(OpKind::Mul, vec![
                substitute_many(component, &pairs),
                derivative.clone(),
            ])
        })
        .collect();
    Some(fold(integrate_over(&fold(sum(terms)), binding)?))
}

/// Squares a term with an exact exponent two.
fn square(term: &Term) -> Term {
    Term::Op(OpKind::Pow, vec![
        term.clone(),
        Term::Num(Value::from_int(2)),
    ])
}

/// The parameter name of a range binding such as `t = a..b`.
fn range_variable(binding: &Term) -> Option<&str> {
    let Term::Call(name, args) = binding else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let Term::Var(parameter) = &args[0] else {
        return None;
    };
    let Term::Call(op, range) = &args[1] else {
        return None;
    };
    if op != ".." || range.len() != 2 {
        return None;
    }
    Some(parameter)
}

/// Substitutes several variables into a term in order.
fn substitute_many(term: &Term, pairs: &[(&str, Term)]) -> Term {
    let mut result = term.clone();
    for (name, value) in pairs {
        result = substitute(&result, name, value);
    }
    result
}

/// Integrates a definite range binding with the existing `int` engine.
fn integrate_over(expression: &Term, binding: &Term) -> Option<Term> {
    crate::symbolic::calculus::int_command(&[expression.clone(), binding.clone()])
}

/// Reads a list of `x = value` equations.
fn equations(term: &Term) -> Option<Vec<(String, Term)>> {
    let items = vector_components(term)?;
    items
        .iter()
        .map(|item| {
            let Term::Call(name, args) = item else {
                return None;
            };
            if name != "eq" || args.len() != 2 {
                return None;
            }
            let Term::Var(variable) = &args[0] else {
                return None;
            };
            Some((variable.clone(), args[1].clone()))
        })
        .collect()
}

/// Whether `term` is the exact integer one.
fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(r)) if r.num == 1 && r.den == 1)
}

/// Replaces every occurrence of `name` in `term` with `value`.
fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter().map(|arg| substitute(arg, name, value)).collect(),
        ),
        Term::Call(func, args) => Term::Call(
            func.clone(),
            args.iter().map(|arg| substitute(arg, name, value)).collect(),
        ),
        _ => term.clone(),
    }
}

/// Reads a comma-separated list or `Vector` of plain variable names.
fn variable_list(term: &Term) -> Option<Vec<&str>> {
    let items = match term {
        Term::Call(name, items) if name == "list" || name == "Vector" => items,
        _ => return None,
    };
    items
        .iter()
        .map(|item| match item {
            Term::Var(name) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// Builds a symbolic `Vector` from component terms.
fn build_vector(components: Vec<Term>) -> Term {
    Term::Call("Vector".to_owned(), components)
}

/// Reads a vector or list of component terms.
fn vector_components(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, items) if name == "Vector" || name == "list" => Some(items),
        _ => None,
    }
}

/// A symbolic sum, kept flat so the printer and simplifier see one node.
fn sum(terms: Vec<Term>) -> Term {
    match terms.len() {
        0 => Term::Num(Value::from_int(0)),
        1 => terms
            .into_iter()
            .next()
            .unwrap_or_else(|| Term::Num(Value::from_int(0))),
        _ => Term::Op(OpKind::Add, terms),
    }
}

/// A symbolic difference `left - right`.
fn difference(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Sub, vec![left, right])
}

/// Simplifies identities and then folds a fully numeric result.
fn fold(term: Term) -> Term {
    let simplified = identity::simplify(&crate::symbolic::normal::normal(&term));
    match collapse(&simplified) {
        Ok(Some(value)) => Term::Num(value),
        _ => simplified,
    }
}
