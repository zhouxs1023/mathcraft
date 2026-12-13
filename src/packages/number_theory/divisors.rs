//! Divisor and factorization commands: `phi`, `tau`, `sigma`, `mobius`,
//! `divisors`, and `ifactors`.

use super::factorization::{factorize, is_prime_u128};
use super::{
    integer_argument, integer_term, integer_term_unchecked, nonnegative_integer, positive_integer,
};
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Refuse to build a divisor set larger than this many elements.
const DIVISOR_LIMIT: u128 = 100_000;

/// Routes the divisor-oriented names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "phi" | "Totient" => totient_command(children),
        "tau" => divisor_sum_command(children, 0),
        "sigma" => sigma_command(children),
        "SumOfDivisors" => sum_of_divisors_command(children),
        "mobius" => mobius_command(children),
        "divisors" | "Divisors" => divisors_command(children),
        "ifactors" => ifactors_command(children),
        "FactorInteger" => factor_integer_command(children),
        _ => None,
    }
}

/// `phi(n)` — Euler's totient: the number of integers in `1..n` coprime to `n`.
fn totient_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = positive_integer(n)?;
    let factors = factorize(n)?;
    let mut result = n;
    for (prime, _) in factors {
        result = result / prime * (prime - 1);
    }
    integer_term(result)
}

/// `tau(n)` and `sigma(n)`, plus `SumOfDivisors(n[, k])`.
///
/// Maple's one-dimensional `sigma(n)` is the sum of the positive divisors;
/// its two-dimensional `sigma[k](n)` arrives here as `sigma(k, n)` because the
/// parser puts the subscript first.
fn sigma_command(children: &[Term]) -> Option<Term> {
    match children {
        [_] => divisor_sum_command(children, 1),
        [k, n] => {
            let k = nonnegative_integer(k)?;
            divisor_sum_command(&[n.clone()], k)
        }
        _ => None,
    }
}

fn sum_of_divisors_command(children: &[Term]) -> Option<Term> {
    match children {
        [_] => divisor_sum_command(children, 1),
        [n, k] => {
            let k = nonnegative_integer(k)?;
            divisor_sum_command(&[n.clone()], k)
        }
        _ => None,
    }
}

/// Sum of the `k`-th powers of the positive divisors of `n`; `k = 0` is the
/// number of divisors. `sigma(0)` and `tau(0)` stay unevaluated.
fn divisor_sum_command(children: &[Term], k: u32) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = positive_integer(n)?;
    let factors = factorize(n)?;

    if k == 0 {
        let mut count: u128 = 1;
        for (_, exponent) in factors {
            count = count.checked_mul(u128::from(exponent) + 1)?;
        }
        return integer_term(count);
    }

    let mut total: u128 = 1;
    for (prime, exponent) in factors {
        // 1 + p^k + ... + p^(k*e), accumulating with overflow checks.
        let prime_power = prime.checked_pow(k)?;
        let mut term: u128 = 1;
        let mut geometric: u128 = 1;
        for _ in 0..exponent {
            term = term.checked_mul(prime_power)?;
            geometric = geometric.checked_add(term)?;
        }
        total = total.checked_mul(geometric)?;
    }
    integer_term(total)
}

/// Maple's Möbius function: `0` when `n` has a squared prime factor, otherwise
/// `(-1)^r` for `r` distinct prime factors. `mobius(1)` is `1`.
fn mobius_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = positive_integer(n)?;
    Some(integer_term_unchecked(mobius_value(n)?))
}

/// The Möbius function of a positive integer whose factorization is in range.
pub(super) fn mobius_value(n: u128) -> Option<i128> {
    let factors = factorize(n)?;
    let mut sign: i128 = 1;
    for (_, exponent) in factors {
        if exponent > 1 {
            return Some(0);
        }
        sign = -sign;
    }
    Some(sign)
}

/// The sorted positive divisors of `n`, or `None` when `n` is out of range.
pub(super) fn positive_divisors(n: u128) -> Option<Vec<u128>> {
    let factors = factorize(n)?;
    let mut divisors: Vec<u128> = vec![1];
    for (prime, exponent) in factors {
        let base = divisors.len();
        let mut power = 1u128;
        for _ in 0..exponent {
            power = power.checked_mul(prime)?;
            for index in 0..base {
                let divisor = divisors[index].checked_mul(power)?;
                divisors.push(divisor);
            }
        }
    }
    divisors.sort_unstable();
    Some(divisors)
}

/// `divisors(n)` — the set of positive divisors.
fn divisors_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    // Maple defines the divisor set of zero as empty. Other non-positive
    // arguments stay unevaluated.
    if integer_argument(n)? == 0 {
        return Some(Term::Call("set".to_owned(), Vec::new()));
    }
    let n = positive_integer(n)?;

    let divisors = positive_divisors(n)?;
    if divisors.len() as u128 > DIVISOR_LIMIT {
        return None;
    }

    let terms: Option<Vec<Term>> = divisors
        .into_iter()
        .map(|divisor| integer_term(divisor))
        .collect();
    Some(Term::Call("set".to_owned(), terms?))
}

