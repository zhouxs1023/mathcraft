//! Maple's `Magma` package for small finite magmas.
//!
//! A magma is a finite set together with a binary operation.  Following Maple,
//! the operation is given by its Cayley table: an `n x n` table whose entries
//! are the integers `1..n`, stored row by row.  The calculator accepts the
//! table either as nested lists (`[[1,2],[2,1]]`) or in the matrix/vector
//! literal forms the parser produces (`<1,2;2,1>`).
//!
//! The package is split by topic:
//!
//! * [`predicates`] holds the `Is*` and `Has*` predicates.
//! * [`elements`] holds the element and subset queries (`Identity`, `Center`,
//!   `Squares`, `SubMagmaClosure`, …).
//! * [`isomorphism`] holds the isomorphism, enumeration, and simplicity
//!   commands.
//! * [`construct`] holds `Rank`, `Unrank`, `RandomMagma`, and `Format`.
//!
//! Answers that cannot be established within the supported range stay
//! unevaluated rather than being guessed.  In particular `Enumerate` is limited
//! to orders 2 and 3, isomorphism tests are limited to order 8, and `Format`
//! returns the formatted text as a display-only value because the calculator has
//! no string type.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::implicit_clone,
    clippy::many_single_char_names,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::needless_pass_by_value,
    clippy::needless_range_loop,
    clippy::similar_names,
    clippy::single_call_fn,
    clippy::too_many_lines
)]

mod construct;
mod elements;
mod isomorphism;
mod predicates;

use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Largest order for which the brute-force isomorphism search is attempted.
pub(crate) const MAX_ISOMORPHISM_ORDER: usize = 8;

/// A finite magma as a flat row-major Cayley table with zero-based entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Magma {
    /// The order of the magma.
    pub(crate) n: usize,
    /// `n * n` entries, row by row; each entry is a zero-based element.
    pub(crate) table: Vec<usize>,
}

impl Magma {
    /// Builds a magma after checking that the table is square and that every
    /// entry lies in `0..n`.
    pub(crate) fn new(n: usize, table: Vec<usize>) -> Option<Self> {
        if n == 0 || table.len() != n.checked_mul(n)? {
            return None;
        }
        if table.iter().any(|&entry| entry >= n) {
            return None;
        }
        Some(Self { n, table })
    }

    /// The entry at row `a`, column `b` (zero-based).
    pub(crate) fn get(&self, a: usize, b: usize) -> usize {
        self.table[a * self.n + b]
    }

    /// Renders the table as nested `list` calls, the form the printer shows as
    /// `[[1, 2], [2, 1]]`.
    pub(crate) fn to_term(&self) -> Term {
        let rows = (0..self.n)
            .map(|row| {
                let entries = (0..self.n)
                    .map(|col| int_term((self.get(row, col) + 1) as i128))
                    .collect();
                Term::Call("list".to_owned(), entries)
            })
            .collect();
        Term::Call("list".to_owned(), rows)
    }
}

