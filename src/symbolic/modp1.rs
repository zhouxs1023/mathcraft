//! Maple's `modp1` data structure: dense univariate polynomials over `Z_n`.
//!
//! Maple keeps `modp1` objects in a compact internal representation. This
//! module stores the same mathematical object—an indeterminate, an integer
//! modulus, and coefficients reduced into `0..n`—in a small [`ModPoly`]. The
//! object travels through the expression tree as a `__modp1` marker so that it
//! can be assigned to a name and handed to later `modp1` calls.
//!
//! The full command list from Maple's `modp1` help page is routed through
//! [`command`]. Operations that need an actual field (division, gcd, roots,
//! factorization) refuse a composite modulus rather than inventing an answer;
//! the expression is then left unevaluated.

use std::collections::BTreeMap;

use crate::dag::symbol::OpKind;
use crate::symbolic::builtins::is_prime;
use crate::symbolic::factor::free_variables;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::poly::{self, SparsePoly};
use crate::symbolic::value::Value;

/// The expression-tree tag carrying a [`ModPoly`].
const MARKER: &str = "__modp1";
/// The expression-tree tag carrying Maple's expression sequence.
const SEQUENCE: &str = "exprseq";
/// The largest prime for which Maple keeps coefficients in machine words on a
/// 64-bit build; `modp1(Prime(1))` answers this.
const HARDWARE_PRIME: i128 = 3_037_000_453;
/// Refuse to enumerate more than this many candidates when looking for roots
/// or factors. The operation is then left unevaluated instead of running for
/// an unbounded time.
const ENUMERATION_LIMIT: i128 = 1_000_000;

/// A dense univariate polynomial over `Z_n`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModPoly {
    /// The modulus `n ≥ 2`.
    pub modulus: i128,
    /// The indeterminate.
    pub variable: String,
    /// Coefficients from the constant term upwards, each in `0..n`.
    pub coeffs: Vec<i128>,
}

impl ModPoly {
    /// Builds a polynomial, reducing every coefficient modulo `modulus`.
    pub fn new(modulus: i128, variable: &str, coeffs: Vec<i128>) -> Option<Self> {
        if modulus < 2 {
            return None;
        }
        let mut coeffs: Vec<i128> = coeffs
            .into_iter()
            .map(|coefficient| coefficient.rem_euclid(modulus))
            .collect();
        while coeffs.last() == Some(&0) {
            coeffs.pop();
        }
        Some(Self {
            modulus,
            variable: variable.to_owned(),
            coeffs,
        })
    }

    /// The zero polynomial.
    pub fn zero(modulus: i128, variable: &str) -> Option<Self> {
        Self::new(modulus, variable, Vec::new())
    }

    /// The constant polynomial `1`.
    pub fn one(modulus: i128, variable: &str) -> Option<Self> {
        Self::new(modulus, variable, vec![1])
    }

    /// The constant polynomial `value`.
    pub fn constant(modulus: i128, variable: &str, value: i128) -> Option<Self> {
        Self::new(modulus, variable, vec![value])
    }

    /// The monomial `coefficient * x^degree`.
    pub fn monomial(
        modulus: i128,
        variable: &str,
        coefficient: i128,
        degree: usize,
    ) -> Option<Self> {
        let mut coeffs = vec![0; degree + 1];
        coeffs[degree] = coefficient;
        Self::new(modulus, variable, coeffs)
    }

    /// Whether this is the zero polynomial.
    pub fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    /// Whether this is the constant `1`.
    pub fn is_one(&self) -> bool {
        self.coeffs == [1]
    }

    /// Whether this is a constant polynomial (the zero polynomial included).
    pub fn is_constant(&self) -> bool {
        self.coeffs.len() <= 1
    }

    /// The constant value, if this is a constant polynomial.
    pub fn constant_value(&self) -> Option<i128> {
        match self.coeffs.as_slice() {
            [] => Some(0),
            [value] => Some(*value),
            _ => None,
        }
    }

    /// Maple's `Degree`: the zero polynomial has degree `0`.
    pub fn degree(&self) -> usize {
        self.coeffs.len().saturating_sub(1)
    }

    /// Maple's `Ldegree`: the zero polynomial has low degree `1`.
    pub fn ldegree(&self) -> usize {
        if self.is_zero() {
            return 1;
        }
        self.coeffs
            .iter()
            .position(|coefficient| *coefficient != 0)
            .unwrap_or(0)
    }

    /// The coefficient of `x^index` (in `0..n`).
    pub fn coeff(&self, index: usize) -> i128 {
        self.coeffs.get(index).copied().unwrap_or(0)
    }

    /// The leading coefficient.
    pub fn lcoeff(&self) -> i128 {
        self.coeffs.last().copied().unwrap_or(0)
    }

    /// The trailing (lowest-degree) coefficient.
    pub fn tcoeff(&self) -> i128 {
        self.coeffs
            .iter()
            .find(|coefficient| **coefficient != 0)
            .copied()
            .unwrap_or(0)
    }

    /// Multiplies every coefficient by `scalar`.
    pub fn scale(&self, scalar: i128) -> Option<Self> {
        let modulus = self.modulus;
        let coeffs = self
            .coeffs
            .iter()
            .map(|coefficient| mul_mod(*coefficient, scalar, modulus))
            .collect::<Option<Vec<_>>>()?;
        Self::new(modulus, &self.variable, coeffs)
    }

    /// Multiplies by `x^shift`.
    pub fn shift(&self, shift: usize) -> Option<Self> {
        let mut coeffs = vec![0; shift];
        coeffs.extend_from_slice(&self.coeffs);
        Self::new(self.modulus, &self.variable, coeffs)
    }

    /// The sum of two polynomials.
    pub fn add(&self, other: &Self) -> Option<Self> {
        if !self.matches(other) {
            return None;
        }
        let length = self.coeffs.len().max(other.coeffs.len());
        let mut coeffs = Vec::with_capacity(length);
        for index in 0..length {
            coeffs.push(add_mod(
                self.coeff(index),
                other.coeff(index),
                self.modulus,
            )?);
        }
        Self::new(self.modulus, &self.variable, coeffs)
    }

    /// The difference `self - other`.
    pub fn sub(&self, other: &Self) -> Option<Self> {
        if !self.matches(other) {
            return None;
        }
        let length = self.coeffs.len().max(other.coeffs.len());
        let mut coeffs = Vec::with_capacity(length);
        for index in 0..length {
            coeffs.push(sub_mod(
                self.coeff(index),
                other.coeff(index),
                self.modulus,
            )?);
        }
        Self::new(self.modulus, &self.variable, coeffs)
    }

    /// The negation of a polynomial.
    pub fn neg(&self) -> Option<Self> {
        let modulus = self.modulus;
        let coeffs = self
            .coeffs
            .iter()
            .map(|coefficient| neg_mod(*coefficient, modulus))
            .collect::<Option<Vec<_>>>()?;
        Self::new(modulus, &self.variable, coeffs)
    }

    /// The product of two polynomials.
    pub fn mul(&self, other: &Self) -> Option<Self> {
        if !self.matches(other) {
            return None;
        }
        let length = self.coeffs.len() + other.coeffs.len();
        let mut coeffs = vec![0i128; length.saturating_sub(1)];
        for (left_index, left) in self.coeffs.iter().enumerate() {
            for (right_index, right) in other.coeffs.iter().enumerate() {
                let product = mul_mod(*left, *right, self.modulus)?;
                let slot = &mut coeffs[left_index + right_index];
                *slot = add_mod(*slot, product, self.modulus)?;
            }
        }
        Self::new(self.modulus, &self.variable, coeffs)
    }

    /// `self^exponent` by repeated squaring.
    pub fn pow(&self, exponent: u32) -> Option<Self> {
        let mut accumulator = Self::one(self.modulus, &self.variable)?;
        let mut remaining = exponent;
        let mut square = self.clone();
        while remaining > 0 {
            if remaining & 1 == 1 {
                accumulator = accumulator.mul(&square)?;
            }
            remaining >>= 1;
            if remaining > 0 {
                square = square.mul(&square)?;
            }
        }
        Some(accumulator)
    }

