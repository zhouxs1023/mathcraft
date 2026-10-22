//! The identities Maple's `simplify` applies on top of the printer's like-term
//! collection: the Pythagorean and double-angle relations for `sin`/`cos`,
//! `exp(ln(u)) = u`, `exp(a)*exp(b) = exp(a+b)`, and the ratio forms of `tan`
//! and `cot`.
//!
//! Only identities that hold without extra assumptions are used, so `sqrt(x^2)`
//! and `ln(exp(x))` are left alone.

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::simplify::collect_summands;
use crate::symbolic::value::Value;

/// `simplify(f)` — simplifies the children, folds the node, and repeats until a
/// pass changes nothing.
pub fn simplify(term: &Term) -> Term {
    let mut current = descend(term);
    for _ in 0..16 {
        let next = descend(&rewrite(&current));
        if next == current {
            return current;
        }
        current = next;
    }
    current
}

fn descend(term: &Term) -> Term {
    match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(simplify).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(simplify).collect()),
        _ => term.clone(),
    }
}

fn rewrite(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => rewrite_sum(term),
        Term::Op(OpKind::Mul, args) => rewrite_product(args),
        Term::Op(OpKind::Div, args) => rewrite_quotient(args),
        Term::Op(OpKind::Pow, args) => rewrite_power(args),
        Term::Call(name, args) => rewrite_call(name, args),
        _ => term.clone(),
    }
}

// ---------------------------------------------------------------------------
// Sums: Pythagorean and double-angle relations
// ---------------------------------------------------------------------------

fn rewrite_sum(node: &Term) -> Term {
    let mut items: Vec<(bool, Term)> = Vec::new();
    flatten_sum(node, true, &mut items);
    let mut used = vec![false; items.len()];
    let mut changed = false;

    // sin^2(u) + cos^2(u) = 1 (and the same with both signs flipped).
    for left in 0..items.len() {
        if used[left] {
            continue;
        }
        let Some((left_name, left_arg)) = trig_square(&items[left].1) else {
            continue;
        };
        for right in (left + 1)..items.len() {
            if used[right] {
                continue;
            }
            let Some((right_name, right_arg)) = trig_square(&items[right].1) else {
                continue;
            };
            if items[right].0 == items[left].0 && left_name != right_name && left_arg == right_arg {
                used[right] = true;
                let sign = items[left].0;
                items[left] = (sign, Term::Num(Value::from_int(1)));
                changed = true;
                break;
            }
        }
    }

    // 1 - sin^2(u) = cos^2(u) and 1 - cos^2(u) = sin^2(u).
    for left in 0..items.len() {
        if used[left] || !items[left].0 || !is_int(&items[left].1, 1) {
            continue;
        }
        for right in 0..items.len() {
            if used[right] || right == left || items[right].0 {
                continue;
            }
            let Some((name, argument)) = trig_square(&items[right].1) else {
                continue;
            };
            used[right] = true;
            let partner = if name == "sin" { "cos" } else { "sin" };
            items[left] = (true, square(call(partner, argument.clone())));
            changed = true;
            break;
        }
    }

    // cos^2(u) - sin^2(u) = cos(2u) and sin^2(u) - cos^2(u) = -cos(2u).
    for left in 0..items.len() {
        if used[left] {
            continue;
        }
        let Some((left_name, left_arg)) = trig_square(&items[left].1) else {
            continue;
        };
        for right in 0..items.len() {
            if used[right] || right == left || items[right].0 == items[left].0 {
                continue;
            }
            let Some((right_name, right_arg)) = trig_square(&items[right].1) else {
                continue;
            };
            if left_name == right_name || left_arg != right_arg {
                continue;
            }
            let cos_positive = if left_name == "cos" {
                items[left].0
            } else {
                items[right].0
            };
            used[right] = true;
            items[left] = (cos_positive, call("cos", double(left_arg.clone())));
            changed = true;
            break;
        }
    }

    if !changed {
        return node.clone();
    }
    let kept = items
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !used[*index])
        .map(|(_, item)| item)
        .collect();
    rebuild_sum(kept)
}

// ---------------------------------------------------------------------------
// Products: exponentials and the double-angle product
// ---------------------------------------------------------------------------

fn rewrite_product(args: &[Term]) -> Term {
    let mut factors: Vec<Term> = Vec::new();
    for arg in args {
        flatten_product(arg, &mut factors);
    }

    // exp(a)*exp(b)*... = exp(a+b+...).
    let exponents: Vec<Term> = factors.iter().filter_map(exp_arg).cloned().collect();
    let changed = if exponents.len() >= 2 {
        let rest: Vec<Term> = factors
            .iter()
            .filter(|factor| exp_arg(factor).is_none())
            .cloned()
            .collect();
        let argument = collect_summands(exponents);
        factors = rest;
        factors.push(if is_zero(&argument) {
            Term::Num(Value::from_int(1))
        } else {
            call("exp", argument)
        });
        true
    } else {
        false
    };

    // c*sin(u)*cos(u) = (c/2)*sin(2u).
    if let Some(rewritten) = double_angle(&factors) {
        return rewritten;
    }

    if changed {
        rebuild_product(factors)
    } else {
        Term::Op(OpKind::Mul, args.to_vec())
    }
}

fn double_angle(factors: &[Term]) -> Option<Term> {
    let mut sine: Option<&Term> = None;
    let mut cosine: Option<&Term> = None;
    let mut coefficient = Value::from_int(1);
    for factor in factors {
        if let Some(argument) = trig_arg(factor, "sin") {
            if sine.is_some() {
                return None;
            }
            sine = Some(argument);
        } else if let Some(argument) = trig_arg(factor, "cos") {
            if cosine.is_some() {
                return None;
            }
            cosine = Some(argument);
        } else if let Term::Num(value) = factor {
            coefficient = coefficient.mul(*value);
        } else {
            return None;
        }
    }
    let (sine, cosine) = (sine?, cosine?);
    if sine != cosine {
        return None;
    }
    let half = coefficient.div(Value::from_int(2));
    Some(scale(half, call("sin", double(sine.clone()))))
}

