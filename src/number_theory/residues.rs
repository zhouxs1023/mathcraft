//! Quadratic-residue, multiplicative-order, and Carmichael commands.
//!
//! `legendre` and `jacobi` answer the quadratic-character symbols; `order` and
//! `primroot` work in the unit group modulo `n`; `lambda` is the Carmichael
//! exponent. Every command stays unevaluated when an argument is outside the
//! deterministic range or when the requested object does not exist.

use super::factorization::{factorize, gcd_u128, is_prime_u128, pow_mod};
use super::{integer_argument, integer_term, integer_term_unchecked, positive_integer};
use crate::symbolic::pipeline::Term;

/// Stop searching for the smallest primitive root after this many candidates.
const PRIMROOT_SEARCH_LIMIT: u128 = 1_000_000;

/// Routes the residue-theoretic names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "legendre" => legendre_command(children),
        "jacobi" => jacobi_command(children),
        "order" => order_command(children),
        "primroot" => primroot_command(children),
        "lambda" => lambda_command(children),
        _ => None,
    }
}

/// `legendre(a, p)` — the Legendre symbol `(a/p)`: `1` for a quadratic
/// residue, `-1` for a nonresidue, and `0` when `p` divides `a`.
///
/// `p` must be prime. For `p = 2` Maple follows the Kronecker extension:
/// the symbol is `0` for even `a`, `1` for `a = ±1 (mod 8)`, and `-1` for
/// `a = ±3 (mod 8)`.
fn legendre_command(children: &[Term]) -> Option<Term> {
    let [a, p] = children else {
        return None;
    };
    let a = integer_argument(a)?;
    let p = positive_integer(p)?;

    if p == 2 {
        let residue = a.rem_euclid(8);
        let value = if residue % 2 == 0 {
            0
        } else if residue == 1 || residue == 7 {
            1
        } else {
            -1
        };
        return Some(integer_term_unchecked(value));
    }

    if p < 3 || p % 2 == 0 || !is_prime_u128(p) {
        return None;
    }

    let a = a.rem_euclid(p as i128) as u128;
    let value = if a == 0 {
        0
    } else if pow_mod(a, (p - 1) / 2, p) == 1 {
        1
    } else {
        -1
    };
    Some(integer_term_unchecked(value))
}

/// `jacobi(a, n)` — the Jacobi symbol `(a/n)` for an odd positive `n`.
fn jacobi_command(children: &[Term]) -> Option<Term> {
    let [a, n] = children else {
        return None;
    };
    let a = integer_argument(a)?;
    let n = positive_integer(n)?;
    if n % 2 == 0 {
        return None;
    }
    Some(integer_term_unchecked(jacobi(a, n)))
}

/// The Jacobi symbol, by the standard reciprocity algorithm.
fn jacobi(a: i128, n: u128) -> i128 {
    let mut a = a.rem_euclid(n as i128);
    let mut n = n as i128;
    let mut result = 1i128;

    while a != 0 {
        while a % 2 == 0 {
            a /= 2;
            if n % 8 == 3 || n % 8 == 5 {
                result = -result;
            }
        }
        std::mem::swap(&mut a, &mut n);
        if a % 4 == 3 && n % 4 == 3 {
            result = -result;
        }
        a %= n;
    }

    if n == 1 { result } else { 0 }
}

/// `order(a, n)` — the multiplicative order of `a` modulo `n`.
///
/// The order is defined only when `a` is a unit; a non-coprime pair stays
/// unevaluated rather than being answered with a placeholder.
fn order_command(children: &[Term]) -> Option<Term> {
    let [a, n] = children else {
        return None;
    };
    let a = integer_argument(a)?;
    let n = positive_integer(n)?;
    if n < 2 {
        return None;
    }

    let a = a.rem_euclid(n as i128) as u128;
    if gcd_u128(a, n) != 1 {
        return None;
    }

    let factors = factorize(n)?;
    let phi = totient_from_factors(&factors)?;
    let phi_factors = factorize(phi)?;
    integer_term(order_from_phi(a, n, phi, &phi_factors)?)
}

/// Divides `phi(n)` down to the order using its prime factors.
fn order_from_phi(a: u128, n: u128, phi: u128, phi_factors: &[(u128, u32)]) -> Option<u128> {
    let mut order = phi;
    for &(prime, _) in phi_factors {
        while order % prime == 0 && pow_mod(a, order / prime, n) == 1 {
            order /= prime;
        }
    }
    (order >= 1).then_some(order)
}

