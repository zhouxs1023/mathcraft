//! Maple's `Berlekamp` command: irreducible factorization of a monic
//! square-free univariate polynomial over a finite field.
//!
//! The command is written as ``Berlekamp(a, x) mod p`` or
//! ``Berlekamp(a, x, K) mod p``. The optional `K` is a `RootOf(f(t), t)` and
//! selects the extension field `GF(p^k)`, `k = deg(f)`. Only a single field
//! extension is supported, matching Maple's documented restriction.
//!
//! The implementation follows Berlekamp's algorithm: build the matrix of the
//! Frobenius map `v -> v^p` (or `v -> v^q` for `q = p^k`), find its fixed
//! space, then split the polynomial with gcds against random combinations of
//! the fixed-space basis (Cantor–Zassenhaus style). The result is a Maple `set`
//! of monic irreducible factors.

use std::cmp::Ordering;

use crate::dag::symbol::OpKind;
use crate::symbolic::builtins::is_prime;
use crate::symbolic::modp1::ModPoly;
use crate::symbolic::pipeline::Term;
use crate::symbolic::poly::{self, Coeff, SparsePoly};
use crate::symbolic::value::{Rat, Value};

/// An element of `GF(p^k)`: the coefficients in the extension generator,
/// lowest degree first. The vector always has length `k`.
pub(crate) type Elem = Vec<i128>;

/// A univariate polynomial over `GF(p^k)`, lowest degree first. The zero
/// polynomial is the empty vector; a nonzero polynomial is trimmed.
pub(crate) type Poly = Vec<Elem>;

/// The finite field the factorization happens in.
pub(crate) struct Field {
    pub(crate) prime: i128,
    /// The monic extension modulus, lowest degree first. For the prime field
    /// this is the linear modulus `[0, 1]`.
    pub(crate) modulus: Vec<i128>,
    /// `deg(modulus)`: 1 means the prime field itself.
    pub(crate) degree: usize,
    /// The `RootOf(f(t), t)` term that generated the extension, kept so the
    /// factors can print their coefficients in that generator.
    pub(crate) root: Option<Term>,
    /// The variable of the `RootOf` modulus. Coefficients with a different
    /// root variable are rejected rather than silently identified.
    pub(crate) root_variable: Option<String>,
}

impl Field {
    pub(crate) fn prime_field(prime: i128) -> Self {
        Self {
            prime,
            modulus: vec![0, 1],
            degree: 1,
            root: None,
            root_variable: None,
        }
    }

    pub(crate) fn zero(&self) -> Elem {
        vec![0; self.degree]
    }

    pub(crate) fn one(&self) -> Elem {
        let mut value = self.zero();
        value[0] = 1;
        value
    }

    pub(crate) fn constant(&self, value: i128) -> Option<Elem> {
        let mut element = self.zero();
        element[0] = value.rem_euclid(self.prime);
        Some(element)
    }

    pub(crate) fn is_zero(&self, element: &Elem) -> bool {
        element.iter().all(|coefficient| *coefficient == 0)
    }

    pub(crate) fn is_one(&self, element: &Elem) -> bool {
        element.first() == Some(&1) && element.iter().skip(1).all(|value| *value == 0)
    }

    pub(crate) fn add(&self, left: &Elem, right: &Elem) -> Option<Elem> {
        left.iter()
            .zip(right)
            .map(|(a, b)| add_residue(*a, *b, self.prime))
            .collect()
    }

    pub(crate) fn neg(&self, value: &Elem) -> Option<Elem> {
        value
            .iter()
            .map(|coefficient| {
                if *coefficient == 0 {
                    Some(0)
                } else {
                    Some(self.prime - coefficient)
                }
            })
            .collect()
    }

    pub(crate) fn sub(&self, left: &Elem, right: &Elem) -> Option<Elem> {
        self.add(left, &self.neg(right)?)
    }

    pub(crate) fn mul(&self, left: &Elem, right: &Elem) -> Option<Elem> {
        let mut product = vec![0i128; 2 * self.degree - 1];
        for (i, a) in left.iter().enumerate() {
            if *a == 0 {
                continue;
            }
            for (j, b) in right.iter().enumerate() {
                if *b == 0 {
                    continue;
                }
                let term = mul_residue(*a, *b, self.prime)?;
                product[i + j] = add_residue(product[i + j], term, self.prime)?;
            }
        }
        self.reduce_element(product)
    }

