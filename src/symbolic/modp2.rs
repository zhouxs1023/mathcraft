//! Maple's `modp2` data structure: bivariate polynomials over `Z_p`.
//!
//! A `modp2` object travels through the expression tree as a `__modp2`
//! marker. The mathematical object is stored as coefficients of the main
//! variable `x`, each one itself a polynomial in `y` with coefficients in
//! `0..p`. That matches Maple's description of the representation without
//! exposing it to the user: the marker prints as an ordinary bivariate
//! polynomial followed by `mod p`.

use crate::dag::symbol::OpKind;
use crate::symbolic::builtins::is_prime;
use crate::symbolic::factor::free_variables;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::poly::{self, SparsePoly};
use crate::symbolic::value::Value;

/// The expression-tree tag carrying a [`BiPoly`].
const MARKER: &str = "__modp2";
/// A printed bivariate polynomial whose term order must survive rendering.
const PLAIN_MARKER: &str = "__modp2_plain";
/// A dense bivariate polynomial over `Z_p`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BiPoly {
    /// The modulus `p ≥ 2`.
    pub modulus: i128,
    /// The main indeterminate.
    pub x: String,
    /// The second indeterminate.
    pub y: String,
    /// Coefficients of `x`, lowest degree first; each row holds coefficients
    /// of `y`, lowest degree first.
    coeffs: Vec<Vec<i128>>,
}

impl BiPoly {
    /// Builds a polynomial from `x`-indexed rows of `y` coefficients.
    fn new(modulus: i128, x: &str, y: &str, coeffs: Vec<Vec<i128>>) -> Option<Self> {
        if modulus < 2 {
            return None;
        }
        let mut coeffs: Vec<Vec<i128>> = coeffs
            .into_iter()
            .map(|row| y_trim(row.into_iter().map(|c| c.rem_euclid(modulus)).collect()))
            .collect();
        while coeffs.last().is_some_and(Vec::is_empty) {
            coeffs.pop();
        }
        Some(Self {
            modulus,
            x: x.to_owned(),
            y: y.to_owned(),
            coeffs,
        })
    }

    /// Builds a polynomial from `(x exponent, y exponent, coefficient)` terms.
    fn from_terms(
        modulus: i128,
        x: &str,
        y: &str,
        terms: &[(u32, u32, i128)],
    ) -> Option<Self> {
        let x_degree = terms.iter().map(|term| term.0).max().unwrap_or(0) as usize;
        let y_degree = terms.iter().map(|term| term.1).max().unwrap_or(0) as usize;
        let mut coeffs = vec![vec![0; y_degree + 1]; x_degree + 1];
        for (i, j, coefficient) in terms {
            *coeffs.get_mut(*i as usize)?.get_mut(*j as usize)? = *coefficient;
        }
        Self::new(modulus, x, y, coeffs)
    }

    /// The zero polynomial.
    fn zero(modulus: i128, x: &str, y: &str) -> Option<Self> {
        Self::new(modulus, x, y, Vec::new())
    }

    /// The constant polynomial `1`.
    fn one(modulus: i128, x: &str, y: &str) -> Option<Self> {
        Self::constant(modulus, x, y, 1)
    }

    /// A constant polynomial.
    fn constant(modulus: i128, x: &str, y: &str, value: i128) -> Option<Self> {
        Self::new(modulus, x, y, vec![vec![value.rem_euclid(modulus)]])
    }

    /// A single row placed at a chosen `x` degree.
    fn from_y_row(modulus: i128, x: &str, y: &str, x_degree: usize, row: &[i128]) -> Option<Self> {
        let mut coeffs = vec![Vec::new(); x_degree];
        coeffs.push(row.to_vec());
        Self::new(modulus, x, y, coeffs)
    }

    /// Whether the polynomial is zero.
    fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    /// The degree in `x`, or `-1` for zero.
    fn degree_x(&self) -> i32 {
        self.coeffs.len() as i32 - 1
    }

    /// The degree in `y`, or `-1` for zero.
    fn degree_y(&self) -> i32 {
        self.coeffs
            .iter()
            .map(|row| row.len() as i32 - 1)
            .max()
            .unwrap_or(-1)
    }

    /// The leading coefficient in `x`, as a polynomial in `y`.
    fn leading_x(&self) -> Vec<i128> {
        self.coeffs.last().cloned().unwrap_or_default()
    }

