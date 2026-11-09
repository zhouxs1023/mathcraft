//! Elementary number-theory commands.
//!
//! [`number_theory_command`] answers the divisor and factorization functions
//! Maple exposes from its number-theory library: Euler's totient (`phi`), the
//! divisor-counting and divisor-summing functions (`tau`, `sigma`,
//! `SumOfDivisors`), the Möbius function, the set of positive divisors, and
//! `ifactors`.
//!
//! Answers stay exact integers. When an argument is outside the range the
//! implementation can factor deterministically, or a result does not fit in the
//! integer representation, the call is left unevaluated rather than answered
//! approximately.

use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// The largest input for which the Miller–Rabin bases below are a proof of
/// primality. Larger inputs stay unevaluated instead of being guessed.
const MAX_EXACT: u128 = 3_317_044_064_679_887_385_961_981;

/// Deterministic Miller–Rabin bases for every `n <= MAX_EXACT`.
const MILLER_RABIN_BASES: [u128; 13] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41];

/// Primes pulled out before Pollard's rho runs.
const SMALL_PRIMES: [u128; 13] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41];

/// Refuse to build a divisor set larger than this many elements.
const DIVISOR_LIMIT: u128 = 100_000;

/// Routes the number-theory names accepted by this module.
///
/// Returns `None` for any other name, and for arguments that are not exact
/// integers or that fall outside the supported range; the caller then keeps the
/// original call unevaluated.
pub fn number_theory_command(name: &str, children: &[Term]) -> Option<Term> {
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

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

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
    let factors = factorize(n)?;
    let mut sign: i128 = 1;
    for (_, exponent) in factors {
        if exponent > 1 {
            return Some(integer_term_unchecked(0));
        }
        sign = -sign;
    }
    Some(integer_term_unchecked(sign))
}

/// `divisors(n)` — the set of positive divisors.
fn divisors_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = positive_integer(n)?;
    let factors = factorize(n)?;

    let count = factors.iter().try_fold(1u128, |count, (_, exponent)| {
        count.checked_mul(u128::from(*exponent) + 1)
    })?;
    if count > DIVISOR_LIMIT {
        return None;
    }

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

// ---------------------------------------------------------------------------
// Argument extraction
// ---------------------------------------------------------------------------

/// Reads a term that evaluates to an exact integer.
fn integer_argument(term: &Term) -> Option<i128> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        _ => None,
    }
}

/// Reads a positive integer that the factorizer can handle.
fn positive_integer(term: &Term) -> Option<u128> {
    let value = integer_argument(term)?;
    if value < 1 {
        return None;
    }
    let value = u128::try_from(value).ok()?;
    (value <= MAX_EXACT).then_some(value)
}

fn nonnegative_integer(term: &Term) -> Option<u32> {
    let value = integer_argument(term)?;
    u32::try_from(value).ok()
}

fn integer_term(value: u128) -> Option<Term> {
    let value = i128::try_from(value).ok()?;
    Some(integer_term_unchecked(value))
}