    /// Reduces a polynomial in the generator to a representative of degree
    /// below `self.degree`.
    pub(crate) fn reduce_element(&self, mut coefficients: Vec<i128>) -> Option<Elem> {
        while coefficients.len() > self.degree {
            let top = coefficients.len() - 1;
            let coefficient = coefficients[top];
            coefficients[top] = 0;
            if coefficient != 0 {
                for index in 0..self.degree {
                    let position = top - self.degree + index;
                    let product = mul_residue(coefficient, self.modulus[index], self.prime)?;
                    coefficients[position] =
                        sub_residue(coefficients[position], product, self.prime)?;
                }
            }
            while coefficients.last() == Some(&0) {
                coefficients.pop();
            }
        }
        coefficients.resize(self.degree, 0);
        Some(coefficients)
    }

    pub(crate) fn inv(&self, value: &Elem) -> Option<Elem> {
        if self.is_zero(value) {
            return None;
        }
        if self.degree == 1 {
            return Some(vec![poly::inverse_mod(value[0], self.prime)?]);
        }
        let inverse = poly_inv_mod_p(value, &self.modulus, self.prime)?;
        let mut out = vec![0; self.degree];
        for (slot, coefficient) in out.iter_mut().zip(inverse) {
            *slot = coefficient;
        }
        Some(out)
    }
}

/// The `Berlekamp` entry point. `args` are the arguments of the call, after the
/// surrounding `mod` has been stripped; `modulus` is the prime.
pub fn command(args: &[Term], modulus: i128) -> Option<Term> {
    if !is_prime(modulus) {
        return None;
    }
    let [argument, variable, rest @ ..] = args else {
        return None;
    };
    if rest.len() > 1 {
        return None;
    }
    let Term::Var(variable) = variable else {
        return None;
    };
    let field = match rest.first() {
        Some(extension) => field_from_extension(extension, modulus)?,
        None => Field::prime_field(modulus),
    };
    let polynomial = input_polynomial(argument, variable, &field)?;
    let mut factors = factor_polynomial(&field, &polynomial)?;
    factors.sort_by(compare_factors);
    let mut terms = Vec::with_capacity(factors.len());
    for factor in &factors {
        terms.push(poly_to_term(&field, factor, variable)?);
    }
    Some(Term::Call("set".to_owned(), terms))
}

/// Reads the optional `K = RootOf(f(t), t)` argument.
pub(crate) fn field_from_extension(extension: &Term, prime: i128) -> Option<Field> {
    let sparse = SparsePoly::from_term(extension)?.reduce_mod(prime)?;
    let Coeff::Adjunct {
        modulus,
        variable,
        poly,
    } = sparse.constant_coefficient()?
    else {
        return None;
    };
    // `K` must be the generator itself, not an algebraic combination of it.
    if poly.len() != 2 || poly[0].num != 0 || poly[0].den != 1 {
        return None;
    }
    if poly[1].num != 1 || poly[1].den != 1 {
        return None;
    }
    let mut field_modulus = Vec::with_capacity(modulus.len());
    for value in modulus {
        if value.den != 1 {
            return None;
        }
        field_modulus.push(value.num.rem_euclid(prime));
    }
    while field_modulus.last() == Some(&0) {
        field_modulus.pop();
    }
    if field_modulus.last() != Some(&1) {
        return None;
    }
    let degree = field_modulus.len().checked_sub(1)?;
    if degree < 2 {
        return None;
    }
    Some(Field {
        prime,
        modulus: field_modulus,
        degree,
        root: Some(extension.clone()),
        root_variable: Some(variable.clone()),
    })
}

/// Converts the input term to a polynomial over the field. A `RootOf`
/// coefficient must use the same modulus and generator variable as `K`.
fn input_polynomial(term: &Term, variable: &str, field: &Field) -> Option<Poly> {
    let sparse = SparsePoly::from_term(term)?.reduce_mod(field.prime)?;
    let coefficients = sparse.univariate_coeffs(variable)?;
    let mut polynomial = Vec::with_capacity(coefficients.len());
    for coefficient in &coefficients {
        polynomial.push(element_from_coeff(field, coefficient)?);
    }
    Some(trim_poly(field, polynomial))
}

