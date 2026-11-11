//! Element and subset queries for the `Magma` package.
//!
//! Every command returns the object Maple returns: identity-like elements are
//! integers, and `Commutant`, `Nucleus`, `Center`, `Centralizer`, `Squares`,
//! `IdempotentElements`, `SubMagmaClosure` are sets.  A command stays
//! unevaluated when the requested element or zero does not exist, matching
//! Maple's exception behaviour without aborting the calculator.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::needless_range_loop,
    clippy::too_many_lines
)]

use super::{Magma, bool_term, closure, int_term, parse_magma, set_term, subset};
use crate::symbolic::pipeline::Term;

/// Routes the element and subset commands.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Identity" => identity_command(children),
        "LeftIdentity" => left_identity_command(children),
        "RightIdentity" => right_identity_command(children),
        "Zero" => zero_command(children),
        "IdempotentElements" => idempotent_elements_command(children),
        "CountIdempotents" => count_idempotents_command(children),
        "Squares" => squares_command(children),
        "CountSquares" => count_squares_command(children),
        "Commutant" => commutant_command(children),
        "Nucleus" => nucleus_command(children),
        "Center" | "Centre" => center_command(children),
        "Centralizer" | "Centraliser" => centralizer_command(children),
        "IsSubMagma" => is_submagma_command(children),
        "SubMagmaClosure" => submagma_closure_command(children),
        "SubMagmaCayleyTable" => submagma_cayley_table_command(children),
        _ => None,
    }
}

/// Reads the single magma argument used by the whole-table queries.
fn one_magma(children: &[Term]) -> Option<Magma> {
    let [magma] = children else {
        return None;
    };
    parse_magma(magma)
}

/// Reads an element in `1..=n` and returns it zero-based.
fn element(term: &Term, n: usize) -> Option<usize> {
    let value = usize::try_from(super::integer_argument(term)?).ok()?;
    (value >= 1 && value <= n).then(|| value - 1)
}

/// Tests whether `element` is a two-sided identity.
pub(crate) fn is_identity(magma: &Magma, element: usize) -> bool {
    if element >= magma.n {
        return false;
    }
    (0..magma.n).all(|x| magma.get(element, x) == x && magma.get(x, element) == x)
}

/// Tests whether `element` is a left identity.
pub(crate) fn is_left_identity(magma: &Magma, element: usize) -> bool {
    if element >= magma.n {
        return false;
    }
    (0..magma.n).all(|x| magma.get(element, x) == x)
}

/// Tests whether `element` is a right identity.
pub(crate) fn is_right_identity(magma: &Magma, element: usize) -> bool {
    if element >= magma.n {
        return false;
    }
    (0..magma.n).all(|x| magma.get(x, element) == x)
}

/// Tests whether `element` is a two-sided zero.
pub(crate) fn is_zero(magma: &Magma, element: usize) -> bool {
    if element >= magma.n {
        return false;
    }
    (0..magma.n).all(|x| magma.get(element, x) == element && magma.get(x, element) == element)
}

/// Tests whether `element` is a left zero (`z*x = z`).
pub(crate) fn is_left_zero(magma: &Magma, element: usize) -> bool {
    if element >= magma.n {
        return false;
    }
    (0..magma.n).all(|x| magma.get(element, x) == element)
}

/// Tests whether `element` is a right zero (`x*z = z`).
pub(crate) fn is_right_zero(magma: &Magma, element: usize) -> bool {
    if element >= magma.n {
        return false;
    }
    (0..magma.n).all(|x| magma.get(x, element) == element)
}

/// Returns the first two-sided identity, if one exists.
pub(crate) fn identity_element(magma: &Magma) -> Option<usize> {
    (0..magma.n).find(|&element| is_identity(magma, element))
}

/// Returns the first left identity, if one exists.
pub(crate) fn left_identity_element(magma: &Magma) -> Option<usize> {
    (0..magma.n).find(|&element| is_left_identity(magma, element))
}

/// Returns the first right identity, if one exists.
pub(crate) fn right_identity_element(magma: &Magma) -> Option<usize> {
    (0..magma.n).find(|&element| is_right_identity(magma, element))
}