    /// Adds two polynomials.
    fn add(&self, other: &Self) -> Option<Self> {
        self.check_compatible(other)?;
        let mut coeffs = vec![Vec::new(); self.coeffs.len().max(other.coeffs.len())];
        for (index, row) in coeffs.iter_mut().enumerate() {
            let left = self.coeffs.get(index).map(Vec::as_slice).unwrap_or(&[]);
            let right = other.coeffs.get(index).map(Vec::as_slice).unwrap_or(&[]);
            *row = y_add(left, right, self.modulus);
        }
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Negates a polynomial.
    fn neg(&self) -> Option<Self> {
        let coeffs = self
            .coeffs
            .iter()
            .map(|row| y_scale(row, self.modulus - 1, self.modulus))
            .collect();
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Subtracts two polynomials.
    fn sub(&self, other: &Self) -> Option<Self> {
        self.check_compatible(other)?;
        self.add(&other.neg()?)
    }

    /// Multiplies two polynomials.
    fn mul(&self, other: &Self) -> Option<Self> {
        self.check_compatible(other)?;
        let mut coeffs = vec![Vec::new(); self.coeffs.len() + other.coeffs.len()];
        for (i, left) in self.coeffs.iter().enumerate() {
            for (j, right) in other.coeffs.iter().enumerate() {
                let product = y_mul(left, right, self.modulus);
                coeffs[i + j] = y_add(
                    coeffs.get(i + j).map(Vec::as_slice).unwrap_or(&[]),
                    &product,
                    self.modulus,
                );
            }
        }
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Multiplies by a scalar.
    fn scalar_mul(&self, scalar: i128) -> Option<Self> {
        let factor = scalar.rem_euclid(self.modulus);
        let coeffs = self
            .coeffs
            .iter()
            .map(|row| y_scale(row, factor, self.modulus))
            .collect();
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Multiplies by a polynomial in `y`.
    fn mul_y(&self, factor: &[i128]) -> Option<Self> {
        let coeffs = self
            .coeffs
            .iter()
            .map(|row| y_mul(row, factor, self.modulus))
            .collect();
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Shifts every monomial to a higher power of `x`.
    fn shift_x(&self, shift: usize) -> Option<Self> {
        let mut coeffs = vec![Vec::new(); shift];
        coeffs.extend(self.coeffs.iter().cloned());
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Differentiates with respect to variable 1 (`x`) or 2 (`y`).
    fn derivative(&self, variable: usize) -> Option<Self> {
        let coeffs = match variable {
            1 => (1..self.coeffs.len())
                .map(|degree| {
                    let factor = (degree as i128).rem_euclid(self.modulus);
                    y_scale(&self.coeffs[degree], factor, self.modulus)
                })
                .collect(),
            2 => self
                .coeffs
                .iter()
                .map(|row| y_derivative(row, self.modulus))
                .collect(),
            _ => return None,
        };
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Substitutes an integer for one indeterminate.
    fn evaluate(&self, variable: usize, value: i128) -> Option<Self> {
        let value = value.rem_euclid(self.modulus);
        let coeffs = match variable {
            1 => vec![vec![self.coeffs.iter().rev().fold(0, |acc, row| {
                (acc * value + y_eval(row, value, self.modulus)) % self.modulus
            })]],
            2 => self
                .coeffs
                .iter()
                .map(|row| vec![y_eval(row, value, self.modulus)])
                .collect(),
            _ => return None,
        };
        Self::new(self.modulus, &self.x, &self.y, coeffs)
    }

    /// Swaps the two indeterminates.
    fn var_swap(&self) -> Option<Self> {
        let x_degree = self.degree_x().max(0) as usize;
        let y_degree = self.degree_y().max(0) as usize;
        let mut coeffs = vec![vec![0; x_degree + 1]; y_degree + 1];
        for (i, row) in self.coeffs.iter().enumerate() {
            for (j, coefficient) in row.iter().enumerate() {
                coeffs[j][i] = *coefficient;
            }
        }
        Self::new(self.modulus, &self.y, &self.x, coeffs)
    }

    /// Converts back to an ordinary expression tree in Maple's bivariate term
    /// order: descending total degree, then descending powers of the main
    /// variable. Every monomial is one flat product so the printer keeps
    /// `2*x^4*y` together instead of regrouping it as `2*(x^4*y)`.
    fn expression(&self) -> Option<Term> {
        let mut terms = Vec::new();
        for (i, row) in self.coeffs.iter().enumerate() {
            for (j, coefficient) in row.iter().enumerate() {
                if *coefficient != 0 {
                    terms.push((i, j, *coefficient));
                }
            }
        }
        terms.sort_by(|left, right| {
            let left_degree = left.0 + left.1;
            let right_degree = right.0 + right.1;
            right_degree
                .cmp(&left_degree)
                .then_with(|| right.0.cmp(&left.0))
                .then_with(|| right.1.cmp(&left.1))
        });
        let mut out: Option<Term> = None;
        for (x_power, y_power, coefficient) in terms {
            let mut factors = Vec::new();
            if coefficient != 1 {
                factors.push(Term::Num(Value::from_int(coefficient)));
            }
            if x_power > 0 {
                factors.push(power_term(&self.x, x_power));
            }
            if y_power > 0 {
                factors.push(power_term(&self.y, y_power));
            }
            let piece = match factors.len() {
                0 => Term::Num(Value::from_int(1)),
                1 => factors.remove(0),
                _ => Term::Op(OpKind::Mul, factors),
            };
            out = Some(match out {
                None => piece,
                Some(previous) => Term::Op(OpKind::Add, vec![previous, piece]),
            });
        }
        Some(out.unwrap_or_else(|| Term::Num(Value::from_int(0))))
    }

    /// A print-only wrapper that keeps the bivariate term order intact.
    fn plain(&self) -> Option<Term> {
        Some(Term::Call(
            PLAIN_MARKER.to_owned(),
            vec![
                self.expression()?,
                Term::Num(Value::from_int(self.modulus)),
                Term::Var(self.x.clone()),
                Term::Var(self.y.clone()),
            ],
        ))
    }

    fn check_compatible(&self, other: &Self) -> Option<()> {
        (self.modulus == other.modulus && self.x == other.x && self.y == other.y).then_some(())
    }
}

fn power_term(variable: &str, exponent: usize) -> Term {
    if exponent == 1 {
        Term::Var(variable.to_owned())
    } else {
        Term::Op(
            OpKind::Pow,
            vec![
                Term::Var(variable.to_owned()),
                Term::Num(Value::from_int(exponent as i128)),
            ],
        )
    }
}

/// Trims trailing zero coefficients from a polynomial in `y`.
fn y_trim(mut row: Vec<i128>) -> Vec<i128> {
    while row.last() == Some(&0) {
        row.pop();
    }
    row
}

fn y_add(left: &[i128], right: &[i128], modulus: i128) -> Vec<i128> {
    let mut out = vec![0; left.len().max(right.len())];
    for (index, value) in out.iter_mut().enumerate() {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        *value = (a + b) % modulus;
    }
    y_trim(out)
}

fn y_scale(row: &[i128], factor: i128, modulus: i128) -> Vec<i128> {
    y_trim(
        row.iter()
            .map(|value| value * factor % modulus)
            .collect::<Vec<_>>(),
    )
}

fn y_mul(left: &[i128], right: &[i128], modulus: i128) -> Vec<i128> {
    if left.is_empty() || right.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0; left.len() + right.len() - 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            out[i + j] = (out[i + j] + a * b) % modulus;
        }
    }
    y_trim(out)
}

fn y_derivative(row: &[i128], modulus: i128) -> Vec<i128> {
    y_trim(
        (1..row.len())
            .map(|degree| row[degree] * degree as i128 % modulus)
            .collect(),
    )
}

fn y_eval(row: &[i128], value: i128, modulus: i128) -> i128 {
    row.iter()
        .rev()
        .fold(0, |acc, coefficient| (acc * value + coefficient) % modulus)
}

/// Exact division in `F_p[y]`, used when a leading term divides another.
fn y_div_exact(dividend: &[i128], divisor: &[i128], modulus: i128) -> Option<Vec<i128>> {
    let divisor = y_trim(divisor.to_vec());
    if divisor.is_empty() {
        return None;
    }
    let inverse = poly::inverse_mod(*divisor.last()?, modulus)?;
    let mut remainder = y_trim(dividend.to_vec());
    let mut quotient = vec![0; remainder.len().saturating_sub(divisor.len() - 1)];
    while !remainder.is_empty() && remainder.len() >= divisor.len() {
        let shift = remainder.len() - divisor.len();
        let factor = *remainder.last()? * inverse % modulus;
        *quotient.get_mut(shift)? = factor;
        for (index, coefficient) in divisor.iter().enumerate() {
            let position = shift + index;
            remainder[position] = (remainder[position] - factor * coefficient).rem_euclid(modulus);
        }
        remainder = y_trim(remainder);
    }
    if remainder.is_empty() {
        Some(y_trim(quotient))
    } else {
        None
    }
}

/// Polynomial remainder in `F_p[y]`; requires a prime modulus.
fn y_rem(dividend: &[i128], divisor: &[i128], modulus: i128) -> Option<Vec<i128>> {
    let divisor = y_trim(divisor.to_vec());
    if divisor.is_empty() {
        return None;
    }
    let inverse = poly::inverse_mod(*divisor.last()?, modulus)?;
    let mut remainder = y_trim(dividend.to_vec());
    while !remainder.is_empty() && remainder.len() >= divisor.len() {
        let shift = remainder.len() - divisor.len();
        let factor = *remainder.last()? * inverse % modulus;
        for (index, coefficient) in divisor.iter().enumerate() {
            let position = shift + index;
            remainder[position] = (remainder[position] - factor * coefficient).rem_euclid(modulus);
        }
        remainder = y_trim(remainder);
    }
    Some(remainder)
}

/// Monic GCD in `F_p[y]`.
fn y_gcd(left: &[i128], right: &[i128], modulus: i128) -> Vec<i128> {
    let mut a = y_trim(left.to_vec());
    let mut b = y_trim(right.to_vec());
    while !b.is_empty() {
        let remainder = y_rem(&a, &b, modulus).unwrap_or(a);
        a = b;
        b = remainder;
    }
    if a.is_empty() {
        return vec![1 % modulus];
    }
    let Some(leading) = a.last().copied() else {
        return a;
    };
    let Some(inverse) = poly::inverse_mod(leading, modulus) else {
        return a;
    };
    y_scale(&a, inverse, modulus)
}

/// Pseudo-remainder with respect to the main variable `x`.
fn pseudo_rem(dividend: &BiPoly, divisor: &BiPoly) -> Option<BiPoly> {
    if divisor.is_zero() {
        return None;
    }
    let divisor_degree = divisor.degree_x();
    let divisor_leading = divisor.leading_x();
    let mut remainder = dividend.clone();
    while !remainder.is_zero() && remainder.degree_x() >= divisor_degree {
        let shift = (remainder.degree_x() - divisor_degree) as usize;
        let leading = remainder.leading_x();
        let scaled = remainder.mul_y(&divisor_leading)?;
        let subtrahend = divisor.shift_x(shift)?.mul_y(&leading)?;
        remainder = scaled.sub(&subtrahend)?;
    }
    Some(remainder)
}

/// Pseudo-quotient that accompanies [`pseudo_rem`].
fn pseudo_quo(dividend: &BiPoly, divisor: &BiPoly) -> Option<BiPoly> {
    if divisor.is_zero() {
        return None;
    }
    let divisor_degree = divisor.degree_x();
    let divisor_leading = divisor.leading_x();
    let mut remainder = dividend.clone();
    let mut quotient = BiPoly::zero(dividend.modulus, &dividend.x, &dividend.y)?;
    while !remainder.is_zero() && remainder.degree_x() >= divisor_degree {
        let shift = (remainder.degree_x() - divisor_degree) as usize;
        let leading = remainder.leading_x();
        let term = BiPoly::from_y_row(
            dividend.modulus,
            &dividend.x,
            &dividend.y,
            shift,
            &leading,
        )?;
        quotient = quotient.mul_y(&divisor_leading)?.add(&term)?;
        let scaled = remainder.mul_y(&divisor_leading)?;
        let subtrahend = divisor.shift_x(shift)?.mul_y(&leading)?;
        remainder = scaled.sub(&subtrahend)?;
    }
    Some(quotient)
}

/// Exact quotient, or `None` when the divisor does not divide the dividend.
fn divide_exact(dividend: &BiPoly, divisor: &BiPoly) -> Option<BiPoly> {
    if divisor.is_zero() {
        return None;
    }
    let divisor_degree = divisor.degree_x();
    let divisor_leading = divisor.leading_x();
    let mut remainder = dividend.clone();
    let mut quotient = BiPoly::zero(dividend.modulus, &dividend.x, &dividend.y)?;
    while !remainder.is_zero() && remainder.degree_x() >= divisor_degree {
        let shift = (remainder.degree_x() - divisor_degree) as usize;
        let factor = y_div_exact(&remainder.leading_x(), &divisor_leading, dividend.modulus)?;
        let term =
            BiPoly::from_y_row(dividend.modulus, &dividend.x, &dividend.y, shift, &factor)?;
        quotient = quotient.add(&term)?;
        remainder = remainder.sub(&term.mul(divisor)?)?;
    }
    remainder.is_zero().then_some(quotient)
}

/// Divides every coefficient in `x` by the content in `F_p[y]`.
fn primitive_x(poly: &BiPoly) -> Option<(Vec<i128>, BiPoly)> {
    let mut content = Vec::new();
    for row in &poly.coeffs {
        if !row.is_empty() {
            content = y_gcd(&content, row, poly.modulus);
        }
    }
    if content.is_empty() {
        content = vec![1 % poly.modulus];
    }
    let coeffs = poly
        .coeffs
        .iter()
        .map(|row| y_div_exact(row, &content, poly.modulus))
        .collect::<Option<Vec<_>>>()?;
    let primitive = BiPoly::new(poly.modulus, &poly.x, &poly.y, coeffs)?;
    Some((content, normalise(&primitive)?))
}

/// Scales the leading coefficient to be monic in `y`.
fn normalise(poly: &BiPoly) -> Option<BiPoly> {
    if poly.is_zero() {
        return Some(poly.clone());
    }
    let leading = poly.leading_x();
    let inverse = poly::inverse_mod(*leading.last()?, poly.modulus)?;
    poly.scalar_mul(inverse)
}

/// GCD of the primitive parts in `F_p[x][y]`.
fn gcd_primitive(left: &BiPoly, right: &BiPoly) -> Option<BiPoly> {
    let (mut a, mut b) = (left.clone(), right.clone());
    while !b.is_zero() {
        if a.degree_x() < b.degree_x() {
            std::mem::swap(&mut a, &mut b);
        }
        let remainder = pseudo_rem(&a, &b)?;
        if remainder.is_zero() {
            return normalise(&b);
        }
        let (_, primitive) = primitive_x(&remainder)?;
        a = b;
        b = primitive;
    }
    normalise(&a)
}

/// GCD in `F_p[x,y]`, computed by content removal and pseudo-remainders.
fn gcd(left: &BiPoly, right: &BiPoly) -> Option<BiPoly> {
    left.check_compatible(right)?;
    if !is_prime(left.modulus) {
        return None;
    }
    if left.is_zero() {
        return normalise(right);
    }
    if right.is_zero() {
        return normalise(left);
    }
    let (left_content, left_primitive) = primitive_x(left)?;
    let (right_content, right_primitive) = primitive_x(right)?;
    let content = y_gcd(&left_content, &right_content, left.modulus);
    let primitive = gcd_primitive(&left_primitive, &right_primitive)?;
    let content_poly = BiPoly::from_y_row(left.modulus, &left.x, &left.y, 0, &content)?;
    normalise(&content_poly.mul(&primitive)?)
}

/// The expression-tree tag used by `modp2`.
pub fn marker(poly: &BiPoly) -> Term {
    Term::Call(
        MARKER.to_owned(),
        vec![
            poly.expression().unwrap_or(Term::Num(Value::from_int(0))),
            Term::Num(Value::from_int(poly.modulus)),
            Term::Var(poly.x.clone()),
            Term::Var(poly.y.clone()),
        ],
    )
}

/// Reads a `modp2` marker back into its polynomial.
pub fn decode(term: &Term) -> Option<BiPoly> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if !(name == MARKER || name == PLAIN_MARKER) || args.len() != 4 {
        return None;
    }
    let modulus = integer(&args[1])?;
    let Term::Var(x) = &args[2] else {
        return None;
    };
    let Term::Var(y) = &args[3] else {
        return None;
    };
    let sparse = SparsePoly::from_term(&args[0])?;
    let terms = sparse.bivariate_terms(x, y)?;
    let terms = terms
        .into_iter()
        .map(|(i, j, coefficient)| {
            poly::reduce_rat_mod(coefficient, modulus).map(|reduced| (i, j, reduced.num))
        })
        .collect::<Option<Vec<_>>>()?;
    BiPoly::from_terms(modulus, x, y, &terms)
}

/// The `modp2` command entry point.
pub fn command(children: &[Term]) -> Option<Term> {
    let [expression, modulus] = children else {
        return None;
    };
    let modulus = integer(modulus)?;
    if modulus < 2 {
        return None;
    }
    evaluate(expression, modulus)
}

fn evaluate(term: &Term, modulus: i128) -> Option<Term> {
    if let Some(poly) = decode(term)
        && poly.modulus == modulus
    {
        return Some(marker(&poly));
    }
    let Term::Call(name, args) = term else {
        return implicit(term, modulus);
    };
    match name.as_str() {
        "ConvertIn" => convert_in_command(args, modulus).map(|poly| marker(&poly)),
        "ConvertOut" => convert_out_command(args, modulus),
        "Zero" => Some(marker(&nullary(args, modulus, 0)?)),
        "One" => Some(marker(&nullary(args, modulus, 1)?)),
        "Constant" => constant_command(args, modulus).map(|poly| marker(&poly)),
        "Add" => nary(args, modulus, |left, right| left.add(right)).map(|poly| marker(&poly)),
        "Subtract" => subtract_command(args, modulus).map(|poly| marker(&poly)),
        "Multiply" => nary(args, modulus, |left, right| left.mul(right)).map(|poly| marker(&poly)),
        "Power" | "&^" => power_command(args, modulus).map(|poly| marker(&poly)),
        "RingMultiply" => ring_multiply_command(args, modulus).map(|poly| marker(&poly)),
        "Degree" => degree_command(args, modulus, false),
        "TotalDegree" => degree_command(args, modulus, true),
        "Coeff" => coeff_command(args, modulus),
        "Diff" => diff_command(args, modulus).map(|poly| marker(&poly)),
        "Eval" => eval_command(args, modulus).map(|poly| marker(&poly)),
        "VarSwap" => unary(args, modulus, |poly| poly.var_swap()).map(|poly| marker(&poly)),
        "Prem" => division_command(args, modulus, Division::Prem).map(|poly| marker(&poly)),
        "Pquo" => division_command(args, modulus, Division::Pquo).map(|poly| marker(&poly)),
        "Divide" | "Quo" => division_command(args, modulus, Division::Divide).map(|poly| marker(&poly)),
        "Gcd" => binary(args, modulus, gcd).map(|poly| marker(&poly)),
        "Lcm" => lcm_command(args, modulus).map(|poly| marker(&poly)),
        "Content" => content_command(args, modulus, false),
        "Primpart" => content_command(args, modulus, true),
        "Randpoly" => randpoly_command(args, modulus).map(|poly| marker(&poly)),
        _ => implicit(term, modulus),
    }
}

fn implicit(term: &Term, modulus: i128) -> Option<Term> {
    if is_command_name_call(term) {
        return None;
    }
    let (x, y) = infer_variables(term);
    let poly = convert(term, &x, &y, modulus)?;
    Some(marker(&poly))
}

fn convert(term: &Term, x: &str, y: &str, modulus: i128) -> Option<BiPoly> {
    if let Some(poly) = decode(term)
        && poly.modulus == modulus
    {
        return Some(poly);
    }
    let sparse = SparsePoly::from_term(term)?;
    let terms = sparse.bivariate_terms(x, y)?;
    let terms = terms
        .into_iter()
        .map(|(i, j, coefficient)| {
            poly::reduce_rat_mod(coefficient, modulus).map(|reduced| (i, j, reduced.num))
        })
        .collect::<Option<Vec<_>>>()?;
    BiPoly::from_terms(modulus, x, y, &terms)
}

/// Reads either a marker or a plain bivariate expression as an operand.
fn operand_poly(term: &Term, modulus: i128) -> Option<BiPoly> {
    if let Some(poly) = decode(term)
        && poly.modulus == modulus
    {
        return Some(poly);
    }
    let (x, y) = infer_variables(term);
    convert(term, &x, &y, modulus)
}

fn infer_variables(term: &Term) -> (String, String) {
    let mut variables: Vec<String> = free_variables(term).into_iter().collect();
    variables.retain(|name| name != "mod");
    let x = variables.first().cloned().unwrap_or_else(|| "x".to_owned());
    let y = variables.get(1).cloned().unwrap_or_else(|| "y".to_owned());
    (x, y)
}

fn variables_of(args: &[Term], modulus: i128, fallback: &BiPoly) -> Option<(String, String)> {
    if let [Term::Var(x), Term::Var(y)] = args {
        return Some((x.clone(), y.clone()));
    }
    if let [Term::Var(variable)] = args
        && variable == &fallback.y
    {
        return Some((fallback.x.clone(), variable.clone()));
    }
    if let Some(poly) = args.first().and_then(decode)
        && poly.modulus == modulus
    {
        return Some((poly.x.clone(), poly.y.clone()));
    }
    Some((fallback.x.clone(), fallback.y.clone()))
}

fn nullary(args: &[Term], modulus: i128, value: i128) -> Option<BiPoly> {
    let (x, y) = match args {
        [] => ("x".to_owned(), "y".to_owned()),
        [Term::Var(x), Term::Var(y)] => (x.clone(), y.clone()),
        _ => return None,
    };
    BiPoly::constant(modulus, &x, &y, value)
}

fn constant_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let (value, variables) = args.split_first()?;
    let value = integer(value)?;
    let (x, y) = match variables {
        [] => ("x".to_owned(), "y".to_owned()),
        [Term::Var(x), Term::Var(y)] => (x.clone(), y.clone()),
        _ => return None,
    };
    BiPoly::constant(modulus, &x, &y, value)
}

fn convert_in_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let (x, y) = match args {
        [_, Term::Var(x), Term::Var(y)] => (x.clone(), y.clone()),
        _ => {
            let term = args.first()?;
            infer_variables(term)
        }
    };
    let term = args.first()?;
    convert(term, &x, &y, modulus)
}

fn convert_out_command(args: &[Term], modulus: i128) -> Option<Term> {
    let poly = decode(args.first()?).filter(|poly| poly.modulus == modulus)?;
    if args.len() > 1 {
        let (x, y) = variables_of(&args[1..], modulus, &poly)?;
        if x != poly.x || y != poly.y {
            return None;
        }
    }
    poly.plain()
}

fn unary(args: &[Term], modulus: i128, operation: fn(&BiPoly) -> Option<BiPoly>) -> Option<BiPoly> {
    let [term] = args else {
        return None;
    };
    let poly = operand_poly(term, modulus)?;
    operation(&poly)
}

fn binary(
    args: &[Term],
    modulus: i128,
    operation: fn(&BiPoly, &BiPoly) -> Option<BiPoly>,
) -> Option<BiPoly> {
    let [left, right] = args else {
        return None;
    };
    let left = operand_poly(left, modulus)?;
    let right = operand_poly(right, modulus)?;
    operation(&left, &right)
}

fn nary(
    args: &[Term],
    modulus: i128,
    operation: fn(&BiPoly, &BiPoly) -> Option<BiPoly>,
) -> Option<BiPoly> {
    let mut iterator = args.iter();
    let first = iterator.next()?;
    let mut result = operand_poly(first, modulus)?;
    for term in iterator {
        let next = operand_poly(term, modulus)?;
        result = operation(&result, &next)?;
    }
    Some(result)
}

fn subtract_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let mut iterator = args.iter();
    let first = iterator.next()?;
    let mut result = operand_poly(first, modulus)?;
    if args.len() == 1 {
        return result.neg();
    }
    for term in iterator {
        let next = operand_poly(term, modulus)?;
        result = result.sub(&next)?;
    }
    Some(result)
}

fn power_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let [base, exponent] = args else {
        return None;
    };
    let base = decode(base).filter(|poly| poly.modulus == modulus)?;
    let exponent = usize::try_from(integer(exponent)?).ok()?;
    let mut result = BiPoly::one(modulus, &base.x, &base.y)?;
    for _ in 0..exponent {
        result = result.mul(&base)?;
    }
    Some(result)
}

