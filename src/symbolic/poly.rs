//! Multivariate sparse polynomials with exact coefficients.
//!
//! Maple's inert `Power(a, n)` place holder `a^n` becomes a plain polynomial
//! once it meets `mod m` / `modp1`: `Power(x+1, 3) mod 2` answers
//! `x^3 + x^2 + x + 1`. Computing that needs a polynomial representation that
//! keeps adding, subtracting and multiplying coefficients exactly, then
//! reducing them modulo `m`.
//!
//! Coefficients are either rational numbers or elements of a finite extension
//! `GF(p^d) = GF(p)[t]/f(t)`, presented as `RootOf(f(t), t)`:
//! `Power(x + RootOf(z^2+1, z), 2) mod 3` stays exact in `GF(9)`. A `RootOf`
//! is carried as an `Adjunct` coefficient — a polynomial in the root modulo
//! `f` — and `reduce_mod` turns it into a finite-field element, rejecting
//! composite moduli and polynomials that are reducible mod `p`.
//!
//! This module is deliberately standalone: `factor` speaks univariate
//! `&[Rat]`; coefficients remain exact rationals here so the inert `Power` path
//! can carry two or three variables when needed.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::dag::symbol::OpKind;
use crate::symbolic::factor::{free_variables, poly_add, poly_divmod, poly_mul, poly_scale, trim};
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// A monomial: variable name → exponent. An empty monomial is the constant.
type Monomial = BTreeMap<String, u32>;

/// The degree cap kept when lifting an integer exponent into a polynomial
/// product. Maple computes `a^10^100` lazily through `mod`, but a term built
/// by repeated multiplication must not exhaust memory on a typo.
const MAX_POW: u32 = 1024;

/// Iteration cap for the polynomial `n`-th root. Each step adds one term, so a
/// normal input needs far fewer; the cap only stops a pathological loop.
const MAX_ROOT_STEPS: usize = 4096;

/// The coefficient of a monomial, exact at all times.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Coeff {
    /// An exact rational number.
    Rational(Rat),
    /// An element of `GF(p)[t]/f(t)` where `f` is the modulus of a `RootOf`,
    /// carried as a polynomial in the root α. `[0, 1]` is α itself; the
    /// degree stays below `deg(f)` because `t^d` is rewritten with `f(t) = 0`.
    Adjunct {
        /// The modulus `f(t)`, monic, lowest degree first.
        modulus: Vec<Rat>,
        /// The variable `t` of the modulus — `z` in `RootOf(z^2+1, z)`.
        variable: String,
        /// The representative of the element, lowest degree first.
        poly: Vec<Rat>,
    },
}

impl Coeff {
    fn zero() -> Self {
        Self::Rational(Rat::from_int(0))
    }

    fn one() -> Self {
        Self::Rational(Rat::from_int(1))
    }

    fn is_zero(&self) -> bool {
        match self {
            Self::Rational(value) => value.num == 0,
            Self::Adjunct { poly, .. } => poly.iter().all(|coefficient| coefficient.num == 0),
        }
    }

    /// Structural ordering, required by the coefficient map. Adjuncts compare
    /// by modulus and representative.
    fn sort_key(&self) -> (u8, String, Vec<(i128, i128)>, Vec<(i128, i128)>) {
        let pack = |values: &[Rat]| values.iter().map(|r| (r.num, r.den)).collect::<Vec<_>>();
        match self {
            Self::Rational(value) => (
                0,
                String::new(),
                pack(std::slice::from_ref(value)),
                Vec::new(),
            ),
            Self::Adjunct {
                modulus,
                variable,
                poly,
            } => (1, variable.clone(), pack(modulus), pack(poly)),
        }
    }

    fn add(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Rational(a), Self::Rational(b)) => Some(Self::Rational(a.add(*b)?)),
            (Self::Rational(a), Self::Adjunct { .. }) => adjunct_add_constant(other, *a),
            (Self::Adjunct { .. }, Self::Rational(b)) => adjunct_add_constant(self, *b),
            (Self::Adjunct { .. }, Self::Adjunct { .. }) => adjunct_add(self, other),
        }
    }

    fn neg(&self) -> Option<Self> {
        match self {
            Self::Rational(value) => Some(Self::Rational(value.neg()?)),
            Self::Adjunct {
                modulus,
                variable,
                poly,
            } => Some(Self::Adjunct {
                modulus: modulus.clone(),
                variable: variable.clone(),
                poly: poly
                    .iter()
                    .map(|value| value.neg())
                    .collect::<Option<Vec<_>>>()?,
            }),
        }
    }

    fn mul(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Rational(a), Self::Rational(b)) => Some(Self::Rational(a.mul(*b)?)),
            (Self::Rational(a), Self::Adjunct { .. }) => adjunct_mul_constant(other, *a),
            (Self::Adjunct { .. }, Self::Rational(b)) => adjunct_mul_constant(self, *b),
            (Self::Adjunct { .. }, Self::Adjunct { .. }) => adjunct_mul(self, other),
        }
    }

    /// Divides one coefficient by another. Rationals divide directly; an
    /// adjunct is inverted in its quotient ring `Q[t]/f(t)`, which also covers
    /// a finite-field representative after `reduce_mod`.
    fn div(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Rational(a), Self::Rational(b)) => Some(Self::Rational(a.div(*b)?)),
            (Self::Adjunct { .. }, Self::Rational(b)) => {
                adjunct_mul_constant(self, Rat::from_int(1).div(*b)?)
            }
            (
                Self::Rational(a),
                Self::Adjunct {
                    modulus, variable, ..
                },
            ) => {
                let constant = Self::Adjunct {
                    modulus: modulus.clone(),
                    variable: variable.clone(),
                    poly: vec![*a],
                };
                constant.div(other)
            }
            (Self::Adjunct { .. }, Self::Adjunct { .. }) => self.mul(&other.inverse()?),
        }
    }

    /// The multiplicative inverse of an adjunct coefficient, or `None` when it
    /// is not invertible modulo its defining polynomial.
    fn inverse(&self) -> Option<Self> {
        let Self::Adjunct {
            modulus,
            variable,
            poly,
        } = self
        else {
            return None;
        };
        let inverse = poly_inverse_modulus(poly, modulus)?;
        Some(Self::Adjunct {
            modulus: modulus.clone(),
            variable: variable.clone(),
            poly: inverse,
        })
    }

    /// Rewrites residues in Maple's symmetric range `-m/2 < a <= m/2`.
    ///
    /// An adjunct coefficient is itself a polynomial over the prime field, so
    /// each of its coefficients is rewritten independently. This is what lets
    /// `Factor(x^3+2, RootOf(...)) mod 5` print `-alpha` rather than `4*alpha`.
    fn symmetric_mod(&self, modulus: i128) -> Option<Self> {
        let signed = |value: Rat| {
            let residue = value.num.rem_euclid(modulus);
            if residue * 2 > modulus {
                Rat::from_int(residue - modulus)
            } else {
                Rat::from_int(residue)
            }
        };
        match self {
            Self::Rational(value) => Some(Self::Rational(signed(*value))),
            Self::Adjunct {
                modulus: defining,
                variable,
                poly,
            } => Some(Self::Adjunct {
                modulus: defining.clone(),
                variable: variable.clone(),
                poly: poly.iter().map(|value| signed(*value)).collect(),
            }),
        }
    }

    /// Reduces the coefficient modulo `modulus`. Rational coefficients become
    /// their residues; an adjunct needs `modulus` prime and its modulus
    /// polynomial irreducible mod `modulus`.
    fn reduce_mod(&self, modulus: i128) -> Option<Self> {
        if modulus < 2 {
            return None;
        }
        match self {
            Self::Rational(value) => Some(Self::Rational(reduce_rat_mod(*value, modulus)?)),
            Self::Adjunct {
                modulus: f,
                variable,
                poly,
            } => {
                // A finite extension GF(p^d) exists only for a prime p.
                if !crate::symbolic::builtins::is_prime(modulus) {
                    return None;
                }
                let monic = monic_mod_p(f, modulus)?;
                let degree = monic.len().checked_sub(1)?;
                if degree == 0 {
                    return None;
                }
                if degree == 1 {
                    // t + c ≡ 0 ⇒ t ≡ -c
                    return Some(Self::Rational(
                        Rat::new(-monic[0], 1).and_then(|c| reduce_rat_mod(c, modulus))?,
                    ));
                }
                if !is_irreducible_mod_p(&monic, modulus) {
                    // Not a finite-field element; Maple rejects it too.
                    return None;
                }
                let reduced_modulus: Vec<Rat> =
                    monic.iter().map(|value| Rat::from_int(*value)).collect();
                let poly = poly
                    .iter()
                    .map(|c| reduce_rat_mod(*c, modulus).map(|r| Rat::from_int(r.num)))
                    .collect::<Option<Vec<_>>>()?;
                Some(Self::Adjunct {
                    modulus: reduced_modulus,
                    variable: variable.clone(),
                    poly: trim(poly),
                })
            }
        }
    }
}

