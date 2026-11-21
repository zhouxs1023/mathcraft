//! Collecting a polynomial by powers of indeterminates: `collect`.
//!
//! [`collect`] rewrites an expression as a sum of coefficients times powers of
//! one or more indeterminates, in Maple's collected form. The result is wrapped
//! in the marker `collect(content)` so the printer keeps coefficients factored,
//! for example `x^2+(a+1)*x`, instead of distributing them back.
//!
//! Supports:
//! - single indeterminate (name or unevaluated function call)
//! - list of indeterminates in recursive or distributed form
//! - set of indeterminates in distributed form
//! - optional coefficient function (`normal`, `simplify`, `factor`, `expand`)
//! - rational powers (including negative/fractional) of the indeterminate

use std::cmp::Ordering;

use crate::dag::symbol::OpKind;
use crate::symbolic::expand;
use crate::symbolic::pipeline::Term;
use crate::symbolic::simplify::is_negative;
use crate::symbolic::value::{Rat, Value};

/// The name the user types, and the label of the marker a collected term
/// carries. A one-argument `collect(content)` is the marker produced by
/// collection, so it never re-enters the command path.
pub const NAME: &str = "collect";

/// The collected content of a `collect(...)` marker, or `None` when `term` is
/// not one. Nested markers are unwrapped all the way down.
#[must_use]
pub fn collected(term: &Term) -> Option<&Term> {
    match term {
        Term::Call(name, args) if name == NAME && args.len() == 1 => {
            let inner = args.first()?;
            Some(collected(inner).unwrap_or(inner))
        }
        _ => None,
    }
}

/// How `collect` orders coefficients across multiple indeterminates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectForm {
    /// Collect indeterminates one at a time, nesting coefficients.
    Recursive,
    /// Collect by monomials in all indeterminates at once.
    Distributed,
}

/// `collect(p, x)`: `p` gathered by powers of `x` (recursive, no function).
#[must_use]
pub fn collect(p: &Term, var: &str) -> Term {
    let indet = Term::Var(var.to_owned());
    collect_with(p, &[indet], CollectForm::Recursive, |c| c)
}

/// Collect `p` by `indeterminates` in `form`, applying `func` to each
/// coefficient.
#[must_use]
pub fn collect_with<F>(p: &Term, indeterminates: &[Term], form: CollectForm, func: F) -> Term
where
    F: Fn(Term) -> Term,
{
    let expanded = expand::expand(p);
    let content = expand::expanded(&expanded).unwrap_or(&expanded).clone();
    let collected = match form {
        CollectForm::Recursive => collect_recursive(&content, indeterminates, &func),
        CollectForm::Distributed => collect_distributed(&content, indeterminates, &func),
    };
    Term::Call(NAME.to_owned(), vec![collected])
}

fn strip_markers(term: &Term) -> Term {
    if let Some(inner) = expand::expanded(term) {
        return strip_markers(inner);
    }
    if let Some(inner) = collected(term) {
        return strip_markers(inner);
    }
    match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(strip_markers).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(strip_markers).collect()),
        _ => term.clone(),
    }
}

fn collect_recursive<F>(term: &Term, indeterminates: &[Term], func: &F) -> Term
where
    F: Fn(Term) -> Term,
{
    let Some((indet, rest)) = indeterminates.split_first() else {
        return func(term.clone());
    };
    let term = strip_markers(term);
    let indet = strip_markers(indet);
    let grouped = collect_one(&term, &indet);
    let mut flat: Vec<Term> = Vec::new();
    for (power, coefficients) in grouped {
        let coeff = sum_terms(&coefficients);
        let coeff = if rest.is_empty() {
            func(coeff)
        } else {
            collect_recursive(&coeff, rest, func)
        };
        emit_term(&mut flat, &coeff, &indet, &power);
    }
    sum_terms(&flat)
}

