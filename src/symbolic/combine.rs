//! Maple's `combine`: the inverse of `expand`, gathering a sum of logarithms
//! into one logarithm, a product of exponentials into one exponential, and a
//! product of sines and cosines into a sum through the product-to-sum
//! identities.

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

/// `combine(f)` — folds each node's special products and sums, children first
/// so a nested `ln` inside a product still combines.
pub fn combine(term: &Term) -> Term {
    let term = match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(combine).collect()),
        Term::Call(func, args) => Term::Call(func.clone(), args.iter().map(combine).collect()),
        _ => term.clone(),
    };
    match &term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => fold_logs(&term),
        Term::Op(OpKind::Mul, args) => fold_product(args),
        Term::Op(OpKind::Div, args) => fold_quotient(args),
        Term::Op(OpKind::Pow, args) => fold_power(args),
        Term::Call(name, args) if name == "ln" && args.len() == 1 => fold_ln_call(args),
        _ => term,
    }
}

// ---------------------------------------------------------------------------
// Power and call folds: exp(a)^c = exp(a*c), ln(exp(u)) = u
// ---------------------------------------------------------------------------

fn fold_power(args: &[Term]) -> Term {
    // exp(a)^c -> exp(a*c) for a numeric c.
    if let Some(argument) = as_exp(&args[0])
        && let Term::Num(value) = &args[1]
    {
        let powered = mul_num(argument.clone(), *value);
        return Term::Call("exp".to_owned(), vec![powered]);
    }
    Term::Op(OpKind::Pow, args.to_vec())
}

fn fold_ln_call(args: &[Term]) -> Term {
    // ln(exp(u)) -> u.
    if let Some(inner) = as_exp(&args[0]) {
        return inner.clone();
    }
    Term::Call("ln".to_owned(), args.to_vec())
}

// ---------------------------------------------------------------------------
// Logarithms: ln(a)+ln(b) = ln(a*b), ln(a)-ln(b) = ln(a/b)
// ---------------------------------------------------------------------------

/// The base a logarithm carries: natural (`ln` or one-argument `log`), or an
/// explicit base (`log[b](x)`).
enum Base<'a> {
    Natural,
    Explicit(&'a Term),
}

/// Reads `ln(u)`, `log(u)` and `log[b](u)` as a logarithm of `u`.
fn as_log(term: &Term) -> Option<(Base<'_>, &Term)> {
    match term {
        Term::Call(name, args) if name == "ln" && args.len() == 1 => {
            Some((Base::Natural, &args[0]))
        }
        Term::Call(name, args) if name == "log" && args.len() == 1 => {
            Some((Base::Natural, &args[0]))
        }
        Term::Call(name, args) if name == "log" && args.len() == 2 => {
            Some((Base::Explicit(&args[0]), &args[1]))
        }
        _ => None,
    }
}

fn same_base(left: &Base<'_>, right: &Base<'_>) -> bool {
    match (left, right) {
        (Base::Natural, Base::Natural) => true,
        (Base::Explicit(a), Base::Explicit(b)) => term_eq(a, b),
        _ => false,
    }
}

fn fold_logs(node: &Term) -> Term {
    let mut summands: Vec<(bool, Term)> = Vec::new();
    flatten_sum(node, true, &mut summands);

    let mut result: Vec<(bool, Term)> = Vec::new();
    let mut used = vec![false; summands.len()];
    let mut combined_any = false;
    for index in 0..summands.len() {
        if used[index] {
            continue;
        }
        let (sign, term) = &summands[index];
        let Some((base, _)) = as_log(term) else {
            result.push((*sign, term.clone()));
            continue;
        };

        let mut numerator: Vec<Term> = Vec::new();
        let mut denominator: Vec<Term> = Vec::new();
        for (other, (other_sign, other_term)) in summands.iter().enumerate().skip(index) {
            if used[other] {
                continue;
            }
            let Some((other_base, argument)) = as_log(other_term) else {
                continue;
            };
            if same_base(&base, &other_base) {
                used[other] = true;
                if *other_sign {
                    numerator.push(argument.clone());
                } else {
                    denominator.push(argument.clone());
                }
            }
        }

        if numerator.len() + denominator.len() == 1 {
            // A lone logarithm has nothing to gather with.
            result.push((*sign, term.clone()));
            continue;
        }
        combined_any = true;
        // All the logs subtracted: `-ln(x)-ln(y)` is `-ln(x*y)`.
        if numerator.is_empty() {
            result.push((false, build_log(&base, denominator, Vec::new())));
        } else {
            result.push((true, build_log(&base, numerator, denominator)));
        }
    }

    if combined_any {
        rebuild_sum(result)
    } else {
        node.clone()
    }
}