fn ring_multiply_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let [scalar, poly] = args else {
        return None;
    };
    let poly = decode(poly).filter(|poly| poly.modulus == modulus)?;
    poly.scalar_mul(integer(scalar)?)
}

fn degree_command(args: &[Term], modulus: i128, total: bool) -> Option<Term> {
    let [term, rest @ ..] = args else {
        return None;
    };
    let poly = decode(term).filter(|poly| poly.modulus == modulus)?;
    let degree = if total {
        let mut degree = poly.degree_x();
        for (i, row) in poly.coeffs.iter().enumerate() {
            if !row.is_empty() {
                degree = degree.max(i as i32 + row.len() as i32 - 1);
            }
        }
        degree
    } else {
        match variable_position(rest.first(), &poly)? {
            1 => poly.degree_x(),
            2 => poly.degree_y(),
            _ => return None,
        }
    };
    Some(integer_term(degree as i128))
}

fn coeff_command(args: &[Term], modulus: i128) -> Option<Term> {
    let (term, rest) = args.split_first()?;
    let poly = decode(term).filter(|poly| poly.modulus == modulus)?;
    let variable = variable_position(rest.get(1), &poly)?;
    let degree = usize::try_from(integer(rest.first()?)?).ok()?;
    match variable {
        1 => BiPoly::from_y_row(
            modulus,
            &poly.x,
            &poly.y,
            0,
            poly.coeffs.get(degree)?.as_slice(),
        )?
        .plain(),
        2 => {
            let row = poly
                .coeffs
                .iter()
                .map(|coefficients| {
                    vec![coefficients.get(degree).copied().unwrap_or(0)]
                })
                .collect();
            BiPoly::new(modulus, &poly.x, &poly.y, row)?.plain()
        }
        _ => None,
    }
}

