//! Multivariate sparse polynomials with exact rational coefficients.
//!
//! Maple's inert `Power(a, n)` place holder `a^n` becomes a plain polynomial
//! once it meets `mod m` / `modp1`: `Power(x+1, 3) mod 2` answers
//! `x^3 + x^2 + x + 1`. Computing that needs a polynomial representation that
//! keeps adding, subtracting and multiplying exact rational coefficients, then
//! reducing them modulo `m`.
//!
//! This module is deliberately standalone: `factor` speaks univariate `&[Rat]`,
//! `packages::Polynomial` speaks `f64`; neither can carry two or three
//! variables, so the inert `Power` path uses its own.

use std::collections::BTreeMap;

use crate::dag::symbol::OpKind;
use crate::symbolic::factor::free_variables;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// A monomial: variable name → exponent. An empty monomial is the constant.
type Monomial = BTreeMap<String, u32>;

/// The degree cap kept when lifting an integer exponent into a polynomial
/// product. Maple computes `a^10^100` lazily through `mod`, but a term built
/// by repeated multiplication must not exhaust memory on a typo.
const MAX_POW: u32 = 1024;

/// An exact rational multivariate polynomial, stored as `monomial → coefficient`.
#[derive(Clone, Debug, PartialEq)]
pub struct SparsePoly {
    terms: BTreeMap<Monomial, Rat>,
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
            terms.insert(Monomial::new(), value);
        }
        Self { terms }
    }

    /// One variable raised to the first power.
    pub fn variable(name: &str) -> Self {
        let mut terms = BTreeMap::new();
        terms.insert(Monomial::from([(name.to_owned(), 1)]), Rat::from_int(1));
        Self { terms }
    }

    /// Whether this is the zero polynomial.
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Whether this is a constant with no free variables.
    pub fn is_constant(&self) -> bool {
        self.terms.len() <= 1 && self.terms.keys().all(|monomial| monomial.is_empty())
    }

    /// The constant value, if any.
    pub fn as_constant(&self) -> Option<Rat> {
        if self.is_constant() {
            Some(
                self.terms
                    .values()
                    .next()
                    .copied()
                    .unwrap_or(Rat::from_int(0)),
            )
        } else {
            None
        }
    }

    fn insert(&mut self, monomial: Monomial, coefficient: Rat) {
        use std::collections::btree_map::Entry;
        if coefficient.num == 0 {
            return;
        }
        match self.terms.entry(monomial) {
            Entry::Occupied(mut slot) => {
                let sum = match slot.get().add(coefficient) {
                    Some(sum) => sum,
                    None => return, // coefficient must stay small; drop on overflow
                };
                if sum.num == 0 {
                    slot.remove();
                } else {
                    slot.insert(sum);
                }
            }
            Entry::Vacant(slot) => {
                slot.insert(coefficient);
            }
        }
    }

    /// Adds two polynomials.
    pub fn add(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for (monomial, coefficient) in &other.terms {
            out.insert(monomial.clone(), *coefficient);
        }
        out
    }

    /// Negates a polynomial.
    pub fn neg(&self) -> Self {
        Self {
            terms: self
                .terms
                .iter()
                .filter_map(|(monomial, coefficient)| {
                    coefficient.neg().map(|value| (monomial.clone(), value))
                })
                .collect(),
        }
    }

    /// Subtracts `other`.
    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }

    /// Multiplies two polynomials.
    pub fn mul(&self, other: &Self) -> Self {
        let mut out = Self::zero();
        for (left_monomial, left_coefficient) in &self.terms {
            for (right_monomial, right_coefficient) in &other.terms {
                let coefficient = match left_coefficient.mul(*right_coefficient) {
                    Some(value) => value,
                    None => continue, // drop on overflow rather than panic
                };
                let mut monomial = left_monomial.clone();
                for (variable, exponent) in right_monomial {
                    *monomial.entry(variable.clone()).or_insert(0) += exponent;
                }
                out.insert(monomial, coefficient);
            }
        }
        out
    }

    /// Raises a polynomial to an exact nonnegative integer power.
    pub fn pow(&self, exponent: u32) -> Self {
        if exponent > MAX_POW {
            return Self::zero(); // refused: the result would not be useful anyway
        }
        let mut accumulator = Self {
            terms: BTreeMap::from([(Monomial::new(), Rat::from_int(1))]),
        };
        let mut remaining = exponent;
        let mut base = self.clone();
        while remaining > 0 {
            if remaining & 1 == 1 {
                accumulator = accumulator.mul(&base);
            }
            remaining >>= 1;
            if remaining > 0 {
                base = base.mul(&base);
            }
        }
        accumulator
    }

    /// Lifts a term into a polynomial, or `None` when it is not one (a
    /// transcendental function, a non-polynomial denominator, an inert form
    /// this engine cannot expand, …).
    #[must_use]
    pub fn from_term(term: &Term) -> Option<Self> {
        match term {
            Term::Num(Value::Exact(value)) => Some(Self::constant(*value)),
            Term::Num(_) => None,
            Term::Var(name) => Some(Self::variable(name)),
            Term::Op(OpKind::Add | OpKind::Sub, args) => {
                let mut accumulator = Self::zero();
                for (index, arg) in args.iter().enumerate() {
                    let poly = Self::from_term(arg)?;
                    if matches!(term, Term::Op(OpKind::Sub, _)) && index > 0 {
                        accumulator = accumulator.sub(&poly);
                    } else {
                        accumulator = accumulator.add(&poly);
                    }
                }
                Some(accumulator)
            }
            Term::Op(OpKind::Neg, args) => Self::from_term(args.first()?).map(|poly| poly.neg()),
            Term::Op(OpKind::Mul, args) => {
                let mut accumulator = Self {
                    terms: BTreeMap::from([(Monomial::new(), Rat::from_int(1))]),
                };
                for arg in args {
                    accumulator = accumulator.mul(&Self::from_term(arg)?);
                }
                Some(accumulator)
            }
            Term::Op(OpKind::Div, args) if args.len() == 2 => {
                let poly = Self::from_term(&args[0])?;
                let denominator = &args[1];
                if !free_variables(denominator).is_empty() {
                    return None;
                }
                // A constant denominator becomes its reciprocal.
                let value = collapse(denominator).ok().flatten();
                let Some(Value::Exact(constant)) = value else {
                    return None;
                };
                let reciprocal = Rat::new(constant.den, constant.num)?;
                Some(poly.mul(&Self::constant(reciprocal)))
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
                Some(base.pow(exponent))
            }
            // `Power(a, n)` is the inert form of `a^n`; consume it the same way.
            Term::Call(name, args) if (name == "Power" || name == "&^") && args.len() == 2 => {
                let base = Self::from_term(&args[0])?;
                let Term::Num(Value::Exact(exponent)) = &args[1] else {
                    return None;
                };
                if exponent.den != 1 || exponent.num < 0 {
                    return None;
                }
                let exponent = u32::try_from(exponent.num).ok()?;
                Some(base.pow(exponent))
            }
            _ => None,
        }
    }

    /// The term (with positive and negative parts folded into `Sub`) this
    /// polynomial stands for. Used as the answer of `Power(a, n) mod m`.
    pub fn to_term(&self) -> Term {
        if self.is_zero() {
            return Term::Num(Value::from_int(0));
        }
        // Descending monomial order matches how Maple prints
        // `x^3+x^2+x+1`: the highest-degree parts come first.
        let mut entries: Vec<(&Monomial, &Rat)> = self.terms.iter().collect();
        entries.sort_by(|left, right| {
            let degree = |entry: &(&Monomial, &Rat)| -> u32 { entry.0.values().sum() };
            degree(right)
                .cmp(&degree(left))
                .then_with(|| right.0.cmp(left.0))
        });

        let mut out: Option<Term> = None;
        for (monomial, coefficient) in entries {
            let positive = coefficient.num >= 0;
            let magnitude = if positive {
                *coefficient
            } else {
                coefficient.neg().unwrap_or(*coefficient)
            };
            let body = monomial_term(monomial);
            let piece = match body {
                // Pure constant term.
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

    /// Reduces every coefficient modulo the integer `modulus` ≥ 2. Denominators
    /// must be invertible mod `modulus`; the inert path reports `None` when
    /// they are not, matching Maple's domain error.
    pub fn reduce_mod(&self, modulus: i128) -> Option<Self> {
        if modulus < 2 {
            return None;
        }
        let mut out = Self::zero();
        for (monomial, coefficient) in &self.terms {
            let reduced = reduce_rat_mod(*coefficient, modulus)?;
            if reduced.num != 0 {
                out.terms.insert(monomial.clone(), reduced);
            }
        }
        Some(out)
    }

    /// `base^exponent mod modulus`, computed with repeated squaring and
    /// coefficient reduction after every multiplication.
    pub fn pow_mod(base: &Self, exponent: u32, modulus: i128) -> Option<Self> {
        let mut accumulator = Self {
            terms: BTreeMap::from([(Monomial::new(), Rat::from_int(1))]),
        };
        let mut remaining = exponent;
        let mut square = base.reduce_mod(modulus)?;
        while remaining > 0 {
            if remaining & 1 == 1 {
                accumulator = accumulator.mul(&square).reduce_mod(modulus)?;
            }
            remaining >>= 1;
            if remaining > 0 {
                square = square.mul(&square).reduce_mod(modulus)?;
            }
        }
        Some(accumulator)
    }
}

/// The `var1^e1 * var2^e2 * …` part of a monomial, or `None` for the constant.
fn monomial_term(monomial: &Monomial) -> Option<Term> {
    let mut out: Option<Term> = None;
    for (variable, exponent) in monomial {
        let factor = if *exponent == 1 {
            Term::Var(variable.clone())
        } else {
            Term::Op(
                OpKind::Pow,
                vec![
                    Term::Var(variable.clone()),
                    Term::Num(Value::from_int(i128::from(*exponent))),
                ],
            )
        };
        out = Some(match out {
            None => factor,
            Some(previous) => Term::Op(OpKind::Mul, vec![previous, factor]),
        });
    }
    out
}

/// `r mod m` as a reduced rational with denominator 1. The denominator of `r`
/// must be invertible mod `m`.
fn reduce_rat_mod(r: Rat, m: i128) -> Option<Rat> {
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
fn inverse_mod(a: i128, m: i128) -> Option<i128> {
    let (mut old_r, mut r) = (a, m);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_holds_for_lone_variable() {
        let x = SparsePoly::variable("x");
        let sum = x.add(&SparsePoly::constant(Rat::from_int(1)));
        let cubed = sum.pow(3);
        // (x+1)^3 = x^3 + 3x^2 + 3x + 1
        for (monomial, coefficient) in &cubed.terms {
            let exponent = monomial.get("x").copied().unwrap_or(0);
            let expected = match exponent {
                3 => 1,
                2 => 3,
                1 => 3,
                0 => 1,
                _ => 0,
            };
            assert_eq!(coefficient.num, expected);
        }
    }

    #[test]
    fn reduce_mod_folds_coefficients() {
        let x = SparsePoly::variable("x");
        let p = x.add(&SparsePoly::constant(Rat::from_int(2))).pow(3);
        let reduced = p.reduce_mod(2).expect("denominator is 1");
        // (x+2)^3 = x^3 + 6x^2 + 12x + 8 ≡ x^3 mod 2
        assert_eq!(reduced.terms.len(), 1);
        assert_eq!(
            reduced.terms.get(&Monomial::from([("x".to_owned(), 3)])),
            Some(&Rat::from_int(1))
        );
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
        let base = x.add(&SparsePoly::constant(Rat::from_int(1)));
        let power = SparsePoly::pow_mod(&base, 3, 2).expect("mod 2");
        // x^3 + x^2 + x + 1 mod 2
        assert_eq!(power.terms.len(), 4);
        for monomial in [
            Monomial::from([("x".to_owned(), 3)]),
            Monomial::from([("x".to_owned(), 2)]),
            Monomial::from([("x".to_owned(), 1)]),
            Monomial::new(),
        ] {
            assert_eq!(power.terms.get(&monomial), Some(&Rat::from_int(1)));
        }
        let fourth = SparsePoly::pow_mod(&base, 4, 2).expect("mod 2");
        // (x+1)^4 ≡ x^4 + 1 mod 2
        assert_eq!(fourth.terms.len(), 2);
    }
}
