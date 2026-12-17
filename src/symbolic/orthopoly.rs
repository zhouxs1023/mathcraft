//! Maple's orthogonal polynomials (symbolic, integer degree).
//!
//! Conservative evaluator: supports integer-degree polynomial forms and returns
//! an exact expanded polynomial in the argument. Non-integer degrees/orders or
//! unsupported forms stay unevaluated (`None`).

use crate::dag::symbol::OpKind;
use crate::symbolic::identity;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

const MAX_DEGREE: u32 = 512;

/// Routes orthogonal polynomial commands.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "ChebyshevT" => chebyshev_t(children),
        "ChebyshevU" => chebyshev_u(children),
        "HermiteH" => hermite_h(children),
        "LaguerreL" => laguerre_l(children),
        _ => None,
    }
}

fn chebyshev_t(children: &[Term]) -> Option<Term> {
    let [n, arg] = children else { return None };
    let degree = nonnegative_integer(n)?;
    let var = arg_var(arg);
    let x = Term::Var(var.clone());
    let poly = poly_term(&chebyshev_t_coeffs(degree)?, &x);
    Some(finish(poly, arg, &var))
}

fn chebyshev_t_coeffs(degree: u32) -> Option<Vec<Rat>> {
    if degree == 0 {
        return Some(vec![Rat::from_int(1)]);
    }
    if degree == 1 {
        return Some(vec![Rat::from_int(0), Rat::from_int(1)]);
    }
    let mut t0 = vec![Rat::from_int(1)];
    let mut t1 = vec![Rat::from_int(0), Rat::from_int(1)];
    for _ in 2..=degree {
        // T_n = 2*x*T_{n-1} - T_{n-2}
        let mut next = vec![Rat::from_int(0); t1.len() + 1];
        for (p, c) in t1.iter().enumerate() {
            next[p + 1] = next[p + 1].add(c.mul(Rat::from_int(2))?)?;
        }
        sub_in_place(&mut next, &t0)?;
        t0 = t1;
        t1 = next;
    }
    Some(t1)
}

fn chebyshev_u(children: &[Term]) -> Option<Term> {
    let [n, arg] = children else { return None };
    let degree = nonnegative_integer(n)?;
    let var = arg_var(arg);
    let x = Term::Var(var.clone());
    let poly = poly_term(&chebyshev_u_coeffs(degree)?, &x);
    Some(finish(poly, arg, &var))
}

fn chebyshev_u_coeffs(degree: u32) -> Option<Vec<Rat>> {
    if degree == 0 {
        return Some(vec![Rat::from_int(1)]);
    }
    if degree == 1 {
        return Some(vec![Rat::from_int(0), Rat::from_int(2)]);
    }
    let mut u0 = vec![Rat::from_int(1)];
    let mut u1 = vec![Rat::from_int(0), Rat::from_int(2)];
    for _ in 2..=degree {
        // U_n = 2*x*U_{n-1} - U_{n-2}
        let mut next = vec![Rat::from_int(0); u1.len() + 1];
        for (p, c) in u1.iter().enumerate() {
            next[p + 1] = next[p + 1].add(c.mul(Rat::from_int(2))?)?;
        }
        sub_in_place(&mut next, &u0)?;
        u0 = u1;
        u1 = next;
    }
    Some(u1)
}

fn hermite_h(children: &[Term]) -> Option<Term> {
    let [n, arg] = children else { return None };
    let degree = nonnegative_integer(n)?;
    let var = arg_var(arg);
    let x = Term::Var(var.clone());
    let poly = poly_term(&hermite_h_coeffs(degree)?, &x);
    Some(finish(poly, arg, &var))
}

fn hermite_h_coeffs(degree: u32) -> Option<Vec<Rat>> {
    if degree == 0 {
        return Some(vec![Rat::from_int(1)]);
    }
    if degree == 1 {
        return Some(vec![Rat::from_int(0), Rat::from_int(2)]);
    }
    let mut h0 = vec![Rat::from_int(1)];
    let mut h1 = vec![Rat::from_int(0), Rat::from_int(2)];
    for n in 2..=degree {
        // H_n = 2*x*H_{n-1} - 2*(n-1)*H_{n-2}
        let mut next = vec![Rat::from_int(0); h1.len() + 1];
        for (p, c) in h1.iter().enumerate() {
            next[p + 1] = next[p + 1].add(c.mul(Rat::from_int(2))?)?;
        }
        let scale = Rat::from_int(2 * i128::from(n - 1));
        sub_scaled_in_place(&mut next, &h0, scale)?;
        h0 = h1;
        h1 = next;
    }
    Some(h1)
}