impl PartialOrd for Coeff {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.sort_key().cmp(&other.sort_key()))
    }
}

impl Ord for Coeff {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sort_key().cmp(&other.sort_key())
    }
}

fn adjunct_add_constant(adjunct: &Coeff, constant: Rat) -> Option<Coeff> {
    let Coeff::Adjunct {
        modulus,
        variable,
        poly,
    } = adjunct
    else {
        return None;
    };
    let mut out = poly.clone();
    if out.is_empty() {
        out.push(Rat::from_int(0));
    }
    out[0] = out[0].add(constant)?;
    Some(Coeff::Adjunct {
        modulus: modulus.clone(),
        variable: variable.clone(),
        poly: trim(out),
    })
}

fn adjunct_add(left: &Coeff, right: &Coeff) -> Option<Coeff> {
    let Coeff::Adjunct {
        modulus: left_modulus,
        variable,
        poly: left_poly,
    } = left
    else {
        return None;
    };
    let Coeff::Adjunct {
        modulus: right_modulus,
        poly: right_poly,
        ..
    } = right
    else {
        return None;
    };
    if left_modulus != right_modulus {
        return None; // different roots of different moduli cannot be added
    }
    Some(Coeff::Adjunct {
        modulus: left_modulus.clone(),
        variable: variable.clone(),
        poly: poly_add(left_poly, right_poly)?,
    })
}

fn adjunct_mul_constant(adjunct: &Coeff, constant: Rat) -> Option<Coeff> {
    let Coeff::Adjunct {
        modulus,
        variable,
        poly,
    } = adjunct
    else {
        return None;
    };
    let scaled: Vec<Rat> = poly
        .iter()
        .map(|coefficient| coefficient.mul(constant))
        .collect::<Option<Vec<_>>>()?;
    Some(Coeff::Adjunct {
        modulus: modulus.to_vec(),
        variable: variable.clone(),
        poly: trim(scaled),
    })
}

fn adjunct_mul(left: &Coeff, right: &Coeff) -> Option<Coeff> {
    let Coeff::Adjunct {
        modulus: left_modulus,
        variable,
        poly: left_poly,
    } = left
    else {
        return None;
    };
    let Coeff::Adjunct {
        modulus: right_modulus,
        poly: right_poly,
        ..
    } = right
    else {
        return None;
    };
    if left_modulus != right_modulus {
        return None;
    }
    let product = poly_mul(left_poly, right_poly)?;
    Some(Coeff::Adjunct {
        modulus: left_modulus.clone(),
        variable: variable.clone(),
        poly: reduce_by_modulus(&product, left_modulus)?,
    })
}

/// The inverse of `value` modulo `modulus`, with both given lowest degree
/// first. The extended Euclidean algorithm over `Q[t]` works because the
/// defining polynomial of a `RootOf` is irreducible over the coefficient field.
fn poly_inverse_modulus(value: &[Rat], modulus: &[Rat]) -> Option<Vec<Rat>> {
    let mut old_remainder = trim(modulus.to_vec());
    let mut remainder = trim(value.to_vec());
    if remainder.is_empty() {
        return None;
    }
    let mut old_coefficient = vec![Rat::from_int(0)];
    let mut coefficient = vec![Rat::from_int(1)];
    // `trim` keeps a zero polynomial as `[0]`, so "nonempty" is not the same
    // as "nonzero"; dividing by `[0]` would fail at the next step.
    while remainder.iter().any(|value| value.num != 0) {
        let (quotient, next_remainder) = poly_divmod(&old_remainder, &remainder)?;
        let product = poly_mul(&quotient, &coefficient)?;
        let negative = poly_scale(&product, Rat::from_int(-1))?;
        let next_coefficient = poly_add(&old_coefficient, &negative)?;
        old_remainder = remainder;
        remainder = next_remainder;
        old_coefficient = coefficient;
        coefficient = next_coefficient;
    }
    // `old_coefficient * value ≡ old_remainder (mod modulus)`, and a successful
    // inverse leaves a nonzero constant.
    if old_remainder.len() != 1 {
        return None;
    }
    let scale = Rat::from_int(1).div(old_remainder[0])?;
    let scaled = poly_scale(&old_coefficient, scale)?;
    reduce_by_modulus(&scaled, modulus)
}

/// Reduces a polynomial in α to degree `< deg(modulus)` using
/// `t^d = -(m_{d-1} t^{d-1} + … + m_0)`, valid over the rationals. `None`
/// when a coefficient overflows.
fn reduce_by_modulus(poly: &[Rat], modulus: &[Rat]) -> Option<Vec<Rat>> {
    let degree = modulus.len().saturating_sub(1);
    let mut out = trim(poly.to_vec());
    loop {
        if out.len() <= degree || out.is_empty() {
            break;
        }
        let top = out.len() - 1;
        let coefficient = out[top];
        out[top] = Rat::from_int(0);
        let shift = top - degree;
        for index in 0..degree {
            let position = index + shift;
            while out.len() <= position {
                out.push(Rat::from_int(0));
            }
            let negated_coefficient = coefficient.mul(modulus[index].neg()?)?;
            out[position] = out[position].add(negated_coefficient)?;
        }
        out = trim(out);
    }
    Some(out)
}

/// The mod-`p` monic version of `poly` (lowest degree first), with decimals
/// of denominators inverted. `None` when a denominator vanishes mod `p`.
pub(crate) fn monic_mod_p(poly: &[Rat], prime: i128) -> Option<Vec<i128>> {
    if prime < 2 {
        return None;
    }
    let mut values: Vec<i128> = Vec::with_capacity(poly.len());
    for coefficient in poly {
        values.push(reduce_rat_mod(*coefficient, prime)?.num);
    }
    let mut trimmed = values;
    while trimmed.last() == Some(&0) {
        trimmed.pop();
    }
    let leading = *trimmed.last()?;
    let inverse = inverse_mod(leading, prime)?;
    trimmed
        .iter()
        .map(|c| c.checked_mul(inverse))
        .collect::<Option<Vec<i128>>>()
        .map(|values| values.into_iter().map(|v| v.rem_euclid(prime)).collect())
}

/// Every monic polynomial of `degree` over GF(p). Feasible while `p^k ≤ 10^6`;
/// larger search spaces are refused (the adjunct is then rejected, which
/// matches Maple's domain strictness for composite fields).
pub(crate) fn monic_polys_of_degree(degree: usize, prime: i128) -> Option<Vec<Vec<i128>>> {
    let count = prime.checked_pow(degree as u32)?;
    if count > 1_000_000 {
        return None;
    }
    let mut out = Vec::with_capacity(count as usize);
    for mask in 0..count {
        let mut coeffs = vec![0i128; degree];
        let mut rest = mask;
        for slot in coeffs.iter_mut() {
            *slot = rest % prime;
            rest /= prime;
        }
        coeffs.push(1);
        out.push(coeffs);
    }
    Some(out)
}

pub(crate) fn evaluate_mod_p(coeffs: &[i128], x: i128, prime: i128) -> i128 {
    let mut accumulator = 0i128;
    for coefficient in coeffs.iter().rev() {
        accumulator = (accumulator * x + coefficient).rem_euclid(prime);
    }
    accumulator
}