/// Returns the first two-sided zero, if one exists.
pub(crate) fn zero_element(magma: &Magma) -> Option<usize> {
    (0..magma.n).find(|&element| is_zero(magma, element))
}

/// Tests whether the magma has a two-sided identity.
pub(crate) fn has_identity(magma: &Magma) -> bool {
    identity_element(magma).is_some()
}

/// Tests whether the magma has a left identity.
pub(crate) fn has_left_identity(magma: &Magma) -> bool {
    left_identity_element(magma).is_some()
}

/// Tests whether the magma has a right identity.
pub(crate) fn has_right_identity(magma: &Magma) -> bool {
    right_identity_element(magma).is_some()
}

/// Tests whether the magma has a two-sided zero.
pub(crate) fn has_zero(magma: &Magma) -> bool {
    zero_element(magma).is_some()
}

/// Tests whether the magma has a left zero.
pub(crate) fn has_left_zero(magma: &Magma) -> bool {
    (0..magma.n).any(|element| is_left_zero(magma, element))
}

/// Tests whether the magma has a right zero.
pub(crate) fn has_right_zero(magma: &Magma) -> bool {
    (0..magma.n).any(|element| is_right_zero(magma, element))
}

/// Tests whether every element is invertible with respect to `identity`.
pub(crate) fn inverses(magma: &Magma, identity: usize) -> bool {
    (0..magma.n)
        .all(|x| (0..magma.n).any(|y| magma.get(x, y) == identity && magma.get(y, x) == identity))
}

/// Tests whether the magma has an identity and inverses with respect to it.
pub(crate) fn has_inverses(magma: &Magma) -> bool {
    identity_element(magma).is_some_and(|identity| inverses(magma, identity))
}

fn identity_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(int_term((identity_element(&magma)? + 1) as i128))
}

fn left_identity_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(int_term((left_identity_element(&magma)? + 1) as i128))
}

fn right_identity_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(int_term((right_identity_element(&magma)? + 1) as i128))
}

fn zero_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(int_term((zero_element(&magma)? + 1) as i128))
}

/// The idempotent elements, `x * x = x`.
pub(crate) fn idempotent_elements(magma: &Magma) -> Vec<usize> {
    (0..magma.n).filter(|&x| magma.get(x, x) == x).collect()
}

fn idempotent_elements_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(set_term(&idempotent_elements(&magma)))
}

fn count_idempotents_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(int_term(idempotent_elements(&magma).len() as i128))
}

/// The distinct squares `x * x`.
pub(crate) fn squares(magma: &Magma) -> Vec<usize> {
    let mut squares = (0..magma.n).map(|x| magma.get(x, x)).collect::<Vec<_>>();
    squares.sort_unstable();
    squares.dedup();
    squares
}

fn squares_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(set_term(&squares(&magma)))
}

fn count_squares_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(int_term(squares(&magma).len() as i128))
}

/// The members that commute with every member.
pub(crate) fn commutant(magma: &Magma) -> Vec<usize> {
    (0..magma.n)
        .filter(|&x| (0..magma.n).all(|y| magma.get(x, y) == magma.get(y, x)))
        .collect()
}

/// The members that associate with every pair of members.
pub(crate) fn nucleus(magma: &Magma) -> Vec<usize> {
    (0..magma.n)
        .filter(|&x| {
            (0..magma.n).all(|y| {
                (0..magma.n).all(|z| {
                    magma.get(magma.get(x, y), z) == magma.get(x, magma.get(y, z))
                        && magma.get(magma.get(y, x), z) == magma.get(y, magma.get(x, z))
                        && magma.get(magma.get(y, z), x) == magma.get(y, magma.get(z, x))
                })
            })
        })
        .collect()
}

fn commutant_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(set_term(&commutant(&magma)))
}

fn nucleus_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(set_term(&nucleus(&magma)))
}

/// The centre: the intersection of the nucleus and the commutant.
pub(crate) fn center(magma: &Magma) -> Vec<usize> {
    let commutant = commutant(magma);
    nucleus(magma)
        .into_iter()
        .filter(|element| commutant.contains(element))
        .collect()
}

