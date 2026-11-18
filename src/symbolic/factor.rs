//! Factoring polynomials over the rationals: `factor`.
//!
//! [`factor`] pulls out the common monomial content, then splits a univariate
//! polynomial at its rational roots. Difference of squares and sum or
//! difference of cubes are recognised directly, so `x^2-y^2` factors even
//! though it has two variables.
//!
//! ```text
//! factor(2*x^2+4*x) -> 2*x*(x+2)
//! factor(x^2-y^2)   -> (x-y)*(x+y)
//! factor(x^3-1)     -> (x-1)*(x^2+x+1)
//! ```

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::{Rat, Value};

/// The largest coefficient we try to split by the rational-root theorem.
const DIVISOR_LIMIT: u128 = 10_000;

/// `factor(p)` — rewrites `p` as a product of factors whose coefficients are
/// integers when possible. A term that is not a polynomial is left alone.
#[must_use]
pub fn factor(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => factor_sum(term),
        Term::Op(op, args) => Term::Op(*op, args.iter().map(factor).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(factor).collect()),
        _ => term.clone(),
    }
}

// ---------------------------------------------------------------------------
// Sums: common factors, then univariate roots, then binomial identities
// ---------------------------------------------------------------------------

/// Factors a sum, trying the cheapest rewrite first.
fn factor_sum(term: &Term) -> Term {
    let mut summands = Vec::new();
    flatten_sum(term, true, &mut summands);
    if summands.is_empty() {
        return term.clone();
    }
    for item in &mut summands {
        let (negative, positive) = strip_sign(&item.1);
        item.0 ^= negative;
        item.1 = positive;
    }
    if let Some((common, reduced)) = common_factor(&summands) {
        let rest = factor(&sum_of(reduced));
        return product(vec![common, rest]);
    }
    if let Some(factored) = factor_univariate(term) {
        return factored;
    }
    if let Some(factored) = factor_square_trinomial(&summands) {
        return factored;
    }
    if let Some(factored) = factor_binomial(&summands) {
        return factored;
    }
    sum_of(summands)
}

/// Splits a numeric sign out of a summand, so `-y^2`, `(-1)*y^2` and `0-y^2`
/// all read as a negative `y^2`.
fn strip_sign(term: &Term) -> (bool, Term) {
    let mut factors = Vec::new();
    flatten_factors(term, &mut factors);
    let mut negative = false;
    let mut kept = Vec::new();
    for factor in &factors {
        strip_factor_sign(factor, &mut negative, &mut kept);
    }
    (negative, product(kept))
}

/// Flattens a nested product into its factors.
fn flatten_factors(term: &Term, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Mul, args) => {
            for arg in args {
                flatten_factors(arg, out);
            }
        }
        _ => out.push(term.clone()),
    }
}

fn strip_factor_sign(factor: &Term, negative: &mut bool, kept: &mut Vec<Term>) {
    match factor {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            if let Some(inner) = args.first() {
                *negative = !*negative;
                let (nested, positive) = strip_sign(inner);
                *negative ^= nested;
                kept.push(positive);
            }
        }
        Term::Num(Value::Exact(value)) if value.num < 0 => {
            if let Some(negated) = value.neg() {
                *negative = !*negative;
                kept.push(Term::Num(Value::Exact(negated)));
            } else {
                kept.push(factor.clone());
            }
        }
        other => kept.push(other.clone()),
    }
}

/// Flattens a nested sum into signed summands.
fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten_sum(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) => {
            for (index, arg) in args.iter().enumerate() {
                flatten_sum(arg, positive != (index > 0), out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            if let Some(arg) = args.first() {
                flatten_sum(arg, !positive, out);
            }
        }
        _ => out.push((positive, term.clone())),
    }
}

/// Rebuilds a signed sum.
fn sum_of(items: Vec<(bool, Term)>) -> Term {
    let mut iter = items.into_iter();
    let Some((sign, first)) = iter.next() else {
        return Term::Num(Value::from_int(0));
    };
    let mut accumulator = if sign {
        first
    } else {
        Term::Op(OpKind::Neg, vec![first])
    };
    for (sign, term) in iter {
        accumulator = Term::Op(
            if sign { OpKind::Add } else { OpKind::Sub },
            vec![accumulator, term],
        );
    }
    accumulator
}

