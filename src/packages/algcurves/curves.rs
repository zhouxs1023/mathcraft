//! The exactly computable part of Maple's `algcurves` package.
//!
//! Four commands are answered exactly:
//!
//! * `homogeneous(f, x, y, z)` raises every term of `f` to the total degree
//!   in `x` and `y` by multiplying it with a power of `z`.
//! * `genus(f, x, y)` handles curves in the hyperelliptic normal form
//!   `y^2 = g(x)` with squarefree `g`, rational curves that are linear in `y`,
//!   and plane curves for which a resultant test proves that the projective
//!   closure is smooth.
//! * `is_hyperelliptic(f, x, y)` answers from the same genus computation.  A
//!   curve of genus 0 or 1 is not hyperelliptic, genus 2 always is, and a
//!   hyperelliptic normal form is hyperelliptic by definition.  Higher-genus
//!   plane curves outside that form stay unevaluated.
//! * `j_invariant(f, x, y)` accepts an elliptic curve of the form
//!   `y^2 = cubic(x)` and returns Maple's exact rational j-invariant.
//!
//! The remaining commands are registered by the package so their calls are
//! preserved, but they stay unevaluated: they need Puiseux expansions, homology
//! bases, period matrices, or plot objects that this calculator does not
//! represent.  Guessing an answer would be worse than leaving the call alone.

use crate::symbolic::factor::{poly_add, poly_mul, poly_scale, trim};
use crate::symbolic::pipeline::Term;
use crate::symbolic::poly::SparsePoly;
use crate::symbolic::value::{Rat, Value};

use super::resultant::{gcd, is_zero_poly, resultant};

/// Routes the commands this module implements.
///
/// Returns `None` for the other `algcurves` names and for arguments outside
/// the exactly supported families; the caller then keeps the original call.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "homogeneous" => homogeneous_command(children),
        "genus" => genus_command(children),
        "is_hyperelliptic" => is_hyperelliptic_command(children),
        "j_invariant" => j_invariant_command(children),
        _ => None,
    }
}

/// `homogeneous(f, x, y, z)`.
fn homogeneous_command(children: &[Term]) -> Option<Term> {
    let [poly, x, y, z] = children else {
        return None;
    };
    let x = variable(x)?;
    let y = variable(y)?;
    let z = variable(z)?;
    let poly = SparsePoly::from_term(poly)?;
    if poly.is_zero() {
        return Some(int_term(0));
    }
    Some(poly.homogenize(x, y, z)?.to_term())
}

/// `genus(f, x, y)`.
fn genus_command(children: &[Term]) -> Option<Term> {
    let (poly, x, y) = curve(children)?;
    genus(&poly, x, y).map(int_term)
}

/// `is_hyperelliptic(f, x, y)`.
fn is_hyperelliptic_command(children: &[Term]) -> Option<Term> {
    let (poly, x, y) = curve(children)?;
    if let Some(genus) = hyperelliptic_genus(&poly, x, y) {
        return Some(bool_term(genus >= 2));
    }
    match genus(&poly, x, y) {
        Some(2) => Some(bool_term(true)),
        // Genus 0 or 1 is not hyperelliptic, and neither is a smooth plane
        // curve of degree at least four: its canonical map is an embedding.
        Some(_) => Some(bool_term(false)),
        None => None,
    }
}

/// `j_invariant(f, x, y)`.
fn j_invariant_command(children: &[Term]) -> Option<Term> {
    let (poly, x, y) = curve(children)?;
    j_invariant(&poly, x, y).map(rat_term)
}

/// Reads `(f, x, y)`, rejecting a zero polynomial and equal variable names.
fn curve(children: &[Term]) -> Option<(SparsePoly, &str, &str)> {
    let [poly, x, y] = children else {
        return None;
    };
    let x = variable(x)?;
    let y = variable(y)?;
    if x == y {
        return None;
    }
    let poly = SparsePoly::from_term(poly)?;
    if poly.is_zero() {
        return None;
    }
    Some((poly, x, y))
}