/// Entry point used by [`crate::symbolic::calculus::command`].
///
/// Handles both the unqualified form (`IsAssociative(m)`) and Maple's package
/// form (`Magma[IsAssociative](m)`).  Returns `None` when the command is not a
/// Magma command, when an argument is not a valid Cayley table, or when the
/// requested answer is outside the supported range.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    if name == "Magma" {
        return package_command(children);
    }
    match name {
        "AreIsomorphic"
        | "GetIsomorphism"
        | "IsomorphicCopy"
        | "IsomorphismClasses"
        | "IsomorphismClassRepresentatives"
        | "TransportStructure"
        | "Enumerate" => isomorphism::command(name, children),
        "Rank" | "Unrank" | "RandomMagma" | "Format" => construct::command(name, children),
        "Center"
        | "Centre"
        | "Centralizer"
        | "Centraliser"
        | "Commutant"
        | "CountIdempotents"
        | "CountSquares"
        | "IdempotentElements"
        | "Identity"
        | "LeftIdentity"
        | "Nucleus"
        | "RightIdentity"
        | "Squares"
        | "SubMagmaCayleyTable"
        | "SubMagmaClosure"
        | "Zero"
        | "IsSubMagma" => elements::command(name, children),
        "HasIdentity"
        | "HasLeftIdentity"
        | "HasLeftZero"
        | "HasRightIdentity"
        | "HasRightZero"
        | "HasZero"
        | "IsAlternative"
        | "IsAntiCommutative"
        | "IsAssociative"
        | "IsBand"
        | "IsCommutative"
        | "IsCrossedSet"
        | "IsDiassociative"
        | "IsDistributive"
        | "IsExtra"
        | "IsFlexible"
        | "IsGroup"
        | "IsIdempotent"
        | "IsIdentity"
        | "IsJordan"
        | "IsKei"
        | "IsLeftAlternative"
        | "IsLeftBol"
        | "IsLeftDistributive"
        | "IsLeftIdentity"
        | "IsLeftInvertible"
        | "IsLeftInvolutary"
        | "IsLeftSemimedial"
        | "IsLeftZero"
        | "IsLoop"
        | "IsMedial"
        | "IsMonoid"
        | "IsParamedial"
        | "IsPower3Associative"
        | "IsPowerAssociative"
        | "IsQuandle"
        | "IsQuasigroup"
        | "IsQuasitrivial"
        | "IsRack"
        | "IsRightAlternative"
        | "IsRightBol"
        | "IsRightDistributive"
        | "IsRightIdentity"
        | "IsRightInvertible"
        | "IsRightInvolutary"
        | "IsRightSemimedial"
        | "IsRightZero"
        | "IsSemigroup"
        | "IsSimple"
        | "IsSquag"
        | "IsSteiner"
        | "IsSzasz"
        | "IsZero"
        | "IsZeropotent" => predicates::command(name, children),
        _ => None,
    }
}

/// Handles `Magma[command](...)`: the parser lowers the subscripted name to
/// `Call("Magma", [Var(command), arguments...])`.
fn package_command(children: &[Term]) -> Option<Term> {
    let [Term::Var(name), args @ ..] = children else {
        return None;
    };
    command(name, args)
}

/// Reads a Term that evaluates to an exact integer.
pub(crate) fn integer_argument(term: &Term) -> Option<i128> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        _ => None,
    }
}

