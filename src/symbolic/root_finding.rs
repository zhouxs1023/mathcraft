//! Simple numerical root-finding commands (`RootFinding`).

use crate::dag::symbol::OpKind;
use crate::symbolic::numerical::{evaluate_at, interval, variable_interval};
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

/// Dispatcher for the `RootFinding` package.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Bisection" => bisection_command(children),
        _ => None,
    }
}
