//! Maple's `powseries` package: formal power series constructors and tools.
//!
//! This module provides the calculator-facing subset used by Maple examples:
//! [`powpoly`] constructs a formal power series from a polynomial and
//! [`tpsform`] renders a series as a truncated polynomial with an order term.

use crate::dag::symbol::OpKind;
use crate::symbolic::convert::coefficients_term;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Routes commands owned by the `powseries` package.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "powpoly" => powpoly(children),
        "tpsform" => tpsform(children),
        _ => None,
    }
}

/// `powseries[powpoly](poly, var)` — a formal power series equivalent to
/// `poly`, whose coefficient of `var^i` is `coeff(poly, var, i)`.
fn powpoly(children: &[Term]) -> Option<Term> {
    let [poly, variable] = children else {
        return None;
    };
    let Term::Var(variable) = variable else {
        return None;
    };
    Some(Term::Call(
        "__powseries".to_owned(),
        vec![
            Term::Var("powpoly".to_owned()),
            poly.clone(),
            Term::Var(variable.clone()),
        ],
    ))
}

/// `tpsform(p, s, order)` — the truncated series of `p` in the variable `s`
/// up to `O(s^order)`.
fn tpsform(children: &[Term]) -> Option<Term> {
    let (series, out_var, order) = match children {
        [series, out_var, order] => (series, variable_name(out_var)?, integer_arg(order)?),
        [series, out_var] => (series, variable_name(out_var)?, 6),
        _ => return None,
    };
    if order < 0 {
        return None;
    }
    let coeffs = series_coefficients(series, out_var, order)?;
    Some(Term::Call(
        "__tpsform".to_owned(),
        vec![
            Term::Var(out_var.to_owned()),
            Term::Num(Value::from_int(order)),
            Term::Call("exprseq".to_owned(), coeffs),
        ],
    ))
}

/// Returns dense coefficients `[c0, c1, ..., c_{order-1}]` for `series`
/// expressed in `out_var`.
fn series_coefficients(series: &Term, out_var: &str, order: i128) -> Option<Vec<Term>> {
    let count = usize::try_from(order).ok()?;
    let coeffs = match series {
        Term::Call(name, args) if name == "__powseries" && args.len() == 3 => {
            let [Term::Var(kind), poly, Term::Var(src_var)] = args.as_slice() else {
                return None;
            };
            if kind != "powpoly" {
                return None;
            }
            coefficients_term(poly, src_var)?
        }
        // A polynomial can be viewed as its own finite series.
        other => coefficients_in_variable(other, out_var)?,
    };
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        out.push(coeffs.get(index).cloned().unwrap_or_else(zero));
    }
    Some(out)
}

fn coefficients_in_variable(term: &Term, variable: &str) -> Option<Vec<Term>> {
    if let Some(coeffs) = coefficients_term(term, variable) {
        return Some(coeffs);
    }
    // If the series/polynomial was built in a different indeterminate, reading
    // it in that indeterminate is still valid (it is constant in `variable`).
    let vars = crate::symbolic::factor::free_variables(term);
    if vars.len() == 1 {
        coefficients_term(term, &vars[0])
    } else {
        Some(vec![term.clone()])
    }
}

fn variable_name(term: &Term) -> Option<&str> {
    match term {
        Term::Var(name) => Some(name),
        _ => None,
    }
}

fn integer_arg(term: &Term) -> Option<i128> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        _ => None,
    }
}

fn zero() -> Term {
    Term::Num(Value::from_int(0))
}

/// Decodes a `__tpsform(variable, order, exprseq(coeffs...))` marker.
#[must_use]
pub fn decode_tpsform(term: &Term) -> Option<(&str, i128, &[Term])> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "__tpsform" || args.len() != 3 {
        return None;
    }
    let Term::Var(variable) = &args[0] else {
        return None;
    };
    let order = match &args[1] {
        Term::Num(Value::Exact(value)) if value.den == 1 => value.num,
        _ => return None,
    };
    let Term::Call(seq, coeffs) = &args[2] else {
        return None;
    };
    if seq != "exprseq" {
        return None;
    }
    Some((variable, order, coeffs.as_slice()))
}

/// Renders a truncated power series as Maple does: `c0 + c1*s + ... + O(s^n)`.
#[must_use]
pub fn render_tpsform(variable: &str, order: i128, coeffs: &[Term], digits: usize) -> String {
    use crate::symbolic::render::{raw_at, render, PREC_MUL};

    let var_term = Term::Var(variable.to_owned());
    let mut pieces: Vec<(bool, String)> = Vec::new();

    for (index, coeff) in coeffs.iter().enumerate() {
        if is_zero(coeff) {
            continue;
        }
        let power = i128::try_from(index).unwrap_or(0);
        let (negative, magnitude) = split_sign(coeff);
        let piece = if power == 0 {
            render(&magnitude, digits)
        } else {
            let base = if power == 1 {
                var_term.clone()
            } else {
                Term::Op(
                    OpKind::Pow,
                    vec![var_term.clone(), Term::Num(Value::from_int(power))],
                )
            };
            if is_one(&magnitude) {
                raw_at(&base, PREC_MUL, digits)
            } else {
                format!(
                    "{}*{}",
                    raw_at(&magnitude, PREC_MUL, digits),
                    raw_at(&base, PREC_MUL, digits)
                )
            }
        };
        pieces.push((negative, piece));
    }

    let order_term = if order == 1 {
        Term::Var(variable.to_owned())
    } else {
        Term::Op(
            OpKind::Pow,
            vec![Term::Var(variable.to_owned()), Term::Num(Value::from_int(order))],
        )
    };
    let big_o = format!("O({})", render(&order_term, digits));

    if pieces.is_empty() {
        return big_o;
    }

    let mut out = String::new();
    for (index, (negative, piece)) in pieces.iter().enumerate() {
        if index == 0 {
            if *negative {
                out.push('-');
            }
            out.push_str(piece);
        } else if *negative {
            out.push('-');
            out.push_str(piece);
        } else {
            out.push('+');
            out.push_str(piece);
        }
    }
    out.push('+');
    out.push_str(&big_o);
    out
}

fn split_sign(term: &Term) -> (bool, Term) {
    match term {
        Term::Num(Value::Exact(r)) if r.num < 0 => (
            true,
            Term::Num(Value::Exact(crate::symbolic::value::Rat {
                num: -r.num,
                den: r.den,
            })),
        ),
        Term::Num(Value::Float(f)) if f.is_sign_negative() => (true, Term::Num(Value::from_f64(-*f))),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => (true, args[0].clone()),
        _ => (false, term.clone()),
    }
}

fn is_zero(term: &Term) -> bool {
    match term {
        Term::Num(value) => value.is_zero(),
        _ => matches!(collapse(term), Ok(Some(value)) if value.is_zero())
            || crate::symbolic::render::render(term, 10) == "0",
    }
}

fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(r)) if r.num == 1 && r.den == 1)
}
