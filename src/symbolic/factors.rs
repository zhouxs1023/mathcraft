//! Maple's inert `Factors` function.
//!
//! `Factors(a)` and `Factors(a, K)` are placeholders. `mod`, `modp1` and
//! `evala` give them a coefficient domain:
//!
//! ```text
//! mod(Factors(2*x^2+6*x+6), 7) -> [2, [[x+6, 1], [x+4, 1]]]
//! mod(Factors(x^5+1, RootOf(t^2+t+1,t)), 2)
//! evala(Factors(2*x^2-1, RootOf(x^2-2)))
//! ```
//!
//! The `mod` path factors over `GF(p)` or a single `RootOf` extension. A
//! univariate polynomial uses Berlekamp's algorithm with multiplicities. A
//! bivariate polynomial is encoded as a univariate polynomial by the Kronecker
//! substitution `x^a y^b -> t^(a + b*(deg_x+1))`, factored with Berlekamp, and
//! decoded by grouping the irreducible factors of the image. `evala` handles a
//! quadratic over a quadratic `RootOf` extension. Larger multivariate inputs,
//! and algebraic fields that this conservative implementation cannot describe,
//! stay unevaluated.

use std::cmp::Ordering;

use crate::dag::symbol::OpKind;
use crate::symbolic::berlekamp::{self, Elem, Field, Poly};
use crate::symbolic::builtins::is_prime;
use crate::symbolic::convert::coefficients_term;
use crate::symbolic::factor;
use crate::symbolic::identity;
use crate::symbolic::normal;
use crate::symbolic::pipeline::Term;
use crate::symbolic::simplify_options::{self, Options};
use crate::symbolic::poly::{Coeff, SparsePoly};
use crate::symbolic::value::{Rat, Value};

/// `Factors(a)` / `Factors(a, K)` — inert form, waiting for `mod`, `modp1` or
/// `evala` to supply a coefficient domain.
pub fn command(children: &[Term]) -> Option<Term> {
    if children.is_empty() || children.len() > 2 {
        return None;
    }
    let mut args = Vec::with_capacity(children.len());
    for child in children {
        args.push(child.clone());
    }
    Some(Term::Call("Factors".to_owned(), args))
}

/// `mod(Factors(a[, K]), p)`.
pub fn mod_command(args: &[Term], modulus: i128) -> Option<Term> {
    if !is_prime(modulus) {
        return None;
    }
    let (argument, extension) = match args {
        [argument] => (argument, None),
        [argument, extension] => (argument, Some(extension)),
        _ => return None,
    };
    let field = match extension {
        Some(extension) => berlekamp::field_from_extension(extension, modulus)?,
        None => Field::prime_field(modulus),
    };
    let polynomial = SparsePoly::from_term(argument)?.reduce_mod(modulus)?;
    if polynomial.is_zero() {
        return Some(factors_result(
            Term::Num(Value::from_int(0)),
            Vec::new(),
        ));
    }
    let variables: Vec<String> = polynomial.variables().into_iter().collect();
    match variables.as_slice() {
        [] => {
            let unit = polynomial.constant_coefficient()?;
            let unit = berlekamp::element_from_coeff(&field, unit)?;
            Some(factors_result(element_to_term(&field, &unit)?, Vec::new()))
        }
        [variable] => univariate_factors(&field, &polynomial, variable),
        [first, second] => bivariate_factors(&field, &polynomial, first, second),
        _ => None,
    }
}

/// The nested list `[u, [[f1, e1], ..., [fn, en]]]`.
fn factors_result(unit: Term, factors: Vec<(Term, u32)>) -> Term {
    let entries = factors
        .into_iter()
        .map(|(factor, exponent)| {
            Term::Call(
                "list".to_owned(),
                vec![factor, Term::Num(Value::from_int(i128::from(exponent)))],
            )
        })
        .collect();
    Term::Call(
        "list".to_owned(),
        vec![unit, Term::Call("list".to_owned(), entries)],
    )
}

fn univariate_factors(field: &Field, polynomial: &SparsePoly, variable: &str) -> Option<Term> {
    let coefficients = polynomial.univariate_coeffs(variable)?;
    let mut terms = Vec::with_capacity(coefficients.len());
    for coefficient in &coefficients {
        terms.push(berlekamp::element_from_coeff(field, coefficient)?);
    }
    let polynomial = berlekamp::trim_poly(field, terms);
    let (unit, factors) = berlekamp::factor_with_multiplicity(field, &polynomial)?;
    let mut rendered = Vec::with_capacity(factors.len());
    for (factor, exponent) in factors {
        rendered.push((
            berlekamp::poly_to_term(field, &factor, variable)?,
            exponent,
        ));
    }
    Some(factors_result(element_to_term(field, &unit)?, rendered))
}