/// `ifactors(n [, opt])` — `[sign, [[p, e], ...]]`, Maple's list form of a
/// factorization. `0` is `[0, []]`; rational denominators carry negative
/// exponents. `opt` selects the easy/easyfunc placeholder style.
fn ifactors_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() || children.len() > 2 {
        return None;
    }
    let value = collapse(&children[0]).ok().flatten();
    let rational = match value {
        Some(Value::Exact(r)) => r,
        _ => {
            let Some(rational) = rational_argument(&children[0]) else {
                return None;
            };
            rational
        }
    };
    let option = if children.len() == 2 {
        Some(match_name(&children[1])?)
    } else {
        None
    };

    if rational.num == 0 {
        return Some(Term::Call("list".to_owned(), vec![
            integer_term_unchecked(0),
            Term::Call("list".to_owned(), Vec::new()),
        ]));
    }

    let sign = if rational.num < 0 { -1 } else { 1 };
    let numer = rational.num.unsigned_abs();
    let denom = rational.den.unsigned_abs();
    let mut factor_terms = ifactor_pairs(numer, option)?;
    if denom != 1 {
        for (prime, exponent) in ifactor_pairs(denom, option)? {
            factor_terms.push((prime, -(exponent as i128)));
        }
    }
    factor_terms.sort_by(|(left, _), (right, _)| factor_key(left).cmp(&factor_key(right)));

    let factor_terms: Vec<Term> = factor_terms
        .into_iter()
        .map(|(prime, exponent)| {
            Term::Call(
                "list".to_owned(),
                vec![prime, integer_term_unchecked(exponent)],
            )
        })
        .collect();

    Some(Term::Call(
        "list".to_owned(),
        vec![
            integer_term_unchecked(sign),
            Term::Call("list".to_owned(), factor_terms),
        ],
    ))
}

/// `FactorInteger(n)` — a conservative list-of-pairs factorization.
///
/// Maple has no top-level `FactorInteger`; its `MmaTranslator[Mma]` version
/// prints a flat `p, e` sequence. This command instead returns the nested list
/// `[[p, e], ...]` and is documented as a non-Maple spelling. Positive
/// integers only; zero, negatives, symbols, and out-of-range values stay
/// unevaluated.
fn factor_integer_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = positive_integer(n)?;
    let factors = factorize(n)?;
    let terms: Option<Vec<Term>> = factors
        .into_iter()
        .map(|(prime, exponent)| {
            Some(Term::Call(
                "list".to_owned(),
                vec![
                    integer_term(prime)?,
                    integer_term_unchecked(i128::from(exponent)),
                ],
            ))
        })
        .collect();
    Some(Term::Call("list".to_owned(), terms?))
}

fn rational_argument(term: &Term) -> Option<super::Rat> {
    match term {
        Term::Num(Value::Exact(r)) => Some(*r),
        Term::Op(crate::dag::symbol::OpKind::Neg, args) if args.len() == 1 => match &args[0] {
            Term::Num(Value::Exact(r)) => r.neg(),
            _ => None,
        },
        _ => None,
    }
}

fn factor_key(term: &Term) -> (u8, String) {
    match term {
        Term::Num(Value::Exact(r)) => {
            let Ok(value) = u128::try_from(r.num) else {
                return (2, String::new());
            };
            (0, format!("{value:039}"))
        }
        Term::Var(name) => (1, name.clone()),
        _ => (2, String::new()),
    }
}

fn match_name(term: &Term) -> Option<&'static str> {
    let name = match term {
        Term::Var(name) => name.as_str(),
        Term::Call(name, args) if name == "uneval" && args.len() == 1 => match &args[0] {
            Term::Var(name) => name.as_str(),
            _ => return None,
        },
        _ => return None,
    };
    match name {
        "easy" => Some("easy"),
        "easyfunc" => Some("easyfunc"),
        "pollard" | "mpqs" | "mpqsmixed" | "morrbril" | "squfof" | "lenstra" | "mixed" => {
            Some("full")
        }
        _ => None,
    }
}

fn ifactor_pairs(n: u128, option: Option<&str>) -> Option<Vec<(Term, i128)>> {
    if n == 0 {
        return Some(Vec::new());
    }
    match option {
        Some("easy") | Some("easyfunc") => {
            let mut pairs = Vec::new();
            let mut rest = n;
            for prime in 2u128..10_000u128 {
                if prime * prime > rest {
                    break;
                }
                if !is_prime_u128(prime) {
                    continue;
                }
                if rest % prime == 0 {
                    let mut exponent = 0i128;
                    while rest % prime == 0 {
                        rest /= prime;
                        exponent += 1;
                    }
                    pairs.push((integer_term_unchecked(prime as i128), exponent));
                }
            }
            if rest > 1 {
                if is_prime_u128(rest) {
                    pairs.push((integer_term_unchecked(rest as i128), 1));
                } else if option == Some("easyfunc") {
                    pairs.push((
                        Term::Var(format!("_c_1({rest})")),
                        1,
                    ));
                } else {
                    let digits = rest.to_string().len();
                    pairs.push((Term::Var(format!("_c{digits}_1")), 1));
                }
            }
            Some(pairs)
        }
        _ => Some(
            factorize(n)?
                .into_iter()
                .map(|(prime, exponent)| {
                    (integer_term_unchecked(prime as i128), i128::from(exponent))
                })
                .collect(),
        ),
    }
}