pub(crate) fn element_from_coeff(field: &Field, coefficient: &Coeff) -> Option<Elem> {
    match coefficient {
        Coeff::Rational(value) => {
            if value.den == 1 {
                field.constant(value.num.rem_euclid(field.prime))
            } else {
                let inverse = poly::inverse_mod(value.den.rem_euclid(field.prime), field.prime)?;
                let residue = mul_residue(value.num, inverse, field.prime)?;
                field.constant(residue)
            }
        }
        Coeff::Adjunct {
            modulus,
            variable,
            poly,
        } => {
            if field.degree <= 1 || field.root_variable.as_deref() != Some(variable.as_str()) {
                return None;
            }
            if modulus.len() != field.modulus.len() {
                return None;
            }
            for (value, expected) in modulus.iter().zip(&field.modulus) {
                if value.den != 1 || value.num.rem_euclid(field.prime) != *expected {
                    return None;
                }
            }
            if poly.len() > field.degree {
                return None;
            }
            let mut element = vec![0; field.degree];
            for (slot, value) in element.iter_mut().zip(poly) {
                if value.den != 1 {
                    return None;
                }
                *slot = value.num.rem_euclid(field.prime);
            }
            Some(element)
        }
    }
}

/// Berlekamp's algorithm. `polynomial` must be monic, square-free and nonzero.
pub(crate) fn factor_polynomial(field: &Field, polynomial: &Poly) -> Option<Vec<Poly>> {
    let polynomial = trim_poly(field, polynomial.clone());
    if polynomial.is_empty() {
        return None;
    }
    let degree = polynomial.len() - 1;
    if degree == 0 {
        return Some(vec![vec![field.one()]]);
    }
    if !field.is_one(polynomial.last()?) {
        // The calling sequence promises a monic polynomial.
        return None;
    }
    // Square-free: gcd(a, a') = 1.
    let derivative = poly_derivative(field, &polynomial)?;
    let gcd = poly_gcd(field, &polynomial, &derivative)?;
    if gcd.len() != 1 || !field.is_one(&gcd[0]) {
        return None;
    }
    if degree == 1 {
        return Some(vec![polynomial]);
    }

    let q = u128::try_from(field.prime)
        .ok()?
        .checked_pow(u32::try_from(field.degree).ok()?)?;
    let x = vec![field.zero(), field.one()];
    let x_to_q = poly_powmod(field, &x, q, &polynomial)?;

    // Matrix of the fixed-space equation `v^q - v = 0`. Column `j` of the
    // Frobenius map is `x^(q*j) mod f`; subtracting the identity gives the
    // matrix whose nullspace is the Berlekamp subspace.
    let mut matrix = vec![vec![field.zero(); degree]; degree];
    for (index, row) in matrix.iter_mut().enumerate() {
        row[index] = field.neg(&field.one())?;
    }
    let mut current = vec![field.one()];
    for column in 0..degree {
        for (row_index, row) in matrix.iter_mut().enumerate() {
            let value = current
                .get(row_index)
                .cloned()
                .unwrap_or_else(|| field.zero());
            row[column] = field.add(&row[column], &value)?;
        }
        current = poly_mod(field, &poly_mul(field, &current, &x_to_q)?, &polynomial)?;
    }

    let basis = nullspace(field, matrix)?;
    if basis.len() <= 1 {
        // A one-dimensional fixed space means the polynomial is irreducible.
        return Some(vec![polynomial]);
    }

    // Split with combinations of the fixed-space basis. Deterministic
    // pseudo-random coefficients keep the output reproducible while still
    // giving Cantor–Zassenhaus its expected short running time.
    let mut seed = (field.prime as u64) ^ ((field.degree as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    let mut factors = vec![polynomial];
    let mut attempts = 0usize;
    let limit = 512usize.saturating_add(basis.len().saturating_mul(8));
    while factors.iter().any(|factor| factor.len() > 2) {
        if attempts >= limit {
            // Leave the call unevaluated rather than report a partial set.
            return None;
        }
        let witness = if attempts < basis.len() {
            basis[attempts].clone()
        } else {
            random_combination(field, &basis, &mut seed)?
        };
        attempts += 1;
        if witness.len() <= 1 {
            continue;
        }
        let mut next = Vec::with_capacity(factors.len() + 1);
        for factor in factors {
            next.extend(split_factor(field, &factor, &witness, q)?);
        }
        factors = next;
        if factors.len() > basis.len() {
            return None;
        }
        if factors.len() == basis.len() {
            break;
        }
    }
    if factors.len() != basis.len() {
        return None;
    }
    Some(factors)
}

/// The irreducible factorization of an arbitrary nonzero polynomial, with
/// multiplicities. The returned unit is the leading coefficient; every factor
/// is monic. This is the general entry point used by `Factors`; `Berlekamp`
/// keeps its stricter monic square-free contract through [`factor_polynomial`].
pub(crate) fn factor_with_multiplicity(
    field: &Field,
    polynomial: &Poly,
) -> Option<(Elem, Vec<(Poly, u32)>)> {
    let polynomial = trim_poly(field, polynomial.clone());
    if polynomial.is_empty() {
        return None;
    }
    let unit = polynomial.last()?.clone();
    let monic = poly_monic(field, &polynomial)?;
    if monic.len() == 1 {
        return Some((unit, Vec::new()));
    }
    let factors = squarefree_factor(field, &monic)?;
    Some((unit, factors))
}

/// Yun's square-free decomposition, with the characteristic-`p` branch for a
/// part whose derivative vanishes. Returns monic irreducible factors with
/// their multiplicities.
fn squarefree_factor(field: &Field, monic: &Poly) -> Option<Vec<(Poly, u32)>> {
    let mut factors = Vec::new();
    let derivative = poly_derivative(field, monic)?;
    let mut common = poly_gcd(field, monic, &derivative)?;
    let mut part = poly_divrem(field, monic, &common)?.0;
    let mut multiplicity = 1u32;
    while part.len() > 1 {
        let shared = poly_gcd(field, &part, &common)?;
        let squarefree = poly_divrem(field, &part, &shared)?.0;
        if squarefree.len() > 1 {
            let mut irreducibles = factor_polynomial(field, &squarefree)?;
            irreducibles.sort_by(compare_factors);
            for factor in irreducibles {
                factors.push((factor, multiplicity));
            }
        }
        part = shared;
        common = poly_divrem(field, &common, &part)?.0;
        multiplicity = multiplicity.checked_add(1)?;
    }
    if common.len() > 1 {
        // The leftover part is a `p`-th power: take its p-th root and multiply
        // every exponent by p.
        let prime = usize::try_from(field.prime).ok()?;
        let degree = common.len() - 1;
        if degree % prime != 0 {
            return None;
        }
        let mut root = Vec::with_capacity(degree / prime + 1);
        for index in (0..=degree).step_by(prime) {
            root.push(field_pth_root(field, common.get(index)?)?);
        }
        let root = trim_poly(field, root);
        let prime = u32::try_from(field.prime).ok()?;
        for (factor, exponent) in squarefree_factor(field, &root)? {
            factors.push((factor, exponent.checked_mul(prime)?));
        }
    }
    Some(factors)
}

/// `value^exponent` in the finite field.
fn field_pow(field: &Field, value: &Elem, mut exponent: u128) -> Option<Elem> {
    let mut result = field.one();
    let mut base = value.clone();
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = field.mul(&result, &base)?;
        }
        exponent >>= 1;
        if exponent > 0 {
            base = field.mul(&base, &base)?;
        }
    }
    Some(result)
}

