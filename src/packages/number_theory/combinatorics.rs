//! Combinatorial and special-number commands: `bernoulli`, `euler`,
//! `fibonacci`, `numbpart`, `mipolys`, `choose` and `permute`.
//!
//! `bernoulli`, `euler` and `fibonacci` answer Maple's number and polynomial
//! forms.
//! Polynomial results carry exact rational (or integer) coefficients and are
//! built through a temporary variable, so their second argument may be any
//! expression. `numbpart` counts integer partitions with Euler's pentagonal
//! recurrence for unrestricted partitions and a bounded dynamic program when a
//! maximum part is supplied. `mipolys` counts monic irreducible univariate
//! polynomials over finite fields via the Gauss/Möbius formula.
//!
//! Every command stays unevaluated when an argument is outside the supported
//! range or when an exact result would overflow the integer representation.

use super::{integer_argument, integer_term_unchecked, positive_integer};
use crate::dag::symbol::OpKind;
use crate::symbolic::expand;
use crate::symbolic::identity;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// Largest index expanded by `bernoulli`, `euler` and `fibonacci`.
const MAX_INDEX: u32 = 512;

/// Largest integer whose partition count is attempted.
const MAX_PARTITION: u32 = 4096;

/// Largest number of lists returned by `choose` or `permute`.
///
/// Maple materializes the whole answer; the calculator keeps a bounded one so
/// a short input such as `permute(20)` cannot exhaust memory. Calls whose
/// answer would be larger stay unevaluated.
const MAX_COMBINATORIAL_RESULTS: u128 = 200_000;

/// Routes the combinatorial names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "bernoulli" => bernoulli_command(children),
        "euler" => euler_command(children),
        "fibonacci" => fibonacci_command(children),
        "numbpart" => numbpart_command(children),
        "mipolys" => mipolys_command(children),
        "choose" => choose_command(children),
        "permute" => permute_command(children),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Bernoulli numbers and polynomials
// ---------------------------------------------------------------------------

/// `bernoulli(n)` and `bernoulli(n, x)`.
///
/// Maple uses the `B_1 = -1/2` convention, and defines the polynomial by
/// `bernoulli(n, 0) = bernoulli(n)`.
fn bernoulli_command(children: &[Term]) -> Option<Term> {
    match children {
        [n] => {
            let n = index(n)?;
            let numbers = bernoulli_numbers(n)?;
            Some(Term::Num(Value::Exact(*numbers.last()?)))
        }
        [n, x] => {
            let n = index(n)?;
            let numbers = bernoulli_numbers(n)?;
            // B_n(x) = sum_{k=0}^n binomial(n, k) B_k x^(n-k).
            let mut coefficients = vec![Rat::from_int(0); n as usize + 1];
            for (k, number) in numbers.iter().enumerate() {
                let power = (n as usize) - k;
                coefficients[power] = binomial(n, k as u32)?.mul(*number)?;
            }
            Some(finish_polynomial(&coefficients, x))
        }
        _ => None,
    }
}

/// The Bernoulli numbers `B_0 .. B_n`, via
/// `sum_{k=0}^m binomial(m+1, k) B_k = 0`.
fn bernoulli_numbers(n: u32) -> Option<Vec<Rat>> {
    let mut numbers = Vec::with_capacity(n as usize + 1);
    numbers.push(Rat::from_int(1));
    for m in 1..=n {
        let mut sum = Rat::from_int(0);
        for k in 0..m {
            let coefficient = binomial(m + 1, k)?;
            sum = sum.add(coefficient.mul(numbers[k as usize])?)?;
        }
        let divisor = Rat::from_int(-(i128::from(m) + 1));
        numbers.push(sum.div(divisor)?);
    }
    Some(numbers)
}

/// `binomial(n, k)` as an exact rational, or `None` when it does not fit.
fn binomial(n: u32, k: u32) -> Option<Rat> {
    if k > n {
        return Some(Rat::from_int(0));
    }
    let k = k.min(n - k);
    let mut result: u128 = 1;
    for i in 0..k {
        result = result
            .checked_mul(u128::from(n - i))?
            .checked_div(u128::from(i + 1))?;
    }
    Some(Rat::from_int(i128::try_from(result).ok()?))
}