fn collect_distributed<F>(term: &Term, indeterminates: &[Term], func: &F) -> Term
where
    F: Fn(Term) -> Term,
{
    if indeterminates.is_empty() {
        return func(term.clone());
    }
    let term = strip_markers(term);
    let indeterminates: Vec<Term> = indeterminates.iter().map(strip_markers).collect();
    let mut summands: Vec<Term> = Vec::new();
    flatten(&term, true, &mut summands);

    let mut groups: Vec<(Vec<Rat>, Vec<Term>)> = Vec::new();
    for summand in &summands {
        let mut coeff_factors: Vec<Term> = Vec::new();
        let mut powers = vec![Rat::from_int(0); indeterminates.len()];
        collect_factors(summand, &indeterminates, &mut powers, &mut coeff_factors);
        if let Some((_, coeffs)) = groups.iter_mut().find(|(p, _)| *p == powers) {
            coeffs.push(product(coeff_factors));
        } else {
            groups.push((powers, vec![product(coeff_factors)]));
        }
    }

    let mut items: Vec<(Vec<Rat>, Term)> = groups
        .into_iter()
        .map(|(powers, coeffs)| (powers, func(sum_terms(&coeffs))))
        .filter(|(_, coeff)| !is_zero_like(coeff))
        .collect();
    items.sort_by(|(a, _), (b, _)| cmp_power_vec(a, b));

    let mut flat: Vec<Term> = Vec::new();
    for (powers, coeff) in items {
        emit_distributed_term(&mut flat, &coeff, &indeterminates, &powers);
    }
    sum_terms(&flat)
}

fn cmp_rat(a: Rat, b: Rat) -> Ordering {
    let left = (a.num as i128) * (b.den as i128);
    let right = (b.num as i128) * (a.den as i128);
    left.cmp(&right)
}

fn cmp_power_vec(a: &[Rat], b: &[Rat]) -> Ordering {
    let da = total_degree(a);
    let db = total_degree(b);
    db.partial_cmp(&da)
        .unwrap_or(Ordering::Equal)
        .then_with(|| {
            for (x, y) in a.iter().zip(b.iter()) {
                let ord = cmp_rat(*y, *x);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        })
}

fn total_degree(powers: &[Rat]) -> f64 {
    powers.iter().map(|p| p.to_f64()).sum()
}

fn collect_one(term: &Term, indet: &Term) -> Vec<(Rat, Vec<Term>)> {
    let mut summands: Vec<Term> = Vec::new();
    flatten(term, true, &mut summands);
    let mut groups: Vec<(Rat, Vec<Term>)> = Vec::new();
    for summand in &summands {
        let (power, coeff) = degree_and_coeff(summand, indet);
    
        if let Some((_, coeffs)) = groups.iter_mut().find(|(p, _)| *p == power) {
            coeffs.push(coeff);
        } else {
            groups.push((power, vec![coeff]));
        }
    }
    groups.sort_by(|(a, _), (b, _)| cmp_rat(*b, *a));
    groups
}

fn collect_factors(term: &Term, indeterminates: &[Term], powers: &mut [Rat], coeff: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            coeff.push(Term::Num(Value::from_int(-1)));
            if let Some(inner) = args.first() {
                collect_factors(inner, indeterminates, powers, coeff);
            }
        }
        Term::Op(OpKind::Mul, factors) => {
            for factor in factors {
                collect_factors(factor, indeterminates, powers, coeff);
            }
        }
        _ => {
            if let Some((idx, power)) = match_indeterminate_power(term, indeterminates) {
                if let Some(slot) = powers.get_mut(idx) {
                    if let Some(sum) = slot.add(power) {
                        *slot = sum;
                    } else {
                        coeff.push(term.clone());
                    }
                }
            } else {
                coeff.push(term.clone());
            }
        }
    }
}

fn match_indeterminate_power(term: &Term, indeterminates: &[Term]) -> Option<(usize, Rat)> {
    for (idx, indet) in indeterminates.iter().enumerate() {
        if let Some(p) = indet_power(term, indet) {
            return Some((idx, p));
        }
    }
    None
}

