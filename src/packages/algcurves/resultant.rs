//! Sylvester resultants over exact rational polynomials.
//!
//! [`resultant`] eliminates one variable from two polynomials whose
//! coefficients are rational polynomials in one remaining variable. The
//! implementation builds the Sylvester matrix and evaluates its determinant
//! with Bareiss' fraction-free algorithm, so every intermediate value stays in
//! `Q[x]` and no rational function arithmetic is needed.
//!
//! The crate has no general resultant yet; this module is the minimal exact
//! tool the `algcurves` commands need for smoothness tests.  It deliberately
//! returns `None` instead of guessing when a pivot vanishes or when an
//! intermediate exact division does not come out even.

use crate::symbolic::factor::{poly_add, poly_divmod, poly_mul, poly_scale, trim};
use crate::symbolic::poly::SparsePoly;
use crate::symbolic::value::Rat;

/// Whether every coefficient of `poly` is zero.
pub(super) fn is_zero_poly(poly: &[Rat]) -> bool {
    poly.iter().all(|value| value.num == 0)
}

/// The resultant of `left` and `right` with respect to `eliminate`.
///
/// The remaining variable is `keep`; the answer is its coefficient vector,
/// lowest degree first.  `None` when a coefficient still mentions another
/// variable, carries a `RootOf`, or the determinant cannot be computed
/// exactly.
pub(super) fn resultant(
    left: &SparsePoly,
    right: &SparsePoly,
    eliminate: &str,
    keep: &str,
) -> Option<Vec<Rat>> {
    let left = coefficients(left, eliminate, keep)?;
    let right = coefficients(right, eliminate, keep)?;
    sylvester(&left, &right)
}

/// The coefficients of `poly` as a polynomial in `eliminate`, each reduced to
/// a univariate polynomial in `keep`.
fn coefficients(poly: &SparsePoly, eliminate: &str, keep: &str) -> Option<Vec<Vec<Rat>>> {
    poly.coefficients_in(eliminate)?
        .iter()
        .map(|coefficient| coefficient.univariate_coefficients(keep))
        .collect()
}

/// The Sylvester resultant of two coefficient lists, lowest degree first.
fn sylvester(left: &[Vec<Rat>], right: &[Vec<Rat>]) -> Option<Vec<Rat>> {
    let Some(left_degree) = degree(left) else {
        return Some(vec![Rat::from_int(0)]);
    };
    let Some(right_degree) = degree(right) else {
        return Some(vec![Rat::from_int(0)]);
    };
    let left = &left[..=left_degree];
    let right = &right[..=right_degree];
    let width = left_degree + right_degree;
    if width == 0 {
        return Some(vec![Rat::from_int(1)]);
    }
    let zero = vec![Rat::from_int(0)];
    let mut matrix = vec![vec![zero; width]; width];
    for shift in 0..right_degree {
        for index in 0..=left_degree {
            matrix[shift][shift + index].clone_from(&left[left_degree - index]);
        }
    }
    for shift in 0..left_degree {
        for index in 0..=right_degree {
            matrix[right_degree + shift][shift + index].clone_from(&right[right_degree - index]);
        }
    }
    determinant(matrix)
}

/// The highest index with a nonzero coefficient, or `None` for the zero
/// polynomial.
fn degree(coefficients: &[Vec<Rat>]) -> Option<usize> {
    (0..coefficients.len())
        .rev()
        .find(|&index| !is_zero_poly(&coefficients[index]))
}

/// The determinant of a polynomial matrix with Bareiss' algorithm.
///
/// Returns `None` when a pivot or an exact division cannot be carried out;
/// the caller then keeps the original call unevaluated.
fn determinant(mut matrix: Vec<Vec<Vec<Rat>>>) -> Option<Vec<Rat>> {
    let size = matrix.len();
    if size == 0 {
        return Some(vec![Rat::from_int(1)]);
    }
    let mut sign = Rat::from_int(1);
    let mut previous = vec![Rat::from_int(1)];
    for pivot_index in 0..size.saturating_sub(1) {
        if is_zero_poly(&matrix[pivot_index][pivot_index]) {
            let Some(swap) =
                ((pivot_index + 1)..size).find(|&row| !is_zero_poly(&matrix[row][pivot_index]))
            else {
                return Some(vec![Rat::from_int(0)]);
            };
            matrix.swap(pivot_index, swap);
            sign = sign.neg()?;
        }
        let pivot = matrix[pivot_index][pivot_index].clone();
        for row in (pivot_index + 1)..size {
            for column in (pivot_index + 1)..size {
                let left = poly_mul(&matrix[row][column], &pivot)?;
                let right = poly_mul(&matrix[row][pivot_index], &matrix[pivot_index][column])?;
                let difference = poly_add(&left, &poly_scale(&right, Rat::from_int(-1))?)?;
                matrix[row][column] = divide_exact(&difference, &previous)?;
            }
        }
        previous = pivot;
    }
    poly_scale(&matrix[size - 1][size - 1], sign)
}

/// Exact polynomial division; `None` when the remainder is nonzero.
fn divide_exact(numerator: &[Rat], denominator: &[Rat]) -> Option<Vec<Rat>> {
    let (quotient, remainder) = poly_divmod(numerator, denominator)?;
    is_zero_poly(&remainder).then_some(quotient)
}

/// A gcd of two univariate polynomials, up to a nonzero constant factor.
pub(super) fn gcd(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>> {
    let mut left = trim(left.to_vec());
    let mut right = trim(right.to_vec());
    while !is_zero_poly(&right) {
        let (_, remainder) = poly_divmod(&left, &right)?;
        left = right;
        right = trim(remainder);
    }
    Some(left)
}
