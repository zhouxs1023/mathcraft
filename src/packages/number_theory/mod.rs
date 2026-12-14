//! Elementary number-theory commands.
//!
//! The package is split by topic:
//!
//! * [`factorization`] holds the deterministic integer factorizer shared by the
//!   divisor functions.
//! * [`divisors`] implements Euler's totient, divisor counting and summing, the
//!   Möbius function, the divisor set, and `ifactors`.
//! * [`primes`] implements primality, prime enumeration, integer roots,
//!   GCD/LCM, and the display form of `ifactor`.
//! * [`residues`] implements the Legendre and Jacobi symbols, multiplicative
//!   order, primitive roots, the Carmichael exponent, and modular roots.
//! * [`combinatorics`] implements the Bernoulli and Euler numbers and
//!   polynomials, Fibonacci numbers and polynomials, integer partitions, and
//!   the count of monic irreducible polynomials over finite fields.
//!
//! [`command`] is the single entry point used by
//! [`crate::symbolic::calculus::command`]. Answers stay exact when possible; when an
//! argument is outside the range the implementation can factor deterministically,
//! or a result does not fit in the integer representation, the call is left
//! unevaluated rather than answered approximately.

mod combinatorics;
mod divisors;
mod extended;
mod factorization;
mod primes;
mod residues;

use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// Routes every number-theory name accepted by this package.
///
/// Returns `None` for any other name, and for arguments that are not exact
/// integers or that fall outside the supported range; the caller then keeps the
/// original call unevaluated.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "phi" | "Totient" | "tau" | "sigma" | "SumOfDivisors" | "mobius" | "divisors"
        | "Divisors" | "ifactors" | "FactorInteger" => divisors::command(name, children),
        "ifactor" | "isprime" | "issqr" | "ithprime" | "isqrt" | "iroot" | "nextprime"
        | "prevprime" | "igcd" | "ilcm" => primes::command(name, children),
        "ChineseRemainder" => crate::symbolic::chrem::chinese_remainder_command(children),
        "legendre" | "jacobi" | "order" | "primroot" | "lambda" | "msqrt" | "mroot" => {
            residues::command(name, children)
        }
        "bernoulli" | "euler" | "fibonacci" | "numbpart" | "mipolys" | "permute" => {
            combinatorics::command(name, children)
        }
        _ => extended::command(name, children),
    }
}

// ---------------------------------------------------------------------------
// Argument extraction shared by the topic modules
// ---------------------------------------------------------------------------

/// Reads a term that evaluates to an exact integer.
pub(super) fn integer_argument(term: &Term) -> Option<i128> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        _ => None,
    }
}

/// Reads a positive integer that the factorizer can handle.
pub(super) fn positive_integer(term: &Term) -> Option<u128> {
    let value = integer_argument(term)?;
    if value < 1 {
        return None;
    }
    let value = u128::try_from(value).ok()?;
    (value <= factorization::MAX_EXACT).then_some(value)
}

pub(super) fn nonnegative_integer(term: &Term) -> Option<u32> {
    let value = integer_argument(term)?;
    u32::try_from(value).ok()
}

pub(super) fn integer_term(value: u128) -> Option<Term> {
    let value = i128::try_from(value).ok()?;
    Some(integer_term_unchecked(value))
}

pub(super) fn integer_term_unchecked(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}