// ---------------------------------------------------------------------------
// Quotients: sin/cos = tan, cos/sin = cot, exp/exp = exp
// ---------------------------------------------------------------------------

fn rewrite_quotient(args: &[Term]) -> Term {
    if args.len() != 2 {
        return Term::Op(OpKind::Div, args.to_vec());
    }
    if let (Some(top), Some(bottom)) = (exp_arg(&args[0]), exp_arg(&args[1])) {
        let argument = subtract(top.clone(), bottom.clone());
        return if is_zero(&argument) {
            Term::Num(Value::from_int(1))
        } else {
            call("exp", argument)
        };
    }
    if let (Some(top), Some(bottom)) = (trig_arg(&args[0], "sin"), trig_arg(&args[1], "cos"))
        && top == bottom
    {
        return call("tan", top.clone());
    }
    if let (Some(top), Some(bottom)) = (trig_arg(&args[0], "cos"), trig_arg(&args[1], "sin"))
        && top == bottom
    {
        return call("cot", top.clone());
    }
    Term::Op(OpKind::Div, args.to_vec())
}

// ---------------------------------------------------------------------------
// Powers and calls
// ---------------------------------------------------------------------------

fn rewrite_power(args: &[Term]) -> Term {
    if args.len() == 2
        && is_int(&args[1], 2)
        && let Term::Call(name, inner) = &args[0]
        && inner.len() == 1
    {
        // |u|^2 = u^2 and sqrt(u)^2 = u.
        if name == "abs" {
            return square(inner[0].clone());
        }
        if name == "sqrt" {
            return inner[0].clone();
        }
    }
    Term::Op(OpKind::Pow, args.to_vec())
}

fn rewrite_call(name: &str, args: &[Term]) -> Term {
    if args.len() == 1 {
        // exp(ln(u)) = u.
        if name == "exp"
            && let Some(inner) = natural_log_arg(&args[0])
        {
            return inner.clone();
        }
        // abs(-u) = abs(u), and the parity of the trigonometric functions.
        if let Term::Op(OpKind::Neg, inner) = &args[0]
            && inner.len() == 1
        {
            let argument = inner[0].clone();
            match name {
                "abs" => return call("abs", argument),
                "sin" | "tan" | "sinh" | "tanh" => return negate(call(name, argument)),
                "cos" | "cosh" => return call(name, argument),
                _ => {}
            }
        }
    }
    Term::Call(name.to_owned(), args.to_vec())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn is_int(term: &Term, expected: i128) -> bool {
    matches!(term, Term::Num(value) if *value == Value::from_int(expected))
}

const fn is_zero(term: &Term) -> bool {
    matches!(term, Term::Num(value) if value.is_zero())
}

/// The argument of `sin(u)`, `cos(u)`, … when `term` is that call.
fn trig_arg<'a>(term: &'a Term, name: &str) -> Option<&'a Term> {
    if let Term::Call(call_name, args) = term
        && call_name == name
        && args.len() == 1
    {
        return Some(&args[0]);
    }
    None
}

/// `(name, argument)` for `sin(u)^2` or `cos(u)^2`.
fn trig_square(term: &Term) -> Option<(&str, &Term)> {
    let Term::Op(OpKind::Pow, args) = term else {
        return None;
    };
    if args.len() != 2 || !is_int(&args[1], 2) {
        return None;
    }
    let Term::Call(name, inner) = &args[0] else {
        return None;
    };
    if inner.len() != 1 {
        return None;
    }
    match name.as_str() {
        "sin" => Some(("sin", &inner[0])),
        "cos" => Some(("cos", &inner[0])),
        _ => None,
    }
}

fn exp_arg(term: &Term) -> Option<&Term> {
    if let Term::Call(name, args) = term
        && name == "exp"
        && args.len() == 1
    {
        return args.first();
    }
    None
}

fn natural_log_arg(term: &Term) -> Option<&Term> {
    if let Term::Call(name, args) = term
        && (name == "ln" || name == "log")
        && args.len() == 1
    {
        return Some(&args[0]);
    }
    None
}

fn call(name: &str, argument: Term) -> Term {
    Term::Call(name.to_owned(), vec![argument])
}

fn square(term: Term) -> Term {
    power(term, Term::Num(Value::from_int(2)))
}

fn power(base: Term, exponent: Term) -> Term {
    Term::Op(OpKind::Pow, vec![base, exponent])
}

fn double(term: Term) -> Term {
    Term::Op(OpKind::Mul, vec![Term::Num(Value::from_int(2)), term])
}

fn negate(term: Term) -> Term {
    Term::Op(OpKind::Neg, vec![term])
}

fn scale(coefficient: Value, term: Term) -> Term {
    if coefficient == Value::from_int(1) {
        term
    } else if coefficient == Value::from_int(-1) {
        negate(term)
    } else {
        Term::Op(OpKind::Mul, vec![Term::Num(coefficient), term])
    }
}

fn subtract(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Sub, vec![left, right])
}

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

fn rebuild_sum(items: Vec<(bool, Term)>) -> Term {
    let mut accumulator: Option<Term> = None;
    for (positive, term) in items {
        accumulator = Some(match accumulator {
            None if positive => term,
            None => negate(term),
            Some(previous) if positive => Term::Op(OpKind::Add, vec![previous, term]),
            Some(previous) => subtract(previous, term),
        });
    }
    accumulator.unwrap_or(Term::Num(Value::from_int(0)))
}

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
