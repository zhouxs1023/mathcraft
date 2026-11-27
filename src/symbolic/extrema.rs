//! Maple-style `max` and `min` over exact values, symbolic terms, and qualifiers.
//!
//! The generic numeric built-ins can only fold fully numeric calls. This layer
//! runs while the term tree is still intact so it can keep the winning argument
//! (for example `ln(2)` instead of its float approximation), ignore `undefined`
//! under `[defined]`, and drop arguments dominated by another argument.

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

#[derive(Clone, Copy, PartialEq)]
enum Qualifier {
    Defined,
    NoDefault,
    Index,
}

/// Qualifiers arrive from `max[defined](...)` as ordinary first arguments.
fn qualifier(term: &Term) -> Option<Qualifier> {
    match term {
        Term::Var(name) => match name.as_str() {
            "defined" => Some(Qualifier::Defined),
            "nodefault" => Some(Qualifier::NoDefault),
            "index" => Some(Qualifier::Index),
            _ => None,
        },
        _ => None,
    }
}

fn special(term: &Term) -> Option<Special> {
    match term {
        Term::Const("nan") => Some(Special::Undefined),
        Term::Const("infinity") => Some(Special::PositiveInfinity),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => match special(&args[0]) {
            Some(Special::PositiveInfinity) => Some(Special::NegativeInfinity),
            Some(Special::NegativeInfinity) => Some(Special::PositiveInfinity),
            Some(Special::Undefined) => Some(Special::Undefined),
            None => None,
        },
        Term::Num(Value::Float(number)) if number.is_nan() => Some(Special::Undefined),
        Term::Num(Value::Float(number)) if number.is_infinite() => {
            Some(if number.is_sign_positive() {
                Special::PositiveInfinity
            } else {
                Special::NegativeInfinity
            })
        }
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Special {
    Undefined,
    PositiveInfinity,
    NegativeInfinity,
}

/// Finite numeric approximation used only for comparisons; the original term
/// is kept for the answer.
fn finite_value(term: &Term) -> Option<f64> {
    if special(term).is_some() {
        return None;
    }
    // Maple orders booleans as `false < true`.
    if let Term::Var(name) = term
        && (name == "false" || name == "true")
    {
        return Some(if name == "true" { 1.0 } else { 0.0 });
    }
    let value = collapse(term).ok().flatten()?;
    let number = value.to_f64();
    number.is_finite().then_some(number)
}

fn flatten(term: &Term, out: &mut Vec<Term>) {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" => {
            for arg in args {
                flatten(arg, out);
            }
        }
        _ => out.push(term.clone()),
    }
}

/// Keeps a symbolic winner from being collapsed back into a float when it has
/// no free symbols (`ln(2)` must stay `ln(2)`, not `0.6931471806`). The marker
/// is transparent to the printer.
fn pin(term: Term) -> Term {
    if matches!(term, Term::Num(_)) {
        return term;
    }
    Term::Call(crate::symbolic::collect::NAME.to_owned(), vec![term])
}

fn complexity(term: &Term) -> usize {
    match term {
        Term::Num(_) | Term::Const(_) | Term::Var(_) => 1,
        Term::Op(_, args) | Term::Call(_, args) => {
            1 + args.iter().map(complexity).sum::<usize>()
        }
    }
}

/// Whether `left` is strictly farther in the requested direction than `right`.
/// A symbolic difference without a collapsed sign cannot settle the ordering.
fn dominates(left: &Term, right: &Term, maximum: bool) -> bool {
    let difference = crate::symbolic::normal::normal(&Term::Op(
        OpKind::Sub,
        vec![left.clone(), right.clone()],
    ));
    let Some(value) = collapse(&difference).ok().flatten() else {
        return false;
    };
    let number = value.to_f64();
    if !number.is_finite() {
        return false;
    }
    if maximum {
        number > 0.0
    } else {
        number < 0.0
    }
}

fn extrema(children: &[Term], maximum: bool) -> Option<Term> {
    let name = if maximum { "max" } else { "min" };
    let mut defined_only = false;
    let mut no_default = false;
    let mut args = Vec::new();
    for child in children {
        match qualifier(child) {
            Some(Qualifier::Defined) => {
                defined_only = true;
                continue;
            }
            Some(Qualifier::Index) => return Some(Term::Call(name.to_owned(), children.to_vec())),
            Some(Qualifier::NoDefault) => {
                no_default = true;
                continue;
            }
            None => flatten(child, &mut args),
        }
    }

    let no_arguments = args.is_empty();
    let winning_infinity = if maximum {
        Special::PositiveInfinity
    } else {
        Special::NegativeInfinity
    };
    if args.iter().any(|arg| special(arg) == Some(winning_infinity)) {
        return Some(Term::Num(Value::Float(if maximum {
            f64::INFINITY
        } else {
            f64::NEG_INFINITY
        })));
    }
    if !defined_only
        && args
            .iter()
            .any(|arg| special(arg) == Some(Special::Undefined))
    {
        return Some(Term::Num(Value::Float(f64::NAN)));
    }

    // Undefined values have been handled above; the non-winning infinity is
    // dominated by every finite value and cannot affect the result.
    args.retain(|arg| {
        !matches!(
            special(arg),
            Some(Special::Undefined | Special::PositiveInfinity | Special::NegativeInfinity)
        )
    });
    if args.is_empty() {
        if no_default && no_arguments {
            return Some(Term::Call(name.to_owned(), children.to_vec()));
        }
        return Some(Term::Num(Value::Float(if maximum {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        })));
    }

    let numbers: Vec<f64> = args.iter().filter_map(finite_value).collect();
    let best = if maximum {
        numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max)
    } else {
        numbers.iter().copied().fold(f64::INFINITY, f64::min)
    };

    let mut survivors: Vec<Term> = args
        .into_iter()
        .filter(|arg| finite_value(arg).is_none_or(|value| value == best))
        .collect();
    let mut kept = Vec::new();
    for (index, candidate) in survivors.iter().enumerate() {
        let undominated = survivors.iter().enumerate().all(|(other_index, other)| {
            other_index == index || !dominates(other, candidate, maximum)
        });
        if undominated {
            kept.push(candidate.clone());
        }
    }
    survivors = kept;
    survivors.sort_by_key(complexity);

    match survivors.as_slice() {
        [only] => Some(pin(only.clone())),
        [] => Some(Term::Num(Value::Float(if maximum {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }))),
        _ => Some(Term::Call(name.to_owned(), survivors)),
    }
}

