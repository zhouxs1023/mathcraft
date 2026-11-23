//! Quadratic-residue, multiplicative-order, and Carmichael commands.
//!
//! `legendre` and `jacobi` answer the quadratic-character symbols; `order` and
//! `primroot` work in the unit group modulo `n`; `lambda` is the Carmichael
//! exponent. Every command stays unevaluated when an argument is outside the
//! deterministic range or when the requested object does not exist.

use super::factorization::{factorize, gcd_u128, is_prime_u128, mul_mod, pow_mod};
use super::{integer_argument, integer_term, integer_term_unchecked, positive_integer};
use crate::symbolic::pipeline::Term;

/// Stop searching for the smallest primitive root after this many candidates.
const PRIMROOT_SEARCH_LIMIT: u128 = 1_000_000;

/// Stop enumerating composite-modulus square roots after this modulus.
const MSQRT_SEARCH_LIMIT: u128 = 1_000_000;

/// Stop enumerating modular `r`-th roots after this modulus.
const MROOT_SEARCH_LIMIT: u128 = 100_000;

/// Routes the residue-theoretic names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "legendre" => legendre_command(children),
        "jacobi" => jacobi_command(children),
        "order" => order_command(children),
        "primroot" => primroot_command(children),
        "lambda" => lambda_command(children),
        "msqrt" => msqrt_command(children),
        "mroot" => mroot_command(children),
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
pub(super) fn jacobi(a: i128, n: u128) -> i128 {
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

/// `msqrt(x, n)` — a nonnegative square root of `x` modulo `n`.
///
/// Maple answers *one* root when one exists and `FAIL` otherwise. The
/// smallest nonnegative root is returned here so the answer is reproducible.
/// Large composite moduli stay unevaluated rather than being searched
/// exhaustively.
fn msqrt_command(children: &[Term]) -> Option<Term> {
    let [x, n] = children else {
        return None;
    };
    let x = integer_argument(x)?;
    let n = positive_integer(n)?;
    let residue = x.rem_euclid(n as i128) as u128;
    match square_root(residue, n)? {
        Some(root) => integer_term(root),
        None => Some(Term::Var("FAIL".to_owned())),
    }
}

/// A square root of `a` modulo `n`.
///
/// The outer `Option` is `None` when the modulus is too large for the
/// deterministic search; the inner `Option` is `None` when no root exists.
pub(super) fn square_root(a: u128, n: u128) -> Option<Option<u128>> {
    if n == 1 {
        return Some(Some(0));
    }
    let a = a % n;
    if a == 0 {
        return Some(Some(0));
    }
    if n == 2 {
        return Some(Some(1));
    }

    if is_prime_u128(n) {
        if pow_mod(a, (n - 1) / 2, n) != 1 {
            return Some(None);
        }
        let root = tonelli_shanks(a, n)?;
        return Some(Some(root.min(n - root)));
    }

    if n <= MSQRT_SEARCH_LIMIT {
        return Some(smallest_root(a, 2, n));
    }
    None
}

/// `mroot(x, r, p)` — an `r`-th root of `x` modulo `p`.
///
/// As in Maple, the root order `r` must be prime. A root that does not exist
/// answers `FAIL`; an unsupported modulus stays unevaluated.
fn mroot_command(children: &[Term]) -> Option<Term> {
    let [x, r, p] = children else {
        return None;
    };
    let x = integer_argument(x)?;
    let r = integer_argument(r)?;
    let p = positive_integer(p)?;
    if r < 2 {
        return None;
    }
    let r = u128::try_from(r).ok()?;
    if !is_prime_u128(r) {
        return None;
    }

    let residue = x.rem_euclid(p as i128) as u128;
    match modular_root(residue, r, p)? {
        Some(root) => integer_term(root),
        None => Some(Term::Var("FAIL".to_owned())),
    }
}

/// An `r`-th root of `a` modulo `p`.
///
/// The outer `Option` is `None` when the modulus is too large for the
/// deterministic search; the inner `Option` is `None` when no root exists.
fn modular_root(a: u128, r: u128, p: u128) -> Option<Option<u128>> {
    if p == 1 {
        return Some(Some(0));
    }
    let a = a % p;
    if a == 0 {
        return Some(Some(0));
    }
    if p == 2 {
        return Some(Some(a % 2));
    }

    if is_prime_u128(p) {
        let order = p - 1;
        let common = gcd_u128(r, order);
        if pow_mod(a, order / common, p) != 1 {
            return Some(None);
        }
        if common == 1 {
            // The exponent map is a bijection: invert it modulo p-1.
            let inverse = mod_inverse(r % order, order)?;
            return Some(Some(pow_mod(a, inverse, p)));
        }
        if p <= MROOT_SEARCH_LIMIT {
            return Some(smallest_root(a, r, p));
        }
        return None;
    }

    if p <= MROOT_SEARCH_LIMIT {
        return Some(smallest_root(a, r, p));
    }
    None
}

/// The smallest `y` in `0..n` with `y^r = a (mod n)`, if one exists.
fn smallest_root(a: u128, r: u128, n: u128) -> Option<u128> {
    (0..n).find(|candidate| pow_mod(*candidate, r, n) == a % n)
}

/// Tonelli–Shanks square root modulo an odd prime `p`.
fn tonelli_shanks(a: u128, p: u128) -> Option<u128> {
    if a == 0 {
        return Some(0);
    }
    if p == 2 {
        return Some(a % 2);
    }
    if p % 4 == 3 {
        return Some(pow_mod(a, (p + 1) / 4, p));
    }

    let mut q = p - 1;
    let mut s = 0u32;
    while q % 2 == 0 {
        q /= 2;
        s += 1;
    }

    // A quadratic nonresidue generates the 2-Sylow subgroup.
    let mut z = 2u128;
    while pow_mod(z, (p - 1) / 2, p) != p - 1 {
        z += 1;
        if z >= p {
            return None;
        }
    }

    let mut m = s;
    let mut c = pow_mod(z, q, p);
    let mut t = pow_mod(a, q, p);
    let mut r = pow_mod(a, (q + 1) / 2, p);

    while t != 1 {
        let mut i = 1u32;
        let mut square = mul_mod(t, t, p);
        while square != 1 {
            square = mul_mod(square, square, p);
            i += 1;
            if i == m {
                return None;
            }
        }
        let exponent = 1u128.checked_shl(m - i - 1)?;
        let b = pow_mod(c, exponent, p);
        r = mul_mod(r, b, p);
        let b_squared = mul_mod(b, b, p);
        t = mul_mod(t, b_squared, p);
        c = b_squared;
        m = i;
    }

    Some(r)
}

/// The inverse of `a` modulo `m`, when `gcd(a, m) = 1`.
fn mod_inverse(a: u128, m: u128) -> Option<u128> {
    let (mut old_r, mut r) = (a as i128, m as i128);
    let (mut old_s, mut s) = (1i128, 0i128);
    while r != 0 {
        let quotient = old_r / r;
        let next_r = old_r - quotient * r;
        old_r = r;
        r = next_r;
        let next_s = old_s - quotient * s;
        old_s = s;
        s = next_s;
    }
    if old_r != 1 {
        return None;
    }
    Some(old_s.rem_euclid(m as i128) as u128)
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

    #[test]
    fn modular_square_roots_match_their_definition() {
        assert_eq!(msqrt_command(&[int(0), int(7)]), Some(int(0)));
        assert_eq!(msqrt_command(&[int(4), int(7)]), Some(int(2)));
        assert_eq!(msqrt_command(&[int(9), int(15)]), Some(int(3)));
        assert_eq!(
            msqrt_command(&[int(2), int(3)]),
            Some(Term::Var("FAIL".to_owned()))
        );
        assert_eq!(
            msqrt_command(&[int(7), int(8)]),
            Some(Term::Var("FAIL".to_owned()))
        );

        // A large prime modulus uses Tonelli-Shanks; check the answer by
        // squaring it again.
        let root = match msqrt_command(&[int(3), int(12347)]) {
            Some(Term::Num(crate::symbolic::value::Value::Exact(rational))) => rational.num,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!((root * root).rem_euclid(12347), 3);
    }

    #[test]
    fn modular_roots_match_their_definition() {
        assert_eq!(mroot_command(&[int(2), int(3), int(5)]), Some(int(3)));
        assert_eq!(mroot_command(&[int(5), int(2), int(11)]), Some(int(4)));
        assert_eq!(mroot_command(&[int(0), int(3), int(7)]), Some(int(0)));
        assert_eq!(
            mroot_command(&[int(2), int(3), int(7)]),
            Some(Term::Var("FAIL".to_owned()))
        );
        assert_eq!(
            mroot_command(&[int(2), int(2), int(3)]),
            Some(Term::Var("FAIL".to_owned()))
        );
        // A composite root order stays unevaluated, as in Maple's contract.
        assert_eq!(mroot_command(&[int(8), int(4), int(7)]), None);
    }

    fn int(value: i128) -> Term {
        integer_term_unchecked(value)
    }
}