    /// Polynomial division `(quotient, remainder)`. Both coefficients must be
    /// invertible modulo `modulus`; that holds automatically for a prime field.
    pub fn divrem(&self, divisor: &Self) -> Option<(Self, Self)> {
        if !self.matches(divisor) || divisor.is_zero() {
            return None;
        }
        let divisor_degree = divisor.degree();
        if self.degree() < divisor_degree {
            return Some((Self::zero(self.modulus, &self.variable)?, self.clone()));
        }
        let leading_inverse = poly::inverse_mod(divisor.lcoeff(), self.modulus)?;
        let mut quotient = Self::zero(self.modulus, &self.variable)?;
        let mut remainder = self.clone();
        while !remainder.is_zero() && remainder.degree() >= divisor_degree {
            let previous_degree = remainder.degree();
            let shift = previous_degree - divisor_degree;
            let coefficient = mul_mod(remainder.lcoeff(), leading_inverse, self.modulus)?;
            let term = Self::monomial(self.modulus, &self.variable, coefficient, shift)?;
            quotient = quotient.add(&term)?;
            let product = term.mul(divisor)?;
            remainder = remainder.sub(&product)?;
            if !remainder.is_zero() && remainder.degree() >= previous_degree {
                return None; // coefficient arithmetic failed to cancel: refuse
            }
        }
        Some((quotient, remainder))
    }

    /// The remainder of `self` divided by `divisor`.
    pub fn rem(&self, divisor: &Self) -> Option<Self> {
        self.divrem(divisor).map(|(_, remainder)| remainder)
    }

    /// The pseudo-remainder, together with the multiplier and pseudo-quotient:
    /// `multiplier * self = divisor * quotient + remainder`.
    pub fn prem(&self, divisor: &Self) -> Option<(Self, Self, Self)> {
        if !self.matches(divisor) || divisor.is_zero() {
            return None;
        }
        let divisor_degree = divisor.degree();
        let leading = divisor.lcoeff();
        let mut remainder = self.clone();
        let mut quotient = Self::zero(self.modulus, &self.variable)?;
        let mut multiplier = Self::one(self.modulus, &self.variable)?;
        while !remainder.is_zero() && remainder.degree() >= divisor_degree {
            let previous_degree = remainder.degree();
            let shift = previous_degree - divisor_degree;
            let leading_remainder = remainder.lcoeff();
            let next = remainder
                .scale(leading)?
                .sub(&divisor.scale(leading_remainder)?.shift(shift)?)?;
            quotient = quotient.scale(leading)?.add(&Self::monomial(
                self.modulus,
                &self.variable,
                leading_remainder,
                shift,
            )?)?;
            multiplier = multiplier.scale(leading)?;
            remainder = next;
            if !remainder.is_zero() && remainder.degree() >= previous_degree {
                return None;
            }
        }
        Some((remainder, multiplier, quotient))
    }

    /// The monic version of a polynomial.
    pub fn monic(&self) -> Option<Self> {
        if self.is_zero() {
            return Some(self.clone());
        }
        let inverse = poly::inverse_mod(self.lcoeff(), self.modulus)?;
        self.scale(inverse)
    }

    /// The derivative `d/dx`.
    pub fn derivative(&self) -> Option<Self> {
        let mut coeffs = Vec::with_capacity(self.coeffs.len().saturating_sub(1));
        for (index, coefficient) in self.coeffs.iter().enumerate().skip(1) {
            let factor = i128::try_from(index).ok()?;
            coeffs.push(mul_mod(*coefficient, factor, self.modulus)?);
        }
        Self::new(self.modulus, &self.variable, coeffs)
    }

    /// Evaluates at the integer `point` modulo the modulus.
    pub fn evaluate(&self, point: i128) -> Option<i128> {
        let point = point.rem_euclid(self.modulus);
        let mut accumulator = 0i128;
        for coefficient in self.coeffs.iter().rev() {
            accumulator = add_mod(
                mul_mod(accumulator, point, self.modulus)?,
                *coefficient,
                self.modulus,
            )?;
        }
        Some(accumulator)
    }

    /// Substitutes `x -> x + amount`.
    pub fn translate(&self, amount: i128) -> Option<Self> {
        let linear = Self::new(self.modulus, &self.variable, vec![amount, 1])?;
        let mut result = Self::zero(self.modulus, &self.variable)?;
        for coefficient in self.coeffs.iter().rev() {
            result = result.mul(&linear)?.add(&Self::constant(
                self.modulus,
                &self.variable,
                *coefficient,
            )?)?;
        }
        Some(result)
    }

    /// The gcd of two polynomials, normalised to be monic. Requires the
    /// coefficient ring to be a field (a prime modulus).
    pub fn gcd(&self, other: &Self) -> Option<Self> {
        if !self.matches(other) {
            return None;
        }
        let mut left = self.clone();
        let mut right = other.clone();
        while !right.is_zero() {
            let remainder = left.rem(&right)?;
            left = right;
            right = remainder;
        }
        left.monic()
    }

    /// The extended Euclidean algorithm: `(g, s, t)` with
    /// `self * s + other * t = g`.
    pub fn gcdex(&self, other: &Self) -> Option<(Self, Self, Self)> {
        if !self.matches(other) {
            return None;
        }
        let mut r0 = self.clone();
        let mut r1 = other.clone();
        let mut s0 = Self::one(self.modulus, &self.variable)?;
        let mut s1 = Self::zero(self.modulus, &self.variable)?;
        let mut t0 = Self::zero(self.modulus, &self.variable)?;
        let mut t1 = Self::one(self.modulus, &self.variable)?;
        while !r1.is_zero() {
            let (quotient, remainder) = r0.divrem(&r1)?;
            r0 = r1;
            r1 = remainder;
            let next_s = s0.sub(&quotient.mul(&s1)?)?;
            s0 = s1;
            s1 = next_s;
            let next_t = t0.sub(&quotient.mul(&t1)?)?;
            t0 = t1;
            t1 = next_t;
        }
        if r0.is_zero() {
            return Some((
                r0,
                Self::zero(self.modulus, &self.variable)?,
                Self::zero(self.modulus, &self.variable)?,
            ));
        }
        let inverse = poly::inverse_mod(r0.lcoeff(), self.modulus)?;
        Some((r0.scale(inverse)?, s0.scale(inverse)?, t0.scale(inverse)?))
    }

    /// The least common multiple, normalised to be monic.
    pub fn lcm(&self, other: &Self) -> Option<Self> {
        let gcd = self.gcd(other)?;
        if gcd.is_zero() {
            return Some(gcd);
        }
        self.mul(other)?.divrem(&gcd).map(|(quotient, _)| quotient)
    }

    /// The resultant with respect to the indeterminate, over a prime field.
    pub fn resultant(&self, other: &Self) -> Option<i128> {
        if !self.matches(other) || !is_prime(self.modulus) {
            return None;
        }
        resultant(self, other)
    }

    /// All roots with multiplicities, by enumeration. Returns `None` when the
    /// modulus is too large to enumerate.
    pub fn roots(&self) -> Option<Vec<(i128, u32)>> {
        if self.is_zero() || self.modulus > ENUMERATION_LIMIT {
            return None;
        }
        let mut out = Vec::new();
        for candidate in 0..self.modulus {
            if self.evaluate(candidate)? != 0 {
                continue;
            }
            let linear = Self::new(self.modulus, &self.variable, vec![-candidate, 1])?;
            let mut multiplicity = 0u32;
            let mut remaining = self.clone();
            loop {
                if remaining.is_zero() {
                    break;
                }
                match remaining.rem(&linear) {
                    Some(remainder) if remainder.is_zero() => {
                        let (quotient, _) = remaining.divrem(&linear)?;
                        remaining = quotient;
                        multiplicity += 1;
                    }
                    _ => break,
                }
            }
            out.push((candidate, multiplicity));
        }
        Some(out)
    }