fn build_log(base: &Base<'_>, numerator: Vec<Term>, denominator: Vec<Term>) -> Term {
    let top = rebuild_product(numerator);
    let argument = if denominator.is_empty() {
        top
    } else {
        div(top, rebuild_product(denominator))
    };
    match base {
        Base::Natural => Term::Call("ln".to_owned(), vec![argument]),
        Base::Explicit(base) => Term::Call("log".to_owned(), vec![(*base).clone(), argument]),
    }
}

// ---------------------------------------------------------------------------
// Exponentials: exp(a)*exp(b) = exp(a+b), exp(a)/exp(b) = exp(a-b)
// ---------------------------------------------------------------------------

fn as_exp(term: &Term) -> Option<&Term> {
    match term {
        Term::Call(name, args) if name == "exp" && args.len() == 1 => Some(&args[0]),
        _ => None,
    }
}

fn fold_product(args: &[Term]) -> Term {
    let mut factors: Vec<Term> = Vec::new();
    for arg in args {
        flatten_product(arg, &mut factors);
    }

    // exp(a)*exp(b)*... -> exp(a+b+...)
    let exponents: Vec<Term> = factors.iter().filter_map(as_exp).cloned().collect();
    if exponents.len() >= 2 {
        let rest: Vec<Term> = factors
            .iter()
            .filter(|factor| as_exp(factor).is_none())
            .cloned()
            .collect();
        let argument = rebuild_sum(exponents.into_iter().map(|e| (true, e)).collect());
        let mut out = rest;
        out.push(Term::Call("exp".to_owned(), vec![argument]));
        return rebuild_product(out);
    }

    // c*ln(u) -> ln(u^c) for a numeric c.
    if factors
        .iter()
        .filter(|factor| as_log(factor).is_some())
        .count()
        == 1
    {
        let mut coefficient = Value::from_int(1);
        let mut numeric = true;
        for factor in &factors {
            if as_log(factor).is_some() {
                continue;
            }
            if let Term::Num(value) = factor {
                coefficient = coefficient.mul(*value);
            } else {
                numeric = false;
                break;
            }
        }
        if numeric && let Some((base, argument)) = factors.iter().find_map(as_log) {
            let powered = Term::Op(OpKind::Pow, vec![argument.clone(), Term::Num(coefficient)]);
            return build_log(&base, vec![powered], Vec::new());
        }
    }

    if let Some(sum) = trig_product(&factors) {
        return sum;
    }

    // sqrt(a)*sqrt(b)*... -> sqrt(a*b*...) when at least two roots meet.
    let roots: Vec<Term> = factors.iter().filter_map(sqrt_arg).cloned().collect();
    if roots.len() >= 2 {
        let rest: Vec<Term> = factors
            .iter()
            .filter(|factor| sqrt_arg(factor).is_none())
            .cloned()
            .collect();
        let mut out = rest;
        out.push(Term::Call("sqrt".to_owned(), vec![rebuild_product(roots)]));
        return rebuild_product(out);
    }

    rebuild_product(factors)
}