// ---------------------------------------------------------------------------
// Common monomial factor
// ---------------------------------------------------------------------------

/// A product of a rational coefficient and integer powers of variables.
#[derive(Clone)]
struct Monomial {
    coeff: Rat,
    powers: BTreeMap<String, i128>,
}

impl Monomial {
    fn degree(&self) -> i128 {
        self.powers.values().sum()
    }

    /// `true` for a factor of `-1` or `1` with nothing else: a bare sign that is
    /// not worth pulling out.
    fn is_sign(&self) -> bool {
        self.coeff.num.unsigned_abs() == self.coeff.den.unsigned_abs() && self.powers.is_empty()
    }

    fn mul(self, other: Self) -> Option<Self> {
        let mut powers = self.powers;
        for (name, power) in other.powers {
            *powers.entry(name).or_insert(0) += power;
        }
        Some(Self {
            coeff: self.coeff.mul(other.coeff)?,
            powers: powers
                .into_iter()
                .filter(|(_, power)| *power != 0)
                .collect(),
        })
    }

    fn pow(self, mut exp: u32) -> Option<Self> {
        let mut base = self;
        let mut result = Self {
            coeff: Rat::from_int(1),
            powers: BTreeMap::new(),
        };
        while exp > 0 {
            if exp % 2 == 1 {
                result = result.mul(base.clone())?;
            }
            exp /= 2;
            if exp > 0 {
                base = base.clone().mul(base)?;
            }
        }
        Some(result)
    }

    fn to_term(&self) -> Term {
        let mut factors = Vec::new();
        if self.coeff.num != self.coeff.den {
            factors.push(Term::Num(Value::Exact(self.coeff)));
        }
        for (name, power) in &self.powers {
            let var = Term::Var(name.clone());
            if *power == 1 {
                factors.push(var);
            } else {
                factors.push(Term::Op(
                    OpKind::Pow,
                    vec![var, Term::Num(Value::from_int(*power))],
                ));
            }
        }
        match factors.len() {
            0 => Term::Num(Value::from_int(1)),
            1 => factors.remove(0),
            _ => Term::Op(OpKind::Mul, factors),
        }
    }
}

/// Parses a pure monomial: a rational times variables with integer powers.
fn monomial(term: &Term) -> Option<Monomial> {
    match term {
        Term::Num(Value::Exact(r)) => Some(Monomial {
            coeff: *r,
            powers: BTreeMap::new(),
        }),
        Term::Var(name) => {
            let mut powers = BTreeMap::new();
            powers.insert(name.clone(), 1);
            Some(Monomial {
                coeff: Rat::from_int(1),
                powers,
            })
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let inner = monomial(args.first()?)?;
            Some(Monomial {
                coeff: inner.coeff.neg()?,
                powers: inner.powers,
            })
        }
        Term::Op(OpKind::Mul, args) => {
            let mut accumulator = Monomial {
                coeff: Rat::from_int(1),
                powers: BTreeMap::new(),
            };
            for arg in args {
                accumulator = accumulator.mul(monomial(arg)?)?;
            }
            Some(accumulator)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = monomial(args.first()?)?;
            let Term::Num(Value::Exact(exp)) = &args[1] else {
                return None;
            };
            if exp.den != 1 || exp.num < 0 {
                return None;
            }
            base.pow(u32::try_from(exp.num).ok()?)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let numerator = monomial(&args[0])?;
            let denominator = monomial(&args[1])?;
            let mut powers = numerator.powers;
            for (name, power) in denominator.powers {
                let current = powers.get(&name).copied().unwrap_or(0);
                let left = current.checked_sub(power)?;
                if left < 0 {
                    return None;
                }
                if left == 0 {
                    powers.remove(&name);
                } else {
                    powers.insert(name, left);
                }
            }
            Some(Monomial {
                coeff: numerator.coeff.div(denominator.coeff)?,
                powers,
            })
        }
        _ => None,
    }
}