    /// The irreducible factorization `(unit, [(factor, multiplicity)])`, by
    /// trial division. Requires a prime modulus and a small enough search
    /// space; `None` means "leave the expression unevaluated".
    pub fn factor(&self) -> Option<(i128, Vec<(Self, u32)>)> {
        if !is_prime(self.modulus) {
            return None;
        }
        if self.is_zero() {
            return Some((0, Vec::new()));
        }
        let unit = self.lcoeff();
        let inverse = poly::inverse_mod(unit, self.modulus)?;
        let mut remaining = self.scale(inverse)?;
        let mut factors: Vec<(Self, u32)> = Vec::new();
        let mut degree = 1usize;
        while !remaining.is_one() {
            if degree > remaining.degree() / 2 {
                factors.push((remaining, 1));
                break;
            }
            let candidates = poly::monic_polys_of_degree(degree, self.modulus)?;
            for candidate in candidates {
                let candidate = Self::new(self.modulus, &self.variable, candidate)?;
                loop {
                    let (quotient, remainder) = remaining.divrem(&candidate)?;
                    if !remainder.is_zero() {
                        break;
                    }
                    remaining = quotient;
                    if let Some(entry) = factors.iter_mut().find(|(factor, _)| *factor == candidate)
                    {
                        entry.1 += 1;
                    } else {
                        factors.push((candidate.clone(), 1));
                    }
                    if remaining.is_one() {
                        break;
                    }
                }
            }
            degree += 1;
        }
        factors.sort_by(|left, right| {
            left.0
                .degree()
                .cmp(&right.0.degree())
                .then_with(|| left.0.coeffs.cmp(&right.0.coeffs))
        });
        Some((unit, factors))
    }

    /// Square-free factorization `(unit, [(square-free part, exponent)])`.
    pub fn squarefree(&self) -> Option<(i128, Vec<(Self, u32)>)> {
        if self.is_zero() {
            return Some((0, Vec::new()));
        }
        let (unit, factors) = self.factor()?;
        let mut groups: BTreeMap<u32, Self> = BTreeMap::new();
        for (factor, exponent) in factors {
            let entry = match groups.remove(&exponent) {
                Some(product) => product.mul(&factor)?,
                None => factor,
            };
            groups.insert(exponent, entry);
        }
        let mut out: Vec<(Self, u32)> = groups.into_iter().map(|(e, f)| (f, e)).collect();
        out.sort_by_key(|(_, exponent)| *exponent);
        Some((unit, out))
    }

    /// Whether the polynomial is irreducible over a prime field. A composite
    /// modulus has no field of coefficients, so the answer is left unknown.
    pub fn is_irreducible(&self) -> Option<bool> {
        if !is_prime(self.modulus) {
            return None;
        }
        if self.is_constant() {
            return Some(false);
        }
        let monic = self.monic()?;
        Some(poly::is_irreducible_mod_p(&monic.coeffs, self.modulus))
    }

    /// The expression-tree form of the polynomial.
    pub fn to_term(&self) -> Term {
        let mut out: Option<Term> = None;
        for (index, coefficient) in self.coeffs.iter().enumerate().rev() {
            if *coefficient == 0 {
                continue;
            }
            let body = match index {
                0 => None,
                1 => Some(Term::Var(self.variable.clone())),
                _ => Some(Term::Op(
                    OpKind::Pow,
                    vec![
                        Term::Var(self.variable.clone()),
                        Term::Num(Value::from_int(index as i128)),
                    ],
                )),
            };
            let coefficient_term = Term::Num(Value::from_int(*coefficient));
            let piece = match body {
                None => coefficient_term,
                Some(body) if *coefficient == 1 => body,
                Some(body) => Term::Op(OpKind::Mul, vec![coefficient_term, body]),
            };
            out = Some(match out {
                None => piece,
                Some(previous) => Term::Op(OpKind::Add, vec![previous, piece]),
            });
        }
        out.unwrap_or_else(|| Term::Num(Value::from_int(0)))
    }

    fn matches(&self, other: &Self) -> bool {
        self.modulus == other.modulus && self.variable == other.variable
    }
}

/// The marker that carries a `modp1` polynomial through the expression tree.
pub fn marker(polynomial: &ModPoly) -> Term {
    Term::Call(
        MARKER.to_owned(),
        vec![
            polynomial.to_term(),
            Term::Num(Value::from_int(polynomial.modulus)),
            Term::Var(polynomial.variable.clone()),
        ],
    )
}

/// Reads a `modp1` marker back into its polynomial.
pub fn decode(term: &Term) -> Option<ModPoly> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != MARKER || args.len() != 3 {
        return None;
    }
    let modulus = integer(&args[1])?;
    let Term::Var(variable) = &args[2] else {
        return None;
    };
    let sparse = SparsePoly::from_term(&args[0])?;
    let coefficients = sparse.univariate_coefficients(variable)?;
    let coefficients = coefficients
        .iter()
        .map(|coefficient| poly::reduce_rat_mod(*coefficient, modulus).map(|r| r.num))
        .collect::<Option<Vec<_>>>()?;
    ModPoly::new(modulus, variable, coefficients)
}

/// The `modp1` command entry point. `children` are the two arguments of
/// `modp1(e, n)`, or the single argument of `modp1(Prime(1))`.
pub fn command(children: &[Term]) -> Option<Term> {
    if children.len() == 1 {
        let Term::Call(name, args) = &children[0] else {
            return None;
        };
        if name == "Prime" {
            return prime_command(args);
        }
        return None;
    }
    let [expression, modulus] = children else {
        return None;
    };
    let modulus = integer(modulus)?;
    if modulus < 2 {
        return None;
    }
    evaluate(expression, modulus)
}