fn integer_term_unchecked(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

// ---------------------------------------------------------------------------
// Factorization
// ---------------------------------------------------------------------------

/// Prime factorization of `n >= 1`, ascending by prime, or `None` when the
/// input is out of range or Pollard's rho cannot split it.
fn factorize(n: u128) -> Option<Vec<(u128, u32)>> {
    if n == 0 || n > MAX_EXACT {
        return None;
    }

    let mut factors = Vec::new();
    let mut rest = n;
    for prime in SMALL_PRIMES {
        if rest % prime == 0 {
            let mut exponent = 0u32;
            while rest % prime == 0 {
                rest /= prime;
                exponent += 1;
            }
            factors.push((prime, exponent));
        }
    }

    if rest > 1 {
        let mut primes = Vec::new();
        if !factor_rec(rest, &mut primes) {
            return None;
        }
        primes.sort_unstable();
        let mut index = 0;
        while index < primes.len() {
            let prime = primes[index];
            let mut exponent = 0u32;
            while index < primes.len() && primes[index] == prime {
                exponent += 1;
                index += 1;
            }
            factors.push((prime, exponent));
        }
    }

    factors.sort_unstable_by_key(|(prime, _)| *prime);
    Some(factors)
}

fn factor_rec(n: u128, out: &mut Vec<u128>) -> bool {
    if n == 1 {
        return true;
    }
    if is_prime_u128(n) {
        out.push(n);
        return true;
    }
    let Some(divisor) = pollard_rho(n) else {
        return false;
    };
    factor_rec(divisor, out) && factor_rec(n / divisor, out)
}

/// Deterministic Miller–Rabin for `n <= MAX_EXACT`.
fn is_prime_u128(n: u128) -> bool {
    if n < 2 {
        return false;
    }
    for prime in MILLER_RABIN_BASES {
        if n == prime {
            return true;
        }
        if n % prime == 0 {
            return false;
        }
    }

    let mut odd = n - 1;
    let shift = odd.trailing_zeros();
    odd >>= shift;

    'witness: for base in MILLER_RABIN_BASES {
        let base = base % n;
        if base == 0 {
            continue;
        }
        let mut power = pow_mod(base, odd, n);
        if power == 1 || power == n - 1 {
            continue;
        }
        for _ in 1..shift {
            power = mul_mod(power, power, n);
            if power == n - 1 {
                continue 'witness;
            }
        }
        return false;
    }
    true
}

/// Pollard's rho with Floyd cycle detection. Returns a non-trivial factor.
fn pollard_rho(n: u128) -> Option<u128> {
    if n % 2 == 0 {
        return Some(2);
    }
    if n % 3 == 0 {
        return Some(3);
    }

    for constant in 1u128..64 {
        let f = |x: u128| (mul_mod(x, x, n) + constant) % n;
        let mut x = 2u128;
        let mut y = 2u128;
        let mut divisor = 1u128;
        let mut steps = 0u32;
        while divisor == 1 && steps < 1_000_000 {
            x = f(x);
            y = f(f(y));
            divisor = gcd_u128(x.abs_diff(y), n);
            steps += 1;
        }
        if divisor > 1 && divisor < n {
            return Some(divisor);
        }
    }
    None
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

/// `a * b mod m`, avoiding the overflow of a plain `u128` multiplication.
fn mul_mod(mut a: u128, mut b: u128, m: u128) -> u128 {
    let mut result = 0u128;
    a %= m;
    while b > 0 {
        if b & 1 == 1 {
            result = (result + a) % m;
        }
        a = (a + a) % m;
        b >>= 1;
    }
    result
}

fn pow_mod(mut base: u128, mut exponent: u128, m: u128) -> u128 {
    let mut result = 1u128;
    base %= m;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = mul_mod(result, base, m);
        }
        base = mul_mod(base, base, m);
        exponent >>= 1;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn factor_string(n: u128) -> String {
        factorize(n)
            .unwrap()
            .into_iter()
            .map(|(prime, exponent)| format!("{prime}^{exponent}"))
            .collect::<Vec<_>>()
            .join("*")
    }

    #[test]
    fn factorizes_small_and_large_numbers() {
        assert_eq!(factor_string(360), "2^3*3^2*5^1");
        assert_eq!(factor_string(97), "97^1");
        assert_eq!(factor_string(1_000_000_007), "1000000007^1");
        assert_eq!(
            factor_string(1_000_000_007 * 1_000_000_009),
            "1000000007^1*1000000009^1"
        );
    }

    #[test]
    fn miller_rabin_agrees_with_small_primes() {
        assert!(is_prime_u128(2));
        assert!(is_prime_u128(97));
        assert!(!is_prime_u128(1));
        assert!(!is_prime_u128(561));
        assert!(is_prime_u128(2u128.pow(61) - 1));
    }

    #[test]
    fn divisor_algebra_matches_known_values() {
        assert_eq!(factor_string(52), "2^2*13^1");
        assert_eq!(factor_string(2u128.pow(10) * 3u128.pow(5)), "2^10*3^5");
    }
}
