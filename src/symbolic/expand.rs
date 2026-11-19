//! Distributing products over sums: `expand`.
//!
//! [`expand`] wraps a term in the marker `expand(content)`, where `content`
//! is the same expression with every product distributed over every sum. The
//! marker is what keeps the printer from immediately re-factoring the result:
//! without it the printed form of `expand(x*y+x)` would go straight back to
//! `x*(y+1)`. [`expanded`] reads the content back out for the printer, which
//! shows it as a sum of products with no common factors pulled out.
//!
//! Distributed: sums, products, positive integer powers up to 64, and
//! divisions whose denominator holds no sum — `(a+b)/c` becomes `a/c+b/c`
//! while `(a+b)/(c+d)` is kept whole. Left alone: the arguments of `exp`,
//! `sin`, `ln` and every other function, since a call only recurses into its
//! arguments, and exponents outside `1..=64`, so `expand((x+1)^100)` cannot
//! hang the REPL.
//!
//! ```text
//! expand((x+1)^2)     -> x^2+2*x+1
//! expand(a*(b+c))     -> a*b+a*c
//! expand((x+1)*(x-1)) -> x^2-1
//! ```

use crate::dag::symbol::OpKind;

use crate::symbolic::pipeline::Term;
use crate::symbolic::simplify::{collect_summands, merge_summands};
use crate::symbolic::value::Value;

/// The name the user types, and the label of the marker a fully expanded
/// term carries.
///
/// `expand(a, b)` has two arguments, so it never matches the marker and is
/// left unevaluated, the way any call the engine cannot fold is.
pub const NAME: &str = "expand";

/// The largest integer power that is distributed: beyond it the exponent
/// keeps its shape, which bounds the work any one input can ask for.
const MAX_POWER: i128 = 64;

/// The point past which a sum is left as written, so no product of sums can
/// hang the REPL.
const MAX_SUMMANDS: usize = 4096;

/// The already-expanded content of an `expand(...)` marker, or `None` when
/// `term` is not one.
///
/// The printer uses this to show the marker as the sum it stands for instead
/// of as a call, and to give it the precedence of that sum. Markers nested
/// inside one another are unwrapped all the way down, so the result is always
/// the content itself rather than another marker.
#[must_use]
pub fn expanded(term: &Term) -> Option<&Term> {
    match term {
        Term::Call(name, args) if name == NAME && args.len() == 1 => {
            let inner = args.first()?;
            Some(expanded(inner).unwrap_or(inner))
        }
        _ => None,
    }
}

/// `term` with the `expand` and `collect` markers removed.
///
/// Both markers only pin the printed form — the expanded sum or the gathered
/// coefficients — and are not part of the mathematics. Commands such as
/// `degree` and `roots` strip them so `degree(expand(p), x)` sees `p` itself.
#[must_use]
pub fn strip_markers(term: Term) -> Term {
    let mut current = term;
    loop {
        if let Some(inner) = expanded(&current) {
            current = inner.clone();
            continue;
        }
        match current {
            Term::Call(name, mut args)
                if name == crate::symbolic::collect::NAME && args.len() == 1 =>
            {
                current = args.pop().expect("one argument");
            }
            other => return other,
        }
    }
}

/// `term` with every product distributed over every sum, wrapped in the
/// marker that stops the printer re-factoring it.
///
/// Expanding a marked term returns it unchanged, so `expand(expand(x+1))` is
/// harmless; a sum that grows past `MAX_SUMMANDS` comes back exactly as
/// written instead of half-expanded. A result that is a plain number needs
/// no marker — nothing could re-factor it — so `expand(1+1)` is just `2`.
#[must_use]
pub fn expand(term: &Term) -> Term {
    if expanded(term).is_some() {
        return term.clone();
    }
    summands(term, true).map_or_else(
        || term.clone(),
        |pieces| match collect_summands(pieces) {
            value @ Term::Num(_) => value,
            content => Term::Call(NAME.to_owned(), vec![content]),
        },
    )
}

