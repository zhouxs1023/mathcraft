//! Maple's `realroot`: isolating intervals for real polynomial roots.
//!
//! ```text
//! realroot(x^2-2)                 -> [[-23/16, -11/8], [11/8, 23/16]]
//! realroot(x^3+37*x-21, 1/100)    -> [[9/16, 73/128]]
//! ```
//!
//! The command returns one interval per real root, sorted in ascending order.
//! An exact rational root is returned as a point interval `[r, r]`; every
//! other root gets an open interval `[a, b]` with `a < b`. All endpoints are
//! binary rationals, as Maple requires.
//!
//! The algorithm is the classical Descartes/Vincent-Akritas bisection. The
//! input is made squarefree, rational roots are split off exactly, and the
//! remaining roots are isolated on a dyadic grid using Descartes' rule of
//! signs. `widthgoal` bounds the width of the intervals; when it is omitted,
//! or larger than the convenient default, the default width is used.

use std::cmp::Ordering;

use bigdecimal::Zero;
use bigdecimal::num_bigint::{BigInt, Sign};

use crate::symbolic::expand;
use crate::symbolic::factor::{coefficients, free_variables, poly_divmod, poly_scale, trim};
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// Cap on the number of isolation steps, so a pathological input cannot spin.
const MAX_STEPS: usize = 1_000_000;
/// Largest coefficient for which the rational-root theorem is enumerated.
const MAX_ROOT_COEFFICIENT: u128 = 1_000_000_000;
/// Cap on candidate rational roots, counting both signs.
const MAX_ROOT_CANDIDATES: usize = 100_000;

/// Dispatches `realroot(poly)` and `realroot(poly, widthgoal)`.
pub fn command(children: &[Term]) -> Option<Term> {
    match children {
        [polynomial] => Some(realroot(polynomial, None)),
        [polynomial, widthgoal] => Some(realroot(polynomial, Some(widthgoal))),
        _ => None,
    }
}

fn realroot(term: &Term, widthgoal: Option<&Term>) -> Term {
    match intervals(term, widthgoal) {
        Ok(result) => intervals_term(&result),
        Err(message) => error_term(&message),
    }
}