/// The unique `p`-th root of `value` in `GF(p^d)`, namely `value^(p^(d-1))`.
fn field_pth_root(field: &Field, value: &Elem) -> Option<Elem> {
    let prime = u128::try_from(field.prime).ok()?;
    let exponent = prime.checked_pow(u32::try_from(field.degree).ok()?.saturating_sub(1))?;
    field_pow(field, value, exponent)
}

/// The nullspace of a square matrix over the field, as polynomial coefficient
/// vectors.
fn nullspace(field: &Field, mut matrix: Vec<Vec<Elem>>) -> Option<Vec<Poly>> {
    let n = matrix.len();
    if n == 0 {
        return Some(Vec::new());
    }
    let mut pivot_columns = Vec::new();
    let mut row = 0;
    for column in 0..n {
        let Some(pivot) = (row..n).find(|&candidate| !field.is_zero(&matrix[candidate][column]))
        else {
            continue;
        };
        matrix.swap(row, pivot);
        let inverse = field.inv(&matrix[row][column])?;
        for cell in matrix[row].iter_mut() {
            *cell = field.mul(cell, &inverse)?;
        }
        for candidate in 0..n {
            if candidate == row || field.is_zero(&matrix[candidate][column]) {
                continue;
            }
            let factor = matrix[candidate][column].clone();
            for index in 0..n {
                let product = field.mul(&factor, &matrix[row][index])?;
                matrix[candidate][index] = field.sub(&matrix[candidate][index], &product)?;
            }
        }
        pivot_columns.push(column);
        row += 1;
        if row == n {
            break;
        }
    }
    let free_columns: Vec<usize> = (0..n)
        .filter(|column| !pivot_columns.contains(column))
        .collect();
    let mut basis = Vec::with_capacity(free_columns.len());
    for free in free_columns {
        let mut vector = vec![field.zero(); n];
        vector[free] = field.one();
        for (row_index, &pivot) in pivot_columns.iter().enumerate() {
            vector[pivot] = field.neg(&matrix[row_index][free])?;
        }
        basis.push(trim_poly(field, vector));
    }
    Some(basis)
}