/// Factors a univariate or bivariate polynomial over the finite field,
/// returning the scalar unit and the irreducible factors with multiplicities.
/// `Gcd` reuses this to multiply the common factors of two polynomials.
pub(crate) fn factor_sparse(
    field: &Field,
    polynomial: &SparsePoly,
) -> Option<(Elem, Vec<(SparsePoly, u32)>)> {
    if polynomial.is_zero() {
        return Some((field.zero(), Vec::new()));
    }
    let variables: Vec<String> = polynomial.variables().into_iter().collect();
    match variables.as_slice() {
        [] => {
            let unit = polynomial.constant_coefficient()?;
            let unit = berlekamp::element_from_coeff(field, unit)?;
            Some((unit, Vec::new()))
        }
        [variable] => {
            let coefficients = polynomial.univariate_coeffs(variable)?;
            let mut terms = Vec::with_capacity(coefficients.len());
            for coefficient in &coefficients {
                terms.push(berlekamp::element_from_coeff(field, coefficient)?);
            }
            let polynomial = berlekamp::trim_poly(field, terms);
            let (unit, factors) = berlekamp::factor_with_multiplicity(field, &polynomial)?;
            let mut rendered = Vec::with_capacity(factors.len());
            for (factor, exponent) in factors {
                let term = berlekamp::poly_to_term(field, &factor, variable)?;
                rendered.push((
                    SparsePoly::from_term(&term)?.reduce_mod(field.prime)?,
                    exponent,
                ));
            }
            Some((unit, rendered))
        }
        [first, second] => {
            let (unit, factors) = factor_bivariate(field, polynomial, first, second)?;
            let mut rendered = Vec::with_capacity(factors.len());
            for (factor, exponent) in factors {
                rendered.push((biv_to_sparse(field, &factor, first, second)?, exponent));
            }
            Some((unit, rendered))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Bivariate factorization
// ---------------------------------------------------------------------------

/// `biv[x][y]` is the coefficient of `x^x_power y^y_power`.
type Biv = Vec<Vec<Elem>>;

fn bivariate_factors(
    field: &Field,
    polynomial: &SparsePoly,
    first: &str,
    second: &str,
) -> Option<Term> {
    let (unit, mut factors) = factor_bivariate(field, polynomial, first, second)?;
    factors.sort_by(|(left, _), (right, _)| compare_biv(left, right));
    let mut rendered = Vec::with_capacity(factors.len());
    for (factor, exponent) in factors {
        let sparse = biv_to_sparse(field, &factor, first, second)?;
        rendered.push((sparse.to_term(), exponent));
    }
    Some(factors_result(element_to_term(field, &unit)?, rendered))
}

/// Factors a bivariate polynomial. The content in `y` is factored as a
/// univariate polynomial; the primitive part is encoded as a univariate
/// polynomial with `x^a y^b -> t^(a + b*(n+1))`, factored with Berlekamp, and
/// the factors of the image are grouped and decoded back.
fn factor_bivariate(
    field: &Field,
    polynomial: &SparsePoly,
    x: &str,
    y: &str,
) -> Option<(Elem, Vec<(Biv, u32)>)> {
    let biv = biv_from_sparse(field, polynomial, x, y)?;
    let mut x_coeffs: Vec<Poly> = biv
        .iter()
        .map(|row| berlekamp::trim_poly(field, row.clone()))
        .collect();
    while x_coeffs.last().is_some_and(Vec::is_empty) {
        x_coeffs.pop();
    }
    if x_coeffs.is_empty() {
        return None;
    }

    // Pull out the content in y, which is a polynomial factor on its own.
    let mut content: Option<Poly> = None;
    for coefficient in &x_coeffs {
        if coefficient.is_empty() {
            continue;
        }
        content = Some(match content {
            None => coefficient.clone(),
            Some(previous) => berlekamp::poly_gcd(field, &previous, coefficient)?,
        });
    }
    let content = berlekamp::poly_monic(field, &content?)?;

    let mut primitive = Vec::with_capacity(x_coeffs.len());
    for coefficient in x_coeffs {
        if coefficient.is_empty() {
            primitive.push(Vec::new());
            continue;
        }
        let (quotient, remainder) = berlekamp::poly_divrem(field, &coefficient, &content)?;
        if !remainder.is_empty() {
            return None;
        }
        primitive.push(quotient);
    }
    while primitive.last().is_some_and(Vec::is_empty) {
        primitive.pop();
    }

    let mut factors: Vec<(Biv, u32)> = Vec::new();
    if content.len() > 1 {
        let (_, content_factors) = berlekamp::factor_with_multiplicity(field, &content)?;
        for (factor, exponent) in content_factors {
            factors.push((vec![factor], exponent));
        }
    }
    if !primitive.is_empty() {
        factors.extend(factor_primitive_kronecker(field, &trim_biv(primitive))?);
    }

    // Normalise every factor to have leading coefficient one and recover the
    // scalar unit from the product.
    for (factor, _) in &mut factors {
        *factor = normalize_biv(field, factor)?;
    }
    let mut product = biv_one(field);
    for (factor, exponent) in &factors {
        for _ in 0..*exponent {
            product = biv_mul(field, &product, factor)?;
        }
    }
    let unit = biv_scalar_ratio(field, &biv, &product)?;
    Some((unit, factors))
}

/// Factors a primitive bivariate polynomial by Kronecker substitution and
/// Berlekamp's algorithm. Returns irreducible factors with multiplicities.
fn factor_primitive_kronecker(field: &Field, polynomial: &Biv) -> Option<Vec<(Biv, u32)>> {
    let mut remaining = polynomial.clone();
    let mut result = Vec::new();
    for _ in 0..256 {
        let (n, m) = biv_bounds(&remaining);
        if n == 0 && m == 0 {
            break;
        }
        if n == 0 {
            // Only `y` remains: factor it as a univariate polynomial.
            let row = remaining.first()?.clone();
            let row = berlekamp::trim_poly(field, row);
            let (_, factors) = berlekamp::factor_with_multiplicity(field, &row)?;
            for (factor, exponent) in factors {
                result.push((vec![factor], exponent));
            }
            return Some(result);
        }
        let d = n + 1;
        let encoded = kronecker_encode(field, &remaining, d)?;
        let (_, factors) = berlekamp::factor_with_multiplicity(field, &encoded)?;
        if factors.is_empty() {
            break;
        }
        let candidate = smallest_kronecker_factor(field, &remaining, d, m, &factors)?;
        let Some(factor) = candidate else {
            result.push((normalize_biv(field, &remaining)?, 1));
            break;
        };
        let mut exponent = 0u32;
        let mut quotient = remaining.clone();
        loop {
            match biv_divrem(field, &quotient, &factor)? {
                Some(next) => {
                    quotient = next;
                    exponent += 1;
                }
                None => break,
            }
            if exponent > 1024 {
                return None;
            }
        }
        if exponent == 0 {
            return None;
        }
        result.push((factor, exponent));
        remaining = quotient;
    }
    Some(result)
}

/// The smallest divisor of `remaining` whose Kronecker image is a product of
/// the given irreducible univariate factors. `None` means the polynomial is
/// irreducible with respect to this evaluation.
fn smallest_kronecker_factor(
    field: &Field,
    remaining: &Biv,
    d: usize,
    m: usize,
    factors: &[(Poly, u32)],
) -> Option<Option<Biv>> {
    let combinations = factors.iter().try_fold(1usize, |product, (_, exponent)| {
        product.checked_mul(usize::try_from(*exponent).ok()? + 1)
    })?;
    if combinations > 4096 {
        return None;
    }
    let mut best: Option<(Biv, usize)> = None;
    let mut counts = vec![0u32; factors.len()];
    loop {
        let total: u32 = counts.iter().sum();
        let complete = counts
            .iter()
            .zip(factors)
            .all(|(count, (_, exponent))| count == exponent);
        if total > 0 && !complete {
            let mut product = vec![field.one()];
            for (index, (factor, _)) in factors.iter().enumerate() {
                for _ in 0..counts[index] {
                    product = berlekamp::poly_mul(field, &product, factor)?;
                }
            }
            if let Some(candidate) = decode_kronecker(field, &product, d, m) {
                if let Some(candidate) = normalize_biv(field, &candidate) {
                    let (x, y) = biv_bounds(&candidate);
                    if (x > 0 || y > 0)
                        && let Some(_) = biv_divrem(field, remaining, &candidate)?
                    {
                        let degree = x + y;
                        let replace = best.as_ref().map_or(true, |(current, current_degree)| {
                            degree < *current_degree
                                || (degree == *current_degree
                                    && compare_biv(&candidate, current) == Ordering::Less)
                        });
                        if replace {
                            best = Some((candidate, degree));
                        }
                    }
                }
            }
        }
        // Advance the mixed-radix counter.
        let mut index = 0;
        loop {
            if index == counts.len() {
                return Some(best.map(|(factor, _)| factor));
            }
            counts[index] += 1;
            if counts[index] <= factors[index].1 {
                break;
            }
            counts[index] = 0;
            index += 1;
        }
    }
}

fn kronecker_encode(field: &Field, biv: &Biv, d: usize) -> Option<Poly> {
    let (n, m) = biv_bounds(biv);
    let mut out = vec![field.zero(); n + m * d + 1];
    for (x_power, row) in biv.iter().enumerate() {
        for (y_power, coefficient) in row.iter().enumerate() {
            if field.is_zero(coefficient) {
                continue;
            }
            let exponent = x_power + y_power * d;
            if exponent >= out.len() {
                return None;
            }
            out[exponent] = coefficient.clone();
        }
    }
    Some(berlekamp::trim_poly(field, out))
}

fn decode_kronecker(field: &Field, polynomial: &Poly, d: usize, m: usize) -> Option<Biv> {
    if d == 0 {
        return None;
    }
    let n = d - 1;
    let mut out = vec![vec![field.zero(); m + 1]; n + 1];
    for (exponent, coefficient) in polynomial.iter().enumerate() {
        if field.is_zero(coefficient) {
            continue;
        }
        let x_power = exponent % d;
        let y_power = exponent / d;
        if y_power > m {
            return None;
        }
        out[x_power][y_power] = coefficient.clone();
    }
    Some(trim_biv(out))
}

fn biv_bounds(biv: &Biv) -> (usize, usize) {
    let x = biv.len().saturating_sub(1);
    let y = biv.iter().map(Vec::len).max().unwrap_or(0).saturating_sub(1);
    (x, y)
}

fn normalize_biv(field: &Field, biv: &Biv) -> Option<Biv> {
    let (_, _, leading) = biv_leading(biv)?;
    let inverse = field.inv(&leading)?;
    biv_scale(field, biv, &inverse)
}

fn biv_from_sparse(field: &Field, polynomial: &SparsePoly, x: &str, y: &str) -> Option<Biv> {
    let terms = polynomial.bivariate_coeffs(x, y)?;
    let x_degree = terms.iter().map(|(x, _, _)| *x).max().unwrap_or(0);
    let y_degree = terms.iter().map(|(_, y, _)| *y).max().unwrap_or(0);
    let mut out = vec![vec![field.zero(); usize::try_from(y_degree).ok()? + 1];
        usize::try_from(x_degree).ok()? + 1];
    for (x_power, y_power, coefficient) in terms {
        let element = berlekamp::element_from_coeff(field, &coefficient)?;
        if !field.is_zero(&element) {
            out[usize::try_from(x_power).ok()?][usize::try_from(y_power).ok()?] = element;
        }
    }
    Some(trim_biv(out))
}

fn biv_to_sparse(field: &Field, biv: &Biv, x: &str, y: &str) -> Option<SparsePoly> {
    let mut terms = Vec::new();
    for (x_power, row) in biv.iter().enumerate() {
        for (y_power, element) in row.iter().enumerate() {
            if field.is_zero(element) {
                continue;
            }
            terms.push((
                u32::try_from(x_power).ok()?,
                u32::try_from(y_power).ok()?,
                coeff_from_element(field, element)?,
            ));
        }
    }
    SparsePoly::from_bivariate_terms(x, y, &terms)
}

fn coeff_from_element(field: &Field, element: &Elem) -> Option<Coeff> {
    if field.degree == 1 {
        return Some(Coeff::Rational(Rat::from_int(element[0])));
    }
    let variable = field.root_variable.clone()?;
    let modulus = field.modulus.iter().map(|value| Rat::from_int(*value)).collect();
    let poly = element.iter().map(|value| Rat::from_int(*value)).collect();
    Some(Coeff::Adjunct {
        modulus,
        variable,
        poly,
    })
}

fn element_to_term(field: &Field, element: &Elem) -> Option<Term> {
    if field.degree == 1 {
        return Some(Term::Num(Value::from_int(element[0])));
    }
    let variable = field.root_variable.clone().unwrap_or_else(|| "x".to_owned());
    berlekamp::poly_to_term(field, &vec![element.clone()], &variable)
}

fn trim_biv(mut biv: Biv) -> Biv {
    while biv.last().is_some_and(|row| row.is_empty() || row.iter().all(is_zero_elem)) {
        biv.pop();
    }
    if biv.is_empty() {
        return biv;
    }
    let width = biv
        .iter()
        .filter_map(|row| row.iter().rposition(|value| !is_zero_elem(value)))
        .max()
        .map_or(0, |index| index + 1);
    for row in &mut biv {
        row.truncate(width);
    }
    biv
}

fn is_zero_elem(element: &Elem) -> bool {
    element.iter().all(|coefficient| *coefficient == 0)
}

fn biv_one(field: &Field) -> Biv {
    vec![vec![field.one()]]
}

fn biv_scale(field: &Field, biv: &Biv, scalar: &Elem) -> Option<Biv> {
    let mut out = Vec::with_capacity(biv.len());
    for row in biv {
        let mut scaled = Vec::with_capacity(row.len());
        for element in row {
            scaled.push(field.mul(element, scalar)?);
        }
        out.push(scaled);
    }
    Some(trim_biv(out))
}

fn biv_mul(field: &Field, left: &Biv, right: &Biv) -> Option<Biv> {
    if left.is_empty() || right.is_empty() {
        return Some(Vec::new());
    }
    let left_width = left.iter().map(Vec::len).max().unwrap_or(0);
    let right_width = right.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = vec![
        vec![field.zero(); left_width + right_width];
        left.len() + right.len()
    ];
    for (i, left_row) in left.iter().enumerate() {
        for (j, left_element) in left_row.iter().enumerate() {
            if field.is_zero(left_element) {
                continue;
            }
            for (k, right_row) in right.iter().enumerate() {
                for (l, right_element) in right_row.iter().enumerate() {
                    if field.is_zero(right_element) {
                        continue;
                    }
                    let product = field.mul(left_element, right_element)?;
                    out[i + k][j + l] = field.add(&out[i + k][j + l], &product)?;
                }
            }
        }
    }
    Some(trim_biv(out))
}

fn biv_leading(biv: &Biv) -> Option<(usize, usize, Elem)> {
    let mut best: Option<(usize, usize, &Elem)> = None;
    for (x_power, row) in biv.iter().enumerate() {
        for (y_power, element) in row.iter().enumerate() {
            if is_zero_elem(element) {
                continue;
            }
            let replace = match best {
                None => true,
                Some((best_x, best_y, _)) => {
                    let total = x_power + y_power;
                    let best_total = best_x + best_y;
                    total > best_total
                        || (total == best_total && x_power > best_x)
                        || (total == best_total && x_power == best_x && y_power > best_y)
                }
            };
            if replace {
                best = Some((x_power, y_power, element));
            }
        }
    }
    best.map(|(x, y, element)| (x, y, element.clone()))
}

fn biv_scalar_ratio(field: &Field, target: &Biv, product: &Biv) -> Option<Elem> {
    let width = target.iter().map(Vec::len).max().unwrap_or(0);
    let height = target.len().max(product.len());
    let width = width.max(product.iter().map(Vec::len).max().unwrap_or(0));
    let mut ratio: Option<Elem> = None;
    for x in 0..height {
        for y in 0..width {
            let target_coefficient = target
                .get(x)
                .and_then(|row| row.get(y))
                .cloned()
                .unwrap_or_else(|| field.zero());
            let product_coefficient = product
                .get(x)
                .and_then(|row| row.get(y))
                .cloned()
                .unwrap_or_else(|| field.zero());
            match &ratio {
                None => {
                    if !field.is_zero(&product_coefficient) {
                        ratio = Some(field.mul(
                            &target_coefficient,
                            &field.inv(&product_coefficient)?,
                        )?);
                    }
                }
                Some(value) => {
                    let expected = field.mul(value, &product_coefficient)?;
                    if !field.is_zero(&field.sub(&expected, &target_coefficient)?) {
                        return None;
                    }
                }
            }
        }
    }
    ratio
}

fn compare_biv(left: &Biv, right: &Biv) -> Ordering {
    let key = |biv: &Biv| -> (usize, usize, Biv) {
        let (x, y) = biv_bounds(biv);
        (x, y, biv.clone())
    };
    key(left).cmp(&key(right))
}

// ---------------------------------------------------------------------------
// Rational functions in y over GF(q)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Frac {
    num: Poly,
    den: Poly,
}

fn frac_from_poly(field: &Field, polynomial: Poly) -> Option<Frac> {
    frac_normalize(field, polynomial, vec![field.one()])
}

fn frac_zero(field: &Field) -> Frac {
    Frac {
        num: Vec::new(),
        den: vec![field.one()],
    }
}

fn frac_normalize(field: &Field, num: Poly, den: Poly) -> Option<Frac> {
    let num = berlekamp::trim_poly(field, num);
    let den = berlekamp::trim_poly(field, den);
    if den.is_empty() {
        return None;
    }
    if num.is_empty() {
        return Some(frac_zero(field));
    }
    let gcd = berlekamp::poly_gcd(field, &num, &den)?;
    let (num, num_remainder) = berlekamp::poly_divrem(field, &num, &gcd)?;
    if !num_remainder.is_empty() {
        return None;
    }
    let (den, den_remainder) = berlekamp::poly_divrem(field, &den, &gcd)?;
    if !den_remainder.is_empty() {
        return None;
    }
    let inverse = field.inv(den.last()?)?;
    Some(Frac {
        num: berlekamp::poly_scale(field, &num, &inverse)?,
        den: berlekamp::poly_scale(field, &den, &inverse)?,
    })
}

fn frac_is_zero(field: &Field, value: &Frac) -> bool {
    value.num.is_empty() || value.num.iter().all(|coefficient| field.is_zero(coefficient))
}

fn frac_add(field: &Field, left: &Frac, right: &Frac) -> Option<Frac> {
    let left_num = berlekamp::poly_mul(field, &left.num, &right.den)?;
    let right_num = berlekamp::poly_mul(field, &right.num, &left.den)?;
    let num = berlekamp::poly_add(field, &left_num, &right_num)?;
    let den = berlekamp::poly_mul(field, &left.den, &right.den)?;
    frac_normalize(field, num, den)
}

fn frac_neg(field: &Field, value: &Frac) -> Option<Frac> {
    let num = value
        .num
        .iter()
        .map(|coefficient| field.neg(coefficient))
        .collect::<Option<Vec<_>>>()?;
    Some(Frac {
        num,
        den: value.den.clone(),
    })
}

fn frac_sub(field: &Field, left: &Frac, right: &Frac) -> Option<Frac> {
    frac_add(field, left, &frac_neg(field, right)?)
}

fn frac_mul(field: &Field, left: &Frac, right: &Frac) -> Option<Frac> {
    let num = berlekamp::poly_mul(field, &left.num, &right.num)?;
    let den = berlekamp::poly_mul(field, &left.den, &right.den)?;
    frac_normalize(field, num, den)
}

fn frac_inverse(field: &Field, value: &Frac) -> Option<Frac> {
    if frac_is_zero(field, value) {
        return None;
    }
    frac_normalize(field, value.den.clone(), value.num.clone())
}

// ---------------------------------------------------------------------------
// Univariate polynomials over GF(q)(y)
// ---------------------------------------------------------------------------

type XPoly = Vec<Frac>;

fn xp_trim(field: &Field, mut polynomial: XPoly) -> XPoly {
    while polynomial
        .last()
        .is_some_and(|coefficient| frac_is_zero(field, coefficient))
    {
        polynomial.pop();
    }
    polynomial
}

fn xp_divrem(field: &Field, dividend: &XPoly, divisor: &XPoly) -> Option<(XPoly, XPoly)> {
    let divisor = xp_trim(field, divisor.clone());
    if divisor.is_empty() {
        return None;
    }
    let mut remainder = xp_trim(field, dividend.clone());
    if remainder.is_empty() {
        return Some((Vec::new(), Vec::new()));
    }
    let leading_inverse = frac_inverse(field, divisor.last()?)?;
    let mut quotient = vec![
        frac_zero(field);
        remainder.len().saturating_sub(divisor.len()) + 1
    ];
    while remainder.len() >= divisor.len() {
        let shift = remainder.len() - divisor.len();
        let coefficient = frac_mul(field, remainder.last()?, &leading_inverse)?;
        quotient[shift] = coefficient.clone();
        for (index, value) in divisor.iter().enumerate() {
            let product = frac_mul(field, &coefficient, value)?;
            remainder[index + shift] = frac_sub(field, &remainder[index + shift], &product)?;
        }
        remainder = xp_trim(field, remainder);
    }
    Some((xp_trim(field, quotient), remainder))
}

fn biv_to_xpoly(field: &Field, biv: &Biv) -> Option<XPoly> {
    let mut out = Vec::with_capacity(biv.len());
    for row in biv {
        out.push(frac_from_poly(field, row.clone())?);
    }
    Some(xp_trim(field, out))
}

fn xpoly_to_biv(field: &Field, polynomial: &XPoly) -> Option<Biv> {
    let mut rows = Vec::with_capacity(polynomial.len());
    for coefficient in polynomial {
        if coefficient.den.len() != 1 {
            return None;
        }
        let inverse = field.inv(&coefficient.den[0])?;
        let row = coefficient
            .num
            .iter()
            .map(|value| field.mul(value, &inverse))
            .collect::<Option<Vec<_>>>()?;
        rows.push(berlekamp::trim_poly(field, row));
    }
    Some(trim_biv(rows))
}

/// Exact division in `K[x, y]`. The outer `None` is an arithmetic error; the
/// inner `None` means the division leaves a remainder or a rational quotient.
fn biv_divrem(field: &Field, dividend: &Biv, divisor: &Biv) -> Option<Option<Biv>> {
    let dividend = biv_to_xpoly(field, dividend)?;
    let divisor = biv_to_xpoly(field, divisor)?;
    let (quotient, remainder) = xp_divrem(field, &dividend, &divisor)?;
    if !xp_trim(field, remainder).is_empty() {
        return Some(None);
    }
    Some(xpoly_to_biv(field, &quotient))
}

// ---------------------------------------------------------------------------
// evala(Factors(...))
// ---------------------------------------------------------------------------

/// `evala(Factors(a[, K]))`. The conservative implementation handles the
/// documented quadratic cases: a quadratic in one variable whose discriminant
/// is a square in the extension generated by a quadratic `RootOf`.
pub fn evala_command(args: &[Term]) -> Option<Term> {
    let (argument, extension) = match args {
        [argument] => (argument, None),
        [argument, extension] => (argument, Some(extension)),
        _ => return None,
    };
    let extension = extension?;
    let extension = root_of_parts(extension)?;

    for variable in factor::free_variables(argument) {
        if let Some(result) = quadratic_over_extension(argument, &variable, &extension) {
            return Some(result);
        }
    }
    None
}

struct QuadraticExtension {
    /// `K^2 = radicand`.
    radicand: Term,
    /// The original `RootOf(...)` term, used as the square root symbol.
    root: Term,
}

/// Reads a `RootOf(t^2 + c, t)` whose linear coefficient vanishes and returns
/// its radicand `-c`. The constant `c` may itself be symbolic, as in the
/// function field `RootOf(y^2 - x, y)`.
fn root_of_parts(term: &Term) -> Option<QuadraticExtension> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "RootOf" || !matches!(args.len(), 1 | 2) {
        return None;
    }
    let variable = match args.as_slice() {
        [_, Term::Var(variable)] => variable.clone(),
        [polynomial] => {
            let variables = factor::free_variables(polynomial);
            match variables.as_slice() {
                [variable] => variable.clone(),
                _ => return None,
            }
        }
        _ => return None,
    };
    let coefficients = coefficients_term(&args[0], &variable)?;
    if coefficients.len() != 3 {
        return None;
    }
    if !is_zero_term(&coefficients[1]) {
        return None;
    }
    let radicand = identity::simplify(&Term::Op(OpKind::Neg, vec![coefficients[0].clone()]));
    Some(QuadraticExtension {
        radicand,
        root: term.clone(),
    })
}

fn quadratic_over_extension(
    argument: &Term,
    variable: &str,
    extension: &QuadraticExtension,
) -> Option<Term> {
    let coefficients = coefficients_term(argument, variable)?;
    if coefficients.len() != 3 {
        return None;
    }
    let constant = coefficients.first()?.clone();
    let linear = coefficients.get(1)?.clone();
    let quadratic = coefficients.get(2)?.clone();
    if is_zero_term(&quadratic) {
        return None;
    }

    let discriminant = identity::simplify(&Term::Op(
        OpKind::Sub,
        vec![
            Term::Op(OpKind::Pow, vec![linear.clone(), Term::Num(Value::from_int(2))]),
            Term::Op(
                OpKind::Mul,
                vec![
                    Term::Num(Value::from_int(4)),
                    quadratic.clone(),
                    constant.clone(),
                ],
            ),
        ],
    ));
    let square_root = square_root_in_extension(&discriminant, extension)?;
    let denominator = identity::simplify(&Term::Op(
        OpKind::Mul,
        vec![Term::Num(Value::from_int(2)), quadratic.clone()],
    ));

    let plus = normal::normal(&Term::Op(
        OpKind::Div,
        vec![
            Term::Op(OpKind::Sub, vec![square_root.clone(), linear.clone()]),
            denominator.clone(),
        ],
    ));
    let minus = normal::normal(&Term::Op(
        OpKind::Div,
        vec![
            Term::Op(
                OpKind::Sub,
                vec![Term::Op(OpKind::Neg, vec![square_root]), linear],
            ),
            denominator,
        ],
    ));

    let first = linear_factor(variable, &plus);
    let second = linear_factor(variable, &minus);
    Some(factors_result(
        identity::simplify(&quadratic),
        vec![(first, 1), (second, 1)],
    ))
}

/// A square root of `value` in `Q(...)[K]`, where `K^2 = radicand`. Only the
/// square-factor case `value = radicand * r^2` with a rational or symbolic
/// square factor `r^2` is recognised.
fn square_root_in_extension(value: &Term, extension: &QuadraticExtension) -> Option<Term> {
    if is_zero_term(value) {
        return Some(Term::Num(Value::from_int(0)));
    }
    let quotient = normal::normal(&Term::Op(
        OpKind::Div,
        vec![value.clone(), extension.radicand.clone()],
    ));
    // `identity::simplify` leaves `sqrt(4)` as written, so run the option-based
    // simplifier with the `sqrt` option to evaluate rational square roots.
    let candidate = simplify_options::simplify(
        &Term::Call("sqrt".to_owned(), vec![quotient]),
        &Options {
            sqrt: true,
            ..Options::default()
        },
    );
    if contains_root_of(&candidate) || contains_call(&candidate, "sqrt") {
        return None;
    }
    Some(identity::simplify(&Term::Op(
        OpKind::Mul,
        vec![candidate, extension.root.clone()],
    )))
}

fn linear_factor(variable: &str, root: &Term) -> Term {
    if is_zero_term(root) {
        return Term::Var(variable.to_owned());
    }
    let (positive, magnitude) = split_sign(root.clone());
    let base = Term::Var(variable.to_owned());
    if positive {
        Term::Op(OpKind::Sub, vec![base, magnitude])
    } else {
        Term::Op(OpKind::Add, vec![base, magnitude])
    }
}

/// Splits a leading minus sign off a term so a linear factor never prints as
/// `x--...`. The sign may sit on a negation, a negative number, or any factor
/// of a product or quotient.
fn split_sign(term: Term) -> (bool, Term) {
    match term {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let inner = args.into_iter().next().unwrap_or(Term::Num(Value::from_int(0)));
            (false, inner)
        }
        Term::Num(Value::Exact(value)) if value.num < 0 => {
            let magnitude = value.neg().unwrap_or(value);
            (false, Term::Num(Value::Exact(magnitude)))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let mut iterator = args.into_iter();
            let numerator = iterator.next().unwrap_or(Term::Num(Value::from_int(0)));
            let denominator = iterator.next().unwrap_or(Term::Num(Value::from_int(1)));
            let (numerator_positive, numerator) = split_sign(numerator);
            let (denominator_positive, denominator) = split_sign(denominator);
            (
                numerator_positive == denominator_positive,
                Term::Op(OpKind::Div, vec![numerator, denominator]),
            )
        }
        Term::Op(OpKind::Mul, args) => {
            let mut positive = true;
            let mut factors = Vec::with_capacity(args.len());
            for factor in args {
                let (factor_positive, magnitude) = split_sign(factor);
                if !factor_positive {
                    positive = !positive;
                }
                factors.push(magnitude);
            }
            (positive, Term::Op(OpKind::Mul, factors))
        }
        // Evaluation wrappers such as `expand(...)` keep their inner sign.
        Term::Call(name, args) if args.len() == 1 => {
            let inner = args.into_iter().next().unwrap_or(Term::Num(Value::from_int(0)));
            let (positive, magnitude) = split_sign(inner);
            (positive, Term::Call(name, vec![magnitude]))
        }
        other => (true, other),
    }
}

fn is_zero_term(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 0)
}

fn contains_root_of(term: &Term) -> bool {
    match term {
        Term::Call(name, args) => name == "RootOf" || args.iter().any(contains_root_of),
        Term::Op(_, args) => args.iter().any(contains_root_of),
        _ => false,
    }
}

fn contains_call(term: &Term, target: &str) -> bool {
    match term {
        Term::Call(name, args) => name == target || args.iter().any(|arg| contains_call(arg, target)),
        Term::Op(_, args) => args.iter().any(|arg| contains_call(arg, target)),
        _ => false,
    }
}