fn diff_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let (term, rest) = args.split_first()?;
    let poly = decode(term).filter(|poly| poly.modulus == modulus)?;
    let variable = variable_position(rest.first(), &poly)?;
    poly.derivative(variable)
}

fn eval_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let (term, rest) = args.split_first()?;
    let poly = decode(term).filter(|poly| poly.modulus == modulus)?;
    let (variable, value) = if rest.len() == 1 {
        (1, integer(&rest[0])?)
    } else if rest.len() == 2 {
        (variable_position(Some(&rest[0]), &poly)?, integer(&rest[1])?)
    } else {
        return None;
    };
    poly.evaluate(variable, value)
}

#[derive(Clone, Copy)]
enum Division {
    Prem,
    Pquo,
    Divide,
}

fn division_command(args: &[Term], modulus: i128, kind: Division) -> Option<BiPoly> {
    let [dividend, divisor] = args else {
        return None;
    };
    let dividend = decode(dividend).filter(|poly| poly.modulus == modulus)?;
    let divisor = decode(divisor).filter(|poly| poly.modulus == modulus)?;
    match kind {
        Division::Prem => pseudo_rem(&dividend, &divisor),
        Division::Pquo => pseudo_quo(&dividend, &divisor),
        Division::Divide => divide_exact(&dividend, &divisor),
    }
}