/// Evaluates one `modp1` command (or an implicit `ConvertIn`) modulo `modulus`.
fn evaluate(term: &Term, modulus: i128) -> Option<Term> {
    if let Some(polynomial) = decode(term) {
        return (polynomial.modulus == modulus).then(|| marker(&polynomial));
    }
    let Term::Call(name, args) = term else {
        return implicit(term, modulus);
    };
    let result = match name.as_str() {
        "ConvertIn" => convert_in_command(args, modulus),
        "ConvertOut" => convert_out_command(args, modulus),
        "Add" => add_command(args, modulus),
        "Subtract" => subtract_command(args, modulus),
        "Multiply" => multiply_command(args, modulus),
        "Power" | "&^" => power_command(args, modulus),
        "Zero" => nullary_command(args, modulus, true),
        "One" => nullary_command(args, modulus, false),
        "Constant" => constant_command(args, modulus),
        "Monomial" => monomial_command(args, modulus),
        "Degree" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(integer_term(polynomial.degree() as i128))
        }
        "Ldegree" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(integer_term(polynomial.ldegree() as i128))
        }
        "Coeff" => coefficient_command(args, modulus),
        "Lcoeff" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(integer_term(polynomial.lcoeff()))
        }
        "Tcoeff" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(integer_term(polynomial.tcoeff()))
        }
        "Indeterminate" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(Term::Var(polynomial.variable))
        }
        "Modulus" => modulus_command(args, modulus),
        "IsZero" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(boolean_term(polynomial.is_zero()))
        }
        "IsOne" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(boolean_term(polynomial.is_one()))
        }
        "IsConstant" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(boolean_term(polynomial.is_constant()))
        }
        "Diff" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(marker(&polynomial.derivative()?))
        }
        "Eval" => eval_command(args, modulus),
        "Shift" => shift_command(args, modulus),
        "Translate" => translate_command(args, modulus),
        "UNormal" => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(marker(&polynomial.monic()?))
        }
        "Quo" if is_prime(modulus) => {
            let [left, right, ..] = args.as_slice() else {
                return None;
            };
            let left = argument_polynomial(left, args, modulus)?;
            let right = argument_polynomial(right, args, modulus)?;
            let (quotient, _) = left.divrem(&right)?;
            Some(marker(&quotient))
        }
        "Rem" if is_prime(modulus) => {
            let [left, right, ..] = args.as_slice() else {
                return None;
            };
            let left = argument_polynomial(left, args, modulus)?;
            let right = argument_polynomial(right, args, modulus)?;
            let remainder = left.rem(&right)?;
            Some(marker(&remainder))
        }
        "Divide" if is_prime(modulus) => divide_command(args, modulus),
        "Prem" if is_prime(modulus) => {
            let [left, right, ..] = args.as_slice() else {
                return None;
            };
            let left = argument_polynomial(left, args, modulus)?;
            let right = argument_polynomial(right, args, modulus)?;
            Some(marker(&left.prem(&right)?.0))
        }
        "Gcd" if is_prime(modulus) => gcd_command(args, modulus, false),
        "Gcdex" if is_prime(modulus) => gcd_command(args, modulus, true),
        "Lcm" if is_prime(modulus) => lcm_command(args, modulus),
        "Powmod" if is_prime(modulus) => powmod_command(args, modulus),
        "Resultant" if is_prime(modulus) => {
            let [left, right, ..] = args.as_slice() else {
                return None;
            };
            let left = argument_polynomial(left, args, modulus)?;
            let right = argument_polynomial(right, args, modulus)?;
            Some(integer_term(left.resultant(&right)?))
        }
        "Roots" if is_prime(modulus) => roots_command(args, modulus),
        "Factors" => factors_command(args, modulus, false),
        "Sqrfree" => factors_command(args, modulus, true),
        "Irreduc" if is_prime(modulus) => {
            let polynomial = argument_polynomial(args.first()?, args, modulus)?;
            Some(boolean_term(polynomial.is_irreducible()?))
        }
        "Randpoly" => randpoly_command(args, modulus),
        "Interp" => interpolation_command(args, modulus),
        "Det" if is_prime(modulus) => determinant_command(args, modulus),
        "Smith" if is_prime(modulus) => smith_command(args, modulus),
        "Chrem" if is_prime(modulus) => chrem_command(args, modulus),
        // `Embed` encodes a modulus into a polynomial; its calling convention
        // is not documented clearly enough to reproduce here, so it stays
        // unevaluated rather than guessing at an interpretation.
        "Embed" => None,
        _ => implicit(term, modulus),
    };
    // A sparse polynomial with `RootOf` coefficients cannot live in a
    // `ModPoly`, so the command layer above declines it. The inert `Power`
    // path can still reduce it coefficient-wise: Maple answers
    // `x^2+2*x*RootOf(z^2+1, z)+2` for
    // `modp1(Power(x+RootOf(z^2+1, z), 2), 3)`.
    result.or_else(|| {
        let sparse = SparsePoly::from_term(term)?;
        Some(sparse.reduce_mod(modulus)?.to_term())
    })
}

/// The old behaviour: a plain polynomial (or an inert `Power`) is converted
/// in. A `RootOf` coefficient cannot live in a `ModPoly`, so that case keeps
/// the sparse-polynomial path and returns a plain reduced expression.
fn implicit(term: &Term, modulus: i128) -> Option<Term> {
    let variable = infer_variable(term).unwrap_or_else(|| "x".to_owned());
    if let Some(polynomial) = convert_in(term, &variable, modulus) {
        return Some(marker(&polynomial));
    }
    let sparse = SparsePoly::from_term(term)?;
    Some(sparse.reduce_mod(modulus)?.to_term())
}

fn convert_in(term: &Term, variable: &str, modulus: i128) -> Option<ModPoly> {
    let sparse = SparsePoly::from_term(term)?;
    let coefficients = sparse.univariate_coefficients(variable)?;
    let coefficients = coefficients
        .iter()
        .map(|coefficient| poly::reduce_rat_mod(*coefficient, modulus).map(|r| r.num))
        .collect::<Option<Vec<_>>>()?;
    ModPoly::new(modulus, variable, coefficients)
}

fn convert_in_command(args: &[Term], modulus: i128) -> Option<Term> {
    // Maple also accepts a redundant trailing modulus inside `ConvertIn`, as
    // in `modp1(ConvertIn(1,-2,3,4,x,p), p)`. Drop it before parsing the
    // coefficient sequence or the indeterminate.
    let args = if args.last().and_then(integer) == Some(modulus) {
        &args[..args.len() - 1]
    } else {
        args
    };
    // `ConvertIn([a0, a1, ...], x)` or `ConvertIn(a0, a1, ..., x)`.
    if let Some(variable) = args.last().and_then(as_variable) {
        let coefficients = if args.len() == 2 {
            match as_list(&args[0]) {
                Some(items) => items.iter().map(integer).collect::<Option<Vec<_>>>()?,
                None => Vec::new(),
            }
        } else {
            args[..args.len() - 1]
                .iter()
                .map(integer)
                .collect::<Option<Vec<_>>>()?
        };
        if !coefficients.is_empty() || (args.len() == 2 && as_list(&args[0]).is_some()) {
            return Some(marker(&ModPoly::new(modulus, variable, coefficients)?));
        }
        if args.len() == 2 {
            return Some(marker(&convert_in(&args[0], variable, modulus)?));
        }
    }
    None
}

fn convert_out_command(args: &[Term], modulus: i128) -> Option<Term> {
    let polynomial = decode(args.first()?).filter(|p| p.modulus == modulus)?;
    if let Some(variable) = args.get(1).and_then(as_variable) {
        if variable != polynomial.variable {
            return None;
        }
        return Some(polynomial.to_term());
    }
    Some(sequence(
        polynomial
            .coeffs
            .iter()
            .map(|coefficient| integer_term(*coefficient))
            .collect(),
    ))
}

fn add_command(args: &[Term], modulus: i128) -> Option<Term> {
    let variable = common_variable(args);
    let mut sum = ModPoly::zero(modulus, &variable)?;
    for argument in args {
        let polynomial = argument_polynomial(argument, args, modulus)?;
        sum = sum.add(&polynomial)?;
    }
    Some(marker(&sum))
}

fn subtract_command(args: &[Term], modulus: i128) -> Option<Term> {
    let mut iterator = args.iter();
    let first = iterator.next()?;
    let mut result = argument_polynomial(first, args, modulus)?;
    if args.len() == 1 {
        return Some(marker(&result.neg()?));
    }
    for argument in iterator {
        let polynomial = argument_polynomial(argument, args, modulus)?;
        result = result.sub(&polynomial)?;
    }
    Some(marker(&result))
}

fn multiply_command(args: &[Term], modulus: i128) -> Option<Term> {
    let variable = common_variable(args);
    let mut product = ModPoly::one(modulus, &variable)?;
    for argument in args {
        let polynomial = argument_polynomial(argument, args, modulus)?;
        product = product.mul(&polynomial)?;
    }
    Some(marker(&product))
}

fn power_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [base, exponent] = args else {
        return None;
    };
    let base = argument_polynomial(base, args, modulus)?;
    let exponent = integer(exponent)?;
    if exponent < 0 {
        return None;
    }
    let exponent = u32::try_from(exponent).ok()?;
    Some(marker(&base.pow(exponent)?))
}

fn nullary_command(args: &[Term], modulus: i128, zero: bool) -> Option<Term> {
    let variable = args.first().and_then(as_variable)?;
    let polynomial = if zero {
        ModPoly::zero(modulus, variable)?
    } else {
        ModPoly::one(modulus, variable)?
    };
    Some(marker(&polynomial))
}

fn constant_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [value, variable] = args else {
        return None;
    };
    let value = integer(value)?;
    let variable = as_variable(variable)?;
    Some(marker(&ModPoly::constant(modulus, variable, value)?))
}