fn center_command(children: &[Term]) -> Option<Term> {
    let magma = one_magma(children)?;
    Some(set_term(&center(&magma)))
}

fn centralizer_command(children: &[Term]) -> Option<Term> {
    let [element_term, magma_term] = children else {
        return None;
    };
    let magma = parse_magma(magma_term)?;
    let element = element(element_term, magma.n)?;
    let centralizer = (0..magma.n)
        .filter(|&y| magma.get(element, y) == magma.get(y, element))
        .collect::<Vec<_>>();
    Some(set_term(&centralizer))
}

/// Tests whether every product of two members stays inside `members`.
pub(crate) fn is_submagma(magma: &Magma, members: &[usize]) -> bool {
    members.iter().all(|&left| {
        members
            .iter()
            .all(|&right| members.contains(&magma.get(left, right)))
    })
}

fn is_submagma_command(children: &[Term]) -> Option<Term> {
    let [members_term, magma_term] = children else {
        return None;
    };
    let magma = parse_magma(magma_term)?;
    let members = subset(members_term, magma.n)?;
    Some(bool_term(is_submagma(&magma, &members)))
}

fn submagma_closure_command(children: &[Term]) -> Option<Term> {
    let [generators_term, magma_term] = children else {
        return None;
    };
    let magma = parse_magma(magma_term)?;
    let generators = subset(generators_term, magma.n)?;
    Some(set_term(&closure(&magma, &generators)))
}

fn submagma_cayley_table_command(children: &[Term]) -> Option<Term> {
    let [members_term, magma_term] = children else {
        return None;
    };
    let magma = parse_magma(magma_term)?;
    let members = subset(members_term, magma.n)?;
    if members.is_empty() || !is_submagma(&magma, &members) {
        return None;
    }

    let order = members.len();
    let mut position = vec![0usize; magma.n];
    for (index, &member) in members.iter().enumerate() {
        position[member] = index;
    }
    let mut table = Vec::with_capacity(order * order);
    for &left in &members {
        for &right in &members {
            table.push(position[magma.get(left, right)]);
        }
    }
    Magma::new(order, table).map(|submagma| submagma.to_term())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn magma(rows: &[&[usize]]) -> Magma {
        let n = rows.len();
        Magma::new(n, rows.iter().flat_map(|row| row.iter().copied()).collect()).unwrap()
    }

    #[test]
    fn finds_units_and_zeroes() {
        let cyclic = magma(&[&[0, 1, 2], &[1, 2, 0], &[2, 0, 1]]);
        assert_eq!(identity_element(&cyclic), Some(0));
        assert_eq!(zero_element(&cyclic), None);

        let with_zero = magma(&[&[0, 1, 2], &[1, 1, 1], &[2, 1, 0]]);
        assert_eq!(zero_element(&with_zero), Some(1));
        assert!(has_zero(&with_zero));
    }

    #[test]
    fn squares_and_idempotents() {
        let m = magma(&[&[0, 1, 2], &[1, 2, 0], &[2, 0, 0]]);
        assert_eq!(squares(&m), vec![0, 2]);
        assert_eq!(idempotent_elements(&m), vec![0]);
    }

    #[test]
    fn nucleus_and_center_of_a_group() {
        let m = magma(&[&[0, 1, 2], &[1, 2, 0], &[2, 0, 1]]);
        assert_eq!(nucleus(&m), vec![0, 1, 2]);
        assert_eq!(center(&m), vec![0, 1, 2]);
    }

    #[test]
    fn submagma_closure_and_table() {
        let m = magma(&[
            &[2, 4, 2, 3, 2],
            &[1, 4, 1, 2, 2],
            &[3, 2, 0, 3, 1],
            &[2, 1, 0, 0, 0],
            &[4, 1, 3, 4, 3],
        ]);
        let closed = closure(&m, &[0, 2]);
        assert_eq!(closed, vec![0, 2, 3]);
        assert!(is_submagma(&m, &closed));
    }
}