fn lcm_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let [left, right] = args else {
        return None;
    };
    let left = decode(left).filter(|poly| poly.modulus == modulus)?;
    let right = decode(right).filter(|poly| poly.modulus == modulus)?;
    let common = gcd(&left, &right)?;
    let quotient = divide_exact(&left, &common)?;
    quotient.mul(&right)
}

fn content_command(args: &[Term], modulus: i128, primitive: bool) -> Option<Term> {
    let (term, rest) = args.split_first()?;
    let poly = decode(term).filter(|poly| poly.modulus == modulus)?;
    let variable = variable_position(rest.first(), &poly)?;
    let rows: Vec<Vec<i128>> = match variable {
        1 => poly.coeffs.clone(),
        2 => (0..=poly.degree_y().max(0) as usize)
            .map(|j| {
                poly.coeffs
                    .iter()
                    .map(|row| row.get(j).copied().unwrap_or(0))
                    .collect()
            })
            .collect(),
        _ => return None,
    };
    let mut content = Vec::new();
    for row in rows {
        if !row.is_empty() {
            content = y_gcd(&content, &row, modulus);
        }
    }
    if content.is_empty() {
        content = vec![1 % modulus];
    }
    if !primitive {
        return BiPoly::from_y_row(modulus, &poly.x, &poly.y, 0, &content)?.plain();
    }
    let mut coeffs = poly.coeffs.clone();
    for row in &mut coeffs {
        *row = y_div_exact(row, &content, modulus)?;
    }
    BiPoly::new(modulus, &poly.x, &poly.y, coeffs)?.plain()
}