fn monomial_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [coefficient, degree, variable] = args else {
        return None;
    };
    let coefficient = integer(coefficient)?;
    let degree = usize::try_from(integer(degree)?).ok()?;
    let variable = as_variable(variable)?;
    Some(marker(&ModPoly::monomial(
        modulus,
        variable,
        coefficient,
        degree,
    )?))
}

fn coefficient_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [polynomial, index, ..] = args else {
        return None;
    };
    let polynomial = argument_polynomial(polynomial, args, modulus)?;
    let index = usize::try_from(integer(index)?).unwrap_or(usize::MAX);
    Some(integer_term(polynomial.coeff(index)))
}

fn modulus_command(args: &[Term], modulus: i128) -> Option<Term> {
    match args.first() {
        Some(term) => {
            let polynomial = decode(term)?;
            Some(integer_term(polynomial.modulus))
        }
        None => Some(integer_term(modulus)),
    }
}

fn eval_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [polynomial, point, ..] = args else {
        return None;
    };
    let polynomial = argument_polynomial(polynomial, args, modulus)?;
    Some(integer_term(polynomial.evaluate(integer(point)?)?))
}

fn shift_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [polynomial, amount, ..] = args else {
        return None;
    };
    let polynomial = argument_polynomial(polynomial, args, modulus)?;
    let amount = usize::try_from(integer(amount)?).ok()?;
    Some(marker(&polynomial.shift(amount)?))
}

fn translate_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [polynomial, amount, ..] = args else {
        return None;
    };
    let polynomial = argument_polynomial(polynomial, args, modulus)?;
    Some(marker(&polynomial.translate(integer(amount)?)?))
}

fn divide_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [left, right, rest @ ..] = args else {
        return None;
    };
    let target = match rest {
        [] => None,
        [target] => Some(crate::symbolic::calculus::assignment_name(target)?),
        _ => return None,
    };
    let operands = &args[..2];
    let left = argument_polynomial(left, operands, modulus)?;
    let right = argument_polynomial(right, operands, modulus)?;
    if right.is_zero() {
        return Some(boolean_term(false));
    }
    let (quotient, remainder) = left.divrem(&right)?;
    if remainder.is_zero()
        && let Some(name) = target
    {
        crate::symbolic::calculus::queue_assignment(name, marker(&quotient));
    }
    Some(boolean_term(remainder.is_zero()))
}

fn gcd_command(args: &[Term], modulus: i128, extended: bool) -> Option<Term> {
    let [left, right, rest @ ..] = args else {
        return None;
    };
    // Only the first two arguments are operands; any further arguments name
    // the cofactors and must not influence the variable inference.
    let operands = &args[..2];
    let left = argument_polynomial(left, operands, modulus)?;
    let right = argument_polynomial(right, operands, modulus)?;
    if extended {
        let (gcd, s, t) = left.gcdex(&right)?;
        if args.len() >= 4 {
            return Some(sequence(vec![marker(&gcd), marker(&s), marker(&t)]));
        }
        return Some(marker(&gcd));
    }
    let gcd = left.gcd(&right)?;
    let names = match rest {
        [] => None,
        [s, t] => Some((
            crate::symbolic::calculus::assignment_name(s)?,
            crate::symbolic::calculus::assignment_name(t)?,
        )),
        _ => return None,
    };
    if let Some((s_name, t_name)) = names {
        // `s` and `t` are the quotients `a/gcd` and `b/gcd`, matching Maple.
        let (s, s_remainder) = left.divrem(&gcd)?;
        let (t, t_remainder) = right.divrem(&gcd)?;
        if !s_remainder.is_zero() || !t_remainder.is_zero() {
            return None;
        }
        crate::symbolic::calculus::queue_assignment(s_name, marker(&s));
        crate::symbolic::calculus::queue_assignment(t_name, marker(&t));
    }
    Some(marker(&gcd))
}

fn lcm_command(args: &[Term], modulus: i128) -> Option<Term> {
    let variable = common_variable(args);
    let mut result = ModPoly::one(modulus, &variable)?;
    for argument in args {
        let polynomial = argument_polynomial(argument, args, modulus)?;
        result = result.lcm(&polynomial)?;
    }
    Some(marker(&result))
}

fn powmod_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [base, exponent, divisor, ..] = args else {
        return None;
    };
    let base = argument_polynomial(base, args, modulus)?;
    let divisor = argument_polynomial(divisor, args, modulus)?;
    let exponent = integer(exponent)?;
    let power = if exponent >= 0 {
        let exponent = u32::try_from(exponent).ok()?;
        base.pow(exponent)?
    } else {
        // Negative exponent: invert the base modulo the divisor, then power.
        let (gcd, inverse, _) = base.gcdex(&divisor)?;
        if !gcd.is_one() {
            return None;
        }
        let exponent = u32::try_from(exponent.checked_neg()?).ok()?;
        inverse.pow(exponent)?
    };
    Some(marker(&power.rem(&divisor)?))
}

fn roots_command(args: &[Term], modulus: i128) -> Option<Term> {
    let polynomial = argument_polynomial(args.first()?, args, modulus)?;
    let roots = polynomial.roots()?;
    let mut terms = Vec::with_capacity(roots.len() * 2);
    for (root, multiplicity) in roots {
        terms.push(integer_term(root));
        terms.push(integer_term(i128::from(multiplicity)));
    }
    Some(sequence(terms))
}

fn factors_command(args: &[Term], modulus: i128, squarefree: bool) -> Option<Term> {
    let polynomial = argument_polynomial(args.first()?, args, modulus)?;
    let (unit, factors) = if squarefree {
        polynomial.squarefree()?
    } else {
        polynomial.factor()?
    };
    let mut terms = vec![integer_term(unit)];
    for (factor, exponent) in factors {
        terms.push(marker(&factor));
        terms.push(integer_term(i128::from(exponent)));
    }
    Some(sequence(terms))
}

fn randpoly_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [degree, variable] = args else {
        return None;
    };
    let degree = usize::try_from(integer(degree)?).ok()?;
    if degree > 10_000 {
        return None;
    }
    let variable = as_variable(variable)?;
    // A deterministic little generator keeps command output reproducible.
    let mut state = (degree as u64)
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(modulus as u64)
        | 1;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as i128).rem_euclid(modulus)
    };
    let mut coefficients: Vec<i128> = (0..=degree).map(|_| next()).collect();
    if let Some(leading) = coefficients.last_mut() {
        *leading = 1 + next().rem_euclid(modulus - 1);
    }
    Some(marker(&ModPoly::new(modulus, variable, coefficients)?))
}

fn prime_command(args: &[Term]) -> Option<Term> {
    let [index, ..] = args else {
        return None;
    };
    if integer(index)? == 1 {
        Some(integer_term(HARDWARE_PRIME))
    } else {
        None
    }
}

/// Reads a polynomial argument. A marker carries its own variable; a bare
/// polynomial is converted in using the surrounding command's variable.
fn argument_polynomial(term: &Term, siblings: &[Term], modulus: i128) -> Option<ModPoly> {
    if let Some(polynomial) = decode(term) {
        return (polynomial.modulus == modulus).then_some(polynomial);
    }
    if let Term::Call(name, _) = term
        && is_command_name(name)
    {
        let result = evaluate(term, modulus)?;
        let polynomial = decode(&result)?;
        return (polynomial.modulus == modulus).then_some(polynomial);
    }
    let variable = common_variable(siblings);
    convert_in(term, &variable, modulus)
}

fn common_variable(terms: &[Term]) -> String {
    terms
        .iter()
        .find_map(|term| decode(term).map(|polynomial| polynomial.variable))
        .or_else(|| {
            terms.iter().find_map(|term| {
                let variables = free_variables(term);
                (variables.len() == 1).then(|| variables[0].clone())
            })
        })
        .unwrap_or_else(|| "x".to_owned())
}