/// Splits `factor` into up to three proper factors using the witness
/// polynomial. For odd `q`, the values of `witness^((q-1)/2)` on the
/// irreducible pieces are `0` or `±1`; for even `q` the trace to `GF(2)` gives
/// the corresponding bits.
fn split_factor(field: &Field, factor: &Poly, witness: &Poly, q: u128) -> Option<Vec<Poly>> {
    if factor.len() <= 2 {
        return Some(vec![factor.clone()]);
    }
    let value = if field.prime == 2 {
        let mut trace = vec![field.zero()];
        let mut term = poly_mod(field, witness, factor)?;
        for _ in 0..field.degree {
            trace = poly_add(field, &trace, &term)?;
            term = poly_powmod(field, &term, 2, factor)?;
        }
        poly_mod(field, &trace, factor)?
    } else {
        poly_powmod(field, witness, (q - 1) / 2, factor)?
    };

    let one = vec![field.one()];
    let mut remaining = factor.clone();
    let mut parts = Vec::new();

    let divisor = poly_gcd(field, &remaining, &value)?;
    if divisor.len() > 1 && divisor.len() < remaining.len() {
        let (quotient, _) = poly_divrem(field, &remaining, &divisor)?;
        parts.push(divisor);
        remaining = quotient;
    }

    let shifted = poly_sub(field, &value, &one)?;
    let divisor = poly_gcd(field, &remaining, &shifted)?;
    if divisor.len() > 1 && divisor.len() < remaining.len() {
        let (quotient, _) = poly_divrem(field, &remaining, &divisor)?;
        parts.push(divisor);
        remaining = quotient;
    }

    if remaining.len() > 1 {
        parts.push(remaining);
    }
    if parts.len() <= 1 {
        return Some(vec![factor.clone()]);
    }
    Some(parts)
}

fn random_combination(field: &Field, basis: &[Poly], state: &mut u64) -> Option<Poly> {
    let mut result = Vec::new();
    for vector in basis {
        let scalar: Elem = (0..field.degree)
            .map(|_| random_residue(state, field.prime))
            .collect();
        if field.is_zero(&scalar) {
            continue;
        }
        let scaled = poly_scale(field, vector, &scalar)?;
        result = poly_add(field, &result, &scaled)?;
    }
    Some(result)
}

fn random_residue(state: &mut u64, prime: i128) -> i128 {
    let high = next_u64(state) as u128;
    let low = next_u64(state) as u128;
    ((high << 64) | low)
        .rem_euclid(prime as u128)
        .try_into()
        .unwrap_or(0)
}

fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

pub(crate) fn trim_poly(field: &Field, mut polynomial: Poly) -> Poly {
    while polynomial
        .last()
        .is_some_and(|coefficient| field.is_zero(coefficient))
    {
        polynomial.pop();
    }
    polynomial
}

pub(crate) fn poly_add(field: &Field, left: &Poly, right: &Poly) -> Option<Poly> {
    let mut out = vec![field.zero(); left.len().max(right.len())];
    for (index, coefficient) in left.iter().enumerate() {
        out[index] = field.add(&out[index], coefficient)?;
    }
    for (index, coefficient) in right.iter().enumerate() {
        out[index] = field.add(&out[index], coefficient)?;
    }
    Some(trim_poly(field, out))
}

pub(crate) fn poly_sub(field: &Field, left: &Poly, right: &Poly) -> Option<Poly> {
    let negated = right
        .iter()
        .map(|coefficient| field.neg(coefficient))
        .collect::<Option<Vec<_>>>()?;
    poly_add(field, left, &negated)
}