/// The geometric genus of a plane curve, when it can be established exactly.
fn genus(poly: &SparsePoly, x: &str, y: &str) -> Option<i128> {
    if let Some(genus) = hyperelliptic_genus(poly, x, y) {
        return Some(genus);
    }
    let degree = i128::from(poly.total_degree()?);
    if !(1..=MAX_PLANE_DEGREE).contains(&degree) || !smooth_plane_curve(poly, x, y)? {
        return None;
    }
    Some((degree - 1) * (degree - 2) / 2)
}

/// The largest plane-curve degree the Sylvester-based smoothness test accepts,
/// keeping the exact determinant small enough for a calculator session.
const MAX_PLANE_DEGREE: i128 = 6;

/// The genus of a curve `y^2 = g(x)`, or `None` when the polynomial is not in
/// that normal form or `g` is not squarefree.
///
/// A curve that is linear in `y` is rational and has genus 0.  For the
/// quadratic case the discriminant `g` is extracted after completing the
/// square; `deg(g)` odd contributes one point at infinity, `deg(g)` even
/// contributes two, which is exactly `floor((deg(g) - 1) / 2)`.
fn hyperelliptic_genus(poly: &SparsePoly, x: &str, y: &str) -> Option<i128> {
    let coefficients = poly.coefficients_in(y)?;
    match coefficients.len() {
        2 => {
            let slope = coefficients[1].univariate_coefficients(x)?;
            let intercept = coefficients[0].univariate_coefficients(x)?;
            if gcd(&slope, &intercept)?.len() != 1 {
                return None;
            }
            Some(0)
        }
        3 => {
            let leading = coefficients[2].as_constant()?;
            if leading.num == 0 {
                return None;
            }
            let linear = coefficients[1].univariate_coefficients(x)?;
            let constant = coefficients[0].univariate_coefficients(x)?;
            let mut discriminant = poly_mul(&linear, &linear)?;
            let cross = poly_scale(&constant, leading.mul(Rat::from_int(4))?)?;
            discriminant = poly_sub(&discriminant, &cross)?;
            let discriminant = trim(discriminant);
            if discriminant.len() <= 1 {
                // A constant right-hand side is two lines, not an irreducible
                // curve, so Maple's genus is not the formula below.
                return None;
            }
            let derivative = derivative(&discriminant)?;
            if gcd(&discriminant, &derivative)?.len() != 1 {
                return None;
            }
            let degree = i128::try_from(discriminant.len() - 1).ok()?;
            Some((degree - 1) / 2)
        }
        _ => None,
    }
}

/// The j-invariant of an elliptic curve `y^2 = cubic(x)`.
///
/// The cubic is first depressed (`x^3 + A x^2 + B x + C = x'^3 + p x' + q`)
/// and then `j = 1728 * 4 p^3 / (4 p^3 + 27 q^2)`.  Quartic models and
/// general cubic plane curves need a birational transformation and stay
/// unevaluated.
#[allow(clippy::many_single_char_names)]
fn j_invariant(poly: &SparsePoly, x: &str, y: &str) -> Option<Rat> {
    let coefficients = poly.coefficients_in(y)?;
    if coefficients.len() != 3 {
        return None;
    }
    let leading = coefficients[2].as_constant()?;
    if leading.num == 0 {
        return None;
    }
    let linear = coefficients[1].univariate_coefficients(x)?;
    let constant = coefficients[0].univariate_coefficients(x)?;
    let mut discriminant = poly_mul(&linear, &linear)?;
    let cross = poly_scale(&constant, leading.mul(Rat::from_int(4))?)?;
    discriminant = poly_sub(&discriminant, &cross)?;
    let discriminant = trim(discriminant);
    if discriminant.len() != 4 {
        return None;
    }
    let derivative = derivative(&discriminant)?;
    if gcd(&discriminant, &derivative)?.len() != 1 {
        return None;
    }
    let cubic = Rat::from_int(3);
    let twenty_seven = Rat::from_int(27);
    // Normalize the cubic to x^3 + a x^2 + b x + c.
    let a = discriminant[2].div(discriminant[3])?;
    let b = discriminant[1].div(discriminant[3])?;
    let c = discriminant[0].div(discriminant[3])?;
    // Depress it to x^3 + p x + q.
    let p = b.sub(a.mul(a)?.div(cubic)?)?;
    let a_cubed = a.mul(a)?.mul(a)?;
    let q = a_cubed
        .mul(Rat::from_int(2))?
        .div(twenty_seven)?
        .sub(a.mul(b)?.div(cubic)?)?
        .add(c)?;
    let p_cubed = p.mul(p)?.mul(p)?;
    let four_p_cubed = p_cubed.mul(Rat::from_int(4))?;
    let denominator = four_p_cubed.add(q.mul(q)?.mul(twenty_seven)?)?;
    if denominator.num == 0 {
        return None;
    }
    four_p_cubed.mul(Rat::from_int(1728))?.div(denominator)
}

