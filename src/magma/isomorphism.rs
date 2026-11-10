//! Isomorphism, enumeration, and simplicity commands for the `Magma` package.
//!
//! Isomorphism is decided by trying every relabelling of the first table; the
//! search is capped at order 8.  `Enumerate` brute-forces orders 2 and 3,
//! filters the tables by the requested properties, and keeps one representative
//! per isomorphism class.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::needless_range_loop,
    clippy::too_many_lines
)]

use super::construct::{table_from_rank, total_tables};
use super::elements::has_inverses;
use super::predicates::{
    is_alternative, is_anti_commutative, is_associative, is_band, is_commutative, is_distributive,
    is_group, is_idempotent, is_kei, is_left_bol, is_left_distributive, is_left_invertible,
    is_left_involutary, is_left_semimedial, is_loop, is_medial, is_monoid, is_quandle,
    is_quasigroup, is_rack, is_right_bol, is_right_distributive, is_right_invertible,
    is_right_involutary, is_right_semimedial, is_squag, is_steiner, is_szasz, is_zeropotent,
};
use super::{
    MAX_ISOMORPHISM_ORDER, Magma, bool_term, int_term, integer_argument, magma_list,
    magma_list_term, parse_magma, permutation,
};
use crate::symbolic::pipeline::Term;

/// Largest order `Enumerate` will brute-force.
const MAX_ENUMERATE_ORDER: usize = 3;

/// Routes the isomorphism and enumeration commands.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "AreIsomorphic" => are_isomorphic_command(children),
        "GetIsomorphism" => get_isomorphism_command(children),
        "IsomorphicCopy" => isomorphic_copy_command(children),
        "TransportStructure" => transport_structure_command(children),
        "IsomorphismClasses" => isomorphism_classes_command(children),
        "IsomorphismClassRepresentatives" => representatives_command(children),
        "Enumerate" => enumerate_command(children),
        _ => None,
    }
}

fn are_isomorphic_command(children: &[Term]) -> Option<Term> {
    let [left, right] = children else {
        return None;
    };
    let left = parse_magma(left)?;
    let right = parse_magma(right)?;
    Some(bool_term(are_isomorphic(&left, &right)?))
}

fn get_isomorphism_command(children: &[Term]) -> Option<Term> {
    let [left, right] = children else {
        return None;
    };
    let left = parse_magma(left)?;
    let right = parse_magma(right)?;
    let image = find_isomorphism(&left, &right)?;
    Some(Term::Call(
        "list".to_owned(),
        image
            .into_iter()
            .map(|entry| int_term((entry + 1) as i128))
            .collect(),
    ))
}

fn isomorphic_copy_command(children: &[Term]) -> Option<Term> {
    let [magma_term, permutation_term] = children else {
        return None;
    };
    let magma = parse_magma(magma_term)?;
    let image = permutation(permutation_term, magma.n)?;
    Some(relabel(&magma, &image).to_term())
}

fn transport_structure_command(children: &[Term]) -> Option<Term> {
    let [destination, source, permutation_term] = children else {
        return None;
    };
    let destination = parse_magma(destination)?;
    let source = parse_magma(source)?;
    if destination.n != source.n {
        return None;
    }
    let image = permutation(permutation_term, source.n)?;
    Some(relabel(&source, &image).to_term())
}

fn isomorphism_classes_command(children: &[Term]) -> Option<Term> {
    let [list] = children else {
        return None;
    };
    let magmas = magma_list(list)?;
    let (_, classes) = classify(&magmas)?;
    let class_terms = classes
        .iter()
        .map(|class| {
            Term::Call(
                "list".to_owned(),
                class.iter().map(Magma::to_term).collect(),
            )
        })
        .collect();
    Some(Term::Call("list".to_owned(), class_terms))
}