/// Returns the rational power if `term` is `indet^p`, else None.
fn indet_power(term: &Term, indet: &Term) -> Option<Rat> {
    if term_eq(term, indet) {
        return Some(Rat::from_int(1));
    }
    match term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = args.first()?;
            let exp = args.get(1)?;
            if term_eq(base, indet) {
                return exact_rat(exp);
            }
            // exp(f(x))^p vs exp(k*f(x)) as indeterminate exp(f(x))
            if let (Term::Call(fname, fargs), Term::Call(iname, iargs)) = (base, indet) {
                if fname == "exp" && iname == "exp" && fargs.len() == 1 && iargs.len() == 1 {
                    if let Some(scale) = exp_arg_scale(&fargs[0], &iargs[0]) {
                        let p = exact_rat(exp)?;
                        return p.mul(scale);
                    }
                }
            }
            None
        }
        Term::Call(fname, fargs) if fname == "exp" => {
            if let Term::Call(iname, iargs) = indet {
                if iname == "exp" && fargs.len() == 1 && iargs.len() == 1 {
                    return exp_arg_scale(&fargs[0], &iargs[0]);
                }
            }
            None
        }
        _ => None,
    }
}

/// For `exp(arg)` vs indeterminate `exp(base_arg)`, return rational scale k if arg == k*base_arg.
fn exp_arg_scale(arg: &Term, base_arg: &Term) -> Option<Rat> {
    if term_eq(arg, base_arg) {
        return Some(Rat::from_int(1));
    }
    match arg {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let inner = args.first()?;
            return exp_arg_scale(inner, base_arg)?.neg();
        }
        Term::Op(OpKind::Mul, factors) => {
            let mut scale = Rat::from_int(1);
            let mut rest: Vec<Term> = Vec::new();
            for f in factors {
                if let Some(r) = exact_rat(f) {
                    scale = scale.mul(r)?;
                } else {
                    rest.push(f.clone());
                }
            }
            let rest_term = if rest.len() == 1 {
                rest.into_iter().next().unwrap()
            } else {
                Term::Op(OpKind::Mul, rest)
            };
            if term_eq(&rest_term, base_arg) {
                return Some(scale);
            }
        }
        _ => {}
    }
    None
}

fn exact_rat(term: &Term) -> Option<Rat> {
    match term {
        Term::Num(Value::Exact(r)) => Some(*r),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => exact_rat(args.first()?)?.neg(),
        _ => None,
    }
}

fn term_eq(a: &Term, b: &Term) -> bool {
    if a == b {
        return true;
    }
    crate::symbolic::render::render(a, 10) == crate::symbolic::render::render(b, 10)
}

/// Splits a sum into its signed summands, with the sign folded into each one.
fn flatten(term: &Term, positive: bool, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            flatten(&args[0], positive, out);
            flatten(&args[1], !positive, out);
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            if let Some(arg) = args.first() {
                flatten(arg, !positive, out);
            }
        }
        _ => out.push(if positive { term.clone() } else { negate(term) }),
    }
}

/// Degree of `term` in `indet`, and coefficient with that power removed.
fn degree_and_coeff(term: &Term, indet: &Term) -> (Rat, Term) {
    match term {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let (degree, coeff) = args
                .first()
                .map_or((Rat::from_int(0), Term::Num(Value::from_int(0))), |inner| {
                    degree_and_coeff(inner, indet)
                });
            (degree, negate(&coeff))
        }
        Term::Op(OpKind::Mul, factors) => {
            let mut degree = Rat::from_int(0);
            let mut rest: Vec<Term> = Vec::new();
            for factor in factors {
                match indet_power(factor, indet) {
                    Some(power) => {
                        degree = degree.add(power).unwrap_or(degree);
                    }
                    None => rest.push(factor.clone()),
                }
            }
            (degree, product(rest))
        }
        _ => indet_power(term, indet).map_or_else(
            || (Rat::from_int(0), term.clone()),
            |power| (power, Term::Num(Value::from_int(1))),
        ),
    }
}

/// The product of `factors`: `1` when empty, the single factor when there is
/// one, otherwise a `*` node. Factors equal to `1` are dropped.
fn product(factors: Vec<Term>) -> Term {
    let factors: Vec<Term> = factors
        .into_iter()
        .filter(|factor| !is_one(factor))
        .collect();
    match factors.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => factors.into_iter().next().unwrap(),
        _ => Term::Op(OpKind::Mul, factors),
    }
}

fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(value) if *value == Value::from_int(1))
}

fn is_zero_like(term: &Term) -> bool {
    match term {
        Term::Num(value) => value.is_zero(),
        _ => crate::symbolic::render::render(term, 10) == "0",
    }
}