// ---------------------------------------------------------------------------
// Euler numbers and polynomials
// ---------------------------------------------------------------------------

/// `euler(n)` and `euler(n, x)`.
///
/// The Euler numbers come from `2/(exp(t)+exp(-t))`; the Euler polynomials
/// come from `2*exp(x*t)/(exp(t)+1)`, so `euler(n, 0)` is the constant term of
/// the polynomial and is not `euler(n)` in general.
fn euler_command(children: &[Term]) -> Option<Term> {
    match children {
        [n] => {
            let n = index(n)?;
            Some(Term::Num(Value::Exact(euler_number(n)?)))
        }
        [n, x] => {
            let n = index(n)?;
            let coefficients = euler_polynomial(n)?;
            Some(finish_polynomial(&coefficients, x))
        }
        _ => None,
    }
}

/// The Euler number `E_n`, from the coefficient identity of
/// `sech(t)*cosh(t) = 1`:
/// `E_n = -sum_{k=1}^{floor(n/2)} binomial(n, 2k) E_{n-2k}`.
fn euler_number(n: u32) -> Option<Rat> {
    if n % 2 == 1 {
        return Some(Rat::from_int(0));
    }
    let mut numbers = vec![Rat::from_int(1)];
    for m in (2..=n).step_by(2) {
        let mut sum = Rat::from_int(0);
        for k in 1..=m / 2 {
            let coefficient = binomial(m, 2 * k)?;
            sum = sum.add(coefficient.mul(numbers[((m - 2 * k) / 2) as usize])?)?;
        }
        numbers.push(sum.neg()?);
    }
    numbers.last().copied()
}

/// The constant terms `E_0(0) .. E_n(0)` of the Euler polynomials, from
/// `E_0(0) = 1` and `E_m(0) = -1/2 sum_{k=0}^{m-1} binomial(m, k) E_k(0)`.
fn euler_constant_terms(n: u32) -> Option<Vec<Rat>> {
    let mut values = Vec::with_capacity(n as usize + 1);
    values.push(Rat::from_int(1));
    for m in 1..=n {
        let mut sum = Rat::from_int(0);
        for k in 0..m {
            sum = sum.add(binomial(m, k)?.mul(values[k as usize])?)?;
        }
        values.push(sum.div(Rat::from_int(-2))?);
    }
    Some(values)
}

/// The coefficients of `E_n(x)`, ascending by power of `x`, from
/// `E_n(x) = sum_{k=0}^n binomial(n, k) E_k(0) x^(n-k)`.
fn euler_polynomial(n: u32) -> Option<Vec<Rat>> {
    let constant_terms = euler_constant_terms(n)?;
    let mut coefficients = vec![Rat::from_int(0); n as usize + 1];
    for (k, constant) in constant_terms.iter().enumerate() {
        let power = (n as usize) - k;
        coefficients[power] = binomial(n, k as u32)?.mul(*constant)?;
    }
    Some(coefficients)
}

// ---------------------------------------------------------------------------
// Fibonacci numbers and polynomials
// ---------------------------------------------------------------------------

/// `fibonacci(n)` and `fibonacci(n, x)`.
///
/// The polynomial satisfies `F_0 = 0`, `F_1 = 1`, and
/// `F_n = x F_{n-1} + F_{n-2}`, so `F_n(1)` is the Fibonacci number `F_n`.
/// Negative indices follow `F_{-n} = (-1)^(n+1) F_n` for both forms.
fn fibonacci_command(children: &[Term]) -> Option<Term> {
    match children {
        [n] => {
            let (n, negative) = fibonacci_index(n)?;
            let number = fibonacci_number(n)?;
            let number = if negative && n % 2 == 0 {
                number.checked_neg()?
            } else {
                number
            };
            Some(integer_term_unchecked(number))
        }
        [n, x] => {
            let (n, negative) = fibonacci_index(n)?;
            let mut coefficients = fibonacci_polynomial(n)?;
            if negative && n % 2 == 0 {
                for coefficient in &mut coefficients {
                    *coefficient = coefficient.neg()?;
                }
            }
            Some(finish_polynomial(&coefficients, x))
        }
        _ => None,
    }
}