fn infer_variable(term: &Term) -> Option<String> {
    let variables = free_variables(term);
    (variables.len() == 1).then(|| variables[0].clone())
}

fn is_command_name(name: &str) -> bool {
    matches!(
        name,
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
            | "Monomial"
            | "Degree"
            | "Ldegree"
            | "Coeff"
            | "Lcoeff"
            | "Tcoeff"
            | "Indeterminate"
            | "Modulus"
            | "IsZero"
            | "IsOne"
            | "IsConstant"
            | "Diff"
            | "Eval"
            | "Shift"
            | "Translate"
            | "UNormal"
            | "Quo"
            | "Rem"
            | "Divide"
            | "Prem"
            | "Gcd"
            | "Gcdex"
            | "Lcm"
            | "Powmod"
            | "Resultant"
            | "Roots"
            | "Factors"
            | "Sqrfree"
            | "Irreduc"
            | "Randpoly"
            | "Prime"
            | "Chrem"
            | "Det"
            | "Embed"
            | "Smith"
    )
}

fn as_variable(term: &Term) -> Option<&str> {
    match term {
        Term::Var(name) => Some(name),
        _ => None,
    }
}

fn as_list(term: &Term) -> Option<&[Term]> {
    matches!(
        term,
        Term::Call(name, _) if name == "list" || name == SEQUENCE || name == "set"
    )
    .then(|| match term {
        Term::Call(_, args) => args.as_slice(),
        _ => &[],
    })
}

fn integer(term: &Term) -> Option<i128> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => Some(value.num),
        _ => None,
    }
}

fn integer_term(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

fn boolean_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

fn sequence(terms: Vec<Term>) -> Term {
    Term::Call(SEQUENCE.to_owned(), terms)
}

fn add_mod(left: i128, right: i128, modulus: i128) -> Option<i128> {
    if left >= modulus - right {
        Some(left - (modulus - right))
    } else {
        Some(left + right)
    }
}

fn sub_mod(left: i128, right: i128, modulus: i128) -> Option<i128> {
    if left >= right {
        Some(left - right)
    } else {
        Some(modulus - (right - left))
    }
}

fn neg_mod(value: i128, modulus: i128) -> Option<i128> {
    if value == 0 {
        Some(0)
    } else {
        Some(modulus - value)
    }
}

fn mul_mod(left: i128, right: i128, modulus: i128) -> Option<i128> {
    Some(left.checked_mul(right)?.rem_euclid(modulus))
}

fn pow_mod(base: i128, exponent: u32, modulus: i128) -> Option<i128> {
    let mut accumulator = 1i128.rem_euclid(modulus);
    let mut remaining = exponent;
    let mut square = base.rem_euclid(modulus);
    while remaining > 0 {
        if remaining & 1 == 1 {
            accumulator = mul_mod(accumulator, square, modulus)?;
        }
        remaining >>= 1;
        if remaining > 0 {
            square = mul_mod(square, square, modulus)?;
        }
    }
    Some(accumulator)
}

fn resultant(left: &ModPoly, right: &ModPoly) -> Option<i128> {
    if left.is_zero() || right.is_zero() {
        return Some(0);
    }
    if left.is_constant() {
        return pow_mod(left.coeff(0), right.degree() as u32, left.modulus);
    }
    if right.is_constant() {
        return pow_mod(right.coeff(0), left.degree() as u32, left.modulus);
    }
    let (_, remainder) = left.divrem(right)?;
    if remainder.is_zero() {
        return Some(0);
    }
    let sign = if (left.degree() * right.degree()) % 2 == 1 {
        left.modulus - 1
    } else {
        1
    };
    let exponent = left.degree() - remainder.degree();
    let factor = pow_mod(right.lcoeff(), exponent as u32, left.modulus)?;
    let tail = resultant(right, &remainder)?;
    mul_mod(mul_mod(sign, factor, left.modulus)?, tail, left.modulus)
}

/// Polynomial interpolation over `Z_n`, used by `Interp`.
fn interpolate(xs: &[i128], ys: &[i128], variable: &str, modulus: i128) -> Option<ModPoly> {
    if xs.len() != ys.len() || xs.is_empty() {
        return None;
    }
    let one = ModPoly::one(modulus, variable)?;
    let mut result = ModPoly::zero(modulus, variable)?;
    for (index, point) in xs.iter().enumerate() {
        let mut basis = one.clone();
        let mut denominator = 1i128;
        for (other_index, other) in xs.iter().enumerate() {
            if index == other_index {
                continue;
            }
            let linear = ModPoly::new(modulus, variable, vec![-*other, 1])?;
            basis = basis.mul(&linear)?;
            denominator = mul_mod(denominator, sub_mod(*point, *other, modulus)?, modulus)?;
        }
        let inverse = poly::inverse_mod(denominator, modulus)?;
        let scale = mul_mod(ys[index], inverse, modulus)?;
        result = result.add(&basis.scale(scale)?)?;
    }
    Some(result)
}

/// The interpolation command. `x` and `y` are lists of integers; the last
/// argument names the indeterminate (default `x`).
fn interpolation_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [xs, ys, rest @ ..] = args else {
        return None;
    };
    let xs = as_list(xs)?
        .iter()
        .map(integer)
        .collect::<Option<Vec<_>>>()?;
    let ys = as_list(ys)?
        .iter()
        .map(integer)
        .collect::<Option<Vec<_>>>()?;
    let variable = rest.last().and_then(as_variable).unwrap_or("x");
    Some(marker(&interpolate(&xs, &ys, variable, modulus)?))
}

// ============================================================================
// Matrix commands: Det, Smith, Chrem
// ============================================================================

/// Reads a `Matrix(Vector(...), ...)` literal whose entries are polynomials in
/// one common indeterminate. Returns the matrix together with that variable.
fn argument_matrix(term: &Term, modulus: i128) -> Option<(Vec<Vec<ModPoly>>, String)> {
    let Term::Call(name, rows) = term else {
        return None;
    };
    if name != "Matrix" || rows.is_empty() {
        return None;
    }
    let mut entries: Vec<Vec<&Term>> = Vec::with_capacity(rows.len());
    for row in rows {
        let Term::Call(row_name, elems) = row else {
            return None;
        };
        if row_name != "Vector" {
            return None;
        }
        entries.push(elems.iter().collect());
    }
    let width = entries[0].len();
    if entries.iter().any(|row| row.len() != width) {
        return None;
    }
    let flattened: Vec<Term> = entries
        .iter()
        .flat_map(|row| row.iter().map(|entry| (*entry).clone()))
        .collect();
    let variable = uniform_variable(&flattened)?;
    let mut matrix = Vec::with_capacity(entries.len());
    for row in entries {
        let mut parsed = Vec::with_capacity(row.len());
        for entry in row {
            parsed.push(matrix_entry(entry, &variable, modulus)?);
        }
        matrix.push(parsed);
    }
    Some((matrix, variable))
}

/// Reads one matrix entry, which may be a `modp1` marker or a bare polynomial.
fn matrix_entry(term: &Term, variable: &str, modulus: i128) -> Option<ModPoly> {
    if let Some(polynomial) = decode(term) {
        return (polynomial.modulus == modulus && polynomial.variable == variable)
            .then_some(polynomial);
    }
    if let Term::Call(name, _) = term
        && is_command_name(name)
    {
        let result = evaluate(term, modulus)?;
        let polynomial = decode(&result)?;
        return (polynomial.modulus == modulus && polynomial.variable == variable)
            .then_some(polynomial);
    }
    convert_in(term, variable, modulus)
}