/// Splits the greatest common monomial out of every summand.
fn common_factor(items: &[(bool, Term)]) -> Option<(Term, Vec<(bool, Term)>)> {
    let mut monomials = Vec::with_capacity(items.len());
    for (sign, term) in items {
        let mut value = monomial(term)?;
        if !sign {
            value.coeff = value.coeff.neg()?;
        }
        if value.coeff.num != 0 {
            monomials.push(value);
        }
    }
    if monomials.is_empty() {
        return None;
    }
    let mut numerator = 0u128;
    let mut denominator = 1u128;
    for value in &monomials {
        numerator = gcd(numerator, value.coeff.num.unsigned_abs());
        denominator = lcm(denominator, value.coeff.den.unsigned_abs())?;
    }
    let leading_negative = monomials
        .iter()
        .max_by(|a, b| {
            a.degree()
                .cmp(&b.degree())
                .then_with(|| a.powers.iter().cmp(b.powers.iter()))
        })
        .is_some_and(|value| value.coeff.num < 0);
    let content = Rat::new(
        i128::try_from(numerator).ok()? * if leading_negative { -1 } else { 1 },
        i128::try_from(denominator).ok()?,
    )?;

    let mut variables = BTreeSet::new();
    for value in &monomials {
        variables.extend(value.powers.keys().cloned());
    }
    let mut shared = BTreeMap::new();
    for name in variables {
        let smallest = monomials
            .iter()
            .map(|value| value.powers.get(&name).copied().unwrap_or(0))
            .min()?;
        if smallest > 0 {
            shared.insert(name, smallest);
        }
    }

    let common = Monomial {
        coeff: content,
        powers: shared.clone(),
    };
    if common.is_sign() {
        return None;
    }

    let mut reduced = Vec::with_capacity(monomials.len());
    for value in monomials {
        let mut powers = value.powers;
        for (name, smallest) in &shared {
            if let Some(power) = powers.get_mut(name) {
                *power -= smallest;
                if *power == 0 {
                    powers.remove(name);
                }
            }
        }
        let value = Monomial {
            coeff: value.coeff.div(content)?,
            powers,
        };
        let (sign, term) = if value.coeff.num < 0 {
            (
                false,
                Monomial {
                    coeff: value.coeff.neg()?,
                    powers: value.powers,
                }
                .to_term(),
            )
        } else {
            (true, value.to_term())
        };
        reduced.push((sign, term));
    }
    Some((common.to_term(), reduced))
}

// ---------------------------------------------------------------------------
// Univariate rational roots
// ---------------------------------------------------------------------------

/// Factors a polynomial in one variable using the rational-root theorem.
fn factor_univariate(term: &Term) -> Option<Term> {
    let variables = free_variables(term);
    if variables.len() != 1 {
        return None;
    }
    let variable = variables.first()?;
    let coeffs = coefficients(term, variable)?;
    if coeffs.len() < 3 {
        return None;
    }
    let (integers, scale) = integers(&coeffs)?;
    let mut current = rational_poly(&integers);
    let mut roots = Vec::new();
    while let Some(root) = rational_root(&current) {
        roots.push(root);
        current = deflate(&current, root)?;
    }
    if roots.is_empty() {
        return None;
    }

    let mut root_factors: Vec<(i128, i128, u32)> = Vec::new();
    for root in &roots {
        if let Some(entry) = root_factors
            .iter_mut()
            .find(|(p, q, _)| *p == root.num && *q == root.den)
        {
            entry.2 += 1;
        } else {
            root_factors.push((root.num, root.den, 1));
        }
    }

    let mut divisor = vec![Rat::from_int(1)];
    for root in &roots {
        let linear = vec![
            Rat::new(root.num.checked_neg()?, 1)?,
            Rat::from_int(root.den),
        ];
        divisor = poly_mul(&divisor, &linear)?;
    }
    let (quotient, remainder) = poly_divmod(&rational_poly(&integers), &divisor)?;
    if remainder.iter().any(|value| value.num != 0) {
        return None;
    }

    let mut factors = Vec::new();
    for (p, q, count) in root_factors {
        let linear = linear_factor(p, q, variable);
        if count == 1 {
            factors.push(linear);
        } else {
            factors.push(Term::Op(
                OpKind::Pow,
                vec![linear, Term::Num(Value::from_int(i128::from(count)))],
            ));
        }
    }

    let quotient = trim(quotient);
    let constant = if quotient.len() == 1 {
        quotient.first().copied()?
    } else {
        factors.push(poly_to_term(&quotient, variable));
        Rat::from_int(1)
    };
    let constant = scale.mul(constant)?;
    if constant.num != constant.den {
        factors.insert(0, Term::Num(Value::Exact(constant)));
    }
    Some(product(factors))
}

