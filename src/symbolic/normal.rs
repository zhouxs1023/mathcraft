//! Putting a rational expression in normal form: `normal`.
//!
//! [`normal`] gathers a sum of fractions over one common denominator, cancels
//! the factors numerator and denominator share, reduces their numeric content,
//! and expands both sides, the way Maple's `normal` leaves
//! `(2*x+3)/(x^2+3*x+2)`.
//!
//! ```text
//! normal(1/(x+1)+1/(x+2)) -> (2*x+3)/(x^2+3*x+2)
//! normal((x+1)/(x^2-1))    -> 1/(x-1)
//! ```

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::{Rat, Value};

/// The marker `expand` leaves on a distributed sum.
const EXPAND: &str = "expand";

/// `normal(f)` — one fraction in lowest terms, numerator and denominator
/// expanded. A polynomial is returned expanded; a term that is not a rational
/// sum is left alone.
#[must_use]
pub fn normal(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => normal_sum(term),
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let numerator = normal(&args[0]);
            let denominator = normal(&args[1]);
            let (numerator, denominator) = flatten_fraction(&numerator, &denominator);
            normal_fraction(&numerator, &denominator)
        }
        Term::Op(OpKind::Mul, args) => {
            let mut numerators = Vec::new();
            let mut denominators = Vec::new();
            for arg in args {
                let arg = normal(arg);
                let (numerator, denominator) = as_fraction(&arg);
                numerators.push(numerator);
                denominators.push(denominator);
            }
            normal_fraction(&product(numerators), &product(denominators))
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(normal).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(normal).collect()),
        _ => term.clone(),
    }
}

/// Normalises a sum of fractions.
fn normal_sum(term: &Term) -> Term {
    let mut summands = Vec::new();
    flatten_sum(term, true, &mut summands);
    if summands.is_empty() {
        return Term::Num(Value::from_int(0));
    }

    let mut numerators = Vec::new();
    let mut denominators = Vec::new();
    for (positive, summand) in &summands {
        let (numerator, denominator) = split_fraction(summand);
        numerators.push((*positive, numerator));
        denominators.push(denominator);
    }

    let common = product(denominators.clone());
    let mut numerator = Term::Num(Value::from_int(0));
    for (index, (positive, part)) in numerators.iter().enumerate() {
        let rest = product_of_others(&denominators, index);
        numerator = add_signed(numerator, product(vec![part.clone(), rest]), *positive);
    }
    normal_fraction(&numerator, &common)
}

/// Expands both sides, cancels their common factors, and wraps the result in
/// the `expand` marker so the printer keeps it expanded.
fn normal_fraction(numerator: &Term, denominator: &Term) -> Term {
    let numerator = expand_content(numerator);
    let denominator = expand_content(denominator);
    if is_zero(&numerator) {
        return Term::Num(Value::from_int(0));
    }
    let (numerator, denominator) = cancel(&numerator, &denominator);
    let numerator = expand_content(&numerator);
    let denominator = expand_content(&denominator);
    let numerator = wrap_expanded(numerator);
    let denominator = wrap_expanded(denominator);
    if is_one(&denominator) {
        numerator
    } else {
        Term::Op(OpKind::Div, vec![numerator, denominator])
    }
}

/// `a/b` written as `(numerator, denominator)`, flattening nested fractions.
fn flatten_fraction(numerator: &Term, denominator: &Term) -> (Term, Term) {
    let (top, bottom) = as_fraction(numerator);
    let (other, inverse) = as_fraction(denominator);
    (product(vec![top, inverse]), product(vec![bottom, other]))
}