/// The signed pieces `term` is a sum of, or `None` once the count passes
/// `MAX_SUMMANDS` and the expansion is abandoned.
///
/// `positive` says how the caller will read the pieces: a subtraction passes
/// `false` to its right operand and the sign is applied once at the end —
/// negating on the way in would un-negate `-(x*y)`.
fn summands(term: &Term, positive: bool) -> Option<Vec<Term>> {
    match term {
        // An inner marker is transparent: its content is what gets expanded.
        Term::Call(name, args) if name == NAME && args.len() == 1 => {
            summands(args.first()?, positive)
        }
        Term::Op(OpKind::Add, args) => {
            let mut out: Vec<Term> = Vec::new();
            for arg in args {
                out.extend(summands(arg, positive)?);
                if out.len() > MAX_SUMMANDS {
                    return None;
                }
            }
            Some(out)
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            let mut out = summands(args.first()?, positive)?;
            out.extend(summands(args.get(1)?, !positive)?);
            Some(out)
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => summands(args.first()?, !positive),
        Term::Op(OpKind::Mul, args) if !args.is_empty() => {
            let mut acc = merge_summands(summands(args.first()?, true)?);
            for arg in args.iter().skip(1) {
                acc = merge_summands(cross(&acc, &summands(arg, true)?)?);
            }
            Some(if positive { acc } else { negated(acc) })
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let (Some(top), Some(bottom)) = (args.first(), args.get(1)) else {
                unreachable!("arity checked by the guard");
            };
            if matches!(bottom, Term::Op(OpKind::Add | OpKind::Sub | OpKind::Neg, _)) {
                // `(a+b)/(c+d)` has no expansion that would help; only the
                // sides are expanded so their sums print without re-factoring.
                let whole = Term::Op(OpKind::Div, vec![expand(top), expand(bottom)]);
                return Some(vec![signed(&whole, positive)]);
            }
            let mut out: Vec<Term> = Vec::new();
            for piece in summands(top, true)? {
                out.push(signed(&quotient(piece, bottom), positive));
            }
            Some(out)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let (Some(base), Some(exponent)) = (args.first(), args.get(1)) else {
                unreachable!("arity checked by the guard");
            };
            if let Term::Num(Value::Exact(r)) = exponent
                && r.den == 1
                && (0..=MAX_POWER).contains(&r.num)
            {
                if r.num == 0 {
                    return Some(vec![signed(&Term::Num(Value::from_int(1)), positive)]);
                }
                let pieces = power(&merge_summands(summands(base, true)?), r.num)?;
                return Some(if positive { pieces } else { negated(pieces) });
            }
            // a^(b+c) -> a^b*a^c, splitting only the top-level sum of the
            // exponent so the products inside it stay whole.
            if matches!(
                exponent,
                Term::Op(OpKind::Add | OpKind::Sub | OpKind::Neg, _)
            ) {
                let mut pieces: Vec<(bool, Term)> = Vec::new();
                shallow_summands(exponent, true, &mut pieces);
                if pieces.len() >= 2 {
                    let mut factors: Vec<Term> = Vec::new();
                    for (sign, piece) in pieces {
                        let expanded = expand(&piece);
                        let power_exponent = if sign { expanded } else { negate(&expanded) };
                        factors.push(Term::Op(OpKind::Pow, vec![expand(base), power_exponent]));
                    }
                    let product = Term::Op(OpKind::Mul, factors);
                    return Some(vec![signed(&product, positive)]);
                }
            }
            Some(vec![signed(
                &Term::Op(OpKind::Pow, vec![expand(base), expand(exponent)]),
                positive,
            )])
        }
        Term::Num(_) | Term::Const(_) | Term::Var(_) => Some(vec![signed(term, positive)]),
        Term::Call(name, args) => Some(vec![signed(
            &Term::Call(name.clone(), args.iter().map(expand).collect()),
            positive,
        )]),
        Term::Op(op, args) => Some(vec![signed(
            &Term::Op(*op, args.iter().map(expand).collect()),
            positive,
        )]),
    }
}

/// Every product of one piece from `left` and one from `right`, or `None`
/// when that many terms would pass `MAX_SUMMANDS`.
fn cross(left: &[Term], right: &[Term]) -> Option<Vec<Term>> {
    let size = left.len().saturating_mul(right.len());
    if size > MAX_SUMMANDS {
        return None;
    }
    let mut out = Vec::with_capacity(size);
    for first in left {
        for second in right {
            out.push(Term::Op(OpKind::Mul, vec![first.clone(), second.clone()]));
        }
    }
    Some(out)
}

/// `base^exponent` as a sum, by repeated self-multiplication; every round is
/// grouped first so like terms meet and the count cannot blow up.
fn power(base: &[Term], exponent: i128) -> Option<Vec<Term>> {
    let mut acc = base.to_vec();
    for _ in 1..exponent {
        acc = merge_summands(cross(&acc, base)?);
    }
    Some(acc)
}

/// `piece / bottom`, folding a numeric denominator into a factor so the
/// coefficient lands where it reads best and constants still group —
/// `(2+4)/3` is `2`, not `2/3+4/3`.
fn quotient(piece: Term, bottom: &Term) -> Term {
    if let Term::Num(value) = bottom
        && !value.is_zero()
    {
        let reciprocal = Term::Op(
            OpKind::Div,
            vec![Term::Num(Value::from_int(1)), bottom.clone()],
        );
        Term::Op(OpKind::Mul, vec![reciprocal, piece])
    } else {
        Term::Op(OpKind::Div, vec![piece, bottom.clone()])
    }
}

/// The signed pieces of a top-level sum, without recursing into products —
/// used to split `a^(b+c)` into `a^b*a^c` while leaving each exponent piece
/// whole.
fn shallow_summands(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                shallow_summands(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            shallow_summands(&args[0], positive, out);
            shallow_summands(&args[1], !positive, out);
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            shallow_summands(&args[0], !positive, out);
        }
        _ => out.push((positive, term.clone())),
    }
}

/// `term` with its sign flipped, folded into the coefficient when the term is
/// a number or is already a negation.
fn negate(term: &Term) -> Term {
    match term {
        Term::Num(value) => Term::Num(value.neg()),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let Some(inner) = args.first() else {
                unreachable!("arity checked by the guard");
            };
            inner.clone()
        }
        _ => Term::Op(OpKind::Neg, vec![term.clone()]),
    }
}

/// `term` as the caller will read it: negated when `positive` is off.
fn signed(term: &Term, positive: bool) -> Term {
    if positive { term.clone() } else { negate(term) }
}

/// Every piece with its sign flipped, applied once at the end of a product
/// so `-(x*y)` is negated exactly one time.
fn negated(pieces: Vec<Term>) -> Vec<Term> {
    pieces.into_iter().map(|piece| negate(&piece)).collect()
}