fn laguerre_l(children: &[Term]) -> Option<Term> {
    let [n, arg] = children else { return None };
    let degree = nonnegative_integer(n)?;
    let var = arg_var(arg);
    let x = Term::Var(var.clone());
    let poly = poly_term(&laguerre_l_coeffs(degree)?, &x);
    Some(finish(poly, arg, &var))
}

fn laguerre_l_coeffs(degree: u32) -> Option<Vec<Rat>> {
    if degree == 0 {
        return Some(vec![Rat::from_int(1)]);
    }
    if degree == 1 {
        // 1 - x
        return Some(vec![Rat::from_int(1), Rat::from_int(-1)]);
    }
    let mut l0 = vec![Rat::from_int(1)];
    let mut l1 = vec![Rat::from_int(1), Rat::from_int(-1)];
    for k in 2..=degree {
        // L_k = ((2k-1-x)*L_{k-1} - (k-1)*L_{k-2}) / k
        let mut next = vec![Rat::from_int(0); l1.len() + 1];
        let a = Rat::from_int(2 * i128::from(k) - 1);
        // (2k-1) * L_{k-1}
        for (p, c) in l1.iter().enumerate() {
            next[p] = next[p].add(c.mul(a)?)?;
        }
        // -x * L_{k-1}
        for (p, c) in l1.iter().enumerate() {
            next[p + 1] = next[p + 1].sub(*c)?;
        }
        // - (k-1) * L_{k-2}
        let scale = Rat::from_int(i128::from(k - 1));
        sub_scaled_in_place(&mut next, &l0, scale)?;
        let inv_k = Rat::new(1, i128::from(k))?;
        next = next.into_iter().map(|c| c.mul(inv_k)).collect::<Option<Vec<_>>>()?;
        l0 = l1;
        l1 = next;
    }
    Some(l1)
}

fn nonnegative_integer(term: &Term) -> Option<u32> {
    match collapse(term).ok().flatten()? {
        Value::Exact(v) if v.den == 1 && v.num >= 0 => {
            let n = u32::try_from(v.num).ok()?;
            (n <= MAX_DEGREE).then_some(n)
        }
        _ => None,
    }
}

fn arg_var(arg: &Term) -> String {
    match arg {
        Term::Var(name) => name.clone(),
        _ => "__orthopoly_arg".to_owned(),
    }
}

fn finish(term: Term, arg: &Term, var: &str) -> Term {
    let term = match arg {
        Term::Var(name) if name == var => term,
        _ => substitute(&term, var, arg),
    };
    identity::simplify(&term)
}

fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter()
                .map(|a| substitute(a, name, value))
                .collect(),
        ),
        Term::Call(f, args) => Term::Call(
            f.clone(),
            args.iter()
                .map(|a| substitute(a, name, value))
                .collect(),
        ),
        _ => term.clone(),
    }
}

fn poly_term(coeffs: &[Rat], x: &Term) -> Term {
    let mut result = Term::Num(Value::Exact(Rat::from_int(0)));
    for &c in coeffs.iter().rev() {
        result = Term::Op(
            OpKind::Add,
            vec![
                Term::Op(OpKind::Mul, vec![result, x.clone()]),
                Term::Num(Value::Exact(c)),
            ],
        );
    }
    identity::simplify(&crate::symbolic::expand::expand(&result))
}

fn sub_in_place(target: &mut Vec<Rat>, sub: &[Rat]) -> Option<()> {
    if target.len() < sub.len() {
        target.resize(sub.len(), Rat::from_int(0));
    }
    for (t, s) in target.iter_mut().zip(sub.iter()) {
        *t = t.sub(*s)?;
    }
    Some(())
}

fn sub_scaled_in_place(target: &mut Vec<Rat>, sub: &[Rat], scale: Rat) -> Option<()> {
    if target.len() < sub.len() {
        target.resize(sub.len(), Rat::from_int(0));
    }
    for (t, s) in target.iter_mut().zip(sub.iter()) {
        *t = t.sub(s.mul(scale)?)?;
    }
    Some(())
}