/// The Fibonacci number `F_n`, by fast doubling with overflow checks.
fn fibonacci_number(n: u32) -> Option<i128> {
    fn pair(n: u32) -> Option<(i128, i128)> {
        if n == 0 {
            return Some((0, 1));
        }
        let (a, b) = pair(n / 2)?;
        let two_b = b.checked_mul(2)?;
        let c = a.checked_mul(two_b.checked_sub(a)?)?;
        let d = a.checked_mul(a)?.checked_add(b.checked_mul(b)?)?;
        if n % 2 == 0 {
            Some((c, d))
        } else {
            Some((d, c.checked_add(d)?))
        }
    }

    pair(n).map(|(value, _)| value)
}

/// The Fibonacci polynomial coefficients of `F_n`, ascending by power of `x`.
fn fibonacci_polynomial(n: u32) -> Option<Vec<Rat>> {
    if n == 0 {
        return Some(vec![Rat::from_int(0)]);
    }
    let mut previous = vec![Rat::from_int(0)];
    let mut current = vec![Rat::from_int(1)];
    for _ in 2..=n {
        // next = x * current + previous
        let mut next = vec![Rat::from_int(0); current.len() + 1];
        for (power, coefficient) in current.iter().enumerate() {
            next[power + 1] = *coefficient;
        }
        for (power, coefficient) in previous.iter().enumerate() {
            next[power] = next[power].add(*coefficient)?;
        }
        previous = current;
        current = next;
    }
    Some(current)
}

// ---------------------------------------------------------------------------
// Integer partitions
// ---------------------------------------------------------------------------

/// `numbpart(n)` and `numbpart(n, m)`.
///
/// `m` is Maple's maximum allowed part; a value larger than `n` is the
/// unrestricted count.
fn numbpart_command(children: &[Term]) -> Option<Term> {
    match children {
        [n] => {
            let n = partition_index(n)?;
            Some(integer_term_unchecked(partition_count(n, n)?))
        }
        [n, m] => {
            let n = partition_index(n)?;
            let m = maximum_part(m)?;
            let m = if m >= u128::from(n) {
                n
            } else {
                u32::try_from(m).ok()?
            };
            Some(integer_term_unchecked(partition_count(n, m)?))
        }
        _ => None,
    }
}

/// Number of partitions of `n` with every part at most `m`.
fn partition_count(n: u32, m: u32) -> Option<i128> {
    if m >= n {
        unrestricted_partition_count(n)
    } else {
        restricted_partition_count(n, m)
    }
}

/// Euler's pentagonal recurrence:
/// `p(n) = sum_{k>=1} (-1)^(k+1) (p(n-g_k) + p(n-h_k))`.
fn unrestricted_partition_count(n: u32) -> Option<i128> {
    let mut values = vec![0i128; n as usize + 1];
    values[0] = 1;
    for total in 1..=n {
        let mut value: i128 = 0;
        let mut k: u32 = 1;
        loop {
            let left = k.checked_mul(3 * k - 1)? / 2;
            let right = k.checked_mul(3 * k + 1)? / 2;
            if left > total && right > total {
                break;
            }
            let sign = if k % 2 == 1 { 1 } else { -1 };
            if left <= total {
                value = value.checked_add(sign * values[(total - left) as usize])?;
            }
            if right <= total {
                value = value.checked_add(sign * values[(total - right) as usize])?;
            }
            k += 1;
        }
        values[total as usize] = value;
    }
    values.last().copied()
}

/// Counts partitions of `n` using only parts `1..=m`.
fn restricted_partition_count(n: u32, m: u32) -> Option<i128> {
    let mut values = vec![0i128; n as usize + 1];
    values[0] = 1;
    for part in 1..=m {
        for total in part..=n {
            values[total as usize] =
                values[total as usize].checked_add(values[(total - part) as usize])?;
        }
    }
    values.last().copied()
}

// ---------------------------------------------------------------------------
// Monic irreducible polynomials over finite fields
// ---------------------------------------------------------------------------

