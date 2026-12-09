//! Maple `IntegrationTools` package (partial).
//!
//! Provides basic manipulation of inert `Int` expressions.

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Routes `IntegrationTools` commands.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "GetIntegrand" => get_integrand(children),
        "GetVariable" | "GetVariables" => get_variable(children),
        "GetRange" | "GetBounds" => get_range(children),
        "GetOptions" => get_options(children),
        "Flip" => flip(children),
        "Expand" => expand_int(children),
        "Combine" => combine_int(children),
        "Split" => split_int(children),
        "Parts" => parts(children),
        "Change" => change(children),
        "StripOptions" => strip_options(children),
        _ => None,
    }
}

fn as_int(term: &Term) -> Option<(&Term, &Term, &[Term])> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "Int" || args.len() < 2 {
        return None;
    }
    Some((&args[0], &args[1], &args[2..]))
}

fn parse_range(binding: &Term) -> Option<(&Term, &Term, &Term)> {
    let Term::Call(eq, eq_args) = binding else {
        return None;
    };
    if eq != "eq" || eq_args.len() != 2 {
        return None;
    }
    let var = &eq_args[0];
    let Term::Call(range, rargs) = &eq_args[1] else {
        return None;
    };
    if range != ".." || rargs.len() != 2 {
        return None;
    }
    Some((var, &rargs[0], &rargs[1]))
}

fn get_integrand(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let (f, _, _) = as_int(t)?;
    Some(f.clone())
}

fn get_variable(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let (_, binding, _) = as_int(t)?;
    if let Some((var, _, _)) = parse_range(binding) {
        return Some(var.clone());
    }
    Some(binding.clone())
}

fn get_range(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let (_, binding, _) = as_int(t)?;
    let (_, a, b) = parse_range(binding)?;
    Some(Term::Call("..".to_owned(), vec![a.clone(), b.clone()]))
}

fn get_options(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let (_, _, opts) = as_int(t)?;
    Some(Term::Call("exprseq".to_owned(), opts.to_vec()))
}

fn strip_options(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let (f, binding, _) = as_int(t)?;
    Some(Term::Call("Int".to_owned(), vec![f.clone(), binding.clone()]))
}

fn flip(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let (f, binding, opts) = as_int(t)?;
    let (var, a, b) = parse_range(binding)?;
    let mut args = vec![
        f.clone(),
        Term::Call(
            "eq".to_owned(),
            vec![var.clone(), Term::Call("..".to_owned(), vec![b.clone(), a.clone()])],
        ),
    ];
    args.extend(opts.iter().cloned());
    Some(Term::Op(OpKind::Neg, vec![Term::Call("Int".to_owned(), args)]))
}

fn expand_int(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let (f, binding, opts) = as_int(t)?;
    let terms = flatten_add(f);
    if terms.len() <= 1 {
        return Some(t.clone());
    }
    let mut out: Option<Term> = None;
    for term in terms {
        let mut args = vec![term, binding.clone()];
        args.extend(opts.iter().cloned());
        let piece = Term::Call("Int".to_owned(), args);
        out = Some(match out {
            Some(acc) => Term::Op(OpKind::Add, vec![acc, piece]),
            None => piece,
        });
    }
    out
}

fn flatten_add(term: &Term) -> Vec<Term> {
    match term {
        Term::Op(OpKind::Add, items) => items.iter().flat_map(flatten_add).collect(),
        Term::Op(OpKind::Sub, items) if items.len() == 2 => {
            let mut left = flatten_add(&items[0]);
            let right = flatten_add(&items[1]);
            for r in right {
                left.push(Term::Op(OpKind::Neg, vec![r]));
            }
            left
        }
        _ => vec![term.clone()],
    }
}