/// `term` as `(numerator, denominator)`, unwrapping an `expand` marker.
fn as_fraction(term: &Term) -> (Term, Term) {
    if let Some(content) = crate::symbolic::expand::expanded(term) {
        return as_fraction(content);
    }
    match term {
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let (top, bottom) = as_fraction(&args[0]);
            let (other, inverse) = as_fraction(&args[1]);
            (product(vec![top, inverse]), product(vec![bottom, other]))
        }
        _ => (term.clone(), Term::Num(Value::from_int(1))),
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

/// Writes `term` as `numerator / denominator`, pulling quotients and negative
/// powers into the denominator and flattening nested fractions.
fn split_fraction(term: &Term) -> (Term, Term) {
    let mut factors = Vec::new();
    flatten_product(term, &mut factors);
    let mut numerator = Vec::new();
    let mut denominator = Vec::new();
    for factor in factors {
        match &factor {
            Term::Op(OpKind::Div, args) if args.len() == 2 => {
                let (top, bottom) = split_fraction(&args[0]);
                let (other, inverse) = split_fraction(&args[1]);
                numerator.push(top);
                numerator.push(inverse);
                denominator.push(bottom);
                denominator.push(other);
            }
            Term::Op(OpKind::Pow, args) if args.len() == 2 => {
                if let Term::Num(Value::Exact(exp)) = &args[1]
                    && exp.den == 1
                    && exp.num < 0
                {
                    denominator.push(Term::Op(
                        OpKind::Pow,
                        vec![args[0].clone(), Term::Num(Value::from_int(-exp.num))],
                    ));
                } else {
                    numerator.push(factor);
                }
            }
            _ => numerator.push(factor),
        }
    }
    (product(numerator), product(denominator))
}

/// Removes the factors `numerator` and `denominator` have in common and puts
/// their numeric content in lowest terms.
fn cancel(numerator: &Term, denominator: &Term) -> (Term, Term) {
    let numerator = crate::symbolic::factor::factor(numerator);
    let denominator = crate::symbolic::factor::factor(denominator);
    let mut left = product_factors(&numerator);
    let mut right = product_factors(&denominator);
    let (left_coefficient, right_coefficient) = take_coefficients(&mut left, &mut right);
    let mut index = 0;
    while index < left.len() {
        if let Some(found) = right
            .iter()
            .position(|factor| canon(factor) == canon(&left[index]))
        {
            left.remove(index);
            right.remove(found);
        } else {
            index += 1;
        }
    }
    (
        with_coefficient(left_coefficient, product(left)),
        with_coefficient(right_coefficient, product(right)),
    )
}

/// Pulls the numeric factors out of both sides and reduces the pair, so
/// `(2*x)/(4*y)` becomes `x/(2*y)`.
fn take_coefficients(left: &mut Vec<Term>, right: &mut Vec<Term>) -> (Value, Value) {
    let left_coefficient = take_coefficient(left);
    let right_coefficient = take_coefficient(right);
    if let (Value::Exact(numerator), Value::Exact(denominator)) =
        (left_coefficient, right_coefficient)
        && let Some(reduced) = numerator.div(denominator)
    {
        return (
            Value::Exact(Rat::from_int(reduced.num)),
            Value::Exact(Rat::from_int(reduced.den)),
        );
    }
    (left_coefficient, right_coefficient)
}

/// The product of the numeric factors in `factors`, which are removed from it.
fn take_coefficient(factors: &mut Vec<Term>) -> Value {
    let mut coefficient = Value::from_int(1);
    factors.retain(|factor| {
        if let Term::Num(value) = factor {
            coefficient = coefficient.mul(*value);
            false
        } else {
            true
        }
    });
    coefficient
}

/// Multiplies `term` back by `coefficient`, leaving it unchanged for `1`.
fn with_coefficient(coefficient: Value, term: Term) -> Term {
    if coefficient == Value::from_int(1) {
        return term;
    }
    if is_one(&term) {
        return Term::Num(coefficient);
    }
    Term::Op(OpKind::Mul, vec![Term::Num(coefficient), term])
}

/// A canonical text form that ignores how a difference is spelled, so
/// `x-1`, `x+(-1)` and `-(-x+1)` all compare equal.
fn canon(term: &Term) -> String {
    let mut parts = Vec::new();
    flatten_compare(term, true, &mut parts);
    parts.sort();
    parts.join("|")
}

/// Every signed piece of a sum, flattened the way `canon` reads them: the
/// sign is folded into the value, so every part starts with `+`.
fn flatten_compare(term: &Term, positive: bool, out: &mut Vec<String>) {
    match term {
        Term::Call(name, args) if name == EXPAND && args.len() == 1 => {
            if let Some(content) = args.first() {
                flatten_compare(content, positive, out);
            }
        }
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten_compare(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) => {
            for (index, arg) in args.iter().enumerate() {
                flatten_compare(arg, positive != (index > 0), out);
            }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            if let Some(arg) = args.first() {
                flatten_compare(arg, !positive, out);
            }
        }
        Term::Num(value) if !positive => {
            out.push(format!("+Num({:?})", value.neg()));
        }
        other if !positive => out.push(format!("-{other:?}")),
        other => out.push(format!("+{other:?}")),
    }
}

/// The factors of a product, with a power written as repeated factors.
fn product_factors(term: &Term) -> Vec<Term> {
    if let Some(content) = crate::symbolic::expand::expanded(term) {
        return product_factors(content);
    }
    match term {
        Term::Op(OpKind::Mul, args) => args.iter().flat_map(product_factors).collect(),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let mut out = vec![Term::Num(Value::from_int(-1))];
            out.extend(product_factors(&args[0]));
            out
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if let Term::Num(Value::Exact(exp)) = &args[1]
                && exp.den == 1
                && exp.num > 0
            {
                let mut out = Vec::new();
                for _ in 0..exp.num {
                    out.push(args[0].clone());
                }
                out
            } else {
                vec![term.clone()]
            }
        }
        _ => vec![term.clone()],
    }
}