/// `max(x1, x2, ...)` — the maximum argument, with Maple's qualifier and
/// undefined-value rules.
pub fn max_command(children: &[Term]) -> Option<Term> {
    extrema(children, true)
}

/// `min(x1, x2, ...)` — the minimum argument.
pub fn min_command(children: &[Term]) -> Option<Term> {
    extrema(children, false)
}

/// `convert(max(a, b), piecewise)` and its `min` counterpart.
///
/// Only univariate polynomial arguments are supported. The real roots of
/// `a - b` partition the line; odd-multiplicity roots switch which polynomial
/// wins. Each finite interval is emitted as `x <= root`, with the last branch
/// as the otherwise value, matching Maple's normal form.
pub fn piecewise_command(term: &Term, variable: Option<&str>) -> Option<Term> {
    let Term::Call(name, arguments) = term else {
        return None;
    };
    let maximum = match name.as_str() {
        "max" => true,
        "min" => false,
        _ => return None,
    };
    let [first, second] = arguments.as_slice() else {
        return None;
    };

    let difference = crate::symbolic::expand::strip_markers(Term::Op(
        OpKind::Sub,
        vec![first.clone(), second.clone()],
    ));
    let variable = variable
        .map(str::to_owned)
        .or_else(|| match crate::symbolic::factor::free_variables(&difference).as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        })?;
    let coefficients = crate::symbolic::factor::coefficients(&difference, &variable)?;
    let degree = coefficients.len().checked_sub(1)?;
    if degree == 0 {
        return None;
    }
    let leading = coefficients.last()?.to_f64();
    let left_sign = leading * if degree % 2 == 1 { -1.0 } else { 1.0 };
    if left_sign == 0.0 {
        return None;
    }

    // A quadratic with an irrational discriminant needs the matching square
    // root as an extension, the way `roots(p, sqrt(d))` does.
    let mut roots_args = vec![difference, Term::Var(variable.clone())];
    if let [constant, linear, quadratic] = coefficients.as_slice() {
        let discriminant = linear.mul(*linear).and_then(|square| {
            quadratic
                .mul(*constant)
                .and_then(|product| product.mul(Rat::from_int(4)))
                .and_then(|four_ac| square.sub(four_ac))
        });
        if let Some(discriminant) = discriminant {
            roots_args.push(Term::Call(
                "sqrt".to_owned(),
                vec![Term::Num(Value::Exact(discriminant))],
            ));
        }
    }
    let roots_term = crate::symbolic::roots::command(&roots_args)?;
    let Term::Call(_, entries) = &roots_term else {
        return None;
    };
    let mut roots = Vec::new();
    for entry in entries {
        let Term::Call(_, pair) = entry else {
            return None;
        };
        let [root, multiplicity] = pair.as_slice() else {
            return None;
        };
        let Term::Num(Value::Exact(multiplicity)) = multiplicity else {
            return None;
        };
        if multiplicity.den != 1 || multiplicity.num < 0 {
            return None;
        }
        let multiplicity = usize::try_from(multiplicity.num).ok()?;
        let value = match collapse(root).ok().flatten()? {
            Value::Complex(..) | Value::FloatComplex(..) => continue,
            value => value.to_f64(),
        };
        if value.is_finite() {
            roots.push((root.clone(), multiplicity));
        }
    }

    let mut choose_first = if maximum {
        left_sign > 0.0
    } else {
        left_sign < 0.0
    };
    if roots.is_empty() {
        return Some(if choose_first {
            first.clone()
        } else {
            second.clone()
        });
    }

    let mut pieces = Vec::new();
    for (root, multiplicity) in roots {
        pieces.push(Term::Call(
            "le".to_owned(),
            vec![Term::Var(variable.clone()), root],
        ));
        pieces.push(if choose_first {
            first.clone()
        } else {
            second.clone()
        });
        if multiplicity % 2 == 1 {
            choose_first = !choose_first;
        }
    }
    pieces.push(if choose_first {
        first.clone()
    } else {
        second.clone()
    });
    Some(pin(Term::Call("piecewise".to_owned(), pieces)))
}