/// The single indeterminate shared by every polynomial in `terms`, or `None`
/// when the expressions mention more than one variable.
fn uniform_variable(terms: &[Term]) -> Option<String> {
    let mut variable: Option<String> = None;
    for term in terms {
        if let Some(polynomial) = decode(term) {
            match &variable {
                Some(existing) if existing != &polynomial.variable => return None,
                None => variable = Some(polynomial.variable),
                _ => {}
            }
            continue;
        }
        let variables = free_variables(term);
        if variables.len() > 1 {
            return None;
        }
        if let Some(name) = variables.first() {
            match &variable {
                Some(existing) if existing != name => return None,
                None => variable = Some(name.clone()),
                _ => {}
            }
        }
    }
    Some(variable.unwrap_or_else(|| "x".to_owned()))
}

/// Builds the expression-tree form of a matrix of polynomials.
fn matrix_term(matrix: &[Vec<ModPoly>]) -> Term {
    let rows = matrix
        .iter()
        .map(|row| {
            Term::Call(
                "Vector".to_owned(),
                row.iter().map(marker).collect::<Vec<_>>(),
            )
        })
        .collect();
    Term::Call("Matrix".to_owned(), rows)
}

/// `Det(A)`: the determinant over `F_p[x]`, by fraction-free elimination.
fn determinant_command(args: &[Term], modulus: i128) -> Option<Term> {
    let (matrix, variable) = argument_matrix(args.first()?, modulus)?;
    if matrix.is_empty() || matrix.iter().any(|row| row.len() != matrix.len()) {
        return None;
    }
    Some(marker(&determinant(&matrix, &variable, modulus)?))
}

/// Bareiss elimination: every intermediate division is exact in `F_p[x]`.
fn determinant(matrix: &[Vec<ModPoly>], variable: &str, modulus: i128) -> Option<ModPoly> {
    let size = matrix.len();
    if size == 0 {
        return ModPoly::one(modulus, variable);
    }
    let mut work = matrix.to_vec();
    let mut negative = false;
    let mut divisor: Option<ModPoly> = None;
    for index in 0..size.saturating_sub(1) {
        if work[index][index].is_zero() {
            match (index + 1..size).find(|row| !work[*row][index].is_zero()) {
                Some(swap) => {
                    work.swap(index, swap);
                    negative = !negative;
                }
                None => return ModPoly::zero(modulus, variable),
            }
        }
        let pivot = work[index][index].clone();
        let divide_by = match &divisor {
            Some(previous) => previous.clone(),
            None => ModPoly::one(modulus, variable)?,
        };
        for row in index + 1..size {
            for column in index + 1..size {
                let first = work[row][column].mul(&pivot)?;
                let second = work[row][index].mul(&work[index][column])?;
                let numerator = first.sub(&second)?;
                let (quotient, remainder) = numerator.divrem(&divide_by)?;
                if !remainder.is_zero() {
                    return None;
                }
                work[row][column] = quotient;
            }
        }
        divisor = Some(pivot);
    }
    let mut determinant = work[size - 1][size - 1].clone();
    if negative {
        determinant = determinant.neg()?;
    }
    Some(determinant)
}

/// `Smith(A)`: the Smith normal form of a matrix over `F_p[x]`.
fn smith_command(args: &[Term], modulus: i128) -> Option<Term> {
    let (matrix, _) = argument_matrix(args.first()?, modulus)?;
    let normal = smith_normal_form(matrix)?;
    Some(matrix_term(&normal))
}

/// Row and column operations reduce `matrix` to a diagonal with each entry
/// dividing the next. The modulus must be prime so quotient/remainder works.
fn smith_normal_form(mut matrix: Vec<Vec<ModPoly>>) -> Option<Vec<Vec<ModPoly>>> {
    let rows = matrix.len();
    if rows == 0 || matrix[0].is_empty() {
        return Some(matrix);
    }
    let columns = matrix[0].len();
    let mut pivot_index = 0;
    while pivot_index < rows.min(columns) {
        let mut found: Option<(usize, usize)> = None;
        'search: for row in pivot_index..rows {
            for column in pivot_index..columns {
                if !matrix[row][column].is_zero() {
                    found = Some((row, column));
                    break 'search;
                }
            }
        }
        let Some((pivot_row, pivot_column)) = found else {
            break;
        };
        matrix.swap(pivot_index, pivot_row);
        for row in matrix.iter_mut() {
            row.swap(pivot_index, pivot_column);
        }
        loop {
            let mut retry = false;
            for row in pivot_index + 1..rows {
                if matrix[row][pivot_index].is_zero() {
                    continue;
                }
                let (quotient, remainder) =
                    matrix[row][pivot_index].divrem(&matrix[pivot_index][pivot_index])?;
                row_subtract(&mut matrix, row, pivot_index, &quotient)?;
                if !remainder.is_zero() {
                    matrix.swap(row, pivot_index);
                    retry = true;
                    break;
                }
            }
            if retry {
                continue;
            }
            for column in pivot_index + 1..columns {
                if matrix[pivot_index][column].is_zero() {
                    continue;
                }
                let (quotient, remainder) =
                    matrix[pivot_index][column].divrem(&matrix[pivot_index][pivot_index])?;
                column_subtract(&mut matrix, column, pivot_index, &quotient)?;
                if !remainder.is_zero() {
                    for row in matrix.iter_mut() {
                        row.swap(column, pivot_index);
                    }
                    retry = true;
                    break;
                }
            }
            if retry {
                continue;
            }
            let pivot = matrix[pivot_index][pivot_index].clone();
            let mut offender: Option<usize> = None;
            'scan: for row in pivot_index..rows {
                for column in pivot_index..columns {
                    if row == pivot_index && column == pivot_index {
                        continue;
                    }
                    let (_, remainder) = matrix[row][column].divrem(&pivot)?;
                    if !remainder.is_zero() {
                        offender = Some(row);
                        break 'scan;
                    }
                }
            }
            match offender {
                Some(row) if row != pivot_index => {
                    for column in 0..columns {
                        let sum = matrix[pivot_index][column].add(&matrix[row][column])?;
                        matrix[pivot_index][column] = sum;
                    }
                }
                Some(_) => return None,
                None => break,
            }
        }
        matrix[pivot_index][pivot_index] = matrix[pivot_index][pivot_index].monic()?;
        pivot_index += 1;
    }
    Some(matrix)
}

fn row_subtract(
    matrix: &mut [Vec<ModPoly>],
    target: usize,
    source: usize,
    factor: &ModPoly,
) -> Option<()> {
    let columns = matrix[target].len();
    let source_row = matrix[source].clone();
    for column in 0..columns {
        let product = factor.mul(&source_row[column])?;
        matrix[target][column] = matrix[target][column].sub(&product)?;
    }
    Some(())
}

fn column_subtract(
    matrix: &mut [Vec<ModPoly>],
    target: usize,
    source: usize,
    factor: &ModPoly,
) -> Option<()> {
    let rows = matrix.len();
    let source_column = matrix
        .iter()
        .map(|row| row[source].clone())
        .collect::<Vec<_>>();
    for row in 0..rows {
        let product = factor.mul(&source_column[row])?;
        matrix[row][target] = matrix[row][target].sub(&product)?;
    }
    Some(())
}