fn intervals(term: &Term, widthgoal: Option<&Term>) -> Result<Vec<(Rat, Rat)>, String> {
    let expanded = expand::expanded(term).unwrap_or(term);
    let variables = free_variables(expanded);
    if variables.len() > 1 {
        return Err("realroot: polynomial must be univariate".to_owned());
    }
    let Some(variable) = variables.first() else {
        // A constant polynomial has no roots, unless it is the zero polynomial,
        // which has infinitely many.
        let value = collapse(expanded).ok().flatten();
        return match value {
            Some(value) if value.is_zero() => {
                Err("realroot: polynomial must not be zero".to_owned())
            }
            Some(_) => Ok(Vec::new()),
            None => Err("realroot: argument should be a polynomial".to_owned()),
        };
    };

    let polynomial = coefficients(expanded, variable)
        .ok_or_else(|| "realroot: argument should be a polynomial".to_owned())?;
    let polynomial = trim(polynomial);
    if polynomial.len() == 1 {
        return if polynomial[0].num == 0 {
            Err("realroot: polynomial must not be zero".to_owned())
        } else {
            Ok(Vec::new())
        };
    }

    // The default width is `B / 2^(2n+2)`, where `B` is the power-of-two
    // Cauchy bound and `n` is the input degree. `widthgoal` only refines it.
    let degree = polynomial.len() - 1;
    let bound = power_of_two_ceiling(cauchy_bound(&polynomial).ok_or_else(overflow)?)
        .ok_or_else(overflow)?;
    let mut target = bound;
    let precision = degree
        .checked_mul(2)
        .and_then(|value| value.checked_add(2))
        .ok_or_else(overflow)?;
    for _ in 0..precision {
        target = target.div(Rat::from_int(2)).ok_or_else(overflow)?;
    }
    if let Some(goal) = widthgoal {
        let goal = positive_rational(goal)?;
        if rat_cmp(goal, target) == Ordering::Less {
            target = goal;
        }
    }

    // Work with the squarefree part, so every root is simple and Descartes'
    // rule of signs counts roots without multiplicity.
    let derivative = derivative(&polynomial).ok_or_else(overflow)?;
    let gcd = poly_gcd(&polynomial, &derivative).ok_or_else(overflow)?;
    let (mut squarefree, remainder) = poly_divmod(&polynomial, &gcd).ok_or_else(overflow)?;
    if !is_zero(&remainder) {
        return Err("realroot: failed to compute the squarefree part".to_owned());
    }
    squarefree = trim(squarefree);

    // Split off exact rational roots. The zero root is special because it makes
    // the constant coefficient vanish.
    let mut exact: Vec<Rat> = Vec::new();
    if squarefree.first().is_some_and(|value| value.num == 0) {
        exact.push(Rat::from_int(0));
        squarefree = trim(squarefree[1..].to_vec());
    }
    let mut rational = Vec::new();
    if squarefree.len() > 1
        && let Some(integers) = integer_coefficients(&squarefree)
    {
        rational = rational_roots(&integers);
    }
    for root in &rational {
        let divisor = [root.neg().ok_or_else(overflow)?, Rat::from_int(1)];
        let (quotient, remainder) = poly_divmod(&squarefree, &divisor).ok_or_else(overflow)?;
        if !is_zero(&remainder) {
            return Err("realroot: failed to split off a rational root".to_owned());
        }
        squarefree = trim(quotient);
    }
    exact.extend(rational);

    // A leftover linear factor is exact even when the rational-root search was
    // skipped for large coefficients.
    if squarefree.len() == 2 {
        let root = squarefree[0]
            .neg()
            .and_then(|constant| constant.div(squarefree[1]))
            .ok_or_else(overflow)?;
        exact.push(root);
        squarefree = vec![Rat::from_int(1)];
    }

    if let Some(normalized) = primitive_integer(&squarefree) {
        squarefree = normalized;
    }

    let (integer, _) = integer_coefficients_big(&squarefree).ok_or_else(overflow)?;
    let mut isolator = Isolator {
        polynomial: integer,
        target,
        out: Vec::new(),
        steps: 0,
    };
    let lower = bound.neg().ok_or_else(overflow)?;
    isolator.isolate(lower, bound)?;

    let mut result: Vec<(Rat, Rat)> = exact
        .into_iter()
        .map(|root| (root, root))
        .chain(isolator.out)
        .collect();
    result.sort_by(|left, right| rat_cmp(left.0, right.0).then_with(|| rat_cmp(left.1, right.1)));
    Ok(result)
}

// ---------------------------------------------------------------------------
// Isolation
// ---------------------------------------------------------------------------

struct Isolator {
    polynomial: Vec<BigInt>,
    target: Rat,
    out: Vec<(Rat, Rat)>,
    steps: usize,
}

impl Isolator {
    fn isolate(&mut self, lower: Rat, upper: Rat) -> Result<(), String> {
        self.step()?;
        let variations = variations_on_open(&self.polynomial, lower, upper).ok_or_else(overflow)?;
        if variations == 0 {
            return Ok(());
        }
        if variations == 1 {
            return self.narrow(lower, upper);
        }

        let middle = midpoint(lower, upper).ok_or_else(overflow)?;
        if scaled_value(&self.polynomial, middle).is_zero() {
            self.out.push((middle, middle));
        }
        self.isolate(lower, middle)?;
        self.isolate(middle, upper)
    }

    /// Narrows an interval known to contain exactly one root.
    fn narrow(&mut self, mut lower: Rat, mut upper: Rat) -> Result<(), String> {
        loop {
            self.step()?;
            let width = upper.sub(lower).ok_or_else(overflow)?;
            if rat_cmp(width, self.target) != Ordering::Greater {
                self.out.push((lower, upper));
                return Ok(());
            }
            let middle = midpoint(lower, upper).ok_or_else(overflow)?;
            if scaled_value(&self.polynomial, middle).is_zero() {
                self.out.push((middle, middle));
                return Ok(());
            }
            let left = variations_on_open(&self.polynomial, lower, middle).ok_or_else(overflow)?;
            if left == 1 {
                upper = middle;
            } else {
                lower = middle;
            }
        }
    }