/// `mipolys(n, p[, m])` — number of monic irreducible univariate polynomials
/// of degree `n` over `GF(p^m)`.
///
/// Uses Gauss's formula `(1/n) * sum_{d | n} mobius(n/d) * (p^m)^d`. When `m`
/// is omitted it defaults to `1`.
fn mipolys_command(children: &[Term]) -> Option<Term> {
    let (n_term, p_term, m_term) = match children {
        [n, p] => (n, p, None),
        [n, p, m] => (n, p, Some(m)),
        _ => return None,
    };

    let n = positive_integer(n_term)?;
    let m = match m_term {
        None => Term::Num(Value::from_int(1)),
        Some(term) => term.clone(),
    };

    let q = if is_one_term(&m) {
        p_term.clone()
    } else {
        pow_term(p_term.clone(), m)
    };

    let divisors = super::divisors::positive_divisors(n)?;
    let mut acc: Option<Term> = None;
    for d in divisors {
        let mu = super::divisors::mobius_value(n / d)?;
        if mu == 0 {
            continue;
        }
        let exponent = Term::Num(Value::from_int(i128::try_from(d).ok()?));
        let qd = pow_term(q.clone(), exponent);
        let term = mul_int_term(mu, qd);
        acc = Some(match acc {
            Some(current) => add_terms(current, term),
            None => term,
        });
    }

    let sum = acc.unwrap_or_else(|| Term::Num(Value::from_int(0)));
    let result = div_by_int(sum, i128::try_from(n).ok()?)?;
    let result = identity::simplify(&expand::expand(&result));
    if let Ok(Some(value)) = collapse(&result) {
        Some(Term::Num(value))
    } else {
        Some(result)
    }
}

fn is_one_term(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(r)) if *r == Rat::from_int(1))
}

fn pow_term(base: Term, exponent: Term) -> Term {
    Term::Op(OpKind::Pow, vec![base, exponent])
}

fn mul_int_term(coefficient: i128, term: Term) -> Term {
    match coefficient {
        0 => Term::Num(Value::from_int(0)),
        1 => term,
        -1 => Term::Op(OpKind::Neg, vec![term]),
        _ => Term::Op(
            OpKind::Mul,
            vec![Term::Num(Value::from_int(coefficient)), term],
        ),
    }
}

fn add_terms(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Add, vec![left, right])
}

fn div_by_int(term: Term, divisor: i128) -> Option<Term> {
    let inverse = Rat::new(1, divisor)?;
    Some(Term::Op(
        OpKind::Mul,
        vec![Term::Num(Value::Exact(inverse)), term],
    ))
}

// ---------------------------------------------------------------------------
// Combinations and permutations
// ---------------------------------------------------------------------------

/// The sequence `choose` and `permute` operate on.
struct SequenceInput {
    items: Vec<Term>,
    /// True when the user passed a set, so `choose` answers with sets.
    is_set: bool,
}

/// `choose(n[, m])` and `permute(n[, r])`.
fn choose_command(children: &[Term]) -> Option<Term> {
    let (input, size) = match children {
        [n] => (sequence_input(n)?, None),
        [n, m] => (sequence_input(n)?, Some(count_argument(m)?)),
        _ => return None,
    };
    let count = input.items.len();
    let (sizes, expected) = match size {
        Some(size) => (vec![size], combination_count(count, size)?),
        None => (
            (0..=count).collect(),
            powerset_count(count)?,
        ),
    };
    if expected > MAX_COMBINATORIAL_RESULTS {
        return None;
    }
    let mut result = Vec::new();
    for size in sizes {
        result.extend(combination_values(&input.items, size));
    }
    let wrap = if input.is_set { set_term } else { list_term };
    Some(wrap(result.into_iter().map(wrap).collect()))
}

/// `permute(n[, r])`.
fn permute_command(children: &[Term]) -> Option<Term> {
    let (input, size) = match children {
        [n] => (sequence_input(n)?, None),
        [n, r] => (sequence_input(n)?, Some(count_argument(r)?)),
        _ => return None,
    };
    let count = input.items.len();
    let size = size.unwrap_or(count);
    if permutation_count(count, size)? > MAX_COMBINATORIAL_RESULTS {
        return None;
    }
    let result = permutation_values(&input.items, size);
    Some(list_term(
        result
            .into_iter()
            .map(|permutation| list_term(permutation))
            .collect(),
    ))
}