fn emit_term(flat: &mut Vec<Term>, coeff: &Term, indet: &Term, power: &Rat) {
    if is_zero_like(coeff) {
        return;
    }
    if power.num == 0 {
        flatten(coeff, true, flat);
        return;
    }
    let power_term = power_of_indet(indet, power);
    match coeff {
        Term::Num(value) if *value == Value::from_int(1) => flat.push(power_term),
        Term::Num(value) if *value == Value::from_int(-1) => {
            flat.push(Term::Op(OpKind::Neg, vec![power_term]))
        }
        _ => {
            let mut factors = Vec::new();
            // Keep coefficient as a single factor to preserve collect's factored form.
            factors.push(coeff.clone());
            factors.push(power_term);
            flat.push(Term::Op(OpKind::Mul, factors));
        }
    }
}

fn emit_distributed_term(flat: &mut Vec<Term>, coeff: &Term, indets: &[Term], powers: &[Rat]) {
    if is_zero_like(coeff) {
        return;
    }
    let mut factors: Vec<Term> = Vec::new();
    let mut has_power = false;
    for (indet, power) in indets.iter().zip(powers.iter()) {
        if power.num != 0 {
            has_power = true;
            factors.push(power_of_indet(indet, power));
        }
    }
    if !has_power {
        flatten(coeff, true, flat);
        return;
    }

    match coeff {
        Term::Num(value) if *value == Value::from_int(1) => {
            flat.push(product(factors));
        }
        Term::Num(value) if *value == Value::from_int(-1) => {
            flat.push(Term::Op(OpKind::Neg, vec![product(factors)]));
        }
        _ => {
            let mut all = vec![coeff.clone()];
            all.extend(factors);
            flat.push(Term::Op(OpKind::Mul, all));
        }
    }
}

fn power_of_indet(indet: &Term, power: &Rat) -> Term {
    if power.num == 1 && power.den == 1 {
        return indet.clone();
    }
    let exp = rat_to_term(*power);
    Term::Op(OpKind::Pow, vec![indet.clone(), exp])
}

fn rat_to_term(r: Rat) -> Term {
    Term::Num(Value::Exact(r))
}

/// The sum of the given terms, signs written as `-` instead of `+(-…)`.
fn sum_terms(terms: &[Term]) -> Term {
    let mut acc: Option<Term> = None;
    for term in terms {
        if is_zero_like(term) {
            continue;
        }
        let (positive, magnitude) = split_sign(term);
        acc = Some(match acc {
            None => {
                if positive {
                    magnitude
                } else {
                    Term::Op(OpKind::Neg, vec![magnitude])
                }
            }
            Some(previous) => {
                if positive {
                    Term::Op(OpKind::Add, vec![previous, magnitude])
                } else {
                    Term::Op(OpKind::Sub, vec![previous, magnitude])
                }
            }
        });
    }
    acc.unwrap_or(Term::Num(Value::from_int(0)))
}

/// Peels a leading sign off a term.
fn split_sign(term: &Term) -> (bool, Term) {
    match term {
        Term::Num(value) if is_negative(value) => (false, Term::Num(value.neg())),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => (
            false,
            args.first()
                .cloned()
                .unwrap_or(Term::Num(Value::from_int(1))),
        ),
        Term::Op(OpKind::Mul, factors) => {
            let mut factors = factors.clone();
            if let Some(Term::Num(value)) = factors.first()
                && is_negative(value)
            {
                let magnitude = value.neg();
                if magnitude == Value::from_int(1) {
                    factors.remove(0);
                } else {
                    factors[0] = Term::Num(magnitude);
                }
                return (false, product(factors));
            }
            (true, Term::Op(OpKind::Mul, factors))
        }
        _ => (true, term.clone()),
    }
}

/// `term` with its sign flipped.
fn negate(term: &Term) -> Term {
    match term {
        Term::Num(value) => Term::Num(value.neg()),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => args
            .first()
            .cloned()
            .unwrap_or(Term::Num(Value::from_int(1))),
        _ => Term::Op(OpKind::Neg, vec![term.clone()]),
    }
}
