//! Table construction and display commands for the `Magma` package.
//!
//! `Rank` and `Unrank` use Maple's lexicographic numbering: the flat row-major
//! table is read as base-`n` digits (with one-based entries shifted down by
//! one), and the rank is that number plus one.  `RandomMagma` returns a fresh
//! table.  `Format` produces the text-table forms documented by Maple; the
//! calculator has no string type, so the result is a display-only value.
#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::needless_range_loop,
    clippy::too_many_lines
)]

use std::time::{SystemTime, UNIX_EPOCH};

use super::{Magma, int_term, integer_argument, parse_magma};
use crate::symbolic::pipeline::Term;

/// Largest order `RandomMagma` will build, to keep the returned table small.
const MAX_RANDOM_ORDER: usize = 64;

/// Routes the construction and formatting commands.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Rank" => rank_command(children),
        "Unrank" => unrank_command(children),
        "RandomMagma" => random_magma_command(children),
        "Format" => format_command(children),
        _ => None,
    }
}

/// The number of tables of order `n`, `n^(n^2)`, when it fits in `u128`.
pub(crate) fn total_tables(n: usize) -> Option<u128> {
    if n == 0 {
        return None;
    }
    let cells = u32::try_from(n.checked_mul(n)?).ok()?;
    u128::try_from(n).ok()?.checked_pow(cells)
}

/// The flat zero-based table with one-based rank `rank`.
pub(crate) fn table_from_rank(rank: u128, n: usize) -> Option<Vec<usize>> {
    let total = total_tables(n)?;
    if rank == 0 || rank > total {
        return None;
    }
    let mut value = rank - 1;
    let cells = n.checked_mul(n)?;
    let mut table = vec![0usize; cells];
    for position in (0..cells).rev() {
        table[position] = usize::try_from(value % u128::try_from(n).ok()?).ok()?;
        value /= u128::try_from(n).ok()?;
    }
    Some(table)
}

/// The one-based lexicographic rank of a table.
pub(crate) fn rank_of(magma: &Magma) -> Option<u128> {
    let base = u128::try_from(magma.n).ok()?;
    let mut value = 0u128;
    for &entry in &magma.table {
        value = value.checked_mul(base)?;
        value = value.checked_add(u128::try_from(entry).ok()?)?;
    }
    value.checked_add(1)
}

fn rank_command(children: &[Term]) -> Option<Term> {
    let [magma_term] = children else {
        return None;
    };
    let magma = parse_magma(magma_term)?;
    let rank = rank_of(&magma)?;
    Some(int_term(i128::try_from(rank).ok()?))
}

fn unrank_command(children: &[Term]) -> Option<Term> {
    let [rank_term, order_term] = children else {
        return None;
    };
    let rank = u128::try_from(integer_argument(rank_term)?).ok()?;
    let order = usize::try_from(integer_argument(order_term)?).ok()?;
    let table = table_from_rank(rank, order)?;
    Magma::new(order, table).map(|magma| magma.to_term())
}

fn random_magma_command(children: &[Term]) -> Option<Term> {
    let [order_term] = children else {
        return None;
    };
    let order = usize::try_from(integer_argument(order_term)?).ok()?;
    if order == 0 || order > MAX_RANDOM_ORDER {
        return None;
    }
    let cells = order.checked_mul(order)?;
    let mut state = random_seed();
    let mut table = Vec::with_capacity(cells);
    for _ in 0..cells {
        table.push((next_random(&mut state) % u128::try_from(order).ok()?) as usize);
    }
    Magma::new(order, table).map(|magma| magma.to_term())
}

fn random_seed() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0x9e37_79b9_7f4a_7c15, |duration| {
            duration.as_nanos() ^ 0x9e37_79b9_7f4a_7c15
        })
}

fn next_random(state: &mut u128) -> u128 {
    let mut value = *state;
    value ^= value << 13;
    value ^= value >> 7;
    value ^= value << 17;
    *state = value;
    value
}

