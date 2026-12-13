//! Maple's top-level `chrem` command.
//!
//! `chrem(u, m)` applies the Chinese remainder theorem to a list of integer
//! residues, polynomial images, or lists. Unlike `modp1(Chrem(...))`, the
//! moduli here are ordinary positive integers and need only be pairwise
//! coprime. Assigning `` `mod` := mods `` selects Maple's symmetric residue
//! range for the answer.

use crate::symbolic::builtins::integer_gcd;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::poly::{SparsePoly, inverse_mod};
use crate::symbolic::value::Value;

/// Routes `chrem(u, m)`. Unsupported shapes stay unevaluated.
#[must_use]
pub fn command(children: &[Term]) -> Option<Term> {
    let [values, moduli] = children else {
        return None;
    };
    let values = as_list(values)?;
    let moduli_terms = as_list(moduli)?;
    if values.is_empty() || values.len() != moduli_terms.len() {
        return None;
    }
    let moduli: Vec<i128> = moduli_terms
        .iter()
        .map(|term| exact_integer(term))
        .collect::<Option<_>>()?;
    if moduli.iter().any(|modulus| *modulus < 2) || !pairwise_coprime(&moduli) {
        return None;
    }
    crt_terms(values, &moduli, crate::symbolic::calculus::symmetric_mod())
}

/// Routes `ChineseRemainder(r, m)` from the `NumberTheory` package.
///
/// Unlike [`command`], the moduli need not be pairwise coprime: the
/// generalized CRT is solved incrementally, and an inconsistent system answers
/// `FAIL`. Non-integer arguments, mismatched list lengths, and overflow stay
/// unevaluated.
#[must_use]
pub(crate) fn chinese_remainder_command(children: &[Term]) -> Option<Term> {
    let [values, moduli] = children else {
        return None;
    };
    let values = as_list(values)?;
    let moduli_terms = as_list(moduli)?;
    if values.is_empty() || values.len() != moduli_terms.len() {
        return None;
    }
    let residues: Vec<i128> = values.iter().map(exact_integer).collect::<Option<_>>()?;
    let moduli: Vec<i128> = moduli_terms
        .iter()
        .map(exact_integer)
        .collect::<Option<_>>()?;
    match crt_general(&residues, &moduli)? {
        CrtOutcome::Solution(value) => Some(Term::Num(Value::from_int(value))),
        CrtOutcome::Inconsistent => Some(Term::Var("FAIL".to_owned())),
    }
}

/// The outcome of the generalized CRT: a unique nonnegative residue modulo
/// the lcm of the moduli, or a provably inconsistent system.
pub(crate) enum CrtOutcome {
    Solution(i128),
    Inconsistent,
}

/// Generalized CRT for arbitrary positive moduli.
///
/// The congruences are merged one at a time. `None` means the arithmetic left
/// the supported `i128` range or a modulus was not positive; the caller keeps
/// the command unevaluated rather than guessing.
pub(crate) fn crt_general(values: &[i128], moduli: &[i128]) -> Option<CrtOutcome> {
    if values.is_empty() || values.len() != moduli.len() {
        return None;
    }
    let mut result = 0_i128;
    let mut product = 1_i128;
    for (&value, &modulus) in values.iter().zip(moduli) {
        if modulus < 1 {
            return None;
        }
        let residue = value.rem_euclid(modulus);
        let current = result.rem_euclid(modulus);
        let gcd = i128::try_from(integer_gcd(product.unsigned_abs(), modulus.unsigned_abs())).ok()?;
        let difference = residue.checked_sub(current)?;
        if difference % gcd != 0 {
            return Some(CrtOutcome::Inconsistent);
        }
        let reduced_modulus = modulus / gcd;
        if reduced_modulus == 1 {
            // The new congruence is already implied by the current one.
            continue;
        }
        let step = product / gcd;
        let rhs = (difference / gcd).rem_euclid(reduced_modulus);
        let inverse = inverse_mod(step.rem_euclid(reduced_modulus), reduced_modulus)?;
        let adjustment = rhs.checked_mul(inverse)?.rem_euclid(reduced_modulus);
        result = result.checked_add(product.checked_mul(adjustment)?)?;
        product = product.checked_mul(reduced_modulus)?;
        result = result.rem_euclid(product);
    }
    Some(CrtOutcome::Solution(result))
}