/// Collects the free variable names in `term`, sorted. Reused by `convert`
/// to infer which variable a form conversion acts on.
#[must_use]
pub fn free_variables(term: &Term) -> Vec<String> {
    fn walk(term: &Term, out: &mut BTreeSet<String>) {
        match term {
            Term::Var(name) => {
                out.insert(name.clone());
            }
            Term::Op(_, args) | Term::Call(_, args) => {
                for arg in args {
                    walk(arg, out);
                }
            }
            _ => {}
        }
    }
    let mut names = BTreeSet::new();
    walk(term, &mut names);
    names.into_iter().collect()
}

/// The coefficients of `term` as a polynomial in `variable`, lowest degree
/// first, or `None` when the term is not such a polynomial. `convert` reads
/// polynomials with it.
#[must_use]
pub fn coefficients(term: &Term, variable: &str) -> Option<Vec<Rat>> {
    match term {
        Term::Num(Value::Exact(value)) => Some(vec![*value]),
        Term::Var(name) if name == variable => Some(vec![Rat::from_int(0), Rat::from_int(1)]),
        Term::Op(OpKind::Add, args) => {
            let mut accumulator = vec![Rat::from_int(0)];
            for arg in args {
                accumulator = poly_add(&accumulator, &coefficients(arg, variable)?)?;
            }
            Some(trim(accumulator))
        }
        Term::Op(OpKind::Sub, args) => {
            let mut iter = args.iter();
            let mut accumulator = coefficients(iter.next()?, variable)?;
            for arg in iter {
                accumulated_subtract(&mut accumulator, &coefficients(arg, variable)?)?;
            }
            Some(trim(accumulator))
        }
        Term::Op(OpKind::Neg, args) => {
            let inner = coefficients(args.first()?, variable)?;
            Some(poly_scale(&inner, Rat::from_int(-1))?)
        }
        Term::Op(OpKind::Mul, args) => {
            let mut accumulator = vec![Rat::from_int(1)];
            for arg in args {
                accumulator = poly_mul(&accumulator, &coefficients(arg, variable)?)?;
            }
            Some(trim(accumulator))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let numerator = coefficients(&args[0], variable)?;
            let denominator = coefficients(&args[1], variable)?;
            if denominator.len() != 1 {
                return None;
            }
            Some(poly_scale(
                &numerator,
                Rat::from_int(1).div(denominator.first().copied()?)?,
            )?)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = coefficients(&args[0], variable)?;
            let Term::Num(Value::Exact(exp)) = &args[1] else {
                return None;
            };
            if exp.den != 1 || exp.num < 0 {
                return None;
            }
            poly_pow(&base, u32::try_from(exp.num).ok()?)
        }
        _ => None,
    }
}

fn accumulated_subtract(accumulator: &mut Vec<Rat>, other: &[Rat]) -> Option<()> {
    let negated = poly_scale(other, Rat::from_int(-1))?;
    *accumulator = poly_add(accumulator, &negated)?;
    Some(())
}