fn fold_quotient(args: &[Term]) -> Term {
    if args.len() != 2 {
        return Term::Op(OpKind::Div, args.to_vec());
    }
    if let (Some(top), Some(bottom)) = (as_exp(&args[0]), as_exp(&args[1])) {
        let argument = sub(top.clone(), bottom.clone());
        return Term::Call("exp".to_owned(), vec![argument]);
    }
    // sqrt(a)/sqrt(b) -> sqrt(a/b).
    if let (Some(top), Some(bottom)) = (sqrt_arg(&args[0]), sqrt_arg(&args[1])) {
        let ratio = div(top.clone(), bottom.clone());
        return Term::Call("sqrt".to_owned(), vec![ratio]);
    }
    Term::Op(OpKind::Div, args.to_vec())
}

fn sqrt_arg(term: &Term) -> Option<&Term> {
    match term {
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => Some(&args[0]),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Trigonometry: product-to-sum
// ---------------------------------------------------------------------------

/// `(name, argument)` for `sin(u)` and `cos(u)`.
fn as_trig(term: &Term) -> Option<(&str, &Term)> {
    match term {
        Term::Call(name, args) if args.len() == 1 && (name == "sin" || name == "cos") => {
            Some((name, &args[0]))
        }
        _ => None,
    }
}

fn trig_product(factors: &[Term]) -> Option<Term> {
    let mut coefficient = Value::from_int(1);
    let mut trig_factors: Vec<&Term> = Vec::new();
    for factor in factors {
        if let Term::Num(value) = factor {
            coefficient = coefficient.mul(*value);
        } else if as_trig(factor).is_some() {
            trig_factors.push(factor);
        } else {
            return None;
        }
    }
    if trig_factors.len() != 2 {
        return None;
    }
    let (left_name, left_arg) = as_trig(trig_factors[0])?;
    let (right_name, right_arg) = as_trig(trig_factors[1])?;
    let a = left_arg.clone();
    let b = right_arg.clone();
    let sum = add(a.clone(), b.clone());
    let difference = sub(a, b);
    // The coefficient lands on each half so the sum stays flat:
    // 2*sin(x)*cos(y) -> sin(x+y)+sin(x-y), not 2*(.../2+.../2).
    let half_coef = coefficient.div(Value::from_int(2));
    let term = match (left_name, right_name) {
        ("sin", "sin") => sub(
            scale(half_coef, cos(difference)),
            scale(half_coef, cos(sum)),
        ),
        ("cos", "cos") => add(
            scale(half_coef, cos(difference)),
            scale(half_coef, cos(sum)),
        ),
        ("sin", "cos") => add(
            scale(half_coef, sin(sum)),
            scale(half_coef, sin(difference)),
        ),
        ("cos", "sin") => sub(
            scale(half_coef, sin(sum)),
            scale(half_coef, sin(difference)),
        ),
        _ => return None,
    };
    Some(term)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn cos(argument: Term) -> Term {
    Term::Call("cos".to_owned(), vec![argument])
}

fn sin(argument: Term) -> Term {
    Term::Call("sin".to_owned(), vec![argument])
}

fn add(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Add, vec![left, right])
}

fn sub(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Sub, vec![left, right])
}

fn div(numerator: Term, denominator: Term) -> Term {
    Term::Op(OpKind::Div, vec![numerator, denominator])
}

/// `term * coefficient`, folding a product of numbers into one number.
fn mul_num(term: Term, coefficient: Value) -> Term {
    if coefficient == Value::from_int(1) {
        term
    } else {
        Term::Op(OpKind::Mul, vec![Term::Num(coefficient), term])
    }
}

/// `coefficient * term`, dropping a unit coefficient.
fn scale(coefficient: Value, term: Term) -> Term {
    if coefficient == Value::from_int(1) {
        term
    } else {
        Term::Op(OpKind::Mul, vec![Term::Num(coefficient), term])
    }
}

/// Flattens a nested sum into signed summands.
fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten_sum(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) => {
            for (index, arg) in args.iter().enumerate() {
                flatten_sum(arg, positive != (index > 0), out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            if let Some(arg) = args.first() {
                flatten_sum(arg, !positive, out);
            }
        }
        _ => out.push((positive, term.clone())),
    }
}

/// Flattens a nested product into its factors.
fn flatten_product(term: &Term, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Mul, args) => {
            for arg in args {
                flatten_product(arg, out);
            }
        }
        _ => out.push(term.clone()),
    }
}

