//! Additional Maple `numtheory` commands.
//!
//! Each command stays unevaluated when its arguments are outside the range the
//! implementation can answer exactly, matching the rest of this package.

use super::{integer_argument, integer_term, integer_term_unchecked};
use super::factorization::{MAX_EXACT, factorize, is_prime_u128, pow_mod};
use crate::symbolic::pipeline::Term;

/// Routes the additional names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "bigomega" => bigomega_command(children),
        "factorset" => factorset_command(children),
        "issqrfree" => issqrfree_command(children),
        "pi" => prime_counting_command(children),
        "safeprime" => safeprime_command(children),
        _ => None,
    }
}

/// `bigomega(n)` — the number of prime divisors of `n`, counted with
/// multiplicity. `bigomega(1)` is `0`; the sign of a negative argument is
/// ignored, and zero stays unevaluated.
fn bigomega_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n == 0 {
        return None;
    }
    let magnitude = n.unsigned_abs();
    if magnitude > MAX_EXACT {
        return None;
    }
    let count: u32 = factorize(magnitude)?.into_iter().map(|(_, e)| e).sum();
    integer_term(u128::from(count))
}

/// `factorset(n)` — the set of distinct prime factors of `n`. The sign is
/// ignored, `factorset(1)` is the empty set, and zero stays unevaluated.
fn factorset_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n == 0 {
        return None;
    }
    let factors = factorize(n.unsigned_abs())?;
    let terms: Option<Vec<Term>> = factors
        .into_iter()
        .map(|(prime, _)| integer_term(prime))
        .collect();
    Some(Term::Call("set".to_owned(), terms?))
}

/// Maple's `true`/`false` answers.
fn boolean(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

/// `issqrfree(n)` — whether `n` is squarefree. `1` is squarefree; zero and
/// inputs outside the deterministic factorization range stay unevaluated.
fn issqrfree_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n == 0 {
        return None;
    }
    let factors = factorize(n.unsigned_abs())?;
    Some(boolean(factors.iter().all(|(_, exponent)| *exponent == 1)))
}

/// `pi(n)` — the number of primes at most `n`, by sieve of Eratosthenes.
const SIEVE_LIMIT: u128 = 10_000_000;

fn prime_counting_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n < 2 {
        return Some(integer_term_unchecked(0));
    }
    let n = u128::try_from(n).ok()?;
    if n > SIEVE_LIMIT {
        return None;
    }
    let mut composite = vec![false; (n + 1) as usize];
    let mut count = 0u128;
    for candidate in 2..=n {
        if !composite[candidate as usize] {
            count += 1;
            if candidate <= n / candidate {
                let mut multiple = candidate * candidate;
                while multiple <= n {
                    composite[multiple as usize] = true;
                    multiple += candidate;
                }
            }
        }
    }
    integer_term(count)
}

/// `safeprime(n)` — the least prime `p > n` with `(p-1)/2` also prime.
fn safeprime_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    let mut candidate = n.checked_add(1)?.max(2);
    for _ in 0..10_000 {
        let half = candidate.checked_sub(1)? / 2;
        if let (Ok(p), Ok(h)) = (u128::try_from(candidate), u128::try_from(half))
            && is_prime_u128(p)
            && is_prime_u128(h)
        {
            return integer_term(p);
        }
        candidate = candidate.checked_add(1)?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(value: i128) -> Term {
        integer_term_unchecked(value)
    }

    #[test]
    fn bigomega_counts_prime_factors_with_multiplicity() {
        assert_eq!(bigomega_command(&[int(1)]), Some(int(0)));
        assert_eq!(bigomega_command(&[int(12)]), Some(int(3)));
        assert_eq!(bigomega_command(&[int(97)]), Some(int(1)));
        assert_eq!(bigomega_command(&[int(962_500)]), Some(int(9)));
        assert_eq!(bigomega_command(&[int(-12)]), Some(int(3)));
        assert_eq!(bigomega_command(&[int(0)]), None);
    }

    #[test]
    fn factorset_returns_distinct_prime_factors() {
        assert_eq!(
            factorset_command(&[int(96)]),
            Some(Term::Call("set".to_owned(), vec![int(2), int(3)]))
        );
        assert_eq!(
            factorset_command(&[int(1)]),
            Some(Term::Call("set".to_owned(), vec![]))
        );
        assert_eq!(factorset_command(&[int(0)]), None);
    }

    #[test]
    fn issqrfree_detects_squared_prime_factors() {
        assert_eq!(issqrfree_command(&[int(1)]), Some(boolean(true)));
        assert_eq!(issqrfree_command(&[int(20)]), Some(boolean(false)));
        assert_eq!(issqrfree_command(&[int(21)]), Some(boolean(true)));
        assert_eq!(issqrfree_command(&[int(0)]), None);
    }

    #[test]
    fn prime_counting_matches_known_values() {
        assert_eq!(prime_counting_command(&[int(1)]), Some(int(0)));
        assert_eq!(prime_counting_command(&[int(10)]), Some(int(4)));
        assert_eq!(prime_counting_command(&[int(100)]), Some(int(25)));
        assert_eq!(prime_counting_command(&[int(1000)]), Some(int(168)));
    }

    #[test]
    fn safeprime_finds_prime_with_prime_half() {
        assert_eq!(safeprime_command(&[int(8)]), Some(int(11)));
        assert_eq!(safeprime_command(&[int(12)]), Some(int(23)));
    }
}