    fn step(&mut self) -> Result<(), String> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err("realroot: too many isolation steps".to_owned());
        }
        Ok(())
    }
}

/// Descartes' rule of signs on `(lower, upper)`: the number of sign variations
/// of `(1+t)^n P((lower + upper*t)/(1+t))` bounds the roots inside the open
/// interval and has the same parity.
///
/// The transform is evaluated over arbitrary-precision integers. Writing the
/// dyadic endpoints as `A/D` and `B/D`, and clearing the polynomial's
/// denominators with the positive factor `L`, the sign variations of
///
/// ```text
/// R(t) = sum_i I_i (A + B t)^i (D + D t)^(n-i)
/// ```
///
/// are the same as those of the Möbius transform. This avoids the huge binary
/// denominators that an exact rational transform would produce.
fn variations_on_open(polynomial: &[BigInt], lower: Rat, upper: Rat) -> Option<usize> {
    let degree = polynomial.len().checked_sub(1)?;
    let denominator = lcm(lower.den, upper.den)?;
    let a = lower.num.checked_mul(denominator / lower.den)?;
    let b = upper.num.checked_mul(denominator / upper.den)?;
    let linear = [BigInt::from(a), BigInt::from(b)];
    let one_plus_t = [BigInt::from(denominator), BigInt::from(denominator)];
    let mut transformed = vec![BigInt::from(0)];
    for (power, coefficient) in polynomial.iter().enumerate() {
        if coefficient.is_zero() {
            continue;
        }
        let left = big_poly_pow(&linear, power);
        let right = big_poly_pow(&one_plus_t, degree - power);
        let product = big_poly_mul(&left, &right);
        let scaled = big_poly_scale(&product, coefficient);
        transformed = big_poly_add(&transformed, &scaled);
    }
    Some(big_sign_variations(&transformed))
}

fn big_sign_variations(polynomial: &[BigInt]) -> usize {
    let mut previous = 0i8;
    let mut variations = 0;
    for coefficient in polynomial.iter().rev() {
        let sign = match coefficient.sign() {
            Sign::Minus => -1,
            Sign::NoSign => 0,
            Sign::Plus => 1,
        };
        if sign == 0 {
            continue;
        }
        if previous != 0 && sign != previous {
            variations += 1;
        }
        previous = sign;
    }
    variations
}

fn big_poly_add(left: &[BigInt], right: &[BigInt]) -> Vec<BigInt> {
    let length = left.len().max(right.len());
    let mut out = Vec::with_capacity(length);
    for index in 0..length {
        let left_value = left.get(index).cloned().unwrap_or_else(|| BigInt::from(0));
        let right_value = right.get(index).cloned().unwrap_or_else(|| BigInt::from(0));
        out.push(left_value + right_value);
    }
    out
}

fn big_poly_scale(polynomial: &[BigInt], scale: &BigInt) -> Vec<BigInt> {
    polynomial.iter().map(|value| value * scale).collect()
}

fn big_poly_mul(left: &[BigInt], right: &[BigInt]) -> Vec<BigInt> {
    if left.is_empty() || right.is_empty() {
        return vec![BigInt::from(0)];
    }
    let mut out = vec![BigInt::from(0); left.len() + right.len() - 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            out[i + j] = &out[i + j] + a * b;
        }
    }
    out
}

fn big_poly_pow(base: &[BigInt], mut exponent: usize) -> Vec<BigInt> {
    let mut result = vec![BigInt::from(1)];
    let mut factor = base.to_vec();
    while exponent > 0 {
        if exponent % 2 == 1 {
            result = big_poly_mul(&result, &factor);
        }
        exponent /= 2;
        if exponent > 0 {
            factor = big_poly_mul(&factor, &factor);
        }
    }
    result
}

/// `P(value) * value.den^degree`, with the denominator positive, so the sign
/// and the zero test match `P(value)` exactly.
fn scaled_value(polynomial: &[BigInt], value: Rat) -> BigInt {
    let numerator = BigInt::from(value.num);
    let denominator = BigInt::from(value.den);
    let mut result = BigInt::from(0);
    let mut denominator_power = BigInt::from(1);
    for coefficient in polynomial.iter().rev() {
        result = result * &numerator + coefficient * &denominator_power;
        denominator_power *= &denominator;
    }
    result
}

