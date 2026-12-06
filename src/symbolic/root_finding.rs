//! Simple numerical root-finding commands (`RootFinding`).

use crate::dag::symbol::OpKind;
use crate::symbolic::numerical::{evaluate_at, interval, number, variable, variable_interval};
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;


fn equation_zero(term: &Term) -> Term {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
    {
        return Term::Op(OpKind::Sub, vec![args[0].clone(), args[1].clone()]);
    }
    term.clone()
}

/// `Bisection(expr, x=a..b)` — bisection root finding on a sign change.
pub fn bisection_command(children: &[Term]) -> Option<Term> {
    let [expression, domain_term] = children else {
        return None;
    };
    let (variable_name, mut low, mut high) = if let Some(found) = variable_interval(domain_term) {
        found
    } else {
        let vars = crate::symbolic::numerical::free_variables(expression);
        let [name] = vars.as_slice() else { return None; };
        let (low, high) = interval(domain_term)?;
        (name.clone(), low, high)
    };
    if !(high > low) {
        return None;
    }
    let expression = equation_zero(expression);
    let mut f_low = evaluate_at(&expression, &variable_name, low)?;
    let mut f_high = evaluate_at(&expression, &variable_name, high)?;
    if f_low == 0.0 {
        return Some(Term::Num(Value::Float(low)));
    }
    if f_high == 0.0 {
        return Some(Term::Num(Value::Float(high)));
    }
    if f_low.is_sign_negative() == f_high.is_sign_negative() {
        return None;
    }
    for _ in 0..120 {
        let mid = 0.5 * (low + high);
        let f_mid = evaluate_at(&expression, &variable_name, mid)?;
        if f_mid == 0.0 || (high - low).abs() <= 1e-12 {
            return Some(Term::Num(Value::Float(mid)));
        }
        if f_low.is_sign_negative() == f_mid.is_sign_negative() {
            low = mid;
            f_low = f_mid;
        } else {
            high = mid;
            f_high = f_mid;
        }
    }
    Some(Term::Num(Value::Float(0.5 * (low + high))))
}

fn derivative(expression: &Term, variable_name: &str) -> Option<Term> {
    Some(crate::symbolic::identity::simplify(
        &crate::symbolic::diff::derivative(expression, variable_name)?,
    ))
}

/// `Newton(expr, x=a [, maxiter])` — Newton's method from an initial point.
pub fn newton_command(children: &[Term]) -> Option<Term> {
    let [first, second, rest @ ..] = children else {
        return None;
    };
    let (variable_name, mut current) = if let Some((name, low, high)) = variable_interval(second) {
        (name, 0.5 * (low + high))
    } else if let Term::Call(name, args) = second
        && name == "eq"
        && args.len() == 2
    {
        let var = variable(&args[0])?.to_owned();
        let value = number(&args[1])?;
        (var, value)
    } else {
        return None;
    };
    let max_iter = match rest {
        [] => 50_usize,
        [term] => {
            let value = number(term)?;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            { value.max(1.0) as usize }
        }
        _ => return None,
    };
    let expression = equation_zero(first);
    let derivative_term = derivative(&expression, &variable_name)?;
    for _ in 0..max_iter {
        let value = evaluate_at(&expression, &variable_name, current)?;
        if value.abs() <= 1e-12 {
            return Some(Term::Num(Value::Float(current)));
        }
        let slope = evaluate_at(&derivative_term, &variable_name, current)?;
        if slope.abs() < 1e-14 || !slope.is_finite() {
            return None;
        }
        let next = current - value / slope;
        if !next.is_finite() {
            return None;
        }
        if (next - current).abs() <= 1e-12 {
            return Some(Term::Num(Value::Float(next)));
        }
        current = next;
    }
    Some(Term::Num(Value::Float(current)))
}

/// `Secant(expr, x=a..b)` or `Secant(expr, x=a, x=b)` — secant method.
pub fn secant_command(children: &[Term]) -> Option<Term> {
    let (expression, variable_name, mut a, mut b, max_iter) = match children {
        [expression, domain] => {
            let (variable_name, low, high) = if let Some(found) = variable_interval(domain) {
                found
            } else {
                let vars = crate::symbolic::numerical::free_variables(expression);
                let [name] = vars.as_slice() else { return None; };
                let (low, high) = interval(domain)?;
                (name.clone(), low, high)
            };
            (equation_zero(expression), variable_name, low, high, 80_usize)
        }
        [expression, first, second, rest @ ..] => {
            let (variable_name, a) = if let Term::Call(name, args) = first
                && name == "eq"
                && args.len() == 2
            {
                (variable(&args[0])?.to_owned(), number(&args[1])?)
            } else {
                return None;
            };
            let b = if let Term::Call(name, args) = second
                && name == "eq"
                && args.len() == 2
            {
                number(&args[1])?
            } else {
                number(second)?
            };
            let max_iter = match rest {
                [] => 80_usize,
                [term] => {
                    let value = number(term)?;
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    { value.max(1.0) as usize }
                }
                _ => return None,
            };
            (equation_zero(expression), variable_name, a, b, max_iter)
        }
        _ => return None,
    };
    let mut fa = evaluate_at(&expression, &variable_name, a)?;
    let mut fb = evaluate_at(&expression, &variable_name, b)?;
    for _ in 0..max_iter {
        let denom = fb - fa;
        if denom.abs() < 1e-14 || !denom.is_finite() {
            return None;
        }
        let next = b - fb * (b - a) / denom;
        if !next.is_finite() {
            return None;
        }
        let f_next = evaluate_at(&expression, &variable_name, next)?;
        if f_next.abs() <= 1e-12 || (next - b).abs() <= 1e-12 {
            return Some(Term::Num(Value::Float(next)));
        }
        a = b;
        fa = fb;
        b = next;
        fb = f_next;
    }
    Some(Term::Num(Value::Float(b)))
}

/// Dispatcher for the `RootFinding` package.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Bisection" => bisection_command(children),
        "Newton" => newton_command(children),
        "Secant" => secant_command(children),
        _ => None,
    }
}