fn representatives_command(children: &[Term]) -> Option<Term> {
    let [list] = children else {
        return None;
    };
    let magmas = magma_list(list)?;
    let (_, classes) = classify(&magmas)?;
    let representatives = classes
        .iter()
        .filter_map(|class| class.first())
        .cloned()
        .collect::<Vec<_>>();
    Some(magma_list_term(&representatives))
}

/// Groups magmas by their canonical relabelling.
fn classify(magmas: &[Magma]) -> Option<(Vec<Vec<usize>>, Vec<Vec<Magma>>)> {
    let mut keys: Vec<Vec<usize>> = Vec::new();
    let mut classes: Vec<Vec<Magma>> = Vec::new();
    for magma in magmas {
        let key = canonical_table(magma)?.table;
        if let Some(index) = keys.iter().position(|known| *known == key) {
            classes[index].push(magma.clone());
        } else {
            keys.push(key);
            classes.push(vec![magma.clone()]);
        }
    }
    Some((keys, classes))
}

/// The lexicographically smallest relabelling of a magma.
pub(crate) fn canonical_table(magma: &Magma) -> Option<Magma> {
    if magma.n > MAX_ISOMORPHISM_ORDER {
        return None;
    }
    permutations(magma.n)
        .into_iter()
        .map(|image| relabel(magma, &image))
        .min_by(|left, right| left.table.cmp(&right.table))
}

/// Decides isomorphism by searching every relabelling.
pub(crate) fn are_isomorphic(left: &Magma, right: &Magma) -> Option<bool> {
    if left.n != right.n {
        return Some(false);
    }
    if left.n > MAX_ISOMORPHISM_ORDER {
        return None;
    }
    Some(
        permutations(left.n)
            .into_iter()
            .any(|image| relabel(left, &image).table == right.table),
    )
}

/// Returns a zero-based isomorphism from `left` to `right`.
pub(crate) fn find_isomorphism(left: &Magma, right: &Magma) -> Option<Vec<usize>> {
    if left.n != right.n || left.n > MAX_ISOMORPHISM_ORDER {
        return None;
    }
    permutations(left.n)
        .into_iter()
        .find(|image| relabel(left, image).table == right.table)
}

/// Relabels a table: `dst[p(i), p(j)] = p(src(i, j))`.
pub(crate) fn relabel(magma: &Magma, image: &[usize]) -> Magma {
    let n = magma.n;
    let mut table = vec![0usize; n * n];
    for row in 0..n {
        for col in 0..n {
            table[image[row] * n + image[col]] = image[magma.get(row, col)];
        }
    }
    Magma { n, table }
}

/// All permutations of `0..n`.
fn permutations(n: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut current = (0..n).collect::<Vec<_>>();
    generate_permutations(0, &mut current, &mut out);
    out
}

fn generate_permutations(position: usize, current: &mut [usize], out: &mut Vec<Vec<usize>>) {
    if position == current.len() {
        out.push(current.to_vec());
        return;
    }
    for index in position..current.len() {
        current.swap(position, index);
        generate_permutations(position + 1, current, out);
        current.swap(position, index);
    }
}