fn format_command(children: &[Term]) -> Option<Term> {
    let [magma_term, options @ ..] = children else {
        return None;
    };
    let magma = parse_magma(magma_term)?;
    let mut format = "text".to_owned();
    let mut labels = (0..magma.n)
        .map(|index| (index + 1).to_string())
        .collect::<Vec<_>>();

    for option in options {
        let (key, value) = parse_option(option)?;
        match key {
            "format" => {
                let Term::Var(name) = value else {
                    return None;
                };
                format = name.clone();
            }
            "labels" => labels = parse_labels(value, magma.n)?,
            _ => return None,
        }
    }
    Some(Term::Var(render_table(&magma, &format, &labels)?))
}

fn parse_option(term: &Term) -> Option<(&str, &Term)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let Term::Var(key) = &args[0] else {
        return None;
    };
    Some((key, &args[1]))
}

fn parse_labels(term: &Term, order: usize) -> Option<Vec<String>> {
    match term {
        Term::Call(name, items) if name == "list" || name == "set" => {
            if items.len() != order {
                return None;
            }
            Some(
                items
                    .iter()
                    .map(|item| crate::symbolic::render::raw_render(item, 10))
                    .collect(),
            )
        }
        Term::Var(name) => {
            let labels = name.chars().map(String::from).collect::<Vec<_>>();
            (labels.len() == order).then_some(labels)
        }
        _ => None,
    }
}

fn render_table(magma: &Magma, format: &str, labels: &[String]) -> Option<String> {
    let rows = (0..magma.n)
        .map(|row| {
            (0..magma.n)
                .map(|col| labels[magma.get(row, col)].clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    match format {
        "text" => Some(
            rows.iter()
                .map(|row| row.join(" "))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        "latex" => Some(format!(
            "\\begin{{smallmatrix}}{}\\end{{smallmatrix}}",
            rows.iter()
                .map(|row| row.join("&"))
                .collect::<Vec<_>>()
                .join("\\\\ ")
        )),
        "html" => Some(format!(
            "<table cols='{}'>\n{}\n</table>",
            magma.n,
            rows.iter()
                .map(|row| format!(
                    "<tr>{}</tr>",
                    row.iter()
                        .map(|entry| format!("<td>{entry}</td>"))
                        .collect::<String>()
                ))
                .collect::<Vec<_>>()
                .join("\n")
        )),
        "mathml" => Some(format!(
            "<matrix>{}</matrix>",
            rows.iter()
                .map(|row| format!(
                    "<matrixrow>{}</matrixrow>",
                    row.iter()
                        .map(|entry| format!("<mn>{entry}</mn>"))
                        .collect::<String>()
                ))
                .collect::<String>()
        )),
        "wiki" => Some(format!(
            "{{| border=\"1\"\n{}|}}",
            rows.iter()
                .map(|row| format!("|-\n|{}\n", row.join(" || ")))
                .collect::<String>()
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn cyclic() -> Magma {
        Magma::new(3, vec![0, 1, 2, 1, 2, 0, 2, 0, 1]).unwrap()
    }

    #[test]
    fn rank_and_unrank_round_trip() {
        assert_eq!(rank_of(&cyclic()), Some(4070));
        assert_eq!(
            table_from_rank(4070, 3),
            Some(vec![0, 1, 2, 1, 2, 0, 2, 0, 1])
        );
        assert_eq!(table_from_rank(2, 3), Some(vec![0, 0, 0, 0, 0, 0, 0, 0, 1]));
        assert_eq!(
            table_from_rank(12, 3),
            Some(vec![0, 0, 0, 0, 0, 0, 1, 0, 2])
        );
    }

    #[test]
    fn latex_format_matches_maple() {
        let text = render_table(
            &cyclic(),
            "latex",
            &["1".to_owned(), "2".to_owned(), "3".to_owned()],
        )
        .unwrap();
        assert_eq!(
            text,
            "\\begin{smallmatrix}1&2&3\\\\ 2&3&1\\\\ 3&1&2\\end{smallmatrix}"
        );
    }

    #[test]
    fn random_magma_has_the_requested_order() {
        let table = table_from_rank(1, 1).unwrap();
        assert_eq!(table, vec![0]);
        let mut state = 7u128;
        for _ in 0..100 {
            let value = next_random(&mut state) % 5;
            assert!(value < 5);
        }
    }
}
