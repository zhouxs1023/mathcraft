//! Deterministic integer factorization.
//!
//! Trial division removes the small primes, Miller–Rabin proves the remaining
//! prime factors, and Pollard's rho splits composites. The Miller–Rabin bases
//! are a proof of primality only up to [`MAX_EXACT`], so larger inputs are
//! rejected instead of being guessed.

/// The largest input for which the Miller–Rabin bases below are a proof of
/// primality. Larger inputs stay unevaluated instead of being guessed.
pub(super) const MAX_EXACT: u128 = 3_317_044_064_679_887_385_961_981;

/// Deterministic Miller–Rabin bases for every `n <= MAX_EXACT`.
const MILLER_RABIN_BASES: [u128; 13] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41];

/// Primes pulled out before Pollard's rho runs.
const SMALL_PRIMES: [u128; 13] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41];

/// Prime factorization of `n >= 1`, ascending by prime, or `None` when the
/// input is out of range or Pollard's rho cannot split it.
pub(super) fn factorize(n: u128) -> Option<Vec<(u128, u32)>> {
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
pub(super) fn is_prime_u128(n: u128) -> bool {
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
pub(super) fn pollard_rho(n: u128) -> Option<u128> {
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

pub(super) fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

/// `a * b mod m`, avoiding the overflow of a plain `u128` multiplication.
pub(super) fn mul_mod(mut a: u128, mut b: u128, m: u128) -> u128 {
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

pub(super) fn pow_mod(mut base: u128, mut exponent: u128, m: u128) -> u128 {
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