/// Expands a term and reads the content out of the marker `expand` leaves.
fn expand_content(term: &Term) -> Term {
    let expanded = crate::symbolic::expand::expand(term);
    crate::symbolic::expand::expanded(&expanded)
        .unwrap_or(&expanded)
        .clone()
}

/// Wraps a term in the `expand` marker so the printer keeps it expanded.
fn wrap_expanded(term: Term) -> Term {
    if matches!(term, Term::Num(_)) {
        return term;
    }
    Term::Call(EXPAND.to_owned(), vec![term])
}

fn add_signed(accumulator: Term, piece: Term, positive: bool) -> Term {
    Term::Op(
        if positive { OpKind::Add } else { OpKind::Sub },
        vec![accumulator, piece],
    )
}

fn product_of_others(denominators: &[Term], skip: usize) -> Term {
    let factors: Vec<Term> = denominators
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != skip)
        .map(|(_, denominator)| denominator.clone())
        .collect();
    product(factors)
}

fn product(mut factors: Vec<Term>) -> Term {
    factors.retain(|factor| !is_one(factor));
    match factors.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => factors.remove(0),
        _ => Term::Op(OpKind::Mul, factors),
    }
}

const fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 1 && value.den == 1)
}

const fn is_zero(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 0)
}

// ---------------------------------------------------------------------------
// The rational part of simplify
// ---------------------------------------------------------------------------

/// Simplifies the rational subexpressions of `term` that contain a quotient.
///
/// Cancelling a common factor and putting a sum of fractions over one
/// denominator are part of Maple's `simplify`.  Expressions with no quotient
/// are left in their current shape, so `a*(b+c)` and `(x+1)^2` are not
/// expanded just because they are rational.
#[must_use]
pub fn simplify_rational(term: &Term) -> Term {
    if is_rational(term) {
        return if has_quotient(term) {
            normal(term)
        } else {
            term.clone()
        };
    }
    match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(simplify_rational).collect()),
        Term::Call(name, args) => {
            Term::Call(name.clone(), args.iter().map(simplify_rational).collect())
        }
        _ => term.clone(),
    }
}

/// Whether `term` is a rational expression: built from numbers, constants and
/// variables with `+`, `-`, `*`, `/` and integer powers.
fn is_rational(term: &Term) -> bool {
    match term {
        Term::Num(_) | Term::Const(_) | Term::Var(_) => true,
        Term::Op(OpKind::Add | OpKind::Sub | OpKind::Mul | OpKind::Div | OpKind::Neg, args) => {
            args.iter().all(is_rational)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            is_rational(&args[0]) && matches!(&args[1], Term::Num(Value::Exact(r)) if r.den == 1)
        }
        _ => false,
    }
}

/// Whether an expression contains a quotient: a division or a negative
/// integer power.
fn has_quotient(term: &Term) -> bool {
    match term {
        Term::Op(OpKind::Div, args) if args.len() == 2 => true,
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            matches!(&args[1], Term::Num(Value::Exact(r)) if r.den == 1 && r.num < 0)
                || args.iter().any(has_quotient)
        }
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(has_quotient),
        _ => false,
    }
}
