//! The identities Maple's `simplify` applies on top of the printer's like-term
//! collection: the Pythagorean and double-angle relations for `sin`/`cos` and
//! for `sinh`/`cosh`, the `1+tan^2 = sec^2` and `1+cot^2 = csc^2` relations,
//! `exp(ln(u)) = u`, `exp(a)*exp(b) = exp(a+b)`, the ratio forms of `tan`
//! and `cot`, the folding of a sum of logarithms into one, and the root rules
//! `sqrt(u)*sqrt(u) = u`, `(u^(1/n))^n = u`, and `u^a*u^b = u^(a+b)` for exact
//! rational exponents.
//!
//! Only identities that hold without extra assumptions are used, so `sqrt(x^2)`
//! and `ln(exp(x))` are left alone.

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::simplify::collect_summands;
use crate::symbolic::value::{Rat, Value};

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

    // cosh^2(u) - sinh^2(u) = 1 (and the flipped signs).
    for left in 0..items.len() {
        if used[left] {
            continue;
        }
        let Some((left_name, left_arg)) = hyper_square(&items[left].1) else {
            continue;
        };
        for right in (left + 1)..items.len() {
            if used[right] {
                continue;
            }
            let Some((right_name, right_arg)) = hyper_square(&items[right].1) else {
                continue;
            };
            if left_name == right_name || left_arg != right_arg {
                continue;
            }
            let cosh_positive = if left_name == "cosh" {
                items[left].0
            } else {
                items[right].0
            };
            let sinh_positive = if left_name == "sinh" {
                items[left].0
            } else {
                items[right].0
            };
            if cosh_positive == sinh_positive {
                continue;
            }
            used[right] = true;
            items[left] = (cosh_positive, Term::Num(Value::from_int(1)));
            changed = true;
            break;
        }
    }

    // cosh^2(u) + sinh^2(u) = cosh(2u).
    for left in 0..items.len() {
        if used[left] {
            continue;
        }
        let Some((left_name, left_arg)) = hyper_square(&items[left].1) else {
            continue;
        };
        for right in (left + 1)..items.len() {
            if used[right] || items[right].0 != items[left].0 {
                continue;
            }
            let Some((right_name, right_arg)) = hyper_square(&items[right].1) else {
                continue;
            };
            if left_name == right_name || left_arg != right_arg {
                continue;
            }
            used[right] = true;
            items[left] = (items[left].0, call("cosh", double(left_arg.clone())));
            changed = true;
            break;
        }
    }

    // 1 + tan^2(u) = sec^2(u) and 1 + cot^2(u) = csc^2(u).
    for left in 0..items.len() {
        if used[left] || !is_int(&items[left].1, 1) {
            continue;
        }
        for right in (left + 1)..items.len() {
            if used[right] || items[right].0 != items[left].0 {
                continue;
            }
            let Some((name, argument)) = tan_square(&items[right].1) else {
                continue;
            };
            used[right] = true;
            let partner = if name == "tan" { "sec" } else { "csc" };
            items[left] = (items[left].0, square(call(partner, argument.clone())));
            changed = true;
            break;
        }
    }

    // ln(a)+ln(b) = ln(a*b), ln(a)-ln(b) = ln(a/b), and c*ln(a) = ln(a^c),
    // gathered only when at least two logarithms of one base meet.
    for index in 0..items.len() {
        if used[index] {
            continue;
        }
        let Some((base, _, _)) = as_log_term(&items[index].1) else {
            continue;
        };
        let mut numerators: Vec<Term> = Vec::new();
        let mut denominators: Vec<Term> = Vec::new();
        let mut gathered = false;
        {
            let (sign, term) = &items[index];
            if let Some((_, argument, coefficient)) = as_log_term(term) {
                let powered = powered_argument(argument, coefficient);
                if *sign {
                    numerators.push(powered);
                } else {
                    denominators.push(powered);
                }
            }
        }
        for (other, (sign, term)) in items.iter().enumerate() {
            if used[other] || other == index {
                continue;
            }
            let Some((other_base, argument, coefficient)) = as_log_term(term) else {
                continue;
            };
            if !same_base(&base, &other_base) {
                continue;
            }
            let powered = powered_argument(argument, coefficient);
            if *sign {
                numerators.push(powered);
            } else {
                denominators.push(powered);
            }
            used[other] = true;
            gathered = true;
        }
        if gathered {
            let top = rebuild_product(numerators);
            let argument = if denominators.is_empty() {
                top
            } else {
                Term::Op(OpKind::Div, vec![top, rebuild_product(denominators)])
            };
            items[index] = (true, build_log(&base, argument));
            changed = true;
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

    // sqrt(u)*sqrt(u) = u, whether the root is written `sqrt(u)` or `u^(1/2)`.
    let mut changed = fold_square_roots(&mut factors);

    // u^a * u^b = u^(a+b) for exact rational exponents, so a repeated root such
    // as `u^(1/3)*u^(1/3)` folds to `u^(2/3)` rather than `(u^(1/3))^2`.
    changed |= fold_fractional_powers(&mut factors);

    // exp(a)*exp(b)*... = exp(a+b+...).
    let exponents: Vec<Term> = factors.iter().filter_map(exp_arg).cloned().collect();
    if exponents.len() >= 2 {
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
        changed = true;
    }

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
    circular_double_angle(factors).or_else(|| hyperbolic_double_angle(factors))
}

fn circular_double_angle(factors: &[Term]) -> Option<Term> {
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

fn hyperbolic_double_angle(factors: &[Term]) -> Option<Term> {
    let mut sinh: Option<&Term> = None;
    let mut cosh: Option<&Term> = None;
    let mut coefficient = Value::from_int(1);
    for factor in factors {
        if let Some(argument) = trig_arg(factor, "sinh") {
            if sinh.is_some() {
                return None;
            }
            sinh = Some(argument);
        } else if let Some(argument) = trig_arg(factor, "cosh") {
            if cosh.is_some() {
                return None;
            }
            cosh = Some(argument);
        } else if let Term::Num(value) = factor {
            coefficient = coefficient.mul(*value);
        } else {
            return None;
        }
    }
    let (sinh, cosh) = (sinh?, cosh?);
    if sinh != cosh {
        return None;
    }
    let half = coefficient.div(Value::from_int(2));
    Some(scale(half, call("sinh", double(sinh.clone()))))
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
    // (u^(1/n))^n = u, for every positive integer n: the principal root is
    // defined so that this holds.
    if args.len() == 2
        && let Some(Value::Exact(outer)) = args.get(1).and_then(exact_exponent)
        && outer.den == 1
        && outer.num > 1
        && let Term::Op(OpKind::Pow, inner) = &args[0]
        && inner.len() == 2
        && let (Some(base), Some(Value::Exact(root))) =
            (inner.first(), inner.get(1).and_then(exact_exponent))
        && root.num == 1
        && root.den == outer.num
    {
        return base.clone();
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

/// The radicand of a square root, whether written `sqrt(u)` or `u^(1/2)`.
fn square_root_arg(term: &Term) -> Option<&Term> {
    if let Term::Call(name, args) = term
        && name == "sqrt"
        && args.len() == 1
    {
        return Some(&args[0]);
    }
    if let Term::Op(OpKind::Pow, args) = term
        && args.len() == 2
        && let Some(Value::Exact(root)) = args.get(1).and_then(exact_exponent)
        && root.num == 1
        && root.den == 2
    {
        return args.first();
    }
    None
}

/// The exact value an exponent expression denotes, reducing `1/2` written as
/// the parsed `Div(1, 2)` as well as the already-evaluated `Num(1/2)`.
fn exact_exponent(term: &Term) -> Option<Value> {
    match term {
        Term::Num(value) => Some(*value),
        _ => collapse(term).ok().flatten(),
    }
}

/// Folds pairs of equal square roots into their radicand.
fn fold_square_roots(factors: &mut Vec<Term>) -> bool {
    let mut changed = false;
    let mut index = 0;
    while index < factors.len() {
        let Some(argument) = square_root_arg(&factors[index]).cloned() else {
            index += 1;
            continue;
        };
        if let Some(other) = (index + 1..factors.len())
            .find(|&other| square_root_arg(&factors[other]) == Some(&argument))
        {
            factors.remove(other);
            factors[index] = argument;
            changed = true;
        } else {
            index += 1;
        }
    }
    changed
}

/// The base and exact exponent of `u^e` when `e` is an exact rational.
fn rational_power(term: &Term) -> Option<(&Term, Rat)> {
    if let Term::Op(OpKind::Pow, args) = term
        && args.len() == 2
        && let Some(Value::Exact(exponent)) = args.get(1).and_then(exact_exponent)
    {
        return Some((args.first()?, exponent));
    }
    None
}

/// Folds the exponents of factors that share a base, but only when that base
/// occurs with a fractional exponent: `u^(1/3)*u^(1/3) = u^(2/3)` and
/// `u^(1/3)*u = u^(4/3)`.
fn fold_fractional_powers(factors: &mut Vec<Term>) -> bool {
    let mut bases: Vec<Term> = Vec::new();
    for factor in factors.iter() {
        if let Some((base, exponent)) = rational_power(factor)
            && exponent.den != 1
            && !bases.iter().any(|seen| seen == base)
        {
            bases.push(base.clone());
        }
    }
    if bases.is_empty() {
        return false;
    }

    let mut changed = false;
    let mut consumed = vec![false; factors.len()];
    let mut result: Vec<Term> = Vec::new();
    for index in 0..factors.len() {
        if consumed[index] {
            continue;
        }
        let Some((base, _)) = rational_power(&factors[index]) else {
            result.push(factors[index].clone());
            continue;
        };
        if !bases.iter().any(|candidate| candidate == base) {
            result.push(factors[index].clone());
            continue;
        }
        let base = base.clone();
        let mut total = Rat::from_int(0);
        let mut count = 0;
        for other in index..factors.len() {
            if consumed[other] {
                continue;
            }
            let exponent = if let Some((other_base, exponent)) = rational_power(&factors[other]) {
                (other_base == &base).then_some(exponent)
            } else if factors[other] == base {
                Some(Rat::from_int(1))
            } else {
                None
            };
            if let Some(exponent) = exponent
                && let Some(sum) = total.add(exponent)
            {
                total = sum;
                consumed[other] = true;
                count += 1;
            }
        }
        if count > 1 {
            result.push(power_term(base, total));
            changed = true;
        } else {
            consumed[index] = false;
            result.push(factors[index].clone());
        }
    }
    if changed {
        *factors = result;
    }
    changed
}

/// `base` raised to `exponent`, written `1` or `base` when the exponent says so.
fn power_term(base: Term, exponent: Rat) -> Term {
    if exponent.num == 0 {
        return Term::Num(Value::from_int(1));
    }
    if exponent.num == 1 && exponent.den == 1 {
        return base;
    }
    Term::Op(OpKind::Pow, vec![base, Term::Num(Value::Exact(exponent))])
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
    named_square(term, &["sin", "cos"])
}

/// `(name, argument)` for `sinh(u)^2` or `cosh(u)^2`.
fn hyper_square(term: &Term) -> Option<(&str, &Term)> {
    named_square(term, &["sinh", "cosh"])
}

/// `(name, argument)` for `tan(u)^2` or `cot(u)^2`.
fn tan_square(term: &Term) -> Option<(&str, &Term)> {
    named_square(term, &["tan", "cot"])
}

/// `(name, argument)` for `f(u)^2` where `f` is one of `names`.
fn named_square<'a>(term: &'a Term, names: &[&str]) -> Option<(&'a str, &'a Term)> {
    let Term::Op(OpKind::Pow, args) = term else {
        return None;
    };
    if args.len() != 2 || !is_int(&args[1], 2) {
        return None;
    }
    let Term::Call(name, inner) = &args[0] else {
        return None;
    };
    if inner.len() != 1 || !names.contains(&name.as_str()) {
        return None;
    }
    Some((name, &inner[0]))
}

/// The base a logarithm carries: natural (`ln` or one-argument `log`), or an
/// explicit base (`log[b](x)`).
enum Base<'a> {
    Natural,
    Explicit(&'a Term),
}

/// Reads `ln(u)`, `log(u)`, `log[b](u)` and a numeric multiple `c*ln(u)` as
/// `(base, argument, coefficient)`.
fn as_log_term(term: &Term) -> Option<(Base<'_>, &Term, Value)> {
    if let Some(inner) = natural_log_arg(term) {
        return Some((Base::Natural, inner, Value::from_int(1)));
    }
    if let Term::Call(name, args) = term
        && name == "log"
        && args.len() == 2
    {
        return Some((Base::Explicit(&args[0]), &args[1], Value::from_int(1)));
    }
    if let Term::Op(OpKind::Mul, args) = term {
        let mut coefficient = Value::from_int(1);
        let mut log_part: Option<&Term> = None;
        for arg in args {
            if let Term::Num(value) = arg {
                coefficient = coefficient.mul(*value);
            } else if log_part.is_none() && (natural_log_arg(arg).is_some() || is_log2(arg)) {
                log_part = Some(arg);
            } else {
                return None;
            }
        }
        if let Some(log) = log_part {
            if let Some(inner) = natural_log_arg(log) {
                return Some((Base::Natural, inner, coefficient));
            }
            if let Term::Call(_, args) = log {
                return Some((Base::Explicit(&args[0]), &args[1], coefficient));
            }
        }
    }
    None
}

fn is_log2(term: &Term) -> bool {
    matches!(term, Term::Call(name, args) if name == "log" && args.len() == 2)
}

fn same_base(left: &Base<'_>, right: &Base<'_>) -> bool {
    match (left, right) {
        (Base::Natural, Base::Natural) => true,
        (Base::Explicit(a), Base::Explicit(b)) => a == b,
        _ => false,
    }
}

fn build_log(base: &Base<'_>, argument: Term) -> Term {
    match base {
        Base::Natural => call("ln", argument),
        Base::Explicit(b) => Term::Call("log".to_owned(), vec![(*b).clone(), argument]),
    }
}

fn powered_argument(argument: &Term, coefficient: Value) -> Term {
    if coefficient == Value::from_int(1) {
        argument.clone()
    } else {
        power(argument.clone(), Term::Num(coefficient))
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