/// Integer CRT over pairwise-coprime positive moduli.
///
/// The iterative form keeps the intermediate product small enough for `i128`
/// and rejects overflow rather than wrapping. With `symmetric`, the final
/// residue is moved into Maple's balanced range (for `M = 35`, `-17..17`).
pub(crate) fn crt_ints(values: &[i128], moduli: &[i128], symmetric: bool) -> Option<i128> {
    if values.is_empty() || values.len() != moduli.len() {
        return None;
    }
    let mut result = 0_i128;
    let mut product = 1_i128;
    for (&value, &modulus) in values.iter().zip(moduli) {
        if modulus < 2 {
            return None;
        }
        let residue = value.rem_euclid(modulus);
        let current = result.rem_euclid(modulus);
        let difference = residue.checked_sub(current)?.rem_euclid(modulus);
        let inverse = inverse_mod(product.rem_euclid(modulus), modulus)?;
        let adjustment = difference.checked_mul(inverse)?.rem_euclid(modulus);
        result = result.checked_add(product.checked_mul(adjustment)?)?;
        product = product.checked_mul(modulus)?;
        result = result.rem_euclid(product);
    }
    if symmetric {
        Some(symmetric_residue(result, product))
    } else {
        Some(result)
    }
}

/// The representative of `value mod modulus` nearest zero.
fn symmetric_residue(value: i128, modulus: i128) -> i128 {
    let residue = value.rem_euclid(modulus);
    if residue * 2 > modulus {
        residue - modulus
    } else {
        residue
    }
}

/// Reads a list literal (`[a, b]`) or a display sequence from a term.
fn as_list(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if matches!(name.as_str(), "list" | "exprseq" | "set") => Some(args),
        _ => None,
    }
}

fn exact_integer(term: &Term) -> Option<i128> {
    let value = collapse(term).ok().flatten()?;
    match value {
        Value::Exact(rational) if rational.den == 1 => Some(rational.num),
        _ => None,
    }
}

fn pairwise_coprime(moduli: &[i128]) -> bool {
    for (index, left) in moduli.iter().enumerate() {
        for right in &moduli[index + 1..] {
            let gcd = integer_gcd(left.unsigned_abs(), right.unsigned_abs());
            if gcd != 1 {
                return false;
            }
        }
    }
    true
}

fn crt_terms(values: &[Term], moduli: &[i128], symmetric: bool) -> Option<Term> {
    if values.iter().all(|term| as_list(term).is_some()) {
        let lists: Vec<&[Term]> = values.iter().map(as_list).collect::<Option<_>>()?;
        let length = lists.first()?.len();
        if lists.iter().any(|list| list.len() != length) {
            return None;
        }
        let elements = (0..length)
            .map(|index| {
                let column: Vec<Term> = lists.iter().map(|list| list[index].clone()).collect();
                crt_terms(&column, moduli, symmetric)
            })
            .collect::<Option<Vec<_>>>()?;
        return Some(Term::Call("list".to_owned(), elements));
    }

    if let Some(integers) = values.iter().map(exact_integer).collect::<Option<Vec<_>>>() {
        return Some(Term::Num(Value::from_int(crt_ints(
            &integers, moduli, symmetric,
        )?)));
    }

    let polynomials: Vec<SparsePoly> = values
        .iter()
        .map(SparsePoly::from_term)
        .collect::<Option<_>>()?;
    Some(SparsePoly::crt(&polynomials, moduli, symmetric)?.to_term())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_crt_uses_the_positive_representative() {
        assert_eq!(crt_ints(&[1, 2], &[5, 7], false), Some(16));
        assert_eq!(crt_ints(&[16, 16], &[5, 7], false), Some(16));
        assert_eq!(crt_ints(&[-1, -1], &[5, 7], false), Some(34));
        assert_eq!(crt_ints(&[-1, -1], &[5, 7], true), Some(-1));
    }

    #[test]
    fn coprime_moduli_are_required() {
        assert_eq!(crt_ints(&[1, 2], &[5, 10], false), None);
        assert_eq!(crt_ints(&[1], &[1], false), None);
    }

    #[test]
    fn generalized_crt_accepts_non_coprime_moduli() {
        let solution = |values, moduli| match crt_general(values, moduli) {
            Some(CrtOutcome::Solution(value)) => Some(value),
            Some(CrtOutcome::Inconsistent) | None => None,
        };
        assert_eq!(solution(&[11, 5], &[31, 17]), Some(73));
        assert_eq!(solution(&[3, 7], &[4, 6]), Some(7));
        assert_eq!(solution(&[1, 2, 5, 5], &[2, 3, 6, 12]), Some(5));
        assert_eq!(solution(&[3, 7, 6, 1], &[4, 12, 11, 6]), Some(127));
        assert_eq!(solution(&[1, 1], &[5, 7]), Some(1));
        assert_eq!(solution(&[5], &[1]), Some(0));
        assert!(matches!(
            crt_general(&[2, 7], &[4, 6]),
            Some(CrtOutcome::Inconsistent)
        ));
        assert!(matches!(
            crt_general(&[1, 3], &[5, 5]),
            Some(CrtOutcome::Inconsistent)
        ));
        assert!(crt_general(&[1], &[0]).is_none());
    }
}