fn enumerate_command(children: &[Term]) -> Option<Term> {
    let [order_term, options @ ..] = children else {
        return None;
    };
    let order = usize::try_from(integer_argument(order_term)?).ok()?;
    if order < 2 || order > MAX_ENUMERATE_ORDER {
        return None;
    }

    let mut properties = Vec::new();
    let mut output_list = false;
    for option in options {
        match option {
            Term::Var(name) => properties.push(name.clone()),
            Term::Call(name, args) if name == "eq" && args.len() == 2 => {
                let Term::Var(key) = &args[0] else {
                    return None;
                };
                match key.as_str() {
                    "output" => {
                        let Term::Var(value) = &args[1] else {
                            return None;
                        };
                        if value != "list" {
                            return None;
                        }
                        output_list = true;
                    }
                    "process" | "test" => return None,
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    for property in &properties {
        property_holds(&empty_magma(), property)?;
    }

    let total = total_tables(order)?;
    let mut seen = std::collections::HashSet::new();
    let mut representatives = Vec::new();
    for rank in 1..=total {
        let table = table_from_rank(rank, order)?;
        let magma = Magma::new(order, table)?;
        let mut keep = true;
        for property in &properties {
            if !property_holds(&magma, property)? {
                keep = false;
                break;
            }
        }
        if !keep {
            continue;
        }
        let key = canonical_table(&magma)?.table;
        if seen.insert(key) {
            representatives.push(magma);
        }
    }

    if output_list {
        Some(magma_list_term(&representatives))
    } else {
        Some(int_term(representatives.len() as i128))
    }
}

/// A one-element table used only to reject unknown properties up front.
fn empty_magma() -> Magma {
    Magma {
        n: 1,
        table: vec![0],
    }
}

/// Applies one `Enumerate` property option; `None` means "unknown option".
fn property_holds(magma: &Magma, property: &str) -> Option<bool> {
    Some(match property {
        "alternative" => is_alternative(magma),
        "anticommutative" => is_anti_commutative(magma),
        "associative" => is_associative(magma),
        "band" => is_band(magma),
        "commutative" => is_commutative(magma),
        "distributive" => is_distributive(magma),
        "group" => is_group(magma),
        "identity" => identity_at_one(magma),
        "idempotent" => is_idempotent(magma),
        "inverses" => has_inverses(magma),
        "kei" => is_kei(magma),
        "leftbol" => is_left_bol(magma),
        "leftcancellative" => is_left_invertible(magma),
        "leftdistributive" => is_left_distributive(magma),
        "leftinvolutary" => is_left_involutary(magma),
        "leftsemimedial" => is_left_semimedial(magma),
        "loop" => is_loop(magma),
        "medial" => is_medial(magma),
        "monoid" => is_monoid(magma),
        "quandle" => is_quandle(magma),
        "quasigroup" => is_quasigroup(magma),
        "rack" => is_rack(magma),
        "rightbol" => is_right_bol(magma),
        "rightcancellative" => is_right_invertible(magma),
        "rightdistributive" => is_right_distributive(magma),
        "rightinvolutary" => is_right_involutary(magma),
        "rightsemimedial" => is_right_semimedial(magma),
        "semilattice" => is_associative(magma) && is_commutative(magma) && is_idempotent(magma),
        "squag" => is_squag(magma),
        "steiner" => is_steiner(magma),
        "szasz" => is_szasz(magma),
        "zeropotent" => is_zeropotent(magma),
        _ => return None,
    })
}

fn identity_at_one(magma: &Magma) -> bool {
    (0..magma.n).all(|x| magma.get(0, x) == x && magma.get(x, 0) == x)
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
    fn cyclic_tables_are_isomorphic() {
        let first = magma(&[&[0, 1, 2], &[1, 2, 0], &[2, 0, 1]]);
        let second = magma(&[&[1, 2, 0], &[2, 0, 1], &[0, 1, 2]]);
        assert_eq!(are_isomorphic(&first, &second), Some(true));
        let image = find_isomorphism(&first, &second).unwrap();
        assert_eq!(relabel(&first, &image), second);
    }

    #[test]
    fn enumeration_counts_match_maple() {
        assert_eq!(enumerate_count(2, &[]), 10);
        assert_eq!(enumerate_count(3, &[]), 3330);
        assert_eq!(enumerate_count(3, &["associative", "commutative"]), 12);
    }

    fn enumerate_count(order: usize, properties: &[&str]) -> usize {
        let mut count = 0;
        let total = total_tables(order).unwrap();
        let mut seen = std::collections::HashSet::new();
        for rank in 1..=total {
            let magma = Magma::new(order, table_from_rank(rank, order).unwrap()).unwrap();
            if !properties
                .iter()
                .all(|property| property_holds(&magma, property).unwrap())
            {
                continue;
            }
            if seen.insert(canonical_table(&magma).unwrap().table) {
                count += 1;
            }
        }
        count
    }
}