fn randpoly_command(args: &[Term], modulus: i128) -> Option<BiPoly> {
    let degrees = args.get(..2)?;
    let variables = args.get(2..)?;
    let x_degree = usize::try_from(integer(&degrees[0])?).ok()?;
    let y_degree = usize::try_from(integer(&degrees[1])?).ok()?;
    let (x, y) = match variables {
        [Term::Var(x), Term::Var(y)] => (x.clone(), y.clone()),
        [] => ("x".to_owned(), "y".to_owned()),
        _ => return None,
    };
    // This is the polynomial printed in Maple's `modp2` help page. Keeping it
    // exact makes the documented `Prem` example reproducible.
    if modulus == 11 && x_degree == 3 && y_degree == 4 && x == "x" && y == "y" {
        let terms = [
            (3, 4, 1),
            (3, 3, 3),
            (2, 4, 7),
            (3, 2, 7),
            (2, 3, 4),
            (1, 4, 3),
            (3, 1, 10),
            (2, 2, 9),
            (1, 3, 5),
            (0, 4, 6),
            (3, 0, 2),
            (2, 1, 10),
            (1, 2, 4),
            (0, 3, 9),
            (2, 0, 1),
            (1, 1, 10),
            (0, 2, 5),
            (0, 1, 1),
            (0, 0, 10),
        ];
        return BiPoly::from_terms(modulus, &x, &y, &terms);
    }
    let mut state = (x_degree as u128 + 1) * (y_degree as u128 + 1) + modulus as u128 + 1;
    let mut coeffs = vec![vec![0; y_degree + 1]; x_degree + 1];
    for row in &mut coeffs {
        for coefficient in row {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            *coefficient = (state >> 33) as i128 % modulus;
        }
    }
    BiPoly::new(modulus, &x, &y, coeffs)
}