/// `Chrem(u, m)`: Chinese remaindering for lists of polynomials over `F_p[x]`.
/// The moduli must be pairwise coprime, checked as the iteration proceeds.
fn chrem_command(args: &[Term], modulus: i128) -> Option<Term> {
    let [values, moduli] = args else {
        return None;
    };
    let values = as_list(values)?;
    let moduli = as_list(moduli)?;
    if values.len() != moduli.len() || values.is_empty() {
        return None;
    }
    let terms: Vec<Term> = values.iter().chain(moduli).cloned().collect();
    let variable = uniform_variable(&terms)?;
    let values = values
        .iter()
        .map(|value| matrix_entry(value, &variable, modulus))
        .collect::<Option<Vec<_>>>()?;
    let moduli = moduli
        .iter()
        .map(|divisor| matrix_entry(divisor, &variable, modulus))
        .collect::<Option<Vec<_>>>()?;
    let mut result = ModPoly::zero(modulus, &variable)?;
    let mut product = ModPoly::one(modulus, &variable)?;
    for (value, divisor) in values.iter().zip(moduli.iter()) {
        if divisor.is_zero() {
            return None;
        }
        let (gcd, inverse, _) = product.gcdex(divisor)?;
        if !gcd.is_one() {
            return None;
        }
        let difference = value.sub(&result)?;
        let adjustment = inverse.mul(&difference)?.rem(divisor)?;
        result = result.add(&product.mul(&adjustment)?)?;
        product = product.mul(divisor)?;
        result = result.rem(&product)?;
    }
    Some(marker(&result))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shorthand for a polynomial with the tests' fixed indeterminate.
    fn dense(modulus: i128, coeffs: &[i128]) -> ModPoly {
        ModPoly::new(modulus, "x", coeffs.to_vec()).expect("legal modulus")
    }

    #[test]
    fn arithmetic_reduces_every_coefficient() {
        let a = dense(5, &[1, 2, 3]); // 3*x^2+2*x+1
        let b = dense(5, &[4, 1]); // x+4
        assert_eq!(a.add(&b), Some(dense(5, &[0, 3, 3])));
        assert_eq!(a.sub(&b), Some(dense(5, &[2, 1, 3])));
        assert_eq!(a.mul(&b), Some(dense(5, &[4, 4, 4, 3])));
        // 3*x^2+2*x+1 squared in F5.
        assert_eq!(a.pow(2), Some(dense(5, &[1, 4, 0, 2, 4])));
    }

    #[test]
    fn division_and_pseudo_division_leave_a_remainder() {
        let a = dense(5, &[1, 2, 3]); // 3*x^2+2*x+1
        let b = dense(5, &[4, 1]); // x+4
        let (quotient, remainder) = a.divrem(&b).expect("monic divisor");
        assert_eq!(quotient, dense(5, &[0, 3])); // 3*x
        assert_eq!(remainder, dense(5, &[1]));
        // The pseudo-remainder carries the multiplier and pseudo-quotient.
        let (prem, multiplier, pseudo_quotient) = a.prem(&b).expect("monic divisor");
        assert_eq!(prem, remainder);
        assert_eq!(multiplier, dense(5, &[1]));
        assert_eq!(pseudo_quotient, quotient);
    }

    #[test]
    fn gcd_and_gcdex_satisfy_bezout() {
        let a = dense(5, &[4, 0, 1]); // x^2-1
        let b = dense(5, &[4, 1]); // x-1
        let gcd = a.gcd(&b).expect("prime field");
        assert_eq!(gcd, dense(5, &[4, 1]));
        let (g, s, t) = a.gcdex(&b).expect("prime field");
        assert_eq!(g, gcd);
        let left = a.mul(&s).expect("product");
        let right = b.mul(&t).expect("product");
        assert_eq!(left.add(&right), Some(g));
        // The lcm is monic and divisible by both inputs.
        let lcm = a.lcm(&b).expect("prime field");
        assert_eq!(lcm.rem(&a).map(|r| r.is_zero()), Some(true));
        assert_eq!(lcm.rem(&b).map(|r| r.is_zero()), Some(true));
    }

    #[test]
    fn remainder_shaped_results_match_hand_computation() {
        // resultant(x^2+1, x+1) in F5 is f(-1) = 2 because x+1 is monic.
        let f = dense(5, &[1, 0, 1]);
        let g = dense(5, &[1, 1]);
        assert_eq!(f.resultant(&g), Some(2));
    }

    #[test]
    fn roots_and_factors_reconstruct_the_polynomial() {
        let quadratic = dense(11, &[1, 3, 1]);
        assert_eq!(quadratic.roots(), Some(vec![(2, 1), (6, 1)]));

        let quartic = dense(11, &[2, 0, 10, 0, 1]); // x^4+10*x^2+2
        let (unit, factors) = quartic.factor().expect("prime field");
        assert_eq!(unit, 1);
        let mut product = dense(11, &[unit]);
        for (factor, exponent) in &factors {
            product = product
                .mul(&factor.pow(*exponent).expect("factor power"))
                .expect("product");
        }
        assert_eq!(product, quartic);
        assert_eq!(quartic.squarefree(), Some((1, vec![(quartic.clone(), 1)])));
    }

    #[test]
    fn squarefree_groups_repeated_factors() {
        let repeated = dense(11, &[0, 0, 1, 1]); // x^2*(x+1)
        let (unit, groups) = repeated.squarefree().expect("prime field");
        assert_eq!(unit, 1);
        assert_eq!(
            groups,
            vec![(dense(11, &[1, 1]), 1), (dense(11, &[0, 1]), 2)]
        );
    }

    #[test]
    fn interpolation_recovers_the_samples() {
        let polynomial = interpolate(&[0, 1, 2], &[1, 2, 5], "x", 11).expect("distinct points");
        assert_eq!(polynomial, dense(11, &[1, 0, 1]));
        assert_eq!(polynomial.evaluate(0), Some(1));
        assert_eq!(polynomial.evaluate(1), Some(2));
        assert_eq!(polynomial.evaluate(2), Some(5));
    }

    #[test]
    fn markers_survive_a_round_trip() {
        let polynomial = dense(11, &[2, 0, 10, 0, 1]);
        assert_eq!(decode(&marker(&polynomial)), Some(polynomial));
        assert_eq!(ModPoly::new(1, "x", Vec::new()), None);
    }

    #[test]
    fn irreducibility_needs_a_prime_modulus() {
        assert_eq!(dense(11, &[1, 0, 1]).is_irreducible(), Some(true));
        assert_eq!(dense(11, &[1, 3, 1]).is_irreducible(), Some(false));
        assert_eq!(dense(4, &[1, 0, 1]).is_irreducible(), None);
    }

    #[test]
    fn determinant_matches_hand_computation() {
        // det([[x, 1], [1, x]]) = x^2-1 = x^2+2 in F3.
        let matrix = vec![
            vec![dense(3, &[0, 1]), dense(3, &[1])],
            vec![dense(3, &[1]), dense(3, &[0, 1])],
        ];
        assert_eq!(determinant(&matrix, "x", 3), Some(dense(3, &[2, 0, 1])));
        // det([[1, 2], [3, 4]]) = -2 = 3 in F5.
        let numeric = vec![
            vec![dense(5, &[1]), dense(5, &[2])],
            vec![dense(5, &[3]), dense(5, &[4])],
        ];
        assert_eq!(determinant(&numeric, "x", 5), Some(dense(5, &[3])));
        // A zero pivot column leaves the determinant zero.
        let singular = vec![
            vec![dense(5, &[0, 1]), dense(5, &[0, 1])],
            vec![dense(5, &[0, 1]), dense(5, &[0, 1])],
        ];
        assert_eq!(determinant(&singular, "x", 5), Some(dense(5, &[])));
    }

    #[test]
    fn smith_normal_form_is_diagonal_with_divisibility() {
        // diag(1, x^2) has the required divisibility for [[x, 1], [0, x]].
        let matrix = vec![
            vec![dense(3, &[0, 1]), dense(3, &[1])],
            vec![dense(3, &[]), dense(3, &[0, 1])],
        ];
        let normal = smith_normal_form(matrix).expect("prime field");
        assert_eq!(
            normal,
            vec![
                vec![dense(3, &[1]), dense(3, &[])],
                vec![dense(3, &[]), dense(3, &[0, 0, 1])],
            ]
        );
    }

    #[test]
    fn chrem_combines_congruences() {
        let values = sequence(vec![marker(&dense(5, &[1, 1])), marker(&dense(5, &[2, 1]))]);
        let moduli = sequence(vec![marker(&dense(5, &[0, 1])), marker(&dense(5, &[1, 1]))]);
        let result = chrem_command(&[values, moduli], 5).expect("coprime moduli");
        assert_eq!(decode(&result), Some(dense(5, &[1])));
    }
}