// ---------------------------------------------------------------------------
// Exact rational roots
// ---------------------------------------------------------------------------

fn rational_roots(integers: &[i128]) -> Vec<Rat> {
    let Some(constant) = integers.first().copied() else {
        return Vec::new();
    };
    let Some(leading) = integers.last().copied() else {
        return Vec::new();
    };
    if constant == 0 || leading == 0 {
        return Vec::new();
    }
    let constant = constant.unsigned_abs();
    let leading = leading.unsigned_abs();
    if constant > MAX_ROOT_COEFFICIENT || leading > MAX_ROOT_COEFFICIENT {
        return Vec::new();
    }
    let numerators = divisors(constant);
    let denominators = divisors(leading);
    if numerators
        .len()
        .saturating_mul(denominators.len())
        .saturating_mul(2)
        > MAX_ROOT_CANDIDATES
    {
        return Vec::new();
    }

    let mut roots = Vec::new();
    for &numerator in &numerators {
        let Ok(numerator) = i128::try_from(numerator) else {
            continue;
        };
        for &denominator in &denominators {
            let Ok(denominator) = i128::try_from(denominator) else {
                continue;
            };
            for sign in [1i128, -1] {
                let Some(candidate) = Rat::new(sign * numerator, denominator) else {
                    continue;
                };
                if roots.contains(&candidate) {
                    continue;
                }
                if evaluate_integer_polynomial(integers, candidate)
                    .is_some_and(|value| value.num == 0)
                {
                    roots.push(candidate);
                }
            }
        }
    }
    roots
}

fn evaluate_integer_polynomial(integers: &[i128], value: Rat) -> Option<Rat> {
    let mut result = Rat::from_int(0);
    for &coefficient in integers.iter().rev() {
        result = result.mul(value)?.add(Rat::from_int(coefficient))?;
    }
    Some(result)
}