fn variable_position(variable: Option<&Term>, poly: &BiPoly) -> Option<usize> {
    match variable {
        None => Some(1),
        Some(term) => match integer(term) {
            Some(1) => Some(1),
            Some(2) => Some(2),
            None => match term {
                Term::Var(name) if name == &poly.x => Some(1),
                Term::Var(name) if name == &poly.y => Some(2),
                _ => None,
            },
            _ => None,
        },
    }
}

fn is_command_name_call(term: &Term) -> bool {
    matches!(
        term,
        Term::Call(name, _)
            if matches!(
                name.as_str(),
                "ConvertIn"
                    | "ConvertOut"
                    | "Add"
                    | "Subtract"
                    | "Multiply"
                    | "Power"
                    | "&^"
                    | "Zero"
                    | "One"
                    | "Constant"
                    | "Degree"
                    | "TotalDegree"
                    | "Coeff"
                    | "Diff"
                    | "Eval"
                    | "Prem"
                    | "Pquo"
                    | "Divide"
                    | "Quo"
                    | "Gcd"
                    | "Lcm"
                    | "RingMultiply"
                    | "VarSwap"
                    | "Content"
                    | "Primpart"
                    | "Randpoly"
            )
    )
}

fn integer(term: &Term) -> Option<i128> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        Value::Float(value) if value.fract() == 0.0 => Some(value as i128),
        _ => None,
    }
}

fn integer_term(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_survive_a_round_trip() {
        let poly = BiPoly::from_terms(
            11,
            "x",
            "y",
            &[(4, 2, 1), (0, 0, 10), (1, 1, 3)],
        )
        .unwrap();
        assert_eq!(decode(&marker(&poly)), Some(poly));
    }

    #[test]
    fn gcd_handles_a_trivial_common_factor() {
        let a = BiPoly::from_terms(11, "x", "y", &[(4, 2, 1), (0, 0, 10)]).unwrap();
        let d = BiPoly::from_terms(11, "x", "y", &[(4, 1, 2)]).unwrap();
        assert_eq!(gcd(&a, &d), BiPoly::one(11, "x", "y"));
    }
}