pub(crate) fn poly_scale(field: &Field, polynomial: &Poly, scalar: &Elem) -> Option<Poly> {
    let scaled = polynomial
        .iter()
        .map(|coefficient| field.mul(coefficient, scalar))
        .collect::<Option<Vec<_>>>()?;
    Some(trim_poly(field, scaled))
}

pub(crate) fn poly_mul(field: &Field, left: &Poly, right: &Poly) -> Option<Poly> {
    if left.is_empty() || right.is_empty() {
        return Some(Vec::new());
    }
    let mut out = vec![field.zero(); left.len() + right.len() - 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            let product = field.mul(a, b)?;
            out[i + j] = field.add(&out[i + j], &product)?;
        }
    }
    Some(trim_poly(field, out))
}

pub(crate) fn poly_divrem(field: &Field, dividend: &Poly, divisor: &Poly) -> Option<(Poly, Poly)> {
    let divisor = trim_poly(field, divisor.clone());
    if divisor.is_empty() {
        return None;
    }
    let mut remainder = trim_poly(field, dividend.clone());
    if remainder.is_empty() {
        return Some((Vec::new(), Vec::new()));
    }
    let leading_inverse = field.inv(divisor.last()?)?;
    let mut quotient = vec![field.zero(); remainder.len().saturating_sub(divisor.len()) + 1];
    while remainder.len() >= divisor.len() {
        let shift = remainder.len() - divisor.len();
        let coefficient = field.mul(remainder.last()?, &leading_inverse)?;
        quotient[shift] = coefficient.clone();
        for (index, value) in divisor.iter().enumerate() {
            let product = field.mul(&coefficient, value)?;
            remainder[index + shift] = field.sub(&remainder[index + shift], &product)?;
        }
        remainder = trim_poly(field, remainder);
    }
    Some((trim_poly(field, quotient), remainder))
}

pub(crate) fn poly_mod(field: &Field, dividend: &Poly, divisor: &Poly) -> Option<Poly> {
    Some(poly_divrem(field, dividend, divisor)?.1)
}

pub(crate) fn poly_monic(field: &Field, polynomial: &Poly) -> Option<Poly> {
    let polynomial = trim_poly(field, polynomial.clone());
    let inverse = field.inv(polynomial.last()?)?;
    poly_scale(field, &polynomial, &inverse)
}

pub(crate) fn poly_gcd(field: &Field, left: &Poly, right: &Poly) -> Option<Poly> {
    let mut left = trim_poly(field, left.clone());
    let mut right = trim_poly(field, right.clone());
    while !right.is_empty() {
        let remainder = poly_mod(field, &left, &right)?;
        left = right;
        right = remainder;
    }
    if left.is_empty() {
        Some(Vec::new())
    } else {
        poly_monic(field, &left)
    }
}

pub(crate) fn poly_powmod(field: &Field, base: &Poly, mut exponent: u128, modulus: &Poly) -> Option<Poly> {
    let mut accumulator = vec![field.one()];
    let mut square = poly_mod(field, base, modulus)?;
    while exponent > 0 {
        if exponent & 1 == 1 {
            accumulator = poly_mod(field, &poly_mul(field, &accumulator, &square)?, modulus)?;
        }
        exponent >>= 1;
        if exponent > 0 {
            square = poly_mod(field, &poly_mul(field, &square, &square)?, modulus)?;
        }
    }
    Some(accumulator)
}

pub(crate) fn poly_derivative(field: &Field, polynomial: &Poly) -> Option<Poly> {
    let mut out = vec![field.zero(); polynomial.len().saturating_sub(1)];
    for (index, coefficient) in polynomial.iter().enumerate().skip(1) {
        let factor = field.constant(i128::try_from(index).ok()?)?;
        out[index - 1] = field.mul(coefficient, &factor)?;
    }
    Some(trim_poly(field, out))
}

pub(crate) fn compare_factors(left: &Poly, right: &Poly) -> Ordering {
    left.len().cmp(&right.len()).then_with(|| {
        for (a, b) in left.iter().zip(right) {
            let ordering = a.cmp(b);
            if ordering != Ordering::Equal {
                return ordering;
            }
        }
        Ordering::Equal
    })
}