/// Builds an exact integer Term.
pub(crate) fn int_term(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

/// Builds the boolean Term Maple prints as `true` or `false`.
pub(crate) fn bool_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

/// Builds a sorted set Term from zero-based element indices.
pub(crate) fn set_term(indices: &[usize]) -> Term {
    let mut indices = indices.to_vec();
    indices.sort_unstable();
    indices.dedup();
    let entries = indices
        .into_iter()
        .map(|index| int_term((index + 1) as i128))
        .collect();
    Term::Call("set".to_owned(), entries)
}

/// Builds a list Term from magmas.
pub(crate) fn magma_list_term(magmas: &[Magma]) -> Term {
    Term::Call(
        "list".to_owned(),
        magmas.iter().map(Magma::to_term).collect(),
    )
}

/// Reads a set, list, or expression sequence of integers.
pub(crate) fn collection(term: &Term) -> Option<Vec<i128>> {
    match term {
        Term::Call(name, items) if name == "set" || name == "list" || name == "exprseq" => {
            items.iter().map(integer_argument).collect()
        }
        _ => Some(vec![integer_argument(term)?]),
    }
}

/// Reads a zero-based subset of `0..n`.
pub(crate) fn subset(term: &Term, n: usize) -> Option<Vec<usize>> {
    let values = collection(term)?;
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        let value = usize::try_from(value).ok()?;
        if value == 0 || value > n {
            return None;
        }
        out.push(value - 1);
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

/// Reads a permutation of `1..n` and returns it zero-based.
pub(crate) fn permutation(term: &Term, n: usize) -> Option<Vec<usize>> {
    let values = collection(term)?;
    if values.len() != n {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for value in values {
        let value = usize::try_from(value).ok()?;
        if value == 0 || value > n {
            return None;
        }
        out.push(value - 1);
    }
    let mut seen = vec![false; n];
    for &value in &out {
        if std::mem::replace(&mut seen[value], true) {
            return None;
        }
    }
    Some(out)
}

/// Reads a list of Cayley tables.
pub(crate) fn magma_list(term: &Term) -> Option<Vec<Magma>> {
    let Term::Call(name, items) = term else {
        return None;
    };
    if name != "list" && name != "set" && name != "exprseq" {
        return None;
    }
    items.iter().map(parse_magma).collect()
}

/// Reads any accepted Cayley-table spelling.
pub(crate) fn parse_magma(term: &Term) -> Option<Magma> {
    let Term::Call(name, rows) = term else {
        return None;
    };
    if name != "list" && name != "Matrix" && name != "Vector" {
        return None;
    }
    if rows.is_empty() {
        return None;
    }

    let mut nested = Vec::new();
    let mut flat = Vec::new();
    for row in rows {
        if let Some(entries) = row_entries(row) {
            nested.push(entries);
        } else if let Some(value) = integer_argument(row) {
            flat.push(value);
        } else {
            return None;
        }
    }

    if nested.is_empty() {
        let len = flat.len();
        let n = (len as f64).sqrt() as usize;
        if n == 0 || n * n != len {
            return None;
        }
        let values = flat
            .into_iter()
            .map(|value| table_entry(value, n))
            .collect::<Option<Vec<_>>>()?;
        return Magma::new(n, values);
    }

    if !flat.is_empty() {
        return None;
    }
    let n = nested.len();
    if nested.iter().any(|row| row.len() != n) {
        return None;
    }
    let values = nested
        .into_iter()
        .flatten()
        .map(|value| table_entry(value, n))
        .collect::<Option<Vec<_>>>()?;
    Magma::new(n, values)
}

/// Reads one row of a nested table.
fn row_entries(term: &Term) -> Option<Vec<i128>> {
    match term {
        Term::Call(name, entries) if name == "list" || name == "Vector" => {
            entries.iter().map(integer_argument).collect()
        }
        _ => None,
    }
}

/// Converts a one-based table entry to zero-based, rejecting out-of-range data.
fn table_entry(value: i128, n: usize) -> Option<usize> {
    let value = usize::try_from(value).ok()?;
    (value >= 1 && value <= n).then(|| value - 1)
}

/// Computes the submagma generated by `generators`, sorted by element.
pub(crate) fn closure(magma: &Magma, generators: &[usize]) -> Vec<usize> {
    let mut present = vec![false; magma.n];
    let mut members = Vec::new();
    for &generator in generators {
        if generator < magma.n && !std::mem::replace(&mut present[generator], true) {
            members.push(generator);
        }
    }
    let mut cursor = 0;
    while cursor < members.len() {
        let left = members[cursor];
        let snapshot = members.clone();
        for right in snapshot {
            let product = magma.get(left, right);
            if !std::mem::replace(&mut present[product], true) {
                members.push(product);
            }
        }
        cursor += 1;
    }
    members.sort_unstable();
    members
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn nested(rows: &[&[i128]]) -> Term {
        Term::Call(
            "list".to_owned(),
            rows.iter()
                .map(|row| {
                    Term::Call(
                        "list".to_owned(),
                        row.iter().map(|&value| int_term(value)).collect(),
                    )
                })
                .collect(),
        )
    }

    #[test]
    fn parses_nested_and_flat_tables() {
        let expected = Magma::new(3, vec![0, 1, 2, 1, 2, 0, 2, 0, 1]).unwrap();
        assert_eq!(
            parse_magma(&nested(&[&[1, 2, 3], &[2, 3, 1], &[3, 1, 2]])),
            Some(expected.clone())
        );

        let flat = Term::Call(
            "list".to_owned(),
            vec![1, 2, 3, 2, 3, 1, 3, 1, 2]
                .into_iter()
                .map(int_term)
                .collect(),
        );
        assert_eq!(parse_magma(&flat), Some(expected));
    }

    #[test]
    fn rejects_bad_tables() {
        assert_eq!(parse_magma(&nested(&[&[1, 2], &[3, 4]])), None);
        assert_eq!(parse_magma(&nested(&[&[0, 1], &[1, 1]])), None);
        assert_eq!(parse_magma(&nested(&[&[1, 3], &[1, 1]])), None);
    }

    #[test]
    fn renders_nested_lists() {
        let magma = Magma::new(2, vec![0, 1, 1, 0]).unwrap();
        assert_eq!(magma.to_term(), nested(&[&[1, 2], &[2, 1]]));
    }
}