fn combine_int(children: &[Term]) -> Option<Term> {
    let [t] = children else { return None; };
    let items = flatten_add(t);
    if items.len() <= 1 {
        return Some(t.clone());
    }
    let mut base_binding: Option<Term> = None;
    let mut base_opts: Option<Vec<Term>> = None;
    let mut sum: Option<Term> = None;
    for item in &items {
        let (sign, inner) = strip_neg(item);
        let Some((f, binding, opts)) = as_int(inner) else {
            return Some(t.clone());
        };
        if let Some(b) = &base_binding {
            if b != binding {
                return Some(t.clone());
            }
        } else {
            base_binding = Some(binding.clone());
            base_opts = Some(opts.to_vec());
        }
        if let Some(o) = &base_opts {
            if o != opts {
                return Some(t.clone());
            }
        }
        let piece = if sign {
            Term::Op(OpKind::Neg, vec![f.clone()])
        } else {
            f.clone()
        };
        sum = Some(match sum {
            Some(acc) => Term::Op(OpKind::Add, vec![acc, piece]),
            None => piece,
        });
    }
    let mut args = vec![sum?, base_binding?];
    args.extend(base_opts.unwrap_or_default());
    Some(Term::Call("Int".to_owned(), args))
}

fn strip_neg(term: &Term) -> (bool, &Term) {
    match term {
        Term::Op(OpKind::Neg, items) if items.len() == 1 => (true, &items[0]),
        _ => (false, term),
    }
}

fn split_int(children: &[Term]) -> Option<Term> {
    let [t, p] = children else { return None; };
    let (f, binding, opts) = as_int(t)?;
    let (var, a, b) = parse_range(binding)?;
    let mk = |lo: &Term, hi: &Term| -> Term {
        let mut args = vec![
            f.clone(),
            Term::Call(
                "eq".to_owned(),
                vec![var.clone(), Term::Call("..".to_owned(), vec![lo.clone(), hi.clone()])],
            ),
        ];
        args.extend(opts.iter().cloned());
        Term::Call("Int".to_owned(), args)
    };
    Some(Term::Op(OpKind::Add, vec![mk(a, p), mk(p, b)]))
}

fn parts(children: &[Term]) -> Option<Term> {
    // Minimal: Parts(Int(f,x), 1) -> Int(f,x); otherwise unevaluated.
    let [t, u] = children else { return None; };
    let (_f, _binding, _) = as_int(t)?;
    if is_one_term(u) {
        return Some(t.clone());
    }
    None
}

fn change(children: &[Term]) -> Option<Term> {
    // Minimal safe support: direct variable rename x = u.
    if children.len() < 2 {
        return None;
    }
    let (f, binding, opts) = as_int(&children[0])?;
    let rule = &children[1];
    let new_var = children.get(2);
    let Term::Call(eq, eq_args) = rule else {
        return None;
    };
    if eq != "eq" || eq_args.len() != 2 {
        return None;
    }
    let old = match &eq_args[0] {
        Term::Var(n) => n.as_str(),
        _ => return None,
    };
    let rhs = &eq_args[1];
    let new_name = match (rhs, new_var) {
        (Term::Var(nv), None) => nv.as_str(),
        (_, Some(Term::Var(nv))) if rhs == &Term::Var(nv.clone()) => nv.as_str(),
        _ => return None,
    };
    let new_f = subst_var(f, old, new_name);
    let new_binding = match parse_range(binding) {
        Some((var, a, b)) => {
            let vname = match var {
                Term::Var(n) => n.as_str(),
                _ => old,
            };
            if vname != old {
                return None;
            }
            Term::Call(
                "eq".to_owned(),
                vec![
                    Term::Var(new_name.to_owned()),
                    Term::Call(
                        "..".to_owned(),
                        vec![subst_var(a, old, new_name), subst_var(b, old, new_name)],
                    ),
                ],
            )
        }
        None => {
            let vname = match binding {
                Term::Var(n) => n.as_str(),
                _ => return None,
            };
            if vname != old {
                return None;
            }
            Term::Var(new_name.to_owned())
        }
    };
    let mut args = vec![new_f, new_binding];
    args.extend(opts.iter().cloned());
    Some(Term::Call("Int".to_owned(), args))
}

fn subst_var(term: &Term, from: &str, to: &str) -> Term {
    match term {
        Term::Var(n) if n == from => Term::Var(to.to_owned()),
        Term::Var(_) | Term::Num(_) | Term::Const(_) => term.clone(),
        Term::Op(op, items) => Term::Op(*op, items.iter().map(|i| subst_var(i, from, to)).collect()),
        Term::Call(name, items) => {
            Term::Call(name.clone(), items.iter().map(|i| subst_var(i, from, to)).collect())
        }
    }
}

fn is_one_term(term: &Term) -> bool {
    matches!(collapse(term).ok().flatten(), Some(Value::Exact(r)) if r.num == 1 && r.den == 1)
}