/// Reads a list, set, or non-negative integer sequence.
fn sequence_input(term: &Term) -> Option<SequenceInput> {
    match term {
        Term::Call(name, items) if name == "list" => Some(SequenceInput {
            items: items.clone(),
            is_set: false,
        }),
        Term::Call(name, items) if name == "set" => Some(SequenceInput {
            items: items.clone(),
            is_set: true,
        }),
        _ => {
            let count = count_argument(term)?;
            if count > 100_000 {
                return None;
            }
            let items = (1..=count)
                .map(|index| Term::Num(Value::from_int(index as i128)))
                .collect();
            Some(SequenceInput {
                items,
                is_set: false,
            })
        }
    }
}

/// Reads a non-negative integer count such as `r` or `m`.
fn count_argument(term: &Term) -> Option<usize> {
    let value = integer_argument(term)?;
    usize::try_from(value).ok()
}

/// `n(n-1)…(n-r+1)`, or `None` when the count overflows.
fn permutation_count(n: usize, r: usize) -> Option<u128> {
    if r > n {
        return Some(0);
    }
    let mut count = 1_u128;
    for index in 0..r {
        count = count.checked_mul((n - index) as u128)?;
    }
    Some(count)
}

/// `n choose m`, or `None` when the count overflows.
fn combination_count(n: usize, m: usize) -> Option<u128> {
    if m > n {
        return Some(0);
    }
    let m = m.min(n - m);
    let mut count = 1_u128;
    for index in 0..m {
        count = count.checked_mul((n - index) as u128)?;
        count /= (index + 1) as u128;
    }
    Some(count)
}

/// `2^n`, or `None` when the count overflows.
fn powerset_count(n: usize) -> Option<u128> {
    1_u128.checked_shl(u32::try_from(n).ok()?)
}

/// All `r`-permutations in lexicographic index order, de-duplicated by value.
fn permutation_values(items: &[Term], size: usize) -> Vec<Vec<Term>> {
    fn walk(
        items: &[Term],
        size: usize,
        used: &mut [bool],
        current: &mut Vec<Term>,
        result: &mut Vec<Vec<Term>>,
    ) {
        if current.len() == size {
            if !result.contains(current) {
                result.push(current.clone());
            }
            return;
        }
        for (index, item) in items.iter().enumerate() {
            if used[index] {
                continue;
            }
            used[index] = true;
            current.push(item.clone());
            walk(items, size, used, current, result);
            current.pop();
            used[index] = false;
        }
    }

    if size > items.len() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut used = vec![false; items.len()];
    let mut current = Vec::with_capacity(size);
    walk(items, size, &mut used, &mut current, &mut result);
    result
}

/// All `m`-combinations in lexicographic index order, de-duplicated by value.
fn combination_values(items: &[Term], size: usize) -> Vec<Vec<Term>> {
    fn walk(
        items: &[Term],
        remaining: usize,
        start: usize,
        current: &mut Vec<Term>,
        result: &mut Vec<Vec<Term>>,
    ) {
        if remaining == 0 {
            if !result.contains(current) {
                result.push(current.clone());
            }
            return;
        }
        for index in start..=items.len() - remaining {
            current.push(items[index].clone());
            walk(items, remaining - 1, index + 1, current, result);
            current.pop();
        }
    }

    if size > items.len() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut current = Vec::with_capacity(size);
    walk(items, size, 0, &mut current, &mut result);
    result
}

fn list_term(items: Vec<Term>) -> Term {
    Term::Call("list".to_owned(), items)
}

fn set_term(items: Vec<Term>) -> Term {
    Term::Call("set".to_owned(), items)
}

// ---------------------------------------------------------------------------
// Shared polynomial helpers
// ---------------------------------------------------------------------------

/// Reads a nonnegative integer index no larger than [`MAX_INDEX`].
fn index(term: &Term) -> Option<u32> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 && value.num >= 0 => {
            let value = u32::try_from(value.num).ok()?;
            (value <= MAX_INDEX).then_some(value)
        }
        _ => None,
    }
}

