//! Maple's `inttrans` transform commands (partial).
//!
//! The module owns the dispatch surface shared by the top-level names and the
//! `inttrans[...]` package-qualified form. Every transform is deliberately
//! conservative: a transform that has no implemented table entry returns
//! `None`, which leaves the original call unevaluated instead of inventing an
//! answer.

use crate::dag::symbol::OpKind;
use crate::symbolic::diff::mentions;
use crate::symbolic::identity;
use crate::symbolic::normal::normal;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Commands exported by the `inttrans` package.
pub const COMMANDS: &[&str] = &[
    "laplace",
    "invlaplace",
    "fourier",
    "invfourier",
    "ztrans",
    "invztrans",
];

/// Routes `inttrans` commands. Returns `None` for an unsupported name or
/// argument shape so the caller keeps the call inert.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "laplace" => laplace(children),
        _ => None,
    }
}

fn laplace(children: &[Term]) -> Option<Term> {
    let [expr, from, to] = children else {
        return None;
    };
    let from = var_name(from)?;
    let to_name = var_name(to)?;
    if from == to_name {
        return None;
    }
    let out = laplace_term(expr, from, to)?;
    Some(fold(out))
}

fn laplace_term(expr: &Term, t: &str, s: &Term) -> Option<Term> {
    if !mentions(expr, t) {
        return Some(div(expr.clone(), s.clone()));
    }
    match expr {
        Term::Var(name) if name == t => Some(div(one(), pow(s.clone(), two()))),
        Term::Op(OpKind::Add, args) => {
            let terms = args
                .iter()
                .map(|arg| laplace_term(arg, t, s))
                .collect::<Option<Vec<_>>>()?;
            Some(add(terms))
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => Some(sub(
            laplace_term(&args[0], t, s)?,
            laplace_term(&args[1], t, s)?,
        )),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            Some(neg(laplace_term(&args[0], t, s)?))
        }
        Term::Op(OpKind::Mul, args) => {
            let (coeff, rest) = split_independent_factor(args, t);
            if is_one_term(&coeff) {
                laplace_product(expr, t, s)
            } else {
                Some(mul(coeff, laplace_term(&rest, t, s)?))
            }
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if mentions(&args[1], t) {
                return None;
            }
            Some(div(laplace_term(&args[0], t, s)?, args[1].clone()))
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if is_var(&args[0], t) {
                let n = nonnegative_int(&args[1])?;
                return Some(div(factorial_term(n), pow(s.clone(), int_term(n + 1))));
            }
            None
        }
        Term::Call(name, args) if name == "exp" && args.len() == 1 => {
            let a = linear_coeff_in_t(&args[0], t)?;
            Some(div(one(), sub(s.clone(), a)))
        }
        Term::Call(name, args) if name == "sin" && args.len() == 1 => {
            let a = linear_coeff_in_t(&args[0], t)?;
            Some(div(a.clone(), add(vec![pow(s.clone(), two()), pow(a, two())])))
        }
        Term::Call(name, args) if name == "cos" && args.len() == 1 => {
            let a = linear_coeff_in_t(&args[0], t)?;
            Some(div(
                s.clone(),
                add(vec![pow(s.clone(), two()), pow(a, two())]),
            ))
        }
        Term::Call(name, args) if name == "sinh" && args.len() == 1 => {
            let a = linear_coeff_in_t(&args[0], t)?;
            Some(div(a.clone(), sub(pow(s.clone(), two()), pow(a, two()))))
        }
        Term::Call(name, args) if name == "cosh" && args.len() == 1 => {
            let a = linear_coeff_in_t(&args[0], t)?;
            Some(div(
                s.clone(),
                sub(pow(s.clone(), two()), pow(a, two())),
            ))
        }
        _ => None,
    }
}

fn laplace_product(_expr: &Term, _t: &str, _s: &Term) -> Option<Term> {
    None
}

fn split_independent_factor(args: &[Term], t: &str) -> (Term, Term) {
    let mut coeff = Vec::new();
    let mut rest = Vec::new();
    for arg in args {
        if mentions(arg, t) {
            rest.push(arg.clone());
        } else {
            coeff.push(arg.clone());
        }
    }
    let coeff = if coeff.is_empty() { one() } else { mul_many(coeff) };
    let rest = if rest.is_empty() { one() } else { mul_many(rest) };
    (coeff, rest)
}

fn linear_coeff_in_t(term: &Term, t: &str) -> Option<Term> {
    if is_var(term, t) {
        return Some(one());
    }
    match term {
        Term::Op(OpKind::Mul, args) => {
            let (coeff, rest) = split_independent_factor(args, t);
            if is_var(&rest, t) || (matches!(&rest, Term::Op(OpKind::Mul, rs) if rs.len() == 1 && is_var(&rs[0], t))) {
                return Some(coeff);
            }
            // handle t * a written as Mul [t,a] already covered; also Mul[a,t]
            if args.len() == 2 {
                if is_var(&args[0], t) && !mentions(&args[1], t) {
                    return Some(args[1].clone());
                }
                if is_var(&args[1], t) && !mentions(&args[0], t) {
                    return Some(args[0].clone());
                }
            }
            None
        }
        _ => None,
    }
}

fn var_name(term: &Term) -> Option<&str> {
    match term {
        Term::Var(name) => Some(name.as_str()),
        _ => None,
    }
}

fn is_var(term: &Term, name: &str) -> bool {
    matches!(term, Term::Var(v) if v == name)
}

fn nonnegative_int(term: &Term) -> Option<i64> {
    match term {
        Term::Num(value) => {
            let n = value.to_f64();
            if n.is_finite() && n >= 0.0 && (n - n.round()).abs() < 1e-12 && n <= 20.0 {
                Some(n.round() as i64)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn factorial_term(n: i64) -> Term {
    let mut acc: i128 = 1;
    for i in 2..=n {
        acc *= i as i128;
    }
    int_term_i128(acc)
}

fn is_one_term(term: &Term) -> bool {
    matches!(term, Term::Num(v) if v.sub(Value::from_int(1)).to_f64().abs() < 1e-14)
}

fn fold(term: Term) -> Term {
    let simplified = identity::simplify(&normal(&term));
    match collapse(&simplified) {
        Ok(Some(value)) => Term::Num(value),
        _ => simplified,
    }
}

fn one() -> Term {
    Term::Num(Value::from_int(1))
}

fn two() -> Term {
    Term::Num(Value::from_int(2))
}

fn int_term(n: i64) -> Term {
    Term::Num(Value::from_int(n as i128))
}

fn int_term_i128(n: i128) -> Term {
    Term::Num(Value::from_int(n))
}

fn add(terms: Vec<Term>) -> Term {
    match terms.len() {
        0 => Term::Num(Value::from_int(0)),
        1 => terms.into_iter().next().unwrap(),
        _ => Term::Op(OpKind::Add, terms),
    }
}

fn sub(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Sub, vec![left, right])
}

fn mul(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Mul, vec![left, right])
}

fn mul_many(terms: Vec<Term>) -> Term {
    match terms.len() {
        0 => one(),
        1 => terms.into_iter().next().unwrap(),
        _ => Term::Op(OpKind::Mul, terms),
    }
}

fn div(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Div, vec![left, right])
}

fn pow(base: Term, exp: Term) -> Term {
    Term::Op(OpKind::Pow, vec![base, exp])
}

fn neg(term: Term) -> Term {
    Term::Op(OpKind::Neg, vec![term])
}