/// Integer polynomial division mod `p`, returning `(quotient, remainder)`.
pub(crate) fn poly_divmod_mod_p(
    dividend: &[i128],
    divisor: &[i128],
    prime: i128,
) -> Option<(Vec<i128>, Vec<i128>)> {
    let divisor = trim_i128(divisor.to_vec(), prime);
    if divisor.is_empty() {
        return None;
    }
    let mut remainder = trim_i128(dividend.to_vec(), prime);
    let divisor_leading = *divisor.last()?;
    let divisor_leading_inverse = inverse_mod(divisor_leading, prime)?;
    let mut quotient = vec![0i128; remainder.len().max(1)];
    while remainder.len() >= divisor.len() {
        let shift = remainder.len() - divisor.len();
        let coefficient = (remainder.last()? * divisor_leading_inverse).rem_euclid(prime);
        quotient[shift] = coefficient;
        for index in 0..divisor.len() {
            let position = index + shift;
            let product = (coefficient * divisor[index]).rem_euclid(prime);
            remainder[position] = (remainder[position] - product).rem_euclid(prime);
        }
        remainder = trim_i128(remainder, prime);
    }
    Some((trim_i128(quotient, prime), remainder))
}

pub(crate) fn trim_i128(poly: Vec<i128>, prime: i128) -> Vec<i128> {
    let mut out: Vec<i128> = poly.into_iter().map(|c| c.rem_euclid(prime)).collect();
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

/// Whether a monic polynomial over GF(p) has no nontrivial factor. The root
/// test settles degrees 2 and 3; higher degrees also enumerate monic
/// candidates of every degree up to `d/2`.
pub(crate) fn is_irreducible_mod_p(poly: &[i128], prime: i128) -> bool {
    let degree = poly.len().saturating_sub(1);
    if prime < 2 || degree == 0 {
        return false;
    }
    if degree == 1 {
        return true;
    }
    for candidate in 0..prime {
        if evaluate_mod_p(poly, candidate, prime) == 0 {
            return false;
        }
    }
    if degree <= 3 {
        return true;
    }
    let half = degree / 2;
    for k in 2..=half {
        let Some(candidates) = monic_polys_of_degree(k, prime) else {
            // Cannot enumerate: not a classified field element. Rejected.
            return false;
        };
        for candidate in candidates {
            let divides = poly_divmod_mod_p(poly, &candidate, prime)
                .map(|(quotient, _)| !quotient.is_empty())
                .unwrap_or(false);
            if divides {
                return false;
            }
        }
    }
    true
}

/// A univariate polynomial with rational coefficients, lowest degree first.
struct RatPoly {
    coefficients: Vec<Rat>,
}

/// The coefficients of `term` as a polynomial in `variable`, lowest degree
/// first. `None` when the term is not a polynomial in exactly that variable.
fn rat_poly(term: &Term, variable: &str) -> Option<RatPoly> {
    let sparse = SparsePoly::from_term(term)?;
    let mut coefficients = vec![Rat::from_int(0)];
    for (monomial, coefficient) in &sparse.terms {
        let Coeff::Rational(rational) = coefficient else {
            return None;
        };
        if monomial.keys().any(|name| name != variable) {
            return None;
        }
        let index = match monomial.get(variable) {
            Some(exponent) => usize::try_from(*exponent).ok()?,
            None => 0,
        };
        if coefficients.len() <= index {
            coefficients.resize(index + 1, Rat::from_int(0));
        }
        coefficients[index] = coefficients[index].add(*rational)?;
    }
    Some(RatPoly {
        coefficients: trim(coefficients),
    })
}

/// Makes a rational polynomial monic, or `None` for the zero polynomial.
fn monicize(poly: &[Rat]) -> Option<Vec<Rat>> {
    let trimmed = trim(poly.to_vec());
    let leading = trimmed.last()?;
    if leading.num == 0 {
        return None;
    }
    let inverse = Rat::new(leading.den, leading.num)?;
    trimmed
        .iter()
        .map(|coefficient| coefficient.mul(inverse))
        .collect()
}

pub(crate) fn reduce_rat_mod(r: Rat, m: i128) -> Option<Rat> {
    if m < 2 {
        return None;
    }
    let num = r.num.rem_euclid(m);
    let den = r.den.rem_euclid(m);
    if den == 0 {
        return None;
    }
    let inverse = inverse_mod(den, m)?;
    let reduced = num.checked_mul(inverse)?.rem_euclid(m);
    Rat::new(reduced, 1)
}

/// Extended-GCD inverse of `a mod m`, or `None` when `gcd(a, m) != 1`.
pub(crate) fn inverse_mod(a: i128, m: i128) -> Option<i128> {
    if m == 1 {
        return Some(0);
    }
    let (mut old_r, mut r) = (a.rem_euclid(m), m);
    let (mut old_s, mut s) = (1i128, 0i128);
    while r != 0 {
        let quotient = old_r / r;
        let new_r = old_r - quotient * r;
        let new_s = old_s - quotient * s;
        old_r = r;
        r = new_r;
        old_s = s;
        s = new_s;
    }
    if old_r != 1 {
        return None;
    }
    Some(old_s.rem_euclid(m))
}

/// An exact multivariate polynomial, stored as `monomial → coefficient`.
#[derive(Clone, Debug, PartialEq)]
pub struct SparsePoly {
    terms: BTreeMap<Monomial, Coeff>,
}

impl SparsePoly {
    /// The zero polynomial.
    pub fn zero() -> Self {
        Self {
            terms: BTreeMap::new(),
        }
    }

    /// The constant polynomial `value`.
    pub fn constant(value: Rat) -> Self {
        let mut terms = BTreeMap::new();
        if value.num != 0 {
            terms.insert(Monomial::new(), Coeff::Rational(value));
        }
        Self { terms }
    }

    /// One variable raised to the first power.
    pub fn variable(name: &str) -> Self {
        let mut terms = BTreeMap::new();
        terms.insert(
            Monomial::from([(name.to_owned(), 1)]),
            Coeff::Rational(Rat::from_int(1)),
        );
        Self { terms }
    }

    /// Whether this is the zero polynomial.
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Whether this is a constant with no free variables.
    pub fn is_constant(&self) -> bool {
        self.terms.len() <= 1 && self.terms.keys().all(|m| m.is_empty())
    }

    /// The constant value, if any — a plain rational, or an adjunct of degree
    /// zero (`2*α^0` inside GF(p^d) shows the plain `2`).
    pub fn as_constant(&self) -> Option<Rat> {
        if !self.is_constant() {
            return None;
        }
        match self.terms.values().next() {
            Some(Coeff::Rational(value)) => Some(*value),
            Some(Coeff::Adjunct { poly, .. }) if poly.len() <= 1 => {
                Some(poly.first().copied().unwrap_or(Rat::from_int(0)))
            }
            Some(Coeff::Adjunct { .. }) => None,
            None => Some(Rat::from_int(0)),
        }
    }

    /// Whether the leading coefficient is negative, for the sign normalization
    /// of Maple's primitive unit normal polynomials. `None` when the leading
    /// coefficient is an adjunct (an algebraic number without a rational sign).
    pub(crate) fn leading_coefficient_is_negative(&self) -> Option<bool> {
        let (_, coefficient) = self.leading_term()?;
        match coefficient {
            Coeff::Rational(value) => Some(value.num < 0),
            Coeff::Adjunct { .. } => None,
        }
    }

    /// Whether every coefficient is an integer rational. `RootOf` adjuncts
    /// count as non-integer.
    pub(crate) fn is_integer(&self) -> bool {
        self.terms.values().all(|coefficient| match coefficient {
            Coeff::Rational(value) => value.den == 1,
            Coeff::Adjunct { .. } => false,
        })
    }

    /// The content of an integer polynomial: the GCD of its coefficient
    /// magnitudes. `None` when a coefficient is not an integer.
    pub(crate) fn integer_content(&self) -> Option<u128> {
        let mut content = 0u128;
        for coefficient in self.terms.values() {
            let Coeff::Rational(value) = coefficient else {
                return None;
            };
            if value.num == 0 {
                continue;
            }
            if value.den != 1 {
                return None;
            }
            content = gcd_u128(content, value.num.unsigned_abs());
        }
        Some(content)
    }

    /// Clears denominators, removes the integer content and fixes the sign so
    /// the leading coefficient is positive. `None` when a coefficient is an
    /// adjunct or an arithmetic operation overflows.
    pub(crate) fn primitive_unit_integer(&self) -> Option<Self> {
        if self.is_zero() {
            return Some(Self::zero());
        }
        let mut denominator_lcm = 1u128;
        for coefficient in self.terms.values() {
            let Coeff::Rational(value) = coefficient else {
                return None;
            };
            denominator_lcm = lcm_u128(denominator_lcm, value.den.unsigned_abs())?;
        }
        let mut integers: BTreeMap<Monomial, i128> = BTreeMap::new();
        let mut content = 0u128;
        for (monomial, coefficient) in &self.terms {
            let Coeff::Rational(value) = coefficient else {
                return None;
            };
            let denominator = value.den.unsigned_abs();
            let factor = i128::try_from(denominator_lcm.checked_div(denominator)?).ok()?;
            let integer = value.num.checked_mul(factor)?;
            content = gcd_u128(content, integer.unsigned_abs());
            integers.insert(monomial.clone(), integer);
        }
        if content == 0 {
            return Some(Self::zero());
        }
        let leading_is_negative = self
            .leading_term()
            .and_then(|(monomial, _)| integers.get(monomial))
            .is_some_and(|value| *value < 0);
        let content = i128::try_from(content).ok()?;
        let mut out = Self::zero();
        for (monomial, integer) in integers {
            let integer = if leading_is_negative {
                integer.checked_neg()?
            } else {
                integer
            };
            out.terms.insert(
                monomial,
                Coeff::Rational(Rat::from_int(integer.checked_div(content)?)),
            );
        }
        Some(out)
    }

    /// Multiplies every coefficient by `factor`.
    pub(crate) fn scale(&self, factor: Rat) -> Option<Self> {
        let mut out = Self::zero();
        for (monomial, coefficient) in &self.terms {
            let scaled = coefficient.mul(&Coeff::Rational(factor))?;
            if !scaled.is_zero() {
                out.terms.insert(monomial.clone(), scaled);
            }
        }
        Some(out)
    }

    /// Applies `map` to every rational coefficient, dropping zeros. Adjunct
    /// coefficients cannot be mapped this way and make the result `None`.
    pub(crate) fn map_rational_coefficients(
        &self,
        mut map: impl FnMut(Rat) -> Option<Rat>,
    ) -> Option<Self> {
        let mut out = Self::zero();
        for (monomial, coefficient) in &self.terms {
            let Coeff::Rational(value) = coefficient else {
                return None;
            };
            let mapped = map(*value)?;
            if mapped.num != 0 {
                out.terms.insert(monomial.clone(), Coeff::Rational(mapped));
            }
        }
        Some(out)
    }

    /// Exact division, or `None` when the remainder is nonzero.
    pub(crate) fn divide_exact(&self, divisor: &Self) -> Option<Self> {
        let (quotient, remainder) = self.divrem(divisor)?;
        if remainder.is_zero() {
            Some(quotient)
        } else {
            None
        }
    }

    /// The coefficients of a univariate polynomial in `variable`, lowest
    /// degree first. `None` when a term mentions another variable or has a
    /// non-rational coefficient (an adjunct).
    pub fn univariate_coefficients(&self, variable: &str) -> Option<Vec<Rat>> {
        let mut coefficients = Vec::new();
        for (monomial, coefficient) in &self.terms {
            if monomial.keys().any(|name| name != variable) {
                return None;
            }
            let Coeff::Rational(rational) = coefficient else {
                return None;
            };
            let index = match monomial.get(variable) {
                Some(exponent) => usize::try_from(*exponent).ok()?,
                None => 0,
            };
            if coefficients.len() <= index {
                coefficients.resize(index + 1, Rat::from_int(0));
            }
            coefficients[index] = coefficients[index].add(*rational)?;
        }
        Some(trim(coefficients))
    }

    /// The coefficients of a univariate polynomial in `variable`, lowest
    /// degree first, keeping adjunct (`RootOf`) coefficients intact.
    ///
    /// `None` when a term mentions another variable or two coefficients cannot
    /// be combined. Callers that need a finite-field element can inspect the
    /// returned [`Coeff`] values directly.
    pub(crate) fn univariate_coeffs(&self, variable: &str) -> Option<Vec<Coeff>> {
        let mut coefficients: Vec<Coeff> = Vec::new();
        for (monomial, coefficient) in &self.terms {
            if monomial.keys().any(|name| name != variable) {
                return None;
            }
            let index = match monomial.get(variable) {
                Some(exponent) => usize::try_from(*exponent).ok()?,
                None => 0,
            };
            if coefficients.len() <= index {
                coefficients.resize(index + 1, Coeff::zero());
            }
            coefficients[index] = coefficients[index].add(coefficient)?;
        }
        while coefficients.last().is_some_and(Coeff::is_zero) {
            coefficients.pop();
        }
        Some(coefficients)
    }

    /// The coefficient of the constant monomial when this polynomial has no
    /// free variables. `None` for the zero polynomial.
    pub(crate) fn constant_coefficient(&self) -> Option<&Coeff> {
        if !self.is_constant() {
            return None;
        }
        self.terms.get(&Monomial::new())
    }

    /// The total degree: the largest sum of exponents over the terms.
    ///
    /// Returns `Some(0)` for a nonzero constant and for the zero polynomial.
    /// `None` when a coefficient is an adjunct.
    pub fn total_degree(&self) -> Option<u32> {
        let mut degree = 0;
        for (monomial, coefficient) in &self.terms {
            if !matches!(coefficient, Coeff::Rational(_)) {
                return None;
            }
            let mut total = 0u32;
            for exponent in monomial.values() {
                total = total.checked_add(*exponent)?;
            }
            degree = degree.max(total);
        }
        Some(degree)
    }

    /// The terms of a bivariate polynomial as `(x exponent, y exponent,
    /// coefficient)`, or `None` when another variable or an adjunct appears.
    pub fn bivariate_terms(&self, x: &str, y: &str) -> Option<Vec<(u32, u32, Rat)>> {
        let mut out = Vec::with_capacity(self.terms.len());
        for (monomial, coefficient) in &self.terms {
            let Coeff::Rational(rational) = coefficient else {
                return None;
            };
            let mut x_power = 0;
            let mut y_power = 0;
            for (variable, exponent) in monomial {
                if variable == x {
                    x_power = *exponent;
                } else if variable == y {
                    y_power = *exponent;
                } else {
                    return None;
                }
            }
            out.push((x_power, y_power, *rational));
        }
        Some(out)
    }

    /// The names of the variables that occur in the monomials.
    pub(crate) fn variables(&self) -> BTreeSet<String> {
        let mut variables = BTreeSet::new();
        for monomial in self.terms.keys() {
            variables.extend(monomial.keys().cloned());
        }
        variables
    }

    /// The terms of a bivariate polynomial as `(x exponent, y exponent,
    /// coefficient)`, keeping adjunct (`RootOf`) coefficients intact. `None`
    /// when a third variable occurs.
    pub(crate) fn bivariate_coeffs(&self, x: &str, y: &str) -> Option<Vec<(u32, u32, Coeff)>> {
        let mut out = Vec::with_capacity(self.terms.len());
        for (monomial, coefficient) in &self.terms {
            let mut x_power = 0;
            let mut y_power = 0;
            for (variable, exponent) in monomial {
                if variable == x {
                    x_power = *exponent;
                } else if variable == y {
                    y_power = *exponent;
                } else {
                    return None;
                }
            }
            out.push((x_power, y_power, coefficient.clone()));
        }
        Some(out)
    }

    /// Builds a bivariate polynomial from `(x exponent, y exponent,
    /// coefficient)` terms, combining like monomials.
    pub(crate) fn from_bivariate_terms(
        x: &str,
        y: &str,
        terms: &[(u32, u32, Coeff)],
    ) -> Option<Self> {
        let mut out = Self::zero();
        for (x_power, y_power, coefficient) in terms {
            let mut monomial = Monomial::new();
            if *x_power > 0 {
                monomial.insert(x.to_owned(), *x_power);
            }
            if *y_power > 0 {
                monomial.insert(y.to_owned(), *y_power);
            }
            out.insert(monomial, coefficient.clone())?;
        }
        Some(out)
    }

    /// The coefficients of this polynomial viewed as a polynomial in
    /// `variable`, lowest degree first, with the remaining variables kept in
    /// the coefficients. Trailing zero coefficients are dropped.
    ///
    /// `None` when a coefficient is an adjunct.
    pub fn coefficients_in(&self, variable: &str) -> Option<Vec<Self>> {
        let mut out: Vec<Self> = Vec::new();
        for (monomial, coefficient) in &self.terms {
            let Coeff::Rational(rational) = coefficient else {
                return None;
            };
            let mut rest = monomial.clone();
            let exponent = rest.remove(variable).unwrap_or(0);
            let index = usize::try_from(exponent).ok()?;
            if out.len() <= index {
                out.resize(index + 1, Self::zero());
            }
            let mut piece = Self::zero();
            piece.terms.insert(rest, Coeff::Rational(*rational));
            out[index] = out[index].add(&piece)?;
        }
        while out.len() > 1 && out.last().is_some_and(Self::is_zero) {
            out.pop();
        }
        if out.is_empty() {
            out.push(Self::zero());
        }
        Some(out)
    }

    /// The formal derivative with respect to `variable`.
    pub fn derivative(&self, variable: &str) -> Option<Self> {
        let mut out = Self::zero();
        for (monomial, coefficient) in &self.terms {
            let Some(&exponent) = monomial.get(variable) else {
                continue;
            };
            if exponent == 0 {
                continue;
            }
            let factor = Coeff::Rational(Rat::from_int(i128::from(exponent)));
            let derivative = coefficient.mul(&factor)?;
            let mut rest = monomial.clone();
            if exponent == 1 {
                rest.remove(variable);
            } else {
                rest.insert(variable.to_owned(), exponent - 1);
            }
            out.insert(rest, derivative)?;
        }
        Some(out)
    }

    /// Substitutes the rational `value` for `variable`.
    ///
    /// `None` when a coefficient is an adjunct or the substitution overflows.
    pub fn substitute_rational(&self, variable: &str, value: Rat) -> Option<Self> {
        let mut out = Self::zero();
        for (monomial, coefficient) in &self.terms {
            let Coeff::Rational(rational) = coefficient else {
                return None;
            };
            let exponent = monomial.get(variable).copied().unwrap_or(0);
            let mut substituted = *rational;
            for _ in 0..exponent {
                substituted = substituted.mul(value)?;
            }
            let mut rest = monomial.clone();
            rest.remove(variable);
            out.insert(rest, Coeff::Rational(substituted))?;
        }
        Some(out)
    }

    /// Homogenizes a polynomial in `x` and `y` with `z`, raising every term to
    /// the total degree in `x` and `y`.
    ///
    /// `None` when another variable, an adjunct, or a repeated variable name
    /// appears.
    pub fn homogenize(&self, x: &str, y: &str, z: &str) -> Option<Self> {
        if x == y || x == z || y == z {
            return None;
        }
        let terms = self.bivariate_terms(x, y)?;
        let degree = terms
            .iter()
            .map(|(x_power, y_power, _)| x_power.checked_add(*y_power))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .max()?;
        let mut out = Self::zero();
        for (x_power, y_power, coefficient) in terms {
            let total = x_power.checked_add(y_power)?;
            let mut monomial = Monomial::new();
            if x_power > 0 {
                monomial.insert(x.to_owned(), x_power);
            }
            if y_power > 0 {
                monomial.insert(y.to_owned(), y_power);
            }
            let z_power = degree.checked_sub(total)?;
            if z_power > 0 {
                monomial.insert(z.to_owned(), z_power);
            }
            out.insert(monomial, Coeff::Rational(coefficient))?;
        }
        Some(out)
    }

    fn insert(&mut self, monomial: Monomial, coefficient: Coeff) -> Option<()> {
        use std::collections::btree_map::Entry;
        if coefficient.is_zero() {
            return Some(());
        }
        match self.terms.entry(monomial) {
            Entry::Occupied(mut slot) => {
                // Different moduli (or an overflow) cannot be combined: the
                // whole polynomial is refused rather than silently dropping
                // one term.
                let sum = slot.get().add(&coefficient)?;
                if sum.is_zero() {
                    slot.remove();
                } else {
                    slot.insert(sum);
                }
            }
            Entry::Vacant(slot) => {
                slot.insert(coefficient);
            }
        }
        Some(())
    }

    /// Adds two polynomials, or `None` when a coefficient cannot be combined
    /// (different `RootOf` moduli, or an overflow).
    pub fn add(&self, other: &Self) -> Option<Self> {
        let mut out = self.clone();
        for (monomial, coefficient) in &other.terms {
            out.insert(monomial.clone(), coefficient.clone())?;
        }
        Some(out)
    }

    /// Negates a polynomial, or `None` on an overflow.
    pub fn neg(&self) -> Option<Self> {
        let mut terms = BTreeMap::new();
        for (monomial, coefficient) in &self.terms {
            terms.insert(monomial.clone(), coefficient.neg()?);
        }
        Some(Self { terms })
    }

    /// Subtracts `other`.
    pub fn sub(&self, other: &Self) -> Option<Self> {
        self.add(&other.neg()?)
    }

    /// Multiplies two polynomials, or `None` when a product cannot be formed.
    pub fn mul(&self, other: &Self) -> Option<Self> {
        let mut out = Self::zero();
        for (left_monomial, left_coefficient) in &self.terms {
            for (right_monomial, right_coefficient) in &other.terms {
                let coefficient = left_coefficient.mul(right_coefficient)?;
                let mut monomial = left_monomial.clone();
                for (variable, exponent) in right_monomial {
                    *monomial.entry(variable.clone()).or_insert(0) += exponent;
                }
                out.insert(monomial, coefficient)?;
            }
        }
        Some(out)
    }

    /// Divides `self` by `divisor` under graded lexicographic order, answering
    /// the quotient and remainder. `None` when `divisor` is zero or a
    /// coefficient cannot be divided (for example two different `RootOf`
    /// moduli).
    ///
    /// A nonzero remainder means the division does not succeed. When the
    /// divisor divides exactly, the quotient is unique, so the chosen monomial
    /// order does not affect the answer.
    pub(crate) fn divrem(&self, divisor: &Self) -> Option<(Self, Self)> {
        if divisor.is_zero() {
            return None;
        }
        let (divisor_monomial, divisor_coefficient) = divisor.leading_term()?;
        let mut quotient = Self::zero();
        let mut remainder = self.clone();
        while let Some((monomial, coefficient)) = remainder
            .leading_term()
            .map(|(monomial, coefficient)| (monomial.clone(), coefficient.clone()))
        {
            let Some(difference) = monomial_quotient(&monomial, divisor_monomial) else {
                break;
            };
            let coefficient = coefficient.div(divisor_coefficient)?;
            let mut term = Self::zero();
            term.terms.insert(difference, coefficient);
            quotient = quotient.add(&term)?;
            let product = term.mul(divisor)?;
            remainder = remainder.sub(&product)?;
        }
        Some((quotient, remainder))
    }

    /// The largest term under graded lexicographic order.
    fn leading_term(&self) -> Option<(&Monomial, &Coeff)> {
        self.terms
            .iter()
            .max_by(|(left, _), (right, _)| compare_monomials(left, right))
    }

    /// Raises a polynomial to an exact nonnegative integer power, or `None`
    /// when the exponent exceeds the safety cap or a coefficient overflows.
    pub fn pow(&self, exponent: u32) -> Option<Self> {
        if exponent > MAX_POW {
            return None;
        }
        let mut accumulator = Self {
            terms: BTreeMap::from([(Monomial::new(), Coeff::one())]),
        };
        let mut remaining = exponent;
        let mut base = self.clone();
        while remaining > 0 {
            if remaining & 1 == 1 {
                accumulator = accumulator.mul(&base)?;
            }
            remaining >>= 1;
            if remaining > 0 {
                base = base.mul(&base)?;
            }
        }
        Some(accumulator)
    }

    /// The exact `n`-th root of this polynomial when one exists over the
    /// rationals, as in Maple's `psqrt`/`proot`.
    ///
    /// The leading term of a power is the power of the leading term, so the
    /// root is built one term at a time: strip the leading term's `n`-th root,
    /// then divide each remainder's leading term by `n*q0^(n-1)`.
    #[must_use]
    pub fn nth_root(&self, n: u32) -> Option<Self> {
        if n == 0 || n > MAX_POW {
            return None;
        }
        if n == 1 {
            return Some(self.clone());
        }
        if self.is_zero() {
            return Some(Self::zero());
        }
        if let Some(constant) = self.as_constant() {
            return Some(Self::constant(constant.nth_root(n)?));
        }

        let (leading_monomial, leading_coefficient) = self.leading_term()?;
        let Coeff::Rational(leading_rational) = leading_coefficient else {
            return None;
        };
        let leading_root = leading_rational.nth_root(n)?;
        let mut root_monomial = Monomial::new();
        for (name, exponent) in leading_monomial {
            if !exponent.is_multiple_of(n) {
                return None;
            }
            root_monomial.insert(name.clone(), exponent / n);
        }

        let mut root = Self::zero();
        root.terms
            .insert(root_monomial.clone(), Coeff::Rational(leading_root));

        // The denominator of every later term is `n * q0^(n-1)`.
        let mut root_power = Monomial::new();
        for (name, exponent) in &root_monomial {
            root_power.insert(name.clone(), exponent.checked_mul(n - 1)?);
        }
        let denominator = leading_root
            .pow_int(i64::from(n) - 1)?
            .mul(Rat::from_int(i128::from(n)))?;

        for _ in 0..MAX_ROOT_STEPS {
            let power = root.pow(n)?;
            if power == *self {
                return Some(root);
            }
            let remainder = self.sub(&power)?;
            if remainder.is_zero() {
                return Some(root);
            }
            let (remainder_monomial, remainder_coefficient) = remainder.leading_term()?;
            let Coeff::Rational(remainder_rational) = remainder_coefficient else {
                return None;
            };
            let monomial = monomial_quotient(remainder_monomial, &root_power)?;
            // A term that is not smaller than the leading term would either
            // change the leading term or repeat forever.
            if compare_monomials(&monomial, &root_monomial) != Ordering::Less {
                return None;
            }
            let coefficient = remainder_rational.div(denominator)?;
            root.terms.insert(monomial, Coeff::Rational(coefficient));
        }
        None
    }

    /// Lifts a term into a polynomial, or `None` when it is not one. A
    /// `RootOf(f, t)` becomes an adjunct coefficient, reduced by its own
    /// modulus; `reduce_mod` turns it into a finite-field element.
    #[must_use]
    pub fn from_term(term: &Term) -> Option<Self> {
        match term {
            Term::Num(Value::Exact(value)) => {
                let mut terms = BTreeMap::new();
                if value.num != 0 {
                    terms.insert(Monomial::new(), Coeff::Rational(*value));
                }
                Some(Self { terms })
            }
            Term::Num(_) => None,
            Term::Var(name) => Some(Self::variable(name)),
            Term::Op(OpKind::Add | OpKind::Sub, args) => {
                let mut accumulator = Self::zero();
                for (index, arg) in args.iter().enumerate() {
                    let poly = Self::from_term(arg)?;
                    if matches!(term, Term::Op(OpKind::Sub, _)) && index > 0 {
                        accumulator = accumulator.sub(&poly)?;
                    } else {
                        accumulator = accumulator.add(&poly)?;
                    }
                }
                Some(accumulator)
            }
            Term::Op(OpKind::Neg, args) => Self::from_term(args.first()?)?.neg(),
            Term::Op(OpKind::Mul, args) => {
                let mut accumulator = Self {
                    terms: BTreeMap::from([(Monomial::new(), Coeff::one())]),
                };
                for arg in args {
                    accumulator = accumulator.mul(&Self::from_term(arg)?)?;
                }
                Some(accumulator)
            }
            Term::Op(OpKind::Div, args) if args.len() == 2 => {
                let poly = Self::from_term(&args[0])?;
                let denominator = &args[1];
                if !free_variables(denominator).is_empty() {
                    return None;
                }
                let value = collapse(denominator).ok().flatten();
                let Some(Value::Exact(constant)) = value else {
                    return None;
                };
                let reciprocal = Rat::new(constant.den, constant.num)?;
                poly.mul(&Self {
                    terms: BTreeMap::from([(Monomial::new(), Coeff::Rational(reciprocal))]),
                })
            }
            Term::Op(OpKind::Pow, args) if args.len() == 2 => {
                let base = Self::from_term(&args[0])?;
                let Term::Num(Value::Exact(exponent)) = &args[1] else {
                    return None;
                };
                if exponent.den != 1 || exponent.num < 0 {
                    return None;
                }
                let exponent = u32::try_from(exponent.num).ok()?;
                base.pow(exponent)
            }
            // An inert `Power(a, n)` is the same as the operator `a^n`.
            Term::Call(name, args) if (name == "Power" || name == "&^") && args.len() == 2 => {
                let base = Self::from_term(&args[0])?;
                let Term::Num(Value::Exact(exponent)) = &args[1] else {
                    return None;
                };
                if exponent.den != 1 || exponent.num < 0 {
                    return None;
                }
                let exponent = u32::try_from(exponent.num).ok()?;
                base.pow(exponent)
            }
            // `RootOf(f, t)` is an algebraic number: exact before `mod`, a
            // finite-field element once `reduce_mod` is asked. Maple also
            // accepts the one-argument spelling `RootOf(f)` for a univariate
            // polynomial and canonicalises the root variable to `_Z`.
            Term::Call(name, args) if name == "RootOf" && matches!(args.len(), 1 | 2) => {
                // With two arguments the second names the polynomial's
                // variable. With one argument Maple accepts any univariate
                // polynomial and canonicalises it to the root variable `_Z`.
                let (variable, polynomial_variable) = match args.as_slice() {
                    [_, Term::Var(variable)] => (variable.clone(), variable.clone()),
                    [polynomial] => {
                        let variables = free_variables(polynomial);
                        let polynomial_variable = match variables.as_slice() {
                            [] => "_Z".to_owned(),
                            [variable] => variable.clone(),
                            _ => return None,
                        };
                        ("_Z".to_owned(), polynomial_variable)
                    }
                    _ => return None,
                };
                let poly = rat_poly(&args[0], &polynomial_variable)?;
                let modulus = monicize(&poly.coefficients)?;
                match modulus.len() {
                    0 | 1 => None,
                    // A linear modulus is a rational number: t ≡ -c.
                    2 => {
                        let root = modulus[0].neg()?;
                        Some(Self {
                            terms: BTreeMap::from([(Monomial::new(), Coeff::Rational(root))]),
                        })
                    }
                    _ => Some(Self {
                        terms: BTreeMap::from([(
                            Monomial::new(),
                            Coeff::Adjunct {
                                modulus,
                                variable: variable.clone(),
                                poly: vec![Rat::from_int(0), Rat::from_int(1)],
                            },
                        )]),
                    }),
                }
            }
            _ => None,
        }
    }

    /// The term this polynomial stands for. Adjunct coefficients are expanded
    /// as polynomials in `RootOf(modulus, variable)`.
    pub fn to_term(&self) -> Term {
        if self.is_zero() {
            return Term::Num(Value::from_int(0));
        }
        let mut entries: Vec<(&Monomial, &Coeff)> = self.terms.iter().collect();
        entries.sort_by(|left, right| {
            let degree = |entry: &(&Monomial, &Coeff)| -> u32 { entry.0.values().sum() };
            degree(right)
                .cmp(&degree(left))
                .then_with(|| right.0.cmp(left.0))
        });

        let mut out: Option<Term> = None;
        for (monomial, coefficient) in entries {
            let positive = coefficient_is_positive(coefficient);
            let magnitude = if positive {
                coefficient.clone()
            } else {
                match coefficient.neg() {
                    Some(magnitude) => magnitude,
                    None => coefficient.clone(),
                }
            };
            let body = monomial_term(monomial);
            let piece = match (body, &magnitude) {
                (None, Coeff::Rational(_) | Coeff::Adjunct { .. }) => adjunct_to_term(&magnitude),
                (Some(_), Coeff::Rational(r)) if r.num == 0 => Term::Num(Value::from_int(0)),
                (Some(body), _) => {
                    let coeff_term = adjunct_to_term(&magnitude);
                    if is_one_term(&coeff_term) {
                        body
                    } else {
                        Term::Op(OpKind::Mul, vec![coeff_term, body])
                    }
                }
            };
            out = Some(match out {
                None if positive => piece,
                // The first term can be negative: keep its sign instead of
                // printing the magnitude as if it were the leading term.
                None => Term::Op(OpKind::Neg, vec![piece]),
                Some(previous) if positive => Term::Op(OpKind::Add, vec![previous, piece]),
                Some(previous) => Term::Op(OpKind::Sub, vec![previous, piece]),
            });
        }
        out.unwrap_or(Term::Num(Value::from_int(0)))
    }

    /// Reduces every coefficient modulo the integer `modulus` ≥ 2, or `None`
    /// when a denominator vanishes mod `modulus` or an adjunct cannot live in
    /// GF(modulus).
    pub fn reduce_mod(&self, modulus: i128) -> Option<Self> {
        if modulus < 2 {
            return None;
        }
        let mut out = Self::zero();
        for (monomial, coefficient) in &self.terms {
            let reduced = coefficient.reduce_mod(modulus)?;
            if !reduced.is_zero() {
                out.terms.insert(monomial.clone(), reduced);
            }
        }
        Some(out)
    }

    /// Inverts a constant polynomial in the field modulo `modulus`.
    ///
    /// The constant may be a rational or an algebraic element presented by a
    /// `RootOf`, which is what `Normal(1/alpha) mod p` needs.
    pub fn inverse_mod(&self, modulus: i128) -> Option<Self> {
        let reduced = self.reduce_mod(modulus)?;
        if !reduced.is_constant() {
            return None;
        }
        let coefficient = match reduced.terms.values().next()? {
            Coeff::Rational(value) => {
                Coeff::Rational(Rat::from_int(inverse_mod(value.num, modulus)?))
            }
            coefficient => coefficient.inverse()?,
        };
        Some(Self {
            terms: BTreeMap::from([(Monomial::new(), coefficient)]),
        })
    }

    /// Rewrites residues in Maple's symmetric range `-m/2 < a <= m/2`.
    pub fn symmetric_mod(&self, modulus: i128) -> Option<Self> {
        if modulus < 2 {
            return None;
        }
        let mut out = Self::zero();
        for (monomial, coefficient) in &self.terms {
            let reduced = coefficient.symmetric_mod(modulus)?;
            if !reduced.is_zero() {
                out.terms.insert(monomial.clone(), reduced);
            }
        }
        Some(out)
    }

    /// Ordering key for the factors printed by ``Factor(a) mod p``: degree
    /// first, then rational factors before algebraic ones, then a positive
    /// `RootOf` coefficient before a negative one.
    pub fn modular_factor_key(&self) -> (u32, u8, u8) {
        let degree = self
            .terms
            .keys()
            .map(|monomial| monomial.values().sum::<u32>())
            .max()
            .unwrap_or(0);
        let algebraic = u8::from(
            self.terms
                .values()
                .any(|coefficient| matches!(coefficient, Coeff::Adjunct { .. })),
        );
        let alpha_sign = self
            .terms
            .iter()
            .find(|(monomial, _)| monomial.values().sum::<u32>() == 1)
            .and_then(|(_, coefficient)| match coefficient {
                Coeff::Adjunct { poly, .. } => poly.last().map(|leading| {
                    if leading.num > 0 {
                        0
                    } else if leading.num < 0 {
                        1
                    } else {
                        2
                    }
                }),
                _ => None,
            })
            .unwrap_or(2);
        (degree, algebraic, alpha_sign)
    }

    /// Applies the integer Chinese remainder theorem to each coefficient of a
    /// family of polynomials. Every modulus reduces its own polynomial first,
    /// so `chrem([3*x+1, x+2*y+2], [5, 7])` can span two variables.
    pub fn crt(polynomials: &[Self], moduli: &[i128], symmetric: bool) -> Option<Self> {
        if polynomials.is_empty() || polynomials.len() != moduli.len() {
            return None;
        }
        let reduced: Vec<Self> = polynomials
            .iter()
            .zip(moduli)
            .map(|(poly, modulus)| poly.reduce_mod(*modulus))
            .collect::<Option<Vec<_>>>()?;
        let mut monomials = BTreeSet::new();
        for poly in &reduced {
            monomials.extend(poly.terms.keys().cloned());
        }
        let mut out = Self::zero();
        for monomial in monomials {
            let residues: Option<Vec<i128>> = reduced
                .iter()
                .map(|poly| match poly.terms.get(&monomial) {
                    None => Some(0),
                    Some(Coeff::Rational(value)) => Some(value.num),
                    Some(Coeff::Adjunct { .. }) => None,
                })
                .collect();
            let value = crate::symbolic::chrem::crt_ints(&residues?, moduli, symmetric)?;
            if value != 0 {
                out.terms
                    .insert(monomial, Coeff::Rational(Rat::from_int(value)));
            }
        }
        Some(out)
    }

    /// `base^exponent mod modulus`, computed with repeated squaring and
    /// coefficient reduction after every multiplication.
    pub fn pow_mod(base: &Self, exponent: u32, modulus: i128) -> Option<Self> {
        let mut accumulator = Self {
            terms: BTreeMap::from([(Monomial::new(), Coeff::one())]),
        };
        let mut remaining = exponent;
        let mut square = base.reduce_mod(modulus)?;
        while remaining > 0 {
            if remaining & 1 == 1 {
                accumulator = accumulator.mul(&square)?.reduce_mod(modulus)?;
            }
            remaining >>= 1;
            if remaining > 0 {
                square = square.mul(&square)?.reduce_mod(modulus)?;
            }
        }
        Some(accumulator)
    }
}

/// Graded lexicographic comparison: total degree first, then the exponent of
/// each variable in ascending name order. A positive result means `left` is the
/// larger term.
fn compare_monomials(left: &Monomial, right: &Monomial) -> Ordering {
    let degree =
        |monomial: &Monomial| -> u64 { monomial.values().map(|value| u64::from(*value)).sum() };
    degree(left).cmp(&degree(right)).then_with(|| {
        let names: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
        for name in names {
            let left_exponent = left.get(name).copied().unwrap_or(0);
            let right_exponent = right.get(name).copied().unwrap_or(0);
            match left_exponent.cmp(&right_exponent) {
                Ordering::Equal => {}
                other => return other,
            }
        }
        Ordering::Equal
    })
}

/// `numerator / divisor` as monomials, or `None` when the divisor monomial has
/// a variable with a larger exponent.
fn monomial_quotient(numerator: &Monomial, divisor: &Monomial) -> Option<Monomial> {
    let mut quotient = Monomial::new();
    for (name, exponent) in numerator {
        let divisor_exponent = divisor.get(name).copied().unwrap_or(0);
        let difference = exponent.checked_sub(divisor_exponent)?;
        if difference != 0 {
            quotient.insert(name.clone(), difference);
        }
    }
    for (name, exponent) in divisor {
        if *exponent > 0 && !numerator.contains_key(name) {
            return None;
        }
    }
    Some(quotient)
}

/// `t` raised to `exponent`, or `None` for exponent 0.
fn pow_term(base: Term, exponent: u32) -> Option<Term> {
    if exponent == 0 {
        return None;
    }
    if exponent == 1 {
        return Some(base);
    }
    Some(Term::Op(
        OpKind::Pow,
        vec![base, Term::Num(Value::from_int(i128::from(exponent)))],
    ))
}

/// The `var1^e1 * var2^e2 * …` part of a monomial, or `None` for the constant.
fn monomial_term(monomial: &Monomial) -> Option<Term> {
    let mut out: Option<Term> = None;
    for (variable, exponent) in monomial {
        let factor = match pow_term(Term::Var(variable.clone()), *exponent) {
            Some(factor) => factor,
            None => return None,
        };
        out = Some(match out {
            None => factor,
            Some(previous) => Term::Op(OpKind::Mul, vec![previous, factor]),
        });
    }
    out
}

/// The polynomial `c0 + c1*α + c2*α² + …` as a term, descending coefficients.
/// `base` is either the variable `t` or `RootOf(f, t)`.
fn alpha_polynomial(coeffs: &[Rat], base: &Term) -> Term {
    let mut out: Option<Term> = None;
    for index in (0..coeffs.len()).rev() {
        let coefficient = coeffs[index];
        if coefficient.num == 0 {
            continue;
        }
        let exponent = u32::try_from(index).unwrap_or(u32::MAX);
        let body = pow_term(base.clone(), exponent);
        let positive = coefficient.num >= 0;
        let magnitude = if positive {
            coefficient
        } else {
            match coefficient.neg() {
                Some(negated) => negated,
                None => coefficient,
            }
        };
        let piece = match body {
            None => Term::Num(Value::Exact(magnitude)),
            Some(body) => {
                if magnitude == Rat::from_int(1) {
                    body
                } else {
                    Term::Op(OpKind::Mul, vec![Term::Num(Value::Exact(magnitude)), body])
                }
            }
        };
        out = Some(match out {
            None => piece,
            Some(previous) if positive => Term::Op(OpKind::Add, vec![previous, piece]),
            Some(previous) => Term::Op(OpKind::Sub, vec![previous, piece]),
        });
    }
    out.unwrap_or(Term::Num(Value::from_int(0)))
}

/// The term for an adjunct coefficient, expanding as a polynomial in
/// `RootOf(modulus, variable)`.
fn adjunct_to_term(coefficient: &Coeff) -> Term {
    match coefficient {
        Coeff::Rational(value) => Term::Num(Value::Exact(*value)),
        Coeff::Adjunct {
            modulus,
            variable,
            poly,
        } => {
            let field_variable = Term::Var(variable.clone());
            let modulus_term = alpha_polynomial(modulus, &field_variable);
            // Maple prints the conventional root variable `_Z` implicitly.
            let alpha = if variable == "_Z" {
                Term::Call("RootOf".to_owned(), vec![modulus_term])
            } else {
                Term::Call("RootOf".to_owned(), vec![modulus_term, field_variable])
            };
            alpha_polynomial(poly, &alpha)
        }
    }
}

/// The sign convention used when assembling the display term.
fn coefficient_is_positive(coefficient: &Coeff) -> bool {
    match coefficient {
        Coeff::Rational(value) => value.num >= 0,
        Coeff::Adjunct { poly, .. } => poly
            .iter()
            .rev()
            .find(|coefficient| coefficient.num != 0)
            .map(|coefficient| coefficient.num >= 0)
            .unwrap_or(true),
    }
}

fn is_one_term(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if *value == Rat::from_int(1))
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

fn lcm_u128(a: u128, b: u128) -> Option<u128> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    a.checked_div(gcd_u128(a, b))?.checked_mul(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_of_z_squared_plus_one() -> Term {
        Term::Call(
            "RootOf".to_owned(),
            vec![
                Term::Op(
                    OpKind::Add,
                    vec![
                        Term::Op(
                            OpKind::Pow,
                            vec![Term::Var("z".to_owned()), Term::Num(Value::from_int(2))],
                        ),
                        Term::Num(Value::from_int(1)),
                    ],
                ),
                Term::Var("z".to_owned()),
            ],
        )
    }

    #[test]
    fn rational_arithmetic_and_reduction_hold() {
        let cubed = SparsePoly::variable("x")
            .add(&SparsePoly::constant(Rat::from_int(1)))
            .expect("combine")
            .pow(3)
            .expect("power");
        // (x+1)^3 = x^3 + 3x^2 + 3x + 1
        for (monomial, coefficient) in &cubed.terms {
            let exponent = monomial.get("x").copied().unwrap_or(0);
            let Coeff::Rational(value) = coefficient else {
                panic!("coefficient must be rational");
            };
            let expected = match exponent {
                3 | 0 => 1,
                2 | 1 => 3,
                _ => 0,
            };
            assert_eq!(value.num, expected);
        }
        let reduced = cubed.reduce_mod(2).expect("2 is fine");
        // (x+1)^3 ≡ x^3 + x^2 + x + 1 mod 2
        assert_eq!(reduced.terms.len(), 4);
    }

    #[test]
    fn denominator_must_be_invertible_mod_modulus() {
        let half = SparsePoly::constant(Rat::new(1, 2).expect("ok"));
        assert!(half.reduce_mod(2).is_none());
        assert!(half.reduce_mod(3).is_some());
    }

    #[test]
    fn pow_mod_matches_textbook() {
        let x = SparsePoly::variable("x");
        let base = x
            .add(&SparsePoly::constant(Rat::from_int(1)))
            .expect("combine");
        let power = SparsePoly::pow_mod(&base, 3, 2).expect("mod 2");
        assert_eq!(power.terms.len(), 4);
        let fourth = SparsePoly::pow_mod(&base, 4, 2).expect("mod 2");
        assert_eq!(fourth.terms.len(), 2);
    }

    #[test]
    fn adjunct_alpha_squared_is_minus_one() {
        let alpha =
            SparsePoly::from_term(&root_of_z_squared_plus_one()).expect("z^2+1 is a polynomial");
        let squared = alpha
            .pow(2)
            .expect("power")
            .reduce_mod(3)
            .expect("GF(9) exists");
        // α² = -1 ≡ 2 mod 3
        assert_eq!(squared.as_constant(), Some(Rat::from_int(2)));
    }

    #[test]
    fn inert_power_is_exact_in_gf9() {
        let root = SparsePoly::from_term(&root_of_z_squared_plus_one()).expect("root");
        let base = SparsePoly::variable("x").add(&root).expect("combine");
        let squared = base
            .pow(2)
            .expect("power")
            .reduce_mod(3)
            .expect("GF(9) exists");
        let printed = crate::symbolic::render::render(&squared.to_term(), 10);
        assert_eq!(printed, "x^2+2*x*RootOf(z^2+1, z)+2");
    }

    #[test]
    fn reducible_modulus_is_rejected() {
        let root = SparsePoly::from_term(&root_of_z_squared_plus_one()).expect("root");
        let base = SparsePoly::variable("x").add(&root).expect("combine");
        assert!(base.pow(2).expect("power").reduce_mod(5).is_none());
    }

    #[test]
    fn different_root_of_moduli_cannot_be_combined() {
        // RootOf(z^2+1, z) + RootOf(z^2+2, z) lives in no single field; the
        // polynomial refuses it rather than dropping one term.
        let first = SparsePoly::from_term(&root_of_z_squared_plus_one()).expect("root 1");
        let second = SparsePoly::from_term(&Term::Call(
            "RootOf".to_owned(),
            vec![
                Term::Op(
                    OpKind::Add,
                    vec![
                        Term::Op(
                            OpKind::Pow,
                            vec![Term::Var("z".to_owned()), Term::Num(Value::from_int(2))],
                        ),
                        Term::Num(Value::from_int(2)),
                    ],
                ),
                Term::Var("z".to_owned()),
            ],
        ))
        .expect("root 2");
        assert!(first.add(&second).is_none());
        assert!(first.mul(&second).is_none());
    }

    #[test]
    fn linear_root_of_is_the_rational_root() {
        // RootOf(z - 2, z) is the rational 2.
        let linear = Term::Call(
            "RootOf".to_owned(),
            vec![
                Term::Op(
                    OpKind::Sub,
                    vec![Term::Var("z".to_owned()), Term::Num(Value::from_int(2))],
                ),
                Term::Var("z".to_owned()),
            ],
        );
        let poly = SparsePoly::from_term(&linear).expect("linear modulus");
        assert_eq!(poly.as_constant(), Some(Rat::from_int(2)));
    }
}