/// Clears denominators, returning integer coefficients and the factor `1/L`
/// that turns them back into the original polynomial.
fn integers(coeffs: &[Rat]) -> Option<(Vec<i128>, Rat)> {
    let mut common = 1u128;
    for value in coeffs {
        common = lcm(common, value.den.unsigned_abs())?;
    }
    let scale = Rat::from_int(1).div(Rat::new(i128::try_from(common).ok()?, 1)?)?;
    let coeffs = coeffs
        .iter()
        .map(|value| {
            let factor = i128::try_from(common).ok()?.checked_div(value.den)?;
            value.num.checked_mul(factor)
        })
        .collect::<Option<Vec<_>>>()?;
    Some((coeffs, scale))
}

fn rational_poly(integers: &[i128]) -> Vec<Rat> {
    integers.iter().copied().map(Rat::from_int).collect()
}

/// Finds one rational root of a polynomial with rational coefficients.
pub(crate) fn rational_root(coeffs: &[Rat]) -> Option<Rat> {
    let (integers, _) = integers(coeffs)?;
    let constant = *integers.first()?;
    let leading = *integers.last()?;
    if constant == 0 {
        return Some(Rat::from_int(0));
    }
    let numerators = divisors(constant.unsigned_abs());
    let denominators = divisors(leading.unsigned_abs());
    for numerator in numerators {
        for &denominator in &denominators {
            for sign in [1, -1] {
                let candidate = Rat::new(
                    sign * i128::try_from(numerator).ok()?,
                    i128::try_from(denominator).ok()?,
                )?;
                if evaluate(coeffs, candidate).is_some_and(|value| value.num == 0) {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Horner evaluation of a lowest-first polynomial.
fn evaluate(coeffs: &[Rat], value: Rat) -> Option<Rat> {
    let mut accumulator = Rat::from_int(0);
    for coefficient in coeffs.iter().rev() {
        accumulator = accumulator.mul(value)?.add(*coefficient)?;
    }
    Some(accumulator)
}

/// Divides by `x - root` with synthetic division.
pub(crate) fn deflate(coeffs: &[Rat], root: Rat) -> Option<Vec<Rat>> {
    let mut carry = Rat::from_int(0);
    let mut values = Vec::with_capacity(coeffs.len());
    for coefficient in coeffs.iter().rev() {
        let value = coefficient.add(carry.mul(root)?)?;
        values.push(value);
        carry = value;
    }
    let remainder = values.pop()?;
    if remainder.num != 0 {
        return None;
    }
    values.reverse();
    Some(values)
}

/// The positive divisors of `n`, bounded so a hostile coefficient cannot make
/// the calculator spin.
fn divisors(n: u128) -> Vec<u128> {
    let mut out = Vec::new();
    let mut divisor = 1u128;
    while divisor <= n / divisor && divisor <= DIVISOR_LIMIT {
        if n.is_multiple_of(divisor) {
            out.push(divisor);
            let other = n / divisor;
            if other != divisor {
                out.push(other);
            }
        }
        divisor += 1;
    }
    if out.is_empty() {
        out.push(1);
    }
    out
}

fn linear_factor(p: i128, q: i128, variable: &str) -> Term {
    let base = if q == 1 {
        Term::Var(variable.to_owned())
    } else {
        Term::Op(
            OpKind::Mul,
            vec![
                Term::Num(Value::from_int(q)),
                Term::Var(variable.to_owned()),
            ],
        )
    };
    match p.cmp(&0) {
        Ordering::Equal => base,
        Ordering::Greater => Term::Op(OpKind::Sub, vec![base, Term::Num(Value::from_int(p))]),
        Ordering::Less => Term::Op(OpKind::Add, vec![base, Term::Num(Value::from_int(-p))]),
    }
}

/// The polynomial with these coefficients as a term, summands ordered from
/// the highest power down. The sum is one flat `Add`, which the printer reads
/// correctly wherever a sum may appear.
#[must_use]
pub fn poly_to_term(coeffs: &[Rat], variable: &str) -> Term {
    let mut terms = Vec::new();
    for (degree, coefficient) in coeffs.iter().enumerate() {
        if coefficient.num == 0 {
            continue;
        }
        let power = if degree == 0 {
            Term::Num(Value::Exact(*coefficient))
        } else {
            let var = if degree == 1 {
                Term::Var(variable.to_owned())
            } else {
                Term::Op(
                    OpKind::Pow,
                    vec![
                        Term::Var(variable.to_owned()),
                        Term::Num(Value::from_int(i128::try_from(degree).unwrap_or(0))),
                    ],
                )
            };
            if coefficient.num == coefficient.den {
                var
            } else {
                Term::Op(
                    OpKind::Mul,
                    vec![Term::Num(Value::Exact(*coefficient)), var],
                )
            }
        };
        terms.push(power);
    }
    match terms.len() {
        0 => Term::Num(Value::from_int(0)),
        1 => terms.remove(0),
        _ => Term::Op(OpKind::Add, terms),
    }
}

// ---------------------------------------------------------------------------
// Binomial identities
// ---------------------------------------------------------------------------

/// Recognises `A^2+2AB+B^2` and `A^2-2AB+B^2` when `A` and `B` are monomials.
fn factor_square_trinomial(items: &[(bool, Term)]) -> Option<Term> {
    if items.len() != 3 {
        return None;
    }
    let mut roots = Vec::new();
    for (index, (positive, term)) in items.iter().enumerate() {
        if *positive && let Some(root) = square_root_monomial(term) {
            roots.push((index, root));
        }
    }
    if roots.len() != 2 {
        return None;
    }
    let middle = (0..items.len()).find(|index| !roots.iter().any(|(i, _)| i == index))?;
    let (positive, term) = &items[middle];
    let center = monomial(term)?;
    let (_, a) = roots.first()?;
    let (_, b) = roots.get(1)?;
    let cross = a.clone().mul(b.clone())?;
    let twice = Monomial {
        coeff: cross.coeff.mul(Rat::from_int(2))?,
        powers: cross.powers,
    };
    let (a_term, b_term) = (a.to_term(), b.to_term());
    if *positive && same_monomial(&center, &twice) {
        return Some(power(&Term::Op(OpKind::Add, vec![a_term, b_term]), 2));
    }
    let opposite = Monomial {
        coeff: twice.coeff.neg()?,
        powers: twice.powers,
    };
    if !*positive && same_monomial(&center, &opposite) {
        return Some(power(&Term::Op(OpKind::Sub, vec![a_term, b_term]), 2));
    }
    None
}

fn square_root_monomial(term: &Term) -> Option<Monomial> {
    let root = perfect_square(term)?;
    monomial(&root)
}

fn same_monomial(left: &Monomial, right: &Monomial) -> bool {
    left.coeff == right.coeff && left.powers == right.powers
}

/// Recognises `A^2-B^2`, `A^3-B^3` and `A^3+B^3`.
fn factor_binomial(items: &[(bool, Term)]) -> Option<Term> {
    if items.len() != 2 {
        return None;
    }
    let (first, second) = (&items.first()?.1, &items.get(1)?.1);
    if !has_variable(first) && !has_variable(second) {
        return None;
    }
    match items {
        [(true, positive), (false, negative)] | [(false, negative), (true, positive)] => {
            if let (Some(a), Some(b)) = (perfect_square(positive), perfect_square(negative)) {
                return Some(product(vec![
                    Term::Op(OpKind::Sub, vec![a.clone(), b.clone()]),
                    Term::Op(OpKind::Add, vec![a, b]),
                ]));
            }
            if let (Some(a), Some(b)) = (perfect_cube(positive), perfect_cube(negative)) {
                return Some(difference_of_cubes(&a, &b));
            }
            None
        }
        [(true, positive), (true, second)] => {
            if let (Some(a), Some(b)) = (perfect_cube(positive), perfect_cube(second)) {
                return Some(sum_of_cubes(&a, &b));
            }
            None
        }
        _ => None,
    }
}

/// `a^3-b^3 = (a-b)*(a^2+a*b+b^2)`.
fn difference_of_cubes(a: &Term, b: &Term) -> Term {
    let quadratic = Term::Op(
        OpKind::Add,
        vec![
            Term::Op(
                OpKind::Add,
                vec![power(a, 2), product(vec![a.clone(), b.clone()])],
            ),
            power(b, 2),
        ],
    );
    product(vec![
        Term::Op(OpKind::Sub, vec![a.clone(), b.clone()]),
        quadratic,
    ])
}

/// `a^3+b^3 = (a+b)*(a^2-a*b+b^2)`.
fn sum_of_cubes(a: &Term, b: &Term) -> Term {
    let quadratic = Term::Op(
        OpKind::Sub,
        vec![
            Term::Op(OpKind::Add, vec![power(a, 2), power(b, 2)]),
            product(vec![a.clone(), b.clone()]),
        ],
    );
    product(vec![
        Term::Op(OpKind::Add, vec![a.clone(), b.clone()]),
        quadratic,
    ])
}

fn has_variable(term: &Term) -> bool {
    match term {
        Term::Var(_) => true,
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(has_variable),
        _ => false,
    }
}

fn perfect_square(term: &Term) -> Option<Term> {
    if let Term::Op(OpKind::Pow, args) = term
        && args.len() == 2
        && let Term::Num(Value::Exact(exp)) = &args[1]
        && exp.den == 1
        && exp.num > 0
        && exp.num % 2 == 0
    {
        return Some(power(args.first()?, exp.num / 2));
    }
    let value = monomial(term)?;
    if value.coeff.num < 0 {
        return None;
    }
    let numerator = integer_sqrt(value.coeff.num)?;
    let denominator = integer_sqrt(value.coeff.den)?;
    let mut root = Monomial {
        coeff: Rat::new(numerator, denominator)?,
        powers: BTreeMap::new(),
    };
    for (name, power) in &value.powers {
        if power % 2 != 0 {
            return None;
        }
        root.powers.insert(name.clone(), power / 2);
    }
    Some(root.to_term())
}

fn perfect_cube(term: &Term) -> Option<Term> {
    if let Term::Op(OpKind::Pow, args) = term
        && args.len() == 2
        && let Term::Num(Value::Exact(exp)) = &args[1]
        && exp.den == 1
        && exp.num > 0
        && exp.num % 3 == 0
    {
        return Some(power(args.first()?, exp.num / 3));
    }
    let value = monomial(term)?;
    if value.coeff.num < 0 {
        return None;
    }
    let numerator = integer_cbrt(value.coeff.num)?;
    let denominator = integer_cbrt(value.coeff.den)?;
    let mut root = Monomial {
        coeff: Rat::new(numerator, denominator)?,
        powers: BTreeMap::new(),
    };
    for (name, power) in &value.powers {
        if power % 3 != 0 {
            return None;
        }
        root.powers.insert(name.clone(), power / 3);
    }
    Some(root.to_term())
}

fn power(base: &Term, exponent: i128) -> Term {
    if exponent == 1 {
        return base.clone();
    }
    Term::Op(
        OpKind::Pow,
        vec![base.clone(), Term::Num(Value::from_int(exponent))],
    )
}

fn integer_sqrt(value: i128) -> Option<i128> {
    let target = u128::try_from(value).ok()?;
    let mut low = 0u128;
    let mut high = target;
    while low <= high {
        let middle = low + (high - low) / 2;
        match middle.checked_mul(middle) {
            Some(square) if square == target => return i128::try_from(middle).ok(),
            Some(square) if square < target => low = middle + 1,
            _ => high = middle.saturating_sub(1),
        }
    }
    None
}

fn integer_cbrt(value: i128) -> Option<i128> {
    let target = u128::try_from(value).ok()?;
    let mut low = 0u128;
    let mut high = target;
    while low <= high {
        let middle = low + (high - low) / 2;
        match cube(middle) {
            Some(cubic) if cubic == target => return i128::try_from(middle).ok(),
            Some(cubic) if cubic < target => low = middle + 1,
            _ => high = middle.saturating_sub(1),
        }
    }
    None
}

fn cube(value: u128) -> Option<u128> {
    value.checked_mul(value)?.checked_mul(value)
}

// ---------------------------------------------------------------------------
// Rational polynomial arithmetic, lowest degree first
// ---------------------------------------------------------------------------

/// Adds two polynomials, lowest degree first. `convert` uses the whole
/// polynomial layer for partial fractions and Horner form.
#[must_use]
pub fn poly_add(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>> {
    let length = left.len().max(right.len());
    let mut out = Vec::with_capacity(length);
    for index in 0..length {
        let a = left.get(index).copied().unwrap_or(Rat::from_int(0));
        let b = right.get(index).copied().unwrap_or(Rat::from_int(0));
        out.push(a.add(b)?);
    }
    Some(trim(out))
}

/// Multiply a polynomial by a constant.
#[must_use]
pub fn poly_scale(poly: &[Rat], scale: Rat) -> Option<Vec<Rat>> {
    poly.iter()
        .map(|coefficient| coefficient.mul(scale))
        .collect()
}

/// Multiply two polynomials (coefficients lowest degree first).
#[must_use]
pub fn poly_mul(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>> {
    if left.is_empty() || right.is_empty() {
        return Some(vec![Rat::from_int(0)]);
    }
    let mut out = vec![Rat::from_int(0); left.len() + right.len() - 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            let product = a.mul(*b)?;
            out[i + j] = out[i + j].add(product)?;
        }
    }
    Some(trim(out))
}

/// Raise a polynomial to a non-negative power.
#[must_use]
pub fn poly_pow(base: &[Rat], mut exponent: u32) -> Option<Vec<Rat>> {
    let mut result = vec![Rat::from_int(1)];
    let mut factor = base.to_vec();
    while exponent > 0 {
        if exponent % 2 == 1 {
            result = poly_mul(&result, &factor)?;
        }
        exponent /= 2;
        if exponent > 0 {
            factor = poly_mul(&factor, &factor)?;
        }
    }
    Some(result)
}

/// Polynomial division, returning `(quotient, remainder)`.
#[must_use]
pub fn poly_divmod(dividend: &[Rat], divisor: &[Rat]) -> Option<(Vec<Rat>, Vec<Rat>)> {
    let divisor = trim(divisor.to_vec());
    if divisor.is_empty() {
        return None;
    }
    let mut remainder = trim(dividend.to_vec());
    if remainder.len() < divisor.len() {
        return Some((vec![Rat::from_int(0)], remainder));
    }
    let leading = *divisor.last()?;
    let mut quotient = vec![Rat::from_int(0); remainder.len() - divisor.len() + 1];
    while remainder.len() >= divisor.len() {
        if remainder.iter().all(|value| value.num == 0) {
            break;
        }
        let degree = remainder.len() - divisor.len();
        let coefficient = remainder.last()?.div(leading)?;
        quotient[degree] = coefficient;
        for (index, value) in divisor.iter().enumerate() {
            let product = coefficient.mul(*value)?;
            let position = degree + index;
            remainder[position] = remainder[position].sub(product)?;
        }
        remainder = trim(remainder);
    }
    Some((trim(quotient), remainder))
}

/// Drop leading-zero coefficients; never returns an empty vector.
#[must_use]
pub fn trim(mut poly: Vec<Rat>) -> Vec<Rat> {
    while poly.len() > 1 && poly.last().is_some_and(|value| value.num == 0) {
        poly.pop();
    }
    if poly.is_empty() {
        poly.push(Rat::from_int(0));
    }
    poly
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

const fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

fn lcm(a: u128, b: u128) -> Option<u128> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    a.checked_div(gcd(a, b))?.checked_mul(b)
}

fn product(factors: Vec<Term>) -> Term {
    let mut flat = Vec::new();
    for factor in factors {
        match factor {
            Term::Num(Value::Exact(value)) if value.num == 1 && value.den == 1 => {}
            Term::Op(OpKind::Mul, args) => flat.extend(args),
            other => flat.push(other),
        }
    }
    match flat.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => flat.remove(0),
        _ => Term::Op(OpKind::Mul, flat),
    }
}