fn divisors(value: u128) -> Vec<u128> {
    if value == 0 {
        return vec![1];
    }
    let mut out = Vec::new();
    let mut candidate = 1u128;
    while let Some(square) = candidate.checked_mul(candidate) {
        if square > value {
            break;
        }
        if value % candidate == 0 {
            out.push(candidate);
            let other = value / candidate;
            if other != candidate {
                out.push(other);
            }
        }
        candidate += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Polynomial helpers
// ---------------------------------------------------------------------------

fn derivative(polynomial: &[Rat]) -> Option<Vec<Rat>> {
    if polynomial.len() <= 1 {
        return Some(vec![Rat::from_int(0)]);
    }
    let mut out = Vec::with_capacity(polynomial.len() - 1);
    for (power, coefficient) in polynomial.iter().enumerate().skip(1) {
        out.push(coefficient.mul(Rat::from_int(power as i128))?);
    }
    Some(trim(out))
}

fn poly_gcd(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>> {
    let mut left = trim(left.to_vec());
    let mut right = trim(right.to_vec());
    while !is_zero(&right) {
        let (_, remainder) = poly_divmod(&left, &right)?;
        left = right;
        right = trim(remainder);
    }
    if is_zero(&left) {
        return Some(vec![Rat::from_int(0)]);
    }
    let leading = *left.last()?;
    poly_scale(&left, Rat::from_int(1).div(leading)?)
}

fn is_zero(polynomial: &[Rat]) -> bool {
    polynomial.iter().all(|value| value.num == 0)
}

fn midpoint(lower: Rat, upper: Rat) -> Option<Rat> {
    lower.add(upper)?.div(Rat::from_int(2))
}

// ---------------------------------------------------------------------------
// Bounds and normalization
// ---------------------------------------------------------------------------

fn cauchy_bound(polynomial: &[Rat]) -> Option<Rat> {
    let leading = absolute(*polynomial.last()?)?;
    let mut largest = Rat::from_int(0);
    for coefficient in &polynomial[..polynomial.len().checked_sub(1)?] {
        let ratio = absolute(*coefficient)?.div(leading)?;
        if rat_cmp(ratio, largest) == Ordering::Greater {
            largest = ratio;
        }
    }
    largest.add(Rat::from_int(1))
}

fn power_of_two_ceiling(value: Rat) -> Option<Rat> {
    let mut power = Rat::from_int(1);
    while rat_cmp(power, value) == Ordering::Less {
        power = power.mul(Rat::from_int(2))?;
    }
    Some(power)
}

fn absolute(value: Rat) -> Option<Rat> {
    if value.num < 0 {
        value.neg()
    } else {
        Some(value)
    }
}

fn integer_coefficients(polynomial: &[Rat]) -> Option<Vec<i128>> {
    let mut common: i128 = 1;
    for coefficient in polynomial {
        let divisor = Rat::gcd(common.unsigned_abs(), coefficient.den.unsigned_abs()) as i128;
        common = common.checked_div(divisor)?.checked_mul(coefficient.den)?;
    }
    let mut integers = Vec::with_capacity(polynomial.len());
    for coefficient in polynomial {
        let factor = common.checked_div(coefficient.den)?;
        integers.push(coefficient.num.checked_mul(factor)?);
    }
    if integers.last().is_some_and(|leading| *leading < 0) {
        for value in &mut integers {
            *value = value.checked_neg()?;
        }
    }
    Some(integers)
}

/// Clears denominators into arbitrary-precision integers. The returned scale
/// is the positive common denominator, so dividing the integers by it restores
/// the polynomial.
fn integer_coefficients_big(polynomial: &[Rat]) -> Option<(Vec<BigInt>, BigInt)> {
    let mut common: i128 = 1;
    for coefficient in polynomial {
        let divisor = Rat::gcd(common.unsigned_abs(), coefficient.den.unsigned_abs()) as i128;
        common = common.checked_div(divisor)?.checked_mul(coefficient.den)?;
    }
    let mut integers = Vec::with_capacity(polynomial.len());
    for coefficient in polynomial {
        let factor = common.checked_div(coefficient.den)?;
        integers.push(BigInt::from(coefficient.num) * BigInt::from(factor));
    }
    Some((integers, BigInt::from(common)))
}

fn lcm(left: i128, right: i128) -> Option<i128> {
    let divisor = Rat::gcd(left.unsigned_abs(), right.unsigned_abs()) as i128;
    left.checked_div(divisor)?.checked_mul(right)
}

fn primitive_integer(polynomial: &[Rat]) -> Option<Vec<Rat>> {
    let integers = integer_coefficients(polynomial)?;
    let mut content: u128 = 0;
    for value in &integers {
        content = Rat::gcd(content, value.unsigned_abs());
    }
    if content <= 1 {
        return Some(integers.into_iter().map(Rat::from_int).collect());
    }
    let content = i128::try_from(content).ok()?;
    integers
        .into_iter()
        .map(|value| value.checked_div(content).map(Rat::from_int))
        .collect()
}

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

fn positive_rational(term: &Term) -> Result<Rat, String> {
    match collapse(term).ok().flatten() {
        Some(Value::Exact(value)) if value.num > 0 => Ok(value),
        _ => Err("realroot: widthgoal should be a positive number".to_owned()),
    }
}

fn intervals_term(intervals: &[(Rat, Rat)]) -> Term {
    let entries = intervals
        .iter()
        .map(|(lower, upper)| {
            Term::Call(
                "list".to_owned(),
                vec![
                    Term::Num(Value::Exact(*lower)),
                    Term::Num(Value::Exact(*upper)),
                ],
            )
        })
        .collect();
    Term::Call("list".to_owned(), entries)
}

fn error_term(message: &str) -> Term {
    Term::Call("__error".to_owned(), vec![Term::Var(message.to_owned())])
}

fn overflow() -> String {
    "realroot: exact arithmetic overflowed".to_owned()
}

fn rat_cmp(left: Rat, right: Rat) -> Ordering {
    match (
        left.num.checked_mul(right.den),
        right.num.checked_mul(left.den),
    ) {
        (Some(left), Some(right)) => left.cmp(&right),
        _ => left
            .to_f64()
            .partial_cmp(&right.to_f64())
            .unwrap_or(Ordering::Equal),
    }
}
