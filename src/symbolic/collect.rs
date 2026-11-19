//! Collecting a polynomial by powers of one variable: `collect`.
//!
//! [`collect`] rewrites a polynomial as a sum of `coefficient * x^degree`
//! terms, one per degree, ordered from the highest power down — Maple's
//! collected form. The result is wrapped in the marker `collect(content)` so
//! the printer shows the coefficients factored, `x^2+(a+1)*x`, instead of
//! distributing them straight back to `x^2+a*x+x`.
//!
//! ```text
//! collect(x^2+a*x+x, x) -> x^2+(a+1)*x
//! collect(2*x+3*x, x)   -> 5*x
//! ```

use std::collections::BTreeMap;

use crate::dag::symbol::OpKind;
use crate::symbolic::expand;
use crate::symbolic::pipeline::Term;
use crate::symbolic::simplify::is_negative;
use crate::symbolic::value::Value;

/// The name the user types, and the label of the marker a collected term
/// carries. A one-argument `collect(content)` is the marker a two-argument
/// `collect(p, x)` produces, so it never re-enters the command path.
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

/// `collect(p, x)`: `p` expanded, then gathered by powers of `x`. The answer
/// is wrapped in the marker that keeps the coefficients factored.
#[must_use]
pub fn collect(p: &Term, var: &str) -> Term {
    collect_with(p, var, |coefficient| coefficient)
}

/// `collect(p, x, func)`: like [`collect`], but `func` is applied to the
/// coefficient of every power before the powers are rebuilt. Maple's third
/// argument works this way, so `collect(zero, x, normal)` can reduce a
/// coefficient to `0` and collapse the whole answer.
#[must_use]
pub fn collect_with<F>(p: &Term, var: &str, func: F) -> Term
where
    F: Fn(Term) -> Term,
{
    let expanded = expand::expand(p);
    let content = expand::expanded(&expanded).unwrap_or(&expanded);

    let mut summands: Vec<Term> = Vec::new();
    flatten(content, true, &mut summands);

    let mut groups: BTreeMap<i64, Vec<Term>> = BTreeMap::new();
    for summand in &summands {
        let (degree, coeff) = degree_and_coeff(summand, var);
        groups.entry(degree).or_default().push(coeff);
    }

    let mut flat: Vec<Term> = Vec::new();
    for (&degree, coefficients) in groups.iter().rev() {
        // The coefficients of one power are combined first, so the function
        // sees the whole coefficient rather than one summand of it.
        let coeff = func(sum_terms(coefficients));
        if degree == 0 {
            // The constant part stays a flat list of summands, so it joins the
            // outer sum without picking up parentheses.
            flatten(&coeff, true, &mut flat);
        } else {
            flat.push(power_product(coeff, var, degree));
        }
    }

    Term::Call(NAME.to_owned(), vec![sum_terms(&flat)])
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

/// The degree of `term` in `var`, and the coefficient left once the powers of
/// `var` are taken out. Anything `var` does not appear in as a positive power
/// counts towards the coefficient, so `sin(x)+1` is all degree zero.
fn degree_and_coeff(term: &Term, var: &str) -> (i64, Term) {
    match term {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let (degree, coeff) = args
                .first()
                .map_or((0, Term::Num(Value::from_int(0))), |inner| {
                    degree_and_coeff(inner, var)
                });
            (degree, negate(&coeff))
        }
        Term::Op(OpKind::Mul, factors) => {
            let mut degree = 0;
            let mut rest: Vec<Term> = Vec::new();
            for factor in factors {
                match x_power(factor, var) {
                    Some(power) => degree += power,
                    None => rest.push(factor.clone()),
                }
            }
            (degree, product(rest))
        }
        _ => x_power(term, var).map_or_else(
            || (0, term.clone()),
            |power| (power, Term::Num(Value::from_int(1))),
        ),
    }
}

/// `var^n` for a positive integer `n`, or `None` when `term` is not a power of
/// `var`.
fn x_power(term: &Term, var: &str) -> Option<i64> {
    match term {
        Term::Var(name) if name == var => Some(1),
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = args.first()?;
            let exponent = args.get(1)?;
            if let Term::Var(name) = base
                && name == var
                && let Term::Num(Value::Exact(r)) = exponent
                && r.den == 1
                && r.num >= 1
            {
                return i64::try_from(r.num).ok();
            }
            None
        }
        _ => None,
    }
}

/// The product of `factors`: `1` when empty, the single factor when there is
/// one, otherwise a `*` node. Factors equal to `1` are dropped, so a coefficient
/// built by an earlier expansion never reads as `1*a`.
fn product(factors: Vec<Term>) -> Term {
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

/// The term `coeff * var^degree`, leaving out the coefficient `1` and folding
/// `-1` into a leading minus so the sum reads `x^2-x` rather than `x^2-1*x`.
fn power_product(coeff: Term, var: &str, degree: i64) -> Term {
    let power = if degree == 1 {
        Term::Var(var.to_owned())
    } else {
        Term::Op(
            OpKind::Pow,
            vec![
                Term::Var(var.to_owned()),
                Term::Num(Value::from_int(i128::from(degree))),
            ],
        )
    };
    match &coeff {
        Term::Num(value) if *value == Value::from_int(1) => power,
        Term::Num(value) if *value == Value::from_int(-1) => Term::Op(OpKind::Neg, vec![power]),
        _ => Term::Op(OpKind::Mul, vec![coeff, power]),
    }
}

/// The sum of the given terms, signs written as `-` instead of `+(-…)`.
fn sum_terms(terms: &[Term]) -> Term {
    let mut acc: Option<Term> = None;
    for term in terms {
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

/// Peels a leading sign off a term: `-x` and `-2*x` both report `false` with a
/// positive magnitude.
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

/// `term` with its sign flipped, folding into the coefficient when the term is
/// a number or is already a negation.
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