/// Rebuilds a term from signed summands.
fn rebuild_sum(items: Vec<(bool, Term)>) -> Term {
    let mut accumulator: Option<Term> = None;
    for (positive, term) in items {
        accumulator = Some(match accumulator {
            None if positive => term,
            None => Term::Op(OpKind::Neg, vec![term]),
            Some(previous) if positive => add(previous, term),
            Some(previous) => sub(previous, term),
        });
    }
    accumulator.unwrap_or(Term::Num(Value::from_int(0)))
}

/// Rebuilds a product from its factors, dropping `1` and collapsing a lone
/// factor.
fn rebuild_product(factors: Vec<Term>) -> Term {
    let factors: Vec<Term> = factors
        .into_iter()
        .filter(|factor| !matches!(factor, Term::Num(value) if *value == Value::from_int(1)))
        .collect();
    match factors.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => factors.into_iter().next().unwrap(),
        _ => Term::Op(OpKind::Mul, factors),
    }
}

/// Structural equality, so two written bases (`log[2]`, `log[a+b]`) group only
/// when they are the same term.
fn term_eq(left: &Term, right: &Term) -> bool {
    match (left, right) {
        (Term::Num(a), Term::Num(b)) => a == b,
        (Term::Const(a), Term::Const(b)) => a == b,
        (Term::Var(a), Term::Var(b)) => a == b,
        (Term::Op(a_op, a_args), Term::Op(b_op, b_args)) => {
            a_op == b_op && terms_eq(a_args, b_args)
        }
        (Term::Call(a_name, a_args), Term::Call(b_name, b_args)) => {
            a_name == b_name && terms_eq(a_args, b_args)
        }
        _ => false,
    }
}

fn terms_eq(left: &[Term], right: &[Term]) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(a, b)| term_eq(a, b))
}

// ---------------------------------------------------------------------------
// combine(expr, conjugate)
// ---------------------------------------------------------------------------

/// `combine(expr, conjugate)` — folds products, sums and powers of conjugates
/// into a single conjugate where the argument is real-free in the obvious way.
/// This is a structural rewrite: `conjugate(x)*conjugate(y)` -> `conjugate(x*y)`.
pub fn combine_conjugate(term: &Term) -> Term {
    let term = match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(combine_conjugate).collect()),
        Term::Call(func, args) => Term::Call(func.clone(), args.iter().map(combine_conjugate).collect()),
        _ => term.clone(),
    };
    fold_conjugate(&term).unwrap_or(term)
}

fn fold_conjugate(term: &Term) -> Option<Term> {
    match term {
        Term::Op(OpKind::Mul, args) => {
            let mut inner = Vec::with_capacity(args.len());
            for arg in args {
                let Term::Call(name, conj_args) = arg else { return None; };
                if name != "conjugate" || conj_args.len() != 1 {
                    return None;
                }
                inner.push(conj_args[0].clone());
            }
            Some(Term::Call(
                "conjugate".to_owned(),
                vec![Term::Op(OpKind::Mul, inner)],
            ))
        }
        Term::Op(OpKind::Add, args) => {
            let mut inner = Vec::with_capacity(args.len());
            for arg in args {
                let Term::Call(name, conj_args) = arg else { return None; };
                if name != "conjugate" || conj_args.len() != 1 {
                    return None;
                }
                inner.push(conj_args[0].clone());
            }
            Some(Term::Call(
                "conjugate".to_owned(),
                vec![Term::Op(OpKind::Add, inner)],
            ))
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let Term::Call(name, conj_args) = &args[0] else { return None; };
            if name != "conjugate" || conj_args.len() != 1 {
                return None;
            }
            Some(Term::Call(
                "conjugate".to_owned(),
                vec![Term::Op(
                    OpKind::Pow,
                    vec![conj_args[0].clone(), args[1].clone()],
                )],
            ))
        }
        _ => None,
    }
}