/// Reads a Fibonacci index, returning its magnitude and whether it was
/// negative. Fibonacci numbers extend to negative indices, unlike the other
/// sequences in this module.
fn fibonacci_index(term: &Term) -> Option<(u32, bool)> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => {
            let magnitude = u32::try_from(value.num.unsigned_abs()).ok()?;
            (magnitude <= MAX_INDEX).then_some((magnitude, value.num < 0))
        }
        _ => None,
    }
}

/// Reads a nonnegative partition index no larger than [`MAX_PARTITION`].
fn partition_index(term: &Term) -> Option<u32> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 && value.num >= 0 => {
            let value = u32::try_from(value.num).ok()?;
            (value <= MAX_PARTITION).then_some(value)
        }
        _ => None,
    }
}

/// Reads the optional maximum part of `numbpart`.
fn maximum_part(term: &Term) -> Option<u128> {
    let value = integer_argument(term)?;
    if value < 0 {
        return None;
    }
    u128::try_from(value).ok()
}

/// Builds a polynomial from ascending coefficients and substitutes `argument`.
fn finish_polynomial(coefficients: &[Rat], argument: &Term) -> Term {
    let variable = argument_variable(argument);
    let x = Term::Var(variable.clone());
    let polynomial = polynomial_term(coefficients, &x);
    let term = match argument {
        Term::Var(name) if name == &variable => polynomial,
        _ => {
            // A composite argument such as `5*x` must be distributed over the
            // polynomial, so `euler(2, 5*x)` prints `25*x^2-5*x`. Strip the
            // expansion marker first so the substitution lands in the sum.
            let content = expand::strip_markers(polynomial);
            let substituted = substitute(&content, &variable, argument);
            identity::simplify(&expand::expand(&substituted))
        }
    };
    identity::simplify(&term)
}

/// The temporary variable used to build the expression.
fn argument_variable(argument: &Term) -> String {
    match argument {
        Term::Var(name) => name.clone(),
        _ => "__bernoulli_argument".to_owned(),
    }
}

/// Builds a polynomial term from ascending coefficients by Horner's rule.
fn polynomial_term(coefficients: &[Rat], x: &Term) -> Term {
    let mut result = Term::Num(Value::Exact(Rat::from_int(0)));
    for &coefficient in coefficients.iter().rev() {
        result = Term::Op(
            OpKind::Add,
            vec![
                Term::Op(OpKind::Mul, vec![result, x.clone()]),
                Term::Num(Value::Exact(coefficient)),
            ],
        );
    }
    identity::simplify(&expand::expand(&result))
}