/// `primroot(n)` — the smallest primitive root modulo `n`.
///
/// Primitive roots exist only for `1`, `2`, `4`, `p^k`, and `2*p^k` with `p`
/// an odd prime; every other modulus stays unevaluated.
fn primroot_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = positive_integer(n)?;
    if n < 2 {
        return None;
    }

    let factors = factorize(n)?;
    if !has_primitive_root(n, &factors) {
        return None;
    }

    let phi = totient_from_factors(&factors)?;
    let phi_factors = factorize(phi)?;
    let limit = n.min(PRIMROOT_SEARCH_LIMIT);
    for candidate in 1u128..limit {
        if gcd_u128(candidate, n) != 1 {
            continue;
        }
        if order_from_phi(candidate, n, phi, &phi_factors) == Some(phi) {
            return integer_term(candidate);
        }
    }
    None
}

/// Whether the multiplicative group modulo `n` is cyclic.
fn has_primitive_root(n: u128, factors: &[(u128, u32)]) -> bool {
    if n == 2 || n == 4 {
        return true;
    }
    match factors {
        [(prime, _)] => *prime != 2,
        [(2, 1), (prime, _)] => *prime != 2,
        _ => false,
    }
}

/// `lambda(n)` — the Carmichael exponent: the least positive `k` with
/// `a^k = 1 (mod n)` for every unit `a`.
fn lambda_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = positive_integer(n)?;
    let factors = factorize(n)?;

    let mut lambda = 1u128;
    for (prime, exponent) in factors {
        let term = if prime == 2 {
            match exponent {
                1 => 1,
                2 => 2,
                _ => 1u128.checked_shl(exponent - 2)?,
            }
        } else {
            prime.checked_pow(exponent - 1)?.checked_mul(prime - 1)?
        };
        lambda = lcm_u128(lambda, term)?;
    }
    integer_term(lambda)
}

fn totient_from_factors(factors: &[(u128, u32)]) -> Option<u128> {
    let mut result = 1u128;
    for &(prime, exponent) in factors {
        let term = (prime.checked_pow(exponent)? / prime).checked_mul(prime - 1)?;
        result = result.checked_mul(term)?;
    }
    Some(result)
}

fn lcm_u128(a: u128, b: u128) -> Option<u128> {
    a.checked_div(gcd_u128(a, b))?.checked_mul(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legendre_and_jacobi_match_known_values() {
        assert_eq!(legendre_command(&[int(2), int(7)]), Some(int(1)));
        assert_eq!(legendre_command(&[int(3), int(7)]), Some(int(-1)));
        assert_eq!(legendre_command(&[int(7), int(7)]), Some(int(0)));
        assert_eq!(legendre_command(&[int(5), int(13)]), Some(int(-1)));

        assert_eq!(jacobi_command(&[int(2), int(15)]), Some(int(1)));
        assert_eq!(jacobi_command(&[int(7), int(15)]), Some(int(-1)));
        assert_eq!(jacobi_command(&[int(5), int(21)]), Some(int(1)));
        assert_eq!(jacobi_command(&[int(9), int(1)]), Some(int(1)));
    }

    #[test]
    fn orders_and_primitive_roots_match_known_values() {
        assert_eq!(order_command(&[int(2), int(7)]), Some(int(3)));
        assert_eq!(order_command(&[int(3), int(7)]), Some(int(6)));
        assert_eq!(order_command(&[int(2), int(9)]), Some(int(6)));
        assert_eq!(order_command(&[int(2), int(8)]), None);

        assert_eq!(primroot_command(&[int(2)]), Some(int(1)));
        assert_eq!(primroot_command(&[int(4)]), Some(int(3)));
        assert_eq!(primroot_command(&[int(5)]), Some(int(2)));
        assert_eq!(primroot_command(&[int(7)]), Some(int(3)));
        assert_eq!(primroot_command(&[int(11)]), Some(int(2)));
        assert_eq!(primroot_command(&[int(8)]), None);
    }

    #[test]
    fn carmichael_exponent_matches_known_values() {
        assert_eq!(lambda_command(&[int(1)]), Some(int(1)));
        assert_eq!(lambda_command(&[int(2)]), Some(int(1)));
        assert_eq!(lambda_command(&[int(4)]), Some(int(2)));
        assert_eq!(lambda_command(&[int(8)]), Some(int(2)));
        assert_eq!(lambda_command(&[int(16)]), Some(int(4)));
        assert_eq!(lambda_command(&[int(15)]), Some(int(4)));
        assert_eq!(lambda_command(&[int(21)]), Some(int(6)));
        assert_eq!(lambda_command(&[int(360)]), Some(int(12)));
    }

    fn int(value: i128) -> Term {
        integer_term_unchecked(value)
    }
}
