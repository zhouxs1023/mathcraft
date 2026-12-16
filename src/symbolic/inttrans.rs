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
        "invlaplace" => invlaplace(children),
        "fourier" => fourier(children),
        "invfourier" => invfourier(children),
        "ztrans" => ztrans(children),
        "invztrans" => invztrans(children),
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

fn invlaplace(children: &[Term]) -> Option<Term> {
    let [expr, from, to] = children else {
        return None;
    };
    let from_name = var_name(from)?;
    let to_name = var_name(to)?;
    if from_name == to_name {
        return None;
    }
    let t = Term::Var(to_name.to_owned());
    let normalized = identity::simplify(&normal(expr));
    if let Some(out) = invlaplace_term(&normalized, from_name, &t) {
        return Some(fold(out));
    }
    let out = invlaplace_term(expr, from_name, &t)?;
    Some(fold(out))
}

fn invlaplace_term(expr: &Term, s: &str, t: &Term) -> Option<Term> {
    if !mentions(expr, s) {
        return None;
    }
    match expr {
        Term::Op(OpKind::Add, args) => {
            let terms = args
                .iter()
                .map(|arg| invlaplace_term(arg, s, t))
                .collect::<Option<Vec<_>>>()?;
            Some(add(terms))
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => Some(sub(
            invlaplace_term(&args[0], s, t)?,
            invlaplace_term(&args[1], s, t)?,
        )),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => Some(neg(invlaplace_term(&args[0], s, t)?)),
        Term::Op(OpKind::Mul, args) => {
            let (coeff, rest) = split_independent_factor(args, s);
            if is_one_term(&coeff) {
                invlaplace_atom(expr, s, t)
            } else {
                Some(mul(coeff, invlaplace_term(&rest, s, t)?))
            }
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if mentions(&args[1], s) {
                return invlaplace_atom(expr, s, t);
            }
            Some(div(invlaplace_term(&args[0], s, t)?, args[1].clone()))
        }
        _ => invlaplace_atom(expr, s, t),
    }
}

fn invlaplace_atom(expr: &Term, s: &str, t: &Term) -> Option<Term> {
    // 1/s^n
    if let Some(n) = inverse_power_of_s(expr, s) {
        return Some(if n == 1 {
            one()
        } else {
            div(pow(t.clone(), int_term(n - 1)), factorial_term(n - 1))
        });
    }

    let Term::Op(OpKind::Div, args) = expr else {
        return None;
    };
    if args.len() != 2 {
        return None;
    }
    let numer = &args[0];
    let denom = &args[1];
    if !mentions(denom, s) {
        return Some(div(invlaplace_term(numer, s, t)?, denom.clone()));
    }

    // A/(s-a)
    if let Some(a) = denom_linear_shift(denom, s) {
        if !mentions(numer, s) {
            return Some(mul(numer.clone(), exp_term(mul(a, t.clone()))));
        }
    }

    // s/(s^2+a^2), a/(s^2+a^2), s/(s^2-a^2), a/(s^2-a^2)
    if let Some((kind, a)) = denom_quadratic(denom, s) {
        match (kind, is_var(numer, s), mentions(numer, s)) {
            (QuadKind::Plus, true, _) => {
                return Some(cos_term(mul(a, t.clone())));
            }
            (QuadKind::Plus, false, false) => {
                // numer / a * sin(a*t)
                return Some(mul(div(numer.clone(), a.clone()), sin_term(mul(a, t.clone()))));
            }
            (QuadKind::Minus, true, _) => {
                return Some(cosh_term(mul(a.clone(), t.clone())));
            }
            (QuadKind::Minus, false, false) => {
                return Some(mul(div(numer.clone(), a.clone()), sinh_term(mul(a, t.clone()))));
            }
            _ => {}
        }
    }

    None
}

fn inverse_power_of_s(term: &Term, s: &str) -> Option<i64> {
    match term {
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if is_one_term(&args[0]) && is_var(&args[1], s) {
                return Some(1);
            }
            if is_one_term(&args[0]) {
                if let Term::Op(OpKind::Pow, p) = &args[1] {
                    if p.len() == 2 && is_var(&p[0], s) {
                        let n = signed_int(&p[1])?;
                        if n >= 1 {
                            return Some(n);
                        }
                    }
                }
            }
            None
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 && is_var(&args[0], s) => {
            let n = signed_int(&args[1])?;
            if n < 0 && (-n) <= 20 {
                return Some(-n);
            }
            None
        }
        Term::Op(OpKind::Mul, args) => {
            let (coeff, rest) = split_independent_factor(args, s);
            if is_one_term(&coeff) {
                return inverse_power_of_s(&rest, s);
            }
            None
        }
        _ => None,
    }
}

fn signed_int(term: &Term) -> Option<i64> {
    match term {
        Term::Num(value) => {
            let n = value.to_f64();
            if n.is_finite() && (n - n.round()).abs() < 1e-12 && n.abs() <= 20.0 {
                Some(n.round() as i64)
            } else {
                None
            }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => signed_int(&args[0]).map(|n| -n),
        _ => None,
    }
}

fn denom_linear_shift(denom: &Term, s: &str) -> Option<Term> {
    // matches s-a or -a+s or s+(-a)
    match denom {
        Term::Var(name) if name == s => Some(Term::Num(Value::from_int(0))),
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            if is_var(&args[0], s) && !mentions(&args[1], s) {
                return Some(args[1].clone());
            }
            if is_var(&args[1], s) && !mentions(&args[0], s) {
                return Some(neg(args[0].clone()));
            }
            None
        }
        Term::Op(OpKind::Add, args) => {
            // s + (-a) or (-a) + s
            if args.len() == 2 {
                if is_var(&args[0], s) && !mentions(&args[1], s) {
                    return Some(neg(args[1].clone()));
                }
                if is_var(&args[1], s) && !mentions(&args[0], s) {
                    return Some(neg(args[0].clone()));
                }
            }
            None
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum QuadKind { Plus, Minus }

fn denom_quadratic(denom: &Term, s: &str) -> Option<(QuadKind, Term)> {
    // matches s^2+a^2, a^2+s^2, s^2-a^2
    let Term::Op(op, args) = denom else { return None; };
    if args.len() != 2 { return None; }
    let s2 = |t: &Term| matches!(t, Term::Op(OpKind::Pow, p) if p.len()==2 && is_var(&p[0], s) && matches!(&p[1], Term::Num(v) if v.to_f64() == 2.0));
    match op {
        OpKind::Add => {
            if s2(&args[0]) && !mentions(&args[1], s) {
                return Some((QuadKind::Plus, sqrt_term(args[1].clone())));
            }
            if s2(&args[1]) && !mentions(&args[0], s) {
                return Some((QuadKind::Plus, sqrt_term(args[0].clone())));
            }
            None
        }
        OpKind::Sub => {
            if s2(&args[0]) && !mentions(&args[1], s) {
                return Some((QuadKind::Minus, sqrt_term(args[1].clone())));
            }
            None
        }
        _ => None,
    }
}

fn sqrt_term(term: Term) -> Term {
    if let Term::Op(OpKind::Pow, args) = &term {
        if args.len() == 2 && matches!(&args[1], Term::Num(v) if v.to_f64() == 2.0) {
            return args[0].clone();
        }
    }
    Term::Call("sqrt".to_owned(), vec![term])
}

fn exp_term(arg: Term) -> Term { Term::Call("exp".to_owned(), vec![arg]) }
fn sin_term(arg: Term) -> Term { Term::Call("sin".to_owned(), vec![arg]) }
fn cos_term(arg: Term) -> Term { Term::Call("cos".to_owned(), vec![arg]) }
fn sinh_term(arg: Term) -> Term { Term::Call("sinh".to_owned(), vec![arg]) }
fn cosh_term(arg: Term) -> Term { Term::Call("cosh".to_owned(), vec![arg]) }

fn fourier(children: &[Term]) -> Option<Term> {
    let [expr, from, to] = children else {
        return None;
    };
    let from_name = var_name(from)?;
    let to_name = var_name(to)?;
    if from_name == to_name {
        return None;
    }
    let out = transform_linear("fourier", expr, from_name, to);
    if same_term(&out, &Term::Call("fourier".to_owned(), children.to_vec())) {
        return None;
    }
    Some(fold(out))
}

fn invfourier(children: &[Term]) -> Option<Term> {
    let [expr, from, to] = children else {
        return None;
    };
    let from_name = var_name(from)?;
    let to_name = var_name(to)?;
    if from_name == to_name {
        return None;
    }
    let out = transform_linear("invfourier", expr, from_name, to);
    if same_term(&out, &Term::Call("invfourier".to_owned(), children.to_vec())) {
        return None;
    }
    Some(fold(out))
}

fn ztrans(children: &[Term]) -> Option<Term> {
    let [expr, from, to] = children else {
        return None;
    };
    let from_name = var_name(from)?;
    let to_name = var_name(to)?;
    if from_name == to_name {
        return None;
    }
    let out = transform_linear("ztrans", expr, from_name, to);
    if same_term(&out, &Term::Call("ztrans".to_owned(), children.to_vec())) {
        return None;
    }
    Some(fold(out))
}

fn invztrans(children: &[Term]) -> Option<Term> {
    let [expr, from, to] = children else {
        return None;
    };
    let from_name = var_name(from)?;
    let to_name = var_name(to)?;
    if from_name == to_name {
        return None;
    }
    let out = transform_linear("invztrans", expr, from_name, to);
    if same_term(&out, &Term::Call("invztrans".to_owned(), children.to_vec())) {
        return None;
    }
    Some(fold(out))
}

fn transform_linear(kind: &str, expr: &Term, from: &str, to: &Term) -> Term {
    let unchanged = || Term::Call(kind.to_owned(), vec![expr.clone(), Term::Var(from.to_owned()), to.clone()]);
    match expr {
        Term::Op(OpKind::Add, args) => {
            let mut changed = false;
            let mut out = Vec::with_capacity(args.len());
            for arg in args {
                let t = transform_linear(kind, arg, from, to);
                changed |= !same_term(&t, &Term::Call(kind.to_owned(), vec![arg.clone(), Term::Var(from.to_owned()), to.clone()]));
                out.push(t);
            }
            if changed { add(out) } else { unchanged() }
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            let a = transform_linear(kind, &args[0], from, to);
            let b = transform_linear(kind, &args[1], from, to);
            let a0 = Term::Call(kind.to_owned(), vec![args[0].clone(), Term::Var(from.to_owned()), to.clone()]);
            let b0 = Term::Call(kind.to_owned(), vec![args[1].clone(), Term::Var(from.to_owned()), to.clone()]);
            if same_term(&a, &a0) && same_term(&b, &b0) { unchanged() } else { sub(a, b) }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let a = transform_linear(kind, &args[0], from, to);
            let a0 = Term::Call(kind.to_owned(), vec![args[0].clone(), Term::Var(from.to_owned()), to.clone()]);
            if same_term(&a, &a0) { unchanged() } else { neg(a) }
        }
        Term::Op(OpKind::Mul, args) => {
            let (coeff, rest) = split_independent_factor(args, from);
            if is_one_term(&coeff) || !mentions(expr, from) {
                unchanged()
            } else {
                mul(coeff, transform_linear(kind, &rest, from, to))
            }
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 && !mentions(&args[1], from) && mentions(&args[0], from) => {
            let inner = transform_linear(kind, &args[0], from, to);
            div(inner, args[1].clone())
        }
        _ => unchanged(),
    }
}

fn same_term(a: &Term, b: &Term) -> bool {
    a == b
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
    match term {
        Term::Num(v) => (v.to_f64() - 1.0).abs() < 1e-12,
        _ => false,
    }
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