/// Replaces `name` with `value` throughout `term`.
fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, arguments) => Term::Op(
            *op,
            arguments
                .iter()
                .map(|argument| substitute(argument, name, value))
                .collect(),
        ),
        Term::Call(function, arguments) => Term::Call(
            function.clone(),
            arguments
                .iter()
                .map(|argument| substitute(argument, name, value))
                .collect(),
        ),
        _ => term.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbolic::render::render;

    fn int(value: i128) -> Term {
        integer_term_unchecked(value)
    }

    fn text(term: &Term) -> String {
        render(term, 80)
    }

    #[test]
    fn bernoulli_numbers_use_the_maple_sign_convention() {
        assert_eq!(bernoulli_command(&[int(0)]), Some(int(1)));
        assert_eq!(
            bernoulli_command(&[int(1)]),
            Some(Term::Num(Value::Exact(Rat::new(-1, 2).unwrap())))
        );
        assert_eq!(
            bernoulli_command(&[int(2)]),
            Some(Term::Num(Value::Exact(Rat::new(1, 6).unwrap())))
        );
        assert_eq!(bernoulli_command(&[int(3)]), Some(int(0)));
        assert_eq!(
            bernoulli_command(&[int(4)]),
            Some(Term::Num(Value::Exact(Rat::new(-1, 30).unwrap())))
        );
        assert_eq!(
            bernoulli_command(&[int(10)]),
            Some(Term::Num(Value::Exact(Rat::new(5, 66).unwrap())))
        );
    }

    #[test]
    fn bernoulli_polynomials_match_their_numbers() {
        let x = Term::Var("x".to_owned());
        assert_eq!(
            text(&bernoulli_command(&[int(1), x.clone()]).unwrap()),
            "x-1/2"
        );
        assert_eq!(
            text(&bernoulli_command(&[int(2), x.clone()]).unwrap()),
            "x^2-x+1/6"
        );
        assert_eq!(
            text(&bernoulli_command(&[int(3), x]).unwrap()),
            "x^3-3/2*x^2+x/2"
        );
    }

    #[test]
    fn euler_numbers_and_polynomials_match_the_generating_functions() {
        assert_eq!(euler_command(&[int(0)]), Some(int(1)));
        assert_eq!(euler_command(&[int(1)]), Some(int(0)));
        assert_eq!(euler_command(&[int(2)]), Some(int(-1)));
        assert_eq!(euler_command(&[int(4)]), Some(int(5)));
        assert_eq!(euler_command(&[int(6)]), Some(int(-61)));
        assert_eq!(euler_command(&[int(8)]), Some(int(1385)));
        assert_eq!(euler_command(&[int(10)]), Some(int(-50_521)));

        let x = Term::Var("x".to_owned());
        assert_eq!(text(&euler_command(&[int(0), x.clone()]).unwrap()), "1");
        assert_eq!(text(&euler_command(&[int(1), x.clone()]).unwrap()), "x-1/2");
        assert_eq!(text(&euler_command(&[int(2), x.clone()]).unwrap()), "x^2-x");
        assert_eq!(
            text(&euler_command(&[int(3), x.clone()]).unwrap()),
            "x^3-3/2*x^2+1/4"
        );
        assert_eq!(text(&euler_command(&[int(4), x]).unwrap()), "x^4-2*x^3+x");
    }

    #[test]
    fn fibonacci_numbers_and_polynomials_match_the_recurrence() {
        assert_eq!(fibonacci_command(&[int(0)]), Some(int(0)));
        assert_eq!(fibonacci_command(&[int(1)]), Some(int(1)));
        assert_eq!(fibonacci_command(&[int(10)]), Some(int(55)));
        assert_eq!(fibonacci_command(&[int(50)]), Some(int(12_586_269_025)));
        // Negative indices: F(-n) = (-1)^(n+1) F(n).
        assert_eq!(fibonacci_command(&[int(-1)]), Some(int(1)));
        assert_eq!(fibonacci_command(&[int(-2)]), Some(int(-1)));
        assert_eq!(fibonacci_command(&[int(-9)]), Some(int(34)));
        assert_eq!(fibonacci_command(&[int(-10)]), Some(int(-55)));

        let x = Term::Var("x".to_owned());
        assert_eq!(text(&fibonacci_command(&[int(2), x.clone()]).unwrap()), "x");
        assert_eq!(
            text(&fibonacci_command(&[int(3), x.clone()]).unwrap()),
            "x^2+1"
        );
        assert_eq!(
            text(&fibonacci_command(&[int(4), x.clone()]).unwrap()),
            "x^3+2*x"
        );
        assert_eq!(
            text(&fibonacci_command(&[int(6), x.clone()]).unwrap()),
            "x^5+4*x^3+3*x"
        );
        assert_eq!(
            text(&fibonacci_command(&[int(-3), x.clone()]).unwrap()),
            "x^2+1"
        );
        assert_eq!(text(&fibonacci_command(&[int(-4), x]).unwrap()), "-x^3-2*x");
    }

    fn var(name: &str) -> Term {
        Term::Var(name.to_owned())
    }

    fn list(items: Vec<Term>) -> Term {
        Term::Call("list".to_owned(), items)
    }

    fn set(items: Vec<Term>) -> Term {
        Term::Call("set".to_owned(), items)
    }

    #[test]
    fn permute_generates_maple_order() {
        assert_eq!(
            text(&permute_command(&[int(3)]).unwrap()),
            "[[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]]"
        );
        assert_eq!(
            text(&permute_command(&[int(3), int(2)]).unwrap()),
            "[[1, 2], [1, 3], [2, 1], [2, 3], [3, 1], [3, 2]]"
        );
        assert_eq!(
            text(&permute_command(&[list(vec![var("a"), var("b")])]).unwrap()),
            "[[a, b], [b, a]]"
        );
        assert_eq!(
            text(
                &permute_command(&[list(vec![var("a"), var("a"), var("b")]), int(2)]).unwrap()
            ),
            "[[a, a], [a, b], [b, a]]"
        );
        // Sets answer with a list of lists, like Maple.
        assert_eq!(
            text(&permute_command(&[set(vec![var("a"), var("b")])]).unwrap()),
            "[[a, b], [b, a]]"
        );
        assert_eq!(text(&permute_command(&[int(3), int(0)]).unwrap()), "[[]]");
        assert_eq!(text(&permute_command(&[int(3), int(4)]).unwrap()), "[]");
        assert_eq!(permute_command(&[int(-1)]), None);
    }

    #[test]
    fn choose_generates_maple_order_and_keeps_duplicates() {
        assert_eq!(
            text(&choose_command(&[int(3), int(2)]).unwrap()),
            "[[1, 2], [1, 3], [2, 3]]"
        );
        assert_eq!(
            text(
                &choose_command(&[
                    list(vec![var("a"), var("b"), var("b"), var("c")]),
                    int(2)
                ])
                .unwrap()
            ),
            "[[a, b], [a, c], [b, b], [b, c]]"
        );
        assert_eq!(
            text(&choose_command(&[int(2)]).unwrap()),
            "[[], [1], [2], [1, 2]]"
        );
        assert_eq!(
            text(&choose_command(&[set(vec![var("a"), var("b"), var("c")])]).unwrap()),
            "{{}, {a}, {b}, {c}, {a, b}, {a, c}, {b, c}, {a, b, c}}"
        );
        assert_eq!(text(&choose_command(&[int(3), int(0)]).unwrap()), "[[]]");
        assert_eq!(text(&choose_command(&[int(3), int(4)]).unwrap()), "[]");
        assert_eq!(choose_command(&[int(-1)]), None);
    }

    #[test]
    fn partition_counts_match_known_values() {
        assert_eq!(numbpart_command(&[int(0)]), Some(int(1)));
        assert_eq!(numbpart_command(&[int(5)]), Some(int(7)));
        assert_eq!(numbpart_command(&[int(10)]), Some(int(42)));
        assert_eq!(numbpart_command(&[int(20)]), Some(int(627)));
        assert_eq!(numbpart_command(&[int(50)]), Some(int(204_226)));
        assert_eq!(numbpart_command(&[int(100)]), Some(int(190_569_292)));

        assert_eq!(numbpart_command(&[int(5), int(2)]), Some(int(3)));
        assert_eq!(numbpart_command(&[int(5), int(3)]), Some(int(5)));
        assert_eq!(numbpart_command(&[int(4), int(1)]), Some(int(1)));
        assert_eq!(numbpart_command(&[int(0), int(0)]), Some(int(1)));
    }

    #[test]
    fn mipolys_counts_monic_irreducible_polynomials() {
        assert_eq!(mipolys_command(&[int(3), int(5)]), Some(int(40)));
        assert_eq!(mipolys_command(&[int(1), int(2), int(4)]), Some(int(16)));

        assert_eq!(
            text(&mipolys_command(&[int(3), Term::Var("p".to_owned()), int(4)]).unwrap()),
            "p^12/3-p^4/3"
        );
        assert_eq!(
            text(
                &mipolys_command(&[int(3), Term::Var("p".to_owned()), Term::Var("k".to_owned())])
                    .unwrap()
            ),
            "-p^k/3+(p^k)^3/3"
        );
        assert_eq!(
            text(&mipolys_command(&[int(1), Term::Var("p".to_owned())]).unwrap()),
            "p"
        );
        assert_eq!(
            text(&mipolys_command(&[int(2), Term::Var("p".to_owned())]).unwrap()),
            "p^2/2-p/2"
        );
        assert_eq!(
            text(&mipolys_command(&[int(4), Term::Var("p".to_owned())]).unwrap()),
            "p^4/4-p^2/4"
        );
    }
}
