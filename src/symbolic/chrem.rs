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
}
