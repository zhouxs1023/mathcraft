//! Divisor and factorization commands: `phi`, `tau`, `sigma`, `mobius`,
//! `divisors`, and `ifactors`.

use super::factorization::factorize;
use super::{
    integer_argument, integer_term, integer_term_unchecked, nonnegative_integer, positive_integer,
};
use crate::symbolic::pipeline::Term;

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

/// `ifactors(n)` — `[sign, [[p, e], ...]]`, Maple's list form of a
/// factorization. `1` and `-1` have no prime factors; `0` stays unevaluated.
fn ifactors_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let value = integer_argument(n)?;
    let sign = if value < 0 { -1 } else { 1 };
    let magnitude = value.unsigned_abs();
    let factors = factorize(magnitude)?;

    let factor_terms: Vec<Term> = factors
        .into_iter()
        .map(|(prime, exponent)| {
            Term::Call(
                "list".to_owned(),
                vec![
                    integer_term_unchecked(prime as i128),
                    integer_term_unchecked(i128::from(exponent)),
                ],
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