pub(crate) fn poly_to_term(field: &Field, factor: &Poly, variable: &str) -> Option<Term> {
    if field.degree == 1 {
        let coefficients: Vec<i128> = factor.iter().map(|element| element[0]).collect();
        return Some(ModPoly::new(field.prime, variable, coefficients)?.to_term());
    }

    let root = SparsePoly::from_term(field.root.as_ref()?)?.reduce_mod(field.prime)?;
    let x = SparsePoly::variable(variable);
    let mut result = SparsePoly::zero();
    let mut x_power = SparsePoly::constant(Rat::from_int(1));
    for element in factor {
        if element.iter().any(|coefficient| *coefficient != 0) {
            let mut coefficient = SparsePoly::zero();
            let mut alpha_power = SparsePoly::constant(Rat::from_int(1));
            for residue in element {
                if *residue != 0 {
                    let scalar = SparsePoly::constant(Rat::from_int(*residue));
                    coefficient = coefficient.add(&alpha_power.mul(&scalar)?)?;
                }
                alpha_power = alpha_power.mul(&root)?.reduce_mod(field.prime)?;
            }
            result = result.add(&coefficient.mul(&x_power)?)?;
        }
        x_power = x_power.mul(&x)?;
    }
    let term = result.reduce_mod(field.prime)?.to_term();
    // The constant coefficient can itself be an `alpha` polynomial. Flatten
    // the outermost sums so `x + (alpha + 1)` prints as `x + alpha + 1`, the
    // way Maple reports the factors.
    let mut pieces = Vec::new();
    flatten_sum(term, &mut pieces);
    Some(assemble_sum(pieces))
}

fn flatten_sum(term: Term, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for argument in args {
                flatten_sum(argument, out);
            }
        }
        other => out.push(other),
    }
}

fn assemble_sum(terms: Vec<Term>) -> Term {
    let mut iterator = terms.into_iter();
    let mut out = iterator
        .next()
        .unwrap_or_else(|| Term::Num(Value::from_int(0)));
    for term in iterator {
        out = Term::Op(OpKind::Add, vec![out, term]);
    }
    out
}

/// Inverts a polynomial modulo `modulus` over `GF(p)`, returning a trimmed
/// coefficient vector.
fn poly_inv_mod_p(value: &[i128], modulus: &[i128], prime: i128) -> Option<Vec<i128>> {
    let mut r0 = poly::trim_i128(modulus.to_vec(), prime);
    let mut r1 = poly::trim_i128(value.to_vec(), prime);
    if r1.is_empty() {
        return None;
    }
    let mut t0: Vec<i128> = vec![0];
    let mut t1: Vec<i128> = vec![1];
    while !r1.is_empty() {
        let (quotient, remainder) = poly::poly_divmod_mod_p(&r0, &r1, prime)?;
        r0 = r1;
        r1 = remainder;
        let next = poly_sub_mod_p(&t0, &poly_mul_mod_p(&quotient, &t1, prime)?, prime)?;
        t0 = t1;
        t1 = next;
    }
    if r0.len() != 1 {
        return None;
    }
    let inverse = poly::inverse_mod(r0[0], prime)?;
    let scaled = t0
        .iter()
        .map(|coefficient| coefficient.checked_mul(inverse))
        .collect::<Option<Vec<_>>>()?;
    Some(poly::trim_i128(scaled, prime))
}

fn poly_mul_mod_p(left: &[i128], right: &[i128], prime: i128) -> Option<Vec<i128>> {
    if left.is_empty() || right.is_empty() {
        return Some(Vec::new());
    }
    let mut out = vec![0i128; left.len() + right.len() - 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            out[i + j] = add_residue(out[i + j], mul_residue(*a, *b, prime)?, prime)?;
        }
    }
    Some(poly::trim_i128(out, prime))
}

fn poly_sub_mod_p(left: &[i128], right: &[i128], prime: i128) -> Option<Vec<i128>> {
    let mut out = left.to_vec();
    if out.len() < right.len() {
        out.resize(right.len(), 0);
    }
    for (index, value) in right.iter().enumerate() {
        out[index] = sub_residue(out[index].rem_euclid(prime), *value, prime)?;
    }
    Some(poly::trim_i128(out, prime))
}

fn add_residue(left: i128, right: i128, modulus: i128) -> Option<i128> {
    Some(left.checked_add(right)?.rem_euclid(modulus))
}

fn sub_residue(left: i128, right: i128, modulus: i128) -> Option<i128> {
    Some(left.checked_sub(right)?.rem_euclid(modulus))
}

fn mul_residue(left: i128, right: i128, modulus: i128) -> Option<i128> {
    Some(left.checked_mul(right)?.rem_euclid(modulus))
}