/// Whether the projective closure of `poly` is proven smooth.
///
/// The test is sound but not complete: in each affine chart, a singular point
/// would make its `x`-coordinate a common root of the two resultants obtained
/// by eliminating `y` from `f` with `f_x` and with `f_y`.  A gcd of one thus
/// proves that the chart has no singular point.  Anything the test cannot
/// settle returns `None` instead of claiming smoothness.
fn smooth_plane_curve(poly: &SparsePoly, x: &str, y: &str) -> Option<bool> {
    let mut z = String::from("z");
    while z == x || z == y {
        z.push('z');
    }
    let homogenized = poly.homogenize(x, y, &z)?;
    let chart_z = poly;
    let chart_y = homogenized.substitute_rational(y, Rat::from_int(1))?;
    let chart_x = homogenized.substitute_rational(x, Rat::from_int(1))?;
    Some(
        proves_smooth(chart_z, x, y)
            && proves_smooth(&chart_y, x, &z)
            && proves_smooth(&chart_x, y, &z),
    )
}

/// A sufficient smoothness test for one affine chart.
fn proves_smooth(poly: &SparsePoly, u: &str, v: &str) -> bool {
    if poly.is_zero() {
        return false;
    }
    if poly.is_constant() {
        // The chart contains no point of the curve.
        return true;
    }
    let Some(du) = poly.derivative(u) else {
        return false;
    };
    let Some(dv) = poly.derivative(v) else {
        return false;
    };
    let Some(left) = resultant(poly, &du, v, u) else {
        return false;
    };
    let Some(right) = resultant(poly, &dv, v, u) else {
        return false;
    };
    if is_zero_poly(&left) || is_zero_poly(&right) {
        return false;
    }
    gcd(&left, &right).is_some_and(|divisor| divisor.len() == 1)
}

/// The formal derivative of a lowest-first rational polynomial.
fn derivative(poly: &[Rat]) -> Option<Vec<Rat>> {
    if poly.len() <= 1 {
        return Some(vec![Rat::from_int(0)]);
    }
    let scaled = poly
        .iter()
        .enumerate()
        .skip(1)
        .map(|(index, coefficient)| {
            let factor = Rat::from_int(i128::try_from(index).ok()?);
            coefficient.mul(factor)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(trim(scaled))
}

/// `left - right`.
fn poly_sub(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>> {
    poly_add(left, &poly_scale(right, Rat::from_int(-1))?)
}

/// The variable named by `term`.
fn variable(term: &Term) -> Option<&str> {
    match term {
        Term::Var(name) => Some(name),
        _ => None,
    }
}

/// An exact integer.
const fn int_term(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

/// An exact rational.
const fn rat_term(value: Rat) -> Term {
    Term::Num(Value::Exact(value))
}

/// The boolean Term Maple prints as `true` or `false`.
fn bool_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}
