//! Additional Maple `numtheory` commands.
//!
//! Each command stays unevaluated when its arguments are outside the range the
//! implementation can answer exactly, matching the rest of this package.

use std::collections::BTreeMap;

use super::factorization::{MAX_EXACT, factorize, gcd_u128, is_prime_u128, mul_mod, pow_mod};
use super::residues::{jacobi, square_root};
use super::{integer_argument, integer_term, integer_term_unchecked};
use crate::dag::symbol::OpKind;
use crate::symbolic::factor::{coefficients, poly_divmod, poly_to_term, trim};
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::poly::{self, SparsePoly};
use crate::symbolic::simplify_options::HOLD;
use crate::symbolic::value::{Algebraic, Rat, Value};

/// Routes the additional names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "bigomega" => bigomega_command(children),
        "iperfpow" => iperfpow_command(children),
        "iratrecon" => iratrecon_command(children),
        "factorset" => factorset_command(children),
        "isqrfree" => isqrfree_command(children),
        "issqrfree" => issqrfree_command(children),
        "pi" => prime_counting_command(children),
        "safeprime" => safeprime_command(children),
        "mcombine" => mcombine_command(children),
        "quadres" => quadres_command(children),
        "nthpow" => nthpow_command(children),
        "imagunit" => imagunit_command(children),
        "mlog" | "index" => discrete_log_command(children),
        "invphi" => invphi_command(children),
        "mersenne" => mersenne_command(children),
        "fermat" => fermat_command(children),
        "pprimroot" => pprimroot_command(children),
        "rootsunity" => rootsunity_command(children),
        "sum2sqr" => sum2sqr_command(children),
        "pdexpand" => pdexpand_command(children),
        "nthconver" => nthconver_command(children),
        "nthnumer" => nthnumer_command(children),
        "nthdenom" => nthdenom_command(children),
        "cyclotomic" => cyclotomic_command(children),
        "iscyclotomic" => iscyclotomic_command(children),
        "ithrational" => ithrational_command(children),
        "GIgcd" => gi_gcd_command(children),
        "igcdex" => igcdex_command(children),
        "migcdex" => migcdex_command(children),
        "sq2factor" | "Sq2factor" => sq2factor_command(children),
        "thue" => thue_command(children),
        "kronecker" => kronecker_command(children),
        "minkowski" => minkowski_command(children),
        "nearestp" => nearestp_command(children),
        "cfracpol" => cfracpol_command(children),
        "factorEQ" => factor_eq_command(children),
        "integral_basis" => integral_basis_command(children),
        _ => None,
    }
}

/// `bigomega(n)` — the number of prime divisors of `n`, counted with
/// multiplicity. `bigomega(1)` is `0`; the sign of a negative argument is
/// ignored, and zero stays unevaluated.
fn bigomega_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n == 0 {
        return None;
    }
    let magnitude = n.unsigned_abs();
    if magnitude > MAX_EXACT {
        return None;
    }
    let count: u32 = factorize(magnitude)?.into_iter().map(|(_, e)| e).sum();
    integer_term(u128::from(count))
}

/// `iperfpow(n, 'p')` — the largest integer whose `p`-th power is `n`.
///
/// A number that is not a perfect power answers `FAIL`, as in Maple. A numeric
/// argument that is not a positive integer is a domain error, while a symbolic
/// argument stays unevaluated.
fn iperfpow_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() || children.len() > 2 {
        return None;
    }
    let name = children
        .get(1)
        .and_then(crate::symbolic::calculus::assignment_name);
    if children.len() == 2 && name.is_none() {
        return None;
    }

    let Some(value) = collapse(&children[0]).ok().flatten() else {
        return None;
    };
    let Value::Exact(r) = value else {
        return Some(error_term("iperfpow: expected a positive integer"));
    };
    if r.den != 1 || r.num < 1 {
        return Some(error_term("iperfpow: expected a positive integer"));
    }
    let Ok(n) = u128::try_from(r.num) else {
        return Some(Term::Var("FAIL".to_owned()));
    };
    if n < 2 || n > MAX_EXACT {
        return Some(Term::Var("FAIL".to_owned()));
    }
    let factors = factorize(n)?;
    let mut power = 0_u32;
    for (_, exponent) in &factors {
        power = gcd_u128(u128::from(power), u128::from(*exponent)) as u32;
    }
    if power < 2 {
        return Some(Term::Var("FAIL".to_owned()));
    }
    // Maple returns the largest base, so use the smallest admissible exponent
    // rather than the gcd itself: `256 = 16^2`, not `2^8`.
    let exponent = (2..=power).find(|candidate| power % candidate == 0)?;
    power = exponent;
    let mut base = 1_u128;
    for (prime, exponent) in factors {
        base = base.checked_mul(prime.checked_pow(exponent / power)?)?;
    }
    if let Some(name) = name {
        crate::symbolic::calculus::queue_assignment(
            name,
            Term::Num(Value::from_int(i128::from(power))),
        );
    }
    integer_term(base)
}

fn error_term(message: &str) -> Term {
    Term::Call("__error".to_owned(), vec![Term::Var(message.to_owned())])
}

// ---------------------------------------------------------------------------
// iratrecon — rational reconstruction of numbers and containers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct ReconstructionOptions {
    /// Wang numerator and denominator bounds.
    numerator_bound: i128,
    denominator_bound: i128,
    /// Monagan's maximal-quotient algorithm instead of Wang's bounds.
    maxquo: bool,
    /// Quotient threshold for `maxquo`.
    quotient_bound: i128,
    /// Return all coefficients over a common denominator.
    scaled: bool,
}

struct ReconstructionCall {
    modulus: i128,
    options: ReconstructionOptions,
    assignments: Option<(String, String)>,
}

/// A reconstructed value. Keeping the container shape lets the same code
/// handle integers, polynomials, lists, vectors, and matrices, and lets the
/// `scaled`/six-argument forms re-express every leaf over one denominator.
enum Reconstructed {
    Scalar(Rat),
    /// A single entry that could not be reconstructed. Maple's recursive forms
    /// keep `FAIL` at that position instead of failing the whole container.
    Failed,
    List(Vec<Reconstructed>),
    Vector(Vec<Reconstructed>),
    Matrix(Vec<Vec<Reconstructed>>),
    Polynomial(SparsePoly),
}

impl Reconstructed {
    fn has_failed(&self) -> bool {
        match self {
            Self::Failed => true,
            Self::Scalar(_) => false,
            Self::List(items) | Self::Vector(items) => items.iter().any(Self::has_failed),
            Self::Matrix(rows) => rows.iter().flatten().any(Self::has_failed),
            Self::Polynomial(_) => false,
        }
    }

    fn collect_denominators(&self, out: &mut Vec<i128>) {
        match self {
            Self::Failed => {}
            Self::Scalar(value) => out.push(value.den),
            Self::List(items) | Self::Vector(items) => {
                for item in items {
                    item.collect_denominators(out);
                }
            }
            Self::Matrix(rows) => {
                for row in rows {
                    for item in row {
                        item.collect_denominators(out);
                    }
                }
            }
            Self::Polynomial(poly) => {
                let _ = poly.map_rational_coefficients(|value| {
                    out.push(value.den);
                    Some(value)
                });
            }
        }
    }

    /// Rebuild the Maple term, optionally scaling every leaf to `denominator`.
    fn to_term(&self, denominator: Option<i128>) -> Option<Term> {
        match self {
            Self::Failed => Some(Term::Var("FAIL".to_owned())),
            Self::Scalar(value) => {
                let value = match denominator {
                    Some(denominator) => {
                        let factor = denominator.checked_div(value.den)?;
                        Rat::from_int(value.num.checked_mul(factor)?)
                    }
                    None => *value,
                };
                Some(Term::Num(Value::Exact(value)))
            }
            Self::List(items) => Some(Term::Call(
                "list".to_owned(),
                items
                    .iter()
                    .map(|item| item.to_term(denominator))
                    .collect::<Option<Vec<_>>>()?,
            )),
            Self::Vector(items) => Some(Term::Call(
                "Vector".to_owned(),
                items
                    .iter()
                    .map(|item| item.to_term(denominator))
                    .collect::<Option<Vec<_>>>()?,
            )),
            Self::Matrix(rows) => Some(Term::Call(
                "Matrix".to_owned(),
                rows.iter()
                    .map(|row| {
                        Some(Term::Call(
                            "Vector".to_owned(),
                            row.iter()
                                .map(|item| item.to_term(denominator))
                                .collect::<Option<Vec<_>>>()?,
                        ))
                    })
                    .collect::<Option<Vec<_>>>()?,
            )),
            Self::Polynomial(poly) => Some(match denominator {
                Some(denominator) => poly
                    .map_rational_coefficients(|value| {
                        let factor = denominator.checked_div(value.den)?;
                        Rat::new(value.num.checked_mul(factor)?, 1)
                    })?
                    .to_term(),
                None => poly.to_term(),
            }),
        }
    }
}

/// The literal option words, accepting both bare and quoted names.
fn option_word(term: &Term) -> Option<&'static str> {
    let name = match term {
        Term::Var(name) => name.as_str(),
        Term::Call(kind, args) if kind == "uneval" && args.len() == 1 => match &args[0] {
            Term::Var(name) => name.as_str(),
            _ => return None,
        },
        _ => return None,
    };
    match name {
        "maxquo" => Some("maxquo"),
        "scaled" => Some("scaled"),
        _ => None,
    }
}

/// The largest integer `i` with `2*i^2 < m`, Maple's default for both bounds.
fn default_reconstruction_bound(modulus: i128) -> Option<i128> {
    let half = u128::try_from(modulus.checked_sub(1)? / 2).ok()?;
    i128::try_from(integer_sqrt(half)).ok()
}

/// Maple's default `maxquo` threshold: `2*ilog2(m)^3`.
fn default_maxquo_bound(modulus: i128) -> Option<i128> {
    let modulus = u128::try_from(modulus).ok()?;
    let bits = u128::BITS - modulus.leading_zeros() - 1;
    2i128.checked_mul(i128::from(bits).checked_pow(3)?)
}

fn lcm_i128(left: i128, right: i128) -> Option<i128> {
    let divisor = Rat::gcd(left.unsigned_abs(), right.unsigned_abs()) as i128;
    left.checked_div(divisor)?.checked_mul(right)
}

/// Parses the documented calling sequences. `None` means the call is outside
/// the supported syntax and stays unevaluated.
fn reconstruction_call(children: &[Term]) -> Option<ReconstructionCall> {
    if children.len() < 2 {
        return None;
    }
    let modulus = integer_argument(&children[1])?;
    if modulus < 2 {
        return None;
    }

    let mut rest = &children[2..];
    let scaled = rest
        .last()
        .is_some_and(|term| option_word(term) == Some("scaled"));
    if scaled {
        rest = &rest[..rest.len() - 1];
    }
    let maxquo = rest
        .first()
        .is_some_and(|term| option_word(term) == Some("maxquo"));
    if maxquo {
        rest = &rest[1..];
    }
    if rest.iter().any(|term| option_word(term).is_some()) {
        return None;
    }

    let mut numbers = Vec::new();
    let mut names = Vec::new();
    for term in rest {
        if let Some(number) = integer_argument(term) {
            numbers.push(number);
        } else if let Some(name) = crate::symbolic::calculus::assignment_name(term) {
            names.push(name);
        } else {
            return None;
        }
    }
    if scaled && !names.is_empty() {
        return None;
    }
    let assignments = match names.as_slice() {
        [] => None,
        [numerator, denominator] => Some((numerator.clone(), denominator.clone())),
        _ => return None,
    };

    let bound = default_reconstruction_bound(modulus)?;
    let quotient_bound = default_maxquo_bound(modulus)?;
    let (numerator_bound, denominator_bound, quotient_bound) = if maxquo {
        match numbers.as_slice() {
            [] => (bound, bound, quotient_bound),
            [q] => (bound, bound, *q),
            _ => return None,
        }
    } else {
        match numbers.as_slice() {
            [] => (bound, bound, quotient_bound),
            [n, d] => (*n, *d, quotient_bound),
            _ => return None,
        }
    };
    if numerator_bound < 1 || denominator_bound < 1 || quotient_bound < 1 {
        return None;
    }

    Some(ReconstructionCall {
        modulus,
        options: ReconstructionOptions {
            numerator_bound,
            denominator_bound,
            maxquo,
            quotient_bound,
            scaled,
        },
        assignments,
    })
}

/// Wang's rational reconstruction: walk the Euclidean remainders until a
/// denominator is within `D` and the matching numerator is within `N`.
fn wang_reconstruct(u: i128, m: i128, n_bound: i128, d_bound: i128) -> Option<Rat> {
    let (mut r0, mut t0) = (m, 0i128);
    let (mut r1, mut t1) = (u.rem_euclid(m), 1i128);
    while r1 != 0 {
        let quotient = r0.checked_div(r1)?;
        let next_r = r0.checked_sub(quotient.checked_mul(r1)?)?;
        let next_t = t0.checked_sub(quotient.checked_mul(t1)?)?;
        (r0, t0) = (r1, t1);
        (r1, t1) = (next_r, next_t);
        if t0 == 0 {
            continue;
        }
        if t0.unsigned_abs() <= d_bound.unsigned_abs()
            && r0.unsigned_abs() <= n_bound.unsigned_abs()
            && Rat::gcd(r0.unsigned_abs(), t0.unsigned_abs()) == 1
        {
            let (numerator, denominator) = if t0 < 0 {
                (r0.checked_neg()?, t0.checked_neg()?)
            } else {
                (r0, t0)
            };
            return Rat::new(numerator, denominator);
        }
        if t0.unsigned_abs() > d_bound.unsigned_abs() {
            break;
        }
    }
    None
}

/// Monagan's maximal-quotient reconstruction. The convergent following the
/// largest Euclidean quotient is the answer once that quotient exceeds `Q`.
fn maxquo_reconstruct(u: i128, m: i128, q_bound: i128) -> Option<Rat> {
    let (mut r0, mut t0) = (m, 0i128);
    let (mut r1, mut t1) = (u.rem_euclid(m), 1i128);
    let mut numerator = 0i128;
    let mut denominator = 0i128;
    let mut threshold = q_bound;
    while r1 != 0 && r0 > threshold {
        let quotient = r0 / r1;
        if quotient > threshold {
            numerator = r1;
            denominator = t1;
            threshold = quotient;
        }
        let next_r = r0.checked_sub(quotient.checked_mul(r1)?)?;
        let next_t = t0.checked_sub(quotient.checked_mul(t1)?)?;
        (r0, t0) = (r1, t1);
        (r1, t1) = (next_r, next_t);
    }
    if denominator == 0 || Rat::gcd(numerator.unsigned_abs(), denominator.unsigned_abs()) != 1 {
        return None;
    }
    if denominator < 0 {
        numerator = numerator.checked_neg()?;
        denominator = denominator.checked_neg()?;
    }
    Rat::new(numerator, denominator)
}

fn reconstruct_residue(u: i128, options: &ReconstructionOptions, modulus: i128) -> Option<Rat> {
    let u = u.rem_euclid(modulus);
    if u == 0 {
        return Some(Rat::from_int(0));
    }
    if options.maxquo {
        maxquo_reconstruct(u, modulus, options.quotient_bound)
    } else {
        wang_reconstruct(
            u,
            modulus,
            options.numerator_bound,
            options.denominator_bound,
        )
    }
}

/// `None` is an unsupported shape; `Some(None)` is Maple's `FAIL`.
fn reconstruct_term(
    term: &Term,
    modulus: i128,
    options: &ReconstructionOptions,
) -> Option<Option<Reconstructed>> {
    if let Some(value) = collapse(term).ok().flatten() {
        let Value::Exact(value) = value else {
            return None;
        };
        let residue = poly::reduce_rat_mod(value, modulus)?;
        return Some(
            reconstruct_residue(residue.num, options, modulus).map(Reconstructed::Scalar),
        );
    }

    match term {
        Term::Call(name, items) if name == "list" || name == "Vector" => {
            let mut reconstructed = Vec::with_capacity(items.len());
            for item in items {
                match reconstruct_term(item, modulus, options)? {
                    Some(value) => reconstructed.push(value),
                    None => reconstructed.push(Reconstructed::Failed),
                }
            }
            let value = if name == "list" {
                Reconstructed::List(reconstructed)
            } else {
                Reconstructed::Vector(reconstructed)
            };
            Some(Some(value))
        }
        Term::Call(name, rows) if name == "Matrix" => {
            let mut reconstructed = Vec::with_capacity(rows.len());
            for row in rows {
                let Term::Call(row_name, items) = row else {
                    return None;
                };
                if row_name != "Vector" && row_name != "list" {
                    return None;
                }
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    match reconstruct_term(item, modulus, options)? {
                        Some(value) => values.push(value),
                        None => values.push(Reconstructed::Failed),
                    }
                }
                reconstructed.push(values);
            }
            Some(Some(Reconstructed::Matrix(reconstructed)))
        }
        _ => {
            let reduced = SparsePoly::from_term(term)?.reduce_mod(modulus)?;
            let mut failed = false;
            let coefficients = reduced.map_rational_coefficients(|coefficient| {
                if coefficient.den != 1 {
                    failed = true;
                    return Some(Rat::from_int(0));
                }
                match reconstruct_residue(coefficient.num, options, modulus) {
                    Some(value) => Some(value),
                    None => {
                        failed = true;
                        Some(Rat::from_int(0))
                    }
                }
            })?;
            if failed {
                Some(None)
            } else {
                Some(Some(Reconstructed::Polynomial(coefficients)))
            }
        }
    }
}

/// `iratrecon(u, m[, N, D | maxquo[, Q] | scaled][, num, den])` — reconstruct
/// rationals from their images modulo `m`, optionally over a common denominator.
fn iratrecon_command(children: &[Term]) -> Option<Term> {
    let call = reconstruction_call(children)?;
    let reconstructed = match reconstruct_term(&children[0], call.modulus, &call.options)? {
        Some(value) => value,
        None => {
            return Some(if call.assignments.is_some() {
                boolean(false)
            } else {
                Term::Var("FAIL".to_owned())
            });
        }
    };

    if reconstructed.has_failed() {
        if call.assignments.is_some() {
            return Some(boolean(false));
        }
        if call.options.scaled {
            return Some(Term::Var("FAIL".to_owned()));
        }
        return reconstructed.to_term(None);
    }

    // `scaled` selects a common-denominator reconstruction algorithm; it does
    // not change the displayed answer. Only the six-argument syntax exposes
    // the common denominator as a separate result.
    if call.assignments.is_none() {
        return reconstructed.to_term(None);
    }

    let mut denominators = Vec::new();
    reconstructed.collect_denominators(&mut denominators);
    let common_denominator = denominators
        .into_iter()
        .try_fold(1i128, lcm_i128)?;

    if let Some((numerator_name, denominator_name)) = call.assignments {
        crate::symbolic::calculus::queue_assignment(
            numerator_name,
            reconstructed.to_term(Some(common_denominator))?,
        );
        crate::symbolic::calculus::queue_assignment(
            denominator_name,
            Term::Num(Value::from_int(common_denominator)),
        );
        Some(boolean(true))
    } else {
        reconstructed.to_term(Some(common_denominator))
    }
}

/// `factorset(n)` — the set of distinct prime factors of `n`. The sign is
/// ignored, `factorset(1)` is the empty set, and zero stays unevaluated.
fn factorset_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n == 0 {
        return None;
    }
    let factors = factorize(n.unsigned_abs())?;
    let terms: Option<Vec<Term>> = factors
        .into_iter()
        .map(|(prime, _)| integer_term(prime))
        .collect();
    Some(Term::Call("set".to_owned(), terms?))
}

/// Maple's `true`/`false` answers.
fn boolean(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

/// `isqrfree(n)` — square-free factorization `[u, [[f1, e1], ...]]`.
///
/// Prime factors sharing an exponent are multiplied into one factor, so
/// `180 = 5 * 6^2` becomes `[1, [[5, 1], [6, 2]]]`. Negative integers keep the
/// sign in `u`; zero is represented by `[0, []]`.
fn isqrfree_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n == 0 {
        return Some(square_free_decomposition(0, Vec::new()));
    }
    let magnitude = n.unsigned_abs();
    if magnitude > MAX_EXACT {
        return None;
    }
    let sign = if n < 0 { -1 } else { 1 };
    let mut by_exponent: BTreeMap<u32, u128> = BTreeMap::new();
    for (prime, exponent) in factorize(magnitude)? {
        let factor = by_exponent.entry(exponent).or_insert(1);
        *factor = factor.checked_mul(prime)?;
    }
    let factors = by_exponent
        .into_iter()
        .map(|(exponent, factor)| {
            Some(Term::Call(
                "list".to_owned(),
                vec![integer_term(factor)?, integer_term(u128::from(exponent))?],
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(square_free_decomposition(sign, factors))
}

fn square_free_decomposition(sign: i128, factors: Vec<Term>) -> Term {
    Term::Call(
        "list".to_owned(),
        vec![
            integer_term_unchecked(sign),
            Term::Call("list".to_owned(), factors),
        ],
    )
}

/// `issqrfree(n)` — whether `n` is squarefree. `1` is squarefree; zero and
/// inputs outside the deterministic factorization range stay unevaluated.
fn issqrfree_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n == 0 {
        return None;
    }
    let factors = factorize(n.unsigned_abs())?;
    Some(boolean(factors.iter().all(|(_, exponent)| *exponent == 1)))
}

/// `pi(n)` — the number of primes at most `n`, by sieve of Eratosthenes.
const SIEVE_LIMIT: u128 = 10_000_000;

fn prime_counting_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n < 2 {
        return Some(integer_term_unchecked(0));
    }
    let n = u128::try_from(n).ok()?;
    if n > SIEVE_LIMIT {
        return None;
    }
    let mut composite = vec![false; (n + 1) as usize];
    let mut count = 0u128;
    for candidate in 2..=n {
        if !composite[candidate as usize] {
            count += 1;
            if candidate <= n / candidate {
                let mut multiple = candidate * candidate;
                while multiple <= n {
                    composite[multiple as usize] = true;
                    multiple += candidate;
                }
            }
        }
    }
    integer_term(count)
}

/// `safeprime(n)` — the least prime `p > n` with `(p-1)/2` also prime.
fn safeprime_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    let mut candidate = n.checked_add(1)?.max(2);
    for _ in 0..10_000 {
        let half = candidate.checked_sub(1)? / 2;
        if let (Ok(p), Ok(h)) = (u128::try_from(candidate), u128::try_from(half))
            && is_prime_u128(p)
            && is_prime_u128(h)
        {
            return integer_term(p);
        }
        candidate = candidate.checked_add(1)?;
    }
    None
}

/// Extended Euclid: `(g, x, y)` with `a*x + b*y = g` for positive `a, b`.
fn extended_gcd(a: i128, b: i128) -> (i128, i128, i128) {
    let (mut old_r, mut r) = (a, b);
    let (mut old_s, mut s) = (1i128, 0i128);
    let (mut old_t, mut t) = (0i128, 1i128);
    while r != 0 {
        let quotient = old_r / r;
        (old_r, r) = (r, old_r - quotient * r);
        (old_s, s) = (s, old_s - quotient * s);
        (old_t, t) = (t, old_t - quotient * t);
    }
    (old_r, old_s, old_t)
}

/// The inverse of `a` modulo `m`, for coprime positive `a` and `m > 1`.
fn inverse_mod(a: i128, m: i128) -> Option<i128> {
    let (g, x, _) = extended_gcd(a, m);
    (g == 1).then(|| x.rem_euclid(m))
}

/// `mcombine(a, ra, b, rb)` — the least nonnegative solution of the two
/// congruences `x = ra (mod a)`, `x = rb (mod b)`, or `FAIL` when they clash.
fn mcombine_command(children: &[Term]) -> Option<Term> {
    let [a, ra, b, rb] = children else {
        return None;
    };
    let (a, ra, b, rb) = (
        integer_argument(a)?,
        integer_argument(ra)?,
        integer_argument(b)?,
        integer_argument(rb)?,
    );
    if a < 1 || b < 1 {
        return None;
    }
    let (d, _, _) = extended_gcd(a, b);
    let difference = rb.checked_sub(ra)?;
    if difference % d != 0 {
        return Some(Term::Var("FAIL".to_owned()));
    }
    let modulus = b / d;
    let step = if modulus == 1 {
        0
    } else {
        let inverse = inverse_mod((a / d).rem_euclid(modulus), modulus)?;
        (difference / d).rem_euclid(modulus) * inverse % modulus
    };
    let solution = ra.checked_add(a.checked_mul(step)?)?;
    Some(integer_term_unchecked(solution.rem_euclid(a.checked_mul(modulus)?)))
}

/// `quadres(a, b)` — Maple's generalized Legendre symbol. It is the product
/// of the Kronecker symbols at the prime factors of `b`, with a zero factor
/// (a numerator divisible by that prime) counted as a residue, as Maple does.
fn quadres_command(children: &[Term]) -> Option<Term> {
    let [a, b] = children else {
        return None;
    };
    let a = integer_argument(a)?;
    let b = integer_argument(b)?;
    if b < 1 {
        return None;
    }
    let modulus = u128::try_from(b).ok()?;
    let mut result = 1i128;
    for (prime, _) in factorize(modulus)? {
        let symbol = if prime == 2 {
            let residue = a.rem_euclid(8);
            if residue % 2 == 0 {
                0
            } else if residue == 1 || residue == 7 {
                1
            } else {
                -1
            }
        } else {
            jacobi(a, prime)
        };
        result *= if symbol == 0 { 1 } else { symbol };
    }
    Some(integer_term_unchecked(result))
}

/// `nthpow(m, n)` — `b^n` where `b` is the largest integer whose `n`-th power
/// divides `m`. The sign of `m` is ignored and zero stays unevaluated.
fn nthpow_command(children: &[Term]) -> Option<Term> {
    let [m, n] = children else {
        return None;
    };
    let m = integer_argument(m)?;
    let n = integer_argument(n)?;
    if m == 0 || n < 1 {
        return None;
    }
    let exponent = u32::try_from(n).ok()?;
    let mut base = 1u128;
    for (prime, power) in factorize(m.unsigned_abs())? {
        base = base.checked_mul(prime.checked_pow(power / exponent)?)?;
    }
    integer_term(base.checked_pow(exponent)?)
}

/// `imagunit(n)` — a square root of `-1` modulo `n`, or `FAIL` when there is
/// none. Moduli larger than the deterministic square-root search stay open.
fn imagunit_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n < 2 {
        return None;
    }
    let modulus = u128::try_from(n).ok()?;
    match square_root(modulus - 1, modulus)? {
        Some(root) => integer_term(root),
        None => Some(Term::Var("FAIL".to_owned())),
    }
}

/// `mlog(x, a, n)` and its alias `index(x, a, n)` — the least exponent `k`
/// with `a^k = x (mod n)`, or `FAIL`. An optional fourth argument (the output
/// name for the characteristic or a `method=...` equation) does not change
/// the answer here.
fn discrete_log_command(children: &[Term]) -> Option<Term> {
    let (x, a, n) = match children {
        [x, a, n] | [x, a, n, _] => (x, a, n),
        _ => return None,
    };
    let n = integer_argument(n)?;
    if n < 2 || n > 100_000 {
        return None;
    }
    let modulus = u128::try_from(n).ok()?;
    let target = integer_argument(x)?.rem_euclid(modulus as i128) as u128;
    let base = integer_argument(a)?.rem_euclid(modulus as i128) as u128;
    let mut power = 1u128;
    for exponent in 0..modulus {
        if power == target {
            return integer_term(exponent);
        }
        power = mul_mod(power, base, modulus);
    }
    Some(Term::Var("FAIL".to_owned()))
}

/// `invphi(m)` — the set of integers `n` with Euler's totient `phi(n) = m`.
/// A sieve evaluates every candidate up to `4*m + 2`, which covers all
/// preimages for the supported range of `m`.
fn invphi_command(children: &[Term]) -> Option<Term> {
    let [m] = children else {
        return None;
    };
    let m = integer_argument(m)?;
    if m < 1 {
        return None;
    }
    let m = u128::try_from(m).ok()?;
    if m > 100_000 {
        return None;
    }
    let bound = m.checked_mul(4)?.checked_add(2)?;
    let mut phi: Vec<u128> = (0..=bound).collect();
    for prime in 2..=bound {
        if phi[prime as usize] == prime {
            let mut value = prime;
            while value <= bound {
                phi[value as usize] -= phi[value as usize] / prime;
                value += prime;
            }
        }
    }
    let terms: Option<Vec<Term>> = (1..=bound)
        .filter(|n| phi[*n as usize] == m)
        .map(integer_term)
        .collect();
    Some(Term::Call("set".to_owned(), terms?))
}

/// Exponents of the Mersenne primes representable in `i128`.
const MERSENNE_EXPONENTS: [u32; 12] = [2, 3, 5, 7, 13, 17, 19, 31, 61, 89, 107, 127];

/// `mersenne(n)` — `2^n - 1` when that number is known prime, `false` for a
/// composite exponent and `FAIL` when primality is not decided here.
/// `mersenne([i])` returns the `i`-th Mersenne prime.
fn mersenne_command(children: &[Term]) -> Option<Term> {
    let [argument] = children else {
        return None;
    };
    if let Term::Call(name, terms) = argument
        && name == "list"
        && let [Term::Num(Value::Exact(index))] = terms.as_slice()
        && index.den == 1
    {
        let position = usize::try_from(index.num.checked_sub(1)?).ok()?;
        let exponent = *MERSENNE_EXPONENTS.get(position)?;
        return integer_term(2u128.checked_pow(exponent)?.checked_sub(1)?);
    }

    let n = integer_argument(argument)?;
    if n < 1 {
        return None;
    }
    let exponent = u32::try_from(n).ok()?;
    if exponent < 2 || !is_prime_u128(u128::from(exponent)) {
        return Some(boolean(false));
    }
    if exponent > 127 {
        return Some(Term::Var("FAIL".to_owned()));
    }
    let value = 2u128.checked_pow(exponent)?.checked_sub(1)?;
    if is_prime_u128(value) {
        integer_term(value)
    } else {
        Some(Term::Var("FAIL".to_owned()))
    }
}

/// `fermat(n)` — `2^(2^n) + 1`, and `fermat()` — the representable Fermat
/// numbers. The optional second argument (a name receiving primality
/// information in Maple) is accepted but cannot be assigned here.
fn fermat_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        let terms: Option<Vec<Term>> = (0..=6).map(fermat_number).collect();
        return Some(Term::Call("list".to_owned(), terms?));
    }
    let ([n] | [n, _]) = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n < 0 {
        return None;
    }
    fermat_number(u32::try_from(n).ok()?)
}

/// A Fermat number small enough for the exact integer representation.
fn fermat_number(n: u32) -> Option<Term> {
    if n > 6 {
        return None;
    }
    let exponent = u32::try_from(1u128.checked_shl(n)?).ok()?;
    integer_term(2u128.checked_pow(exponent)?.checked_add(1)?)
}

/// Euler's totient from a prime factorization.
fn totient(factors: &[(u128, u32)]) -> Option<u128> {
    let mut result = factors.first()?.0.checked_sub(1)?;
    for (prime, _) in &factors[1..] {
        result = result.checked_mul(prime.checked_sub(1)?)?;
    }
    Some(result)
}

fn multiplicative_order(a: u128, n: u128, phi: u128, phi_factors: &[(u128, u32)]) -> Option<u128> {
    let mut order = phi;
    for &(prime, _) in phi_factors {
        while order % prime == 0 && pow_mod(a, order / prime, n) == 1 {
            order /= prime;
        }
    }
    (order >= 1).then_some(order)
}

fn has_primitive_root(n: u128, factors: &[(u128, u32)]) -> bool {
    if n == 2 || n == 4 {
        return true;
    }
    match factors {
        [(prime, _)] => *prime != 2,
        [(2, 1), (prime, _)] => *prime != 2,
        _ => false,
    }
}

/// Whether no `x` satisfies `x^r = y (mod n)` for a prime divisor `r` of
/// `phi(n)`. This is Maple's fallback when `n` has no primitive roots.
fn is_pseudo_root(y: u128, n: u128, phi_factors: &[(u128, u32)]) -> bool {
    if gcd_u128(y, n) != 1 {
        return false;
    }
    for &(prime, _) in phi_factors {
        for x in 0..n {
            if pow_mod(x, prime, n) == y {
                return false;
            }
        }
    }
    true
}

/// `pprimroot(n)` and `pprimroot(g, n)` — the least primitive root of `n`, or
/// the first one after `g`. When `n` has no primitive roots, Maple returns a
/// pseudo-root: a unit that is not a power of any prime order divisor.
fn pprimroot_command(children: &[Term]) -> Option<Term> {
    let (start, n_term) = match children {
        [n] => (1i128, n),
        [g, n] => (integer_argument(g)?.checked_add(1)?, n),
        _ => return None,
    };
    if start < 1 {
        return None;
    }
    let n = integer_argument(n_term)?;
    if n < 2 || n > 10_000 {
        return None;
    }
    let n = n as u128;
    let factors = factorize(n)?;
    let phi = totient(&factors)?;
    let phi_factors = factorize(phi)?;
    let primitive = has_primitive_root(n, &factors);
    let start = (start as u128).max(1);
    for candidate in start..start.checked_add(n)? {
        let y = candidate % n;
        if y == 0 || gcd_u128(y, n) != 1 {
            continue;
        }
        if primitive {
            if multiplicative_order(y, n, phi, &phi_factors) == Some(phi) {
                return integer_term(y);
            }
        } else if is_pseudo_root(y, n, &phi_factors) {
            return integer_term(y);
        }
    }
    None
}

/// `rootsunity(p, r)` — all `p`-th roots of unity modulo `r`, where `p` is
/// prime. The modulus search is bounded so the answer stays deterministic.
fn rootsunity_command(children: &[Term]) -> Option<Term> {
    let [p, r] = children else {
        return None;
    };
    let p = integer_argument(p)?;
    let r = integer_argument(r)?;
    if p < 2 || r < 2 || r > 100_000 {
        return None;
    }
    let (p, r) = (p as u128, r as u128);
    if !is_prime_u128(p) {
        return None;
    }
    let mut roots = Vec::new();
    for candidate in 1..r {
        if pow_mod(candidate, p, r) == 1 {
            roots.push(integer_term(candidate)?);
        }
    }
    Some(Term::Call("list".to_owned(), roots))
}

fn integer_sqrt(value: u128) -> u128 {
    let mut low = 0u128;
    let mut high = 1u128;
    while high <= value / high {
        high <<= 1;
    }
    while low + 1 < high {
        let mid = low + (high - low) / 2;
        if mid <= value / mid {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

fn is_square(value: u128) -> Option<u128> {
    let root = integer_sqrt(value);
    (root.checked_mul(root) == Some(value)).then_some(root)
}

/// `sum2sqr(n)` — every pair of non-negative integers `(a, b)` with
/// `a <= b` and `a^2 + b^2 = n`, in increasing order of `a`.
fn sum2sqr_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let n = integer_argument(n)?;
    if n < 0 {
        return None;
    }
    let n = u128::try_from(n).ok()?;
    let limit = integer_sqrt(n);
    let mut pairs = Vec::new();
    for a in 0..=limit {
        let a_squared = a.checked_mul(a)?;
        let remainder = n.checked_sub(a_squared)?;
        if let Some(b) = is_square(remainder)
            && a <= b
        {
            pairs.push(Term::Call(
                "list".to_owned(),
                vec![integer_term(a)?, integer_term(b)?],
            ));
        }
    }
    Some(Term::Call("list".to_owned(), pairs))
}

fn rational_argument(term: &Term) -> Option<Rat> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) => Some(value),
        _ => None,
    }
}

fn digit_list(digits: &[u128]) -> Option<Term> {
    let terms: Option<Vec<Term>> = digits.iter().copied().map(integer_term).collect();
    Some(Term::Call("list".to_owned(), terms?))
}

/// `pdexpand(n)` — the periodic decimal expansion as
/// `PDEXPAND(sign, integer_part, nonperiodic_digits, periodic_digits)`.
fn pdexpand_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let value = rational_argument(n)?;
    if value.den < 1 || value.den > 1_000_000_000 {
        return None;
    }
    let sign = if value.num < 0 { -1 } else { 1 };
    let numerator = value.num.unsigned_abs();
    let denominator = value.den as u128;
    let integer_part = numerator / denominator;
    let mut remainder = numerator % denominator;
    let mut digits = Vec::new();
    let mut seen: Vec<(u128, usize)> = Vec::new();
    let period_start = loop {
        if let Some((_, position)) = seen.iter().find(|(value, _)| *value == remainder) {
            break *position;
        }
        if digits.len() > 1000 {
            return None;
        }
        seen.push((remainder, digits.len()));
        let scaled = remainder.checked_mul(10)?;
        digits.push(scaled / denominator);
        remainder = scaled % denominator;
    };
    let (nonperiodic, periodic) = digits.split_at(period_start);
    Some(Term::Call(
        "PDEXPAND".to_owned(),
        vec![
            integer_term_unchecked(sign),
            integer_term(integer_part)?,
            digit_list(nonperiodic)?,
            digit_list(periodic)?,
        ],
    ))
}

fn integer_list(term: &Term) -> Option<Vec<i128>> {
    let Term::Call(name, terms) = term else {
        return None;
    };
    if name != "list" {
        return None;
    }
    terms.iter().map(integer_argument).collect()
}

/// The numerator and denominator of `p_n/q_n` for a simple continued
/// fraction, using the standard three-term recurrence.
fn convergent(quotients: &[i128], index: usize) -> Option<(i128, i128)> {
    let (mut previous_numerator, mut numerator) = (0i128, 1i128);
    let (mut previous_denominator, mut denominator) = (1i128, 0i128);
    for (position, quotient) in quotients.iter().enumerate() {
        let next_numerator = quotient
            .checked_mul(numerator)?
            .checked_add(previous_numerator)?;
        let next_denominator = quotient
            .checked_mul(denominator)?
            .checked_add(previous_denominator)?;
        previous_numerator = numerator;
        numerator = next_numerator;
        previous_denominator = denominator;
        denominator = next_denominator;
        if position == index {
            return Some((numerator, denominator));
        }
    }
    None
}

fn convergent_arguments(children: &[Term]) -> Option<(Vec<i128>, usize)> {
    let [cf, index] = children else {
        return None;
    };
    let quotients = integer_list(cf)?;
    let index = usize::try_from(integer_argument(index)?).ok()?;
    if index >= quotients.len() || quotients.len() > 100 {
        return None;
    }
    Some((quotients, index))
}

/// `nthconver(cf, n)` — the `n`-th convergent of a simple continued fraction.
fn nthconver_command(children: &[Term]) -> Option<Term> {
    let (quotients, index) = convergent_arguments(children)?;
    let (numerator, denominator) = convergent(&quotients, index)?;
    Some(Term::Num(Value::Exact(Rat::new(numerator, denominator)?)))
}

/// `nthnumer(cf, n)` — the numerator of the `n`-th convergent.
fn nthnumer_command(children: &[Term]) -> Option<Term> {
    let (quotients, index) = convergent_arguments(children)?;
    let (numerator, _) = convergent(&quotients, index)?;
    Some(integer_term_unchecked(numerator))
}

/// `nthdenom(cf, n)` — the denominator of the `n`-th convergent.
fn nthdenom_command(children: &[Term]) -> Option<Term> {
    let (quotients, index) = convergent_arguments(children)?;
    let (_, denominator) = convergent(&quotients, index)?;
    Some(integer_term_unchecked(denominator))
}

fn divisors(n: u32) -> Vec<u32> {
    let mut result = Vec::new();
    for candidate in 1..=n {
        if n % candidate == 0 {
            result.push(candidate);
        }
    }
    result
}

/// The `n`-th cyclotomic polynomial as dense coefficients, lowest degree
/// first. The recursion divides `x^n - 1` by the cyclotomic polynomials of
/// the proper divisors of `n`.
fn cyclotomic_polynomial(n: u32) -> Option<Vec<Rat>> {
    if n == 0 || n > 500 {
        return None;
    }
    let mut polynomial = vec![Rat::from_int(0); n as usize + 1];
    polynomial[0] = Rat::from_int(-1);
    polynomial[n as usize] = Rat::from_int(1);
    for divisor in divisors(n).into_iter().filter(|d| *d < n) {
        let factor = cyclotomic_polynomial(divisor)?;
        let (quotient, remainder) = poly_divmod(&polynomial, &factor)?;
        if trim(remainder).iter().any(|coefficient| coefficient.num != 0) {
            return None;
        }
        polynomial = quotient;
    }
    Some(trim(polynomial))
}

/// `cyclotomic(n, x)` — the `n`-th cyclotomic polynomial in `x`.
fn cyclotomic_command(children: &[Term]) -> Option<Term> {
    let [n, variable] = children else {
        return None;
    };
    let Term::Var(name) = variable else {
        return None;
    };
    let n = u32::try_from(integer_argument(n)?).ok()?;
    Some(poly_to_term(&cyclotomic_polynomial(n)?, name))
}

/// `iscyclotomic(m, x)` — whether `m` is a cyclotomic polynomial in `x`.
/// An optional third argument (the Maple output name for the order) is
/// accepted but not assigned here.
fn iscyclotomic_command(children: &[Term]) -> Option<Term> {
    let (polynomial, variable) = match children {
        [polynomial, Term::Var(name)] => (polynomial, name.as_str()),
        [polynomial, Term::Var(name), _] => (polynomial, name.as_str()),
        _ => return None,
    };
    let actual = trim(coefficients(polynomial, variable)?);
    if actual.len() < 2 {
        return Some(boolean(false));
    }
    for order in 1..=500 {
        let expected = cyclotomic_polynomial(order)?;
        if trim(expected) == actual {
            return Some(boolean(true));
        }
    }
    Some(boolean(false))
}

fn stern(n: u128, memo: &mut std::collections::HashMap<u128, u128>) -> Option<u128> {
    if n == 0 {
        return Some(0);
    }
    if n == 1 {
        return Some(1);
    }
    if let Some(value) = memo.get(&n) {
        return Some(*value);
    }
    let key = n;
    let value = if n % 2 == 0 {
        stern(n / 2, memo)?
    } else {
        let half = n / 2;
        stern(half, memo)?.checked_add(stern(half + 1, memo)?)?
    };
    memo.insert(key, value);
    Some(value)
}

/// `ithrational(i)` — the `i`-th positive rational in the Calkin–Wilf
/// enumeration. Index `0` and index `1` are both `1`.
fn ithrational_command(children: &[Term]) -> Option<Term> {
    let [index] = children else {
        return None;
    };
    let index = u128::try_from(integer_argument(index)?).ok()?;
    if index > 1_000_000_000 {
        return None;
    }
    if index <= 1 {
        return Some(Term::Num(Value::Exact(Rat::from_int(1))));
    }
    let mut memo = std::collections::HashMap::new();
    let numerator = stern(index, &mut memo)?;
    let denominator = stern(index.checked_add(1)?, &mut memo)?;
    Some(Term::Num(Value::Exact(Rat::new(
        i128::try_from(numerator).ok()?,
        i128::try_from(denominator).ok()?,
    )?)))
}

fn gaussian_integer(term: &Term) -> Option<(i128, i128)> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 => Some((value.num, 0)),
        Value::Complex(re, im) => Some((re.to_rational()?.num, im.to_rational()?.num)),
        _ => None,
    }
}

fn gaussian_term(value: (i128, i128)) -> Term {
    Term::Num(Value::complex(
        Algebraic::rational(Rat::from_int(value.0)),
        Algebraic::rational(Rat::from_int(value.1)),
    ))
}

fn gaussian_norm(value: (i128, i128)) -> Option<i128> {
    value.0.checked_mul(value.0)?.checked_add(value.1.checked_mul(value.1)?)
}

/// Euclidean quotient and remainder for Gaussian integers. The quotient is
/// obtained by rounding the real and imaginary parts of the exact quotient.
fn gaussian_divrem(a: (i128, i128), b: (i128, i128)) -> Option<((i128, i128), (i128, i128))> {
    let denominator = gaussian_norm(b)?;
    if denominator == 0 {
        return None;
    }
    let real = a.0.checked_mul(b.0)?.checked_add(a.1.checked_mul(b.1)?)?;
    let imaginary = a.1.checked_mul(b.0)?.checked_sub(a.0.checked_mul(b.1)?)?;
    let quotient = (
        (real as f64 / denominator as f64).round() as i128,
        (imaginary as f64 / denominator as f64).round() as i128,
    );
    let remainder = (
        a.0.checked_sub(quotient.0.checked_mul(b.0)?.checked_sub(quotient.1.checked_mul(b.1)?)?)?,
        a.1.checked_sub(quotient.0.checked_mul(b.1)?.checked_add(quotient.1.checked_mul(b.0)?)?)?,
    );
    Some((quotient, remainder))
}

fn gaussian_gcd(mut a: (i128, i128), mut b: (i128, i128)) -> Option<(i128, i128)> {
    for _ in 0..1000 {
        if b == (0, 0) {
            break;
        }
        let (_, remainder) = gaussian_divrem(a, b)?;
        a = b;
        b = remainder;
    }
    let (re, im) = a;
    let associates = [
        (re, im),
        (-re, -im),
        (-im, re),
        (im, -re),
    ];
    associates
        .iter()
        .copied()
        .find(|candidate| candidate.0 > 0 && candidate.1 >= 0)
        .or_else(|| {
            associates
                .iter()
                .copied()
                .find(|candidate| candidate.0 == 0 && candidate.1 > 0)
        })
}

/// `GIgcd(...)` — the first-quadrant associate of a gcd of Gaussian integers.
fn gi_gcd_command(children: &[Term]) -> Option<Term> {
    let mut values = children.iter().map(gaussian_integer);
    let mut result = values.next()??;
    for value in values {
        result = gaussian_gcd(result, value?)?;
    }
    Some(gaussian_term(result))
}

fn gcd_i128(a: i128, b: i128) -> Option<u128> {
    if a == 0 && b == 0 {
        return None;
    }
    Some(gcd_u128(a.unsigned_abs(), b.unsigned_abs()))
}

fn search_mod_extended_gcd(
    position: isize,
    coefficients: &mut [i128],
    n: u128,
    a: i128,
    b: &[i128],
    target: u128,
) -> Option<Vec<i128>> {
    if position < 0 {
        let mut total = a;
        for (coefficient, basis) in coefficients.iter().zip(b) {
            total = total.checked_add(coefficient.checked_mul(*basis)?)?;
        }
        return (gcd_i128(n as i128, total)? == target).then(|| coefficients.to_vec());
    }
    for value in 0..100 {
        coefficients[position as usize] = value;
        if let Some(solution) =
            search_mod_extended_gcd(position - 1, coefficients, n, a, b, target)
        {
            return Some(solution);
        }
    }
    None
}

/// `igcdex(a, b, 's', 't')` — the extended Euclidean algorithm for integers.
/// Returns `g = igcd(a, b)` and optionally assigns `s`, `t` such that
/// `a*s + b*t = g`.
fn igcdex_command(children: &[Term]) -> Option<Term> {
    if children.len() < 2 || children.len() > 4 {
        return None;
    }
    let a = integer_argument(&children[0])?;
    let b = integer_argument(&children[1])?;
    let s_name = children
        .get(2)
        .and_then(crate::symbolic::calculus::assignment_name);
    let t_name = children
        .get(3)
        .and_then(crate::symbolic::calculus::assignment_name);
    if (children.len() >= 3 && s_name.is_none()) || (children.len() >= 4 && t_name.is_none()) {
        return None;
    }

    let (s, t) = crate::symbolic::calculus::extended_gcd(a, b)?;
    let g = a.checked_mul(s)?.checked_add(b.checked_mul(t)?)?;
    if let Some(name) = s_name {
        crate::symbolic::calculus::queue_assignment(name, Term::Num(Value::from_int(s)));
    }
    if let Some(name) = t_name {
        crate::symbolic::calculus::queue_assignment(name, Term::Num(Value::from_int(t)));
    }
    Some(Term::Num(Value::from_int(g)))
}

/// `migcdex(N, a, b1, ..., bk)` — the lexicographically minimal non-negative
/// coefficients `c` with `gcd(N, a, b1, ..., bk) = gcd(N, a + sum(c_i*b_i))`.
fn migcdex_command(children: &[Term]) -> Option<Term> {
    if children.len() < 3 || children.len() > 5 {
        return None;
    }
    let values: Option<Vec<i128>> = children.iter().map(integer_argument).collect();
    let values = values?;
    let n = values[0];
    if n < 1 {
        return None;
    }
    let n = u128::try_from(n).ok()?;
    let a = values[1];
    let b = &values[2..];
    let mut target = gcd_i128(n as i128, a)?;
    for value in b {
        target = gcd_u128(target, value.unsigned_abs());
    }
    let mut coefficients = vec![0i128; b.len()];
    let solution = search_mod_extended_gcd(
        b.len() as isize - 1,
        &mut coefficients,
        n,
        a,
        b,
        target,
    )?;
    let terms: Option<Vec<Term>> = solution
        .into_iter()
        .map(|value| integer_term(value.unsigned_abs()))
        .collect();
    Some(Term::Call("list".to_owned(), terms?))
}

fn power_term(base: Term, exponent: u32) -> Term {
    match exponent {
        0 => integer_term_unchecked(1),
        1 => base,
        _ => Term::Op(
            OpKind::Pow,
            vec![base, integer_term_unchecked(i128::from(exponent))],
        ),
    }
}

fn product_term(mut terms: Vec<Term>) -> Term {
    match terms.len() {
        0 => integer_term_unchecked(1),
        1 => terms.remove(0),
        _ => Term::Op(OpKind::Mul, terms),
    }
}

/// An element of `Z[√2]`, kept exact while an integer factorization runs.
#[derive(Clone, Copy)]
struct Sqrt2Integer {
    rational: i128,
    coeff: i128,
}

impl Sqrt2Integer {
    fn norm(self) -> Option<i128> {
        let rational = self.rational.checked_mul(self.rational)?;
        let coeff = self.coeff.checked_mul(self.coeff)?.checked_mul(2)?;
        rational.checked_sub(coeff)
    }

    fn mul(self, other: Self) -> Option<Self> {
        let rational = self
            .rational
            .checked_mul(other.rational)?
            .checked_add(2_i128.checked_mul(self.coeff.checked_mul(other.coeff)?)?)?;
        let coeff = self
            .rational
            .checked_mul(other.coeff)?
            .checked_add(self.coeff.checked_mul(other.rational)?)?;
        Some(Self {
            rational,
            coeff,
        })
    }

    /// Multiplies by the fundamental unit `1+√2`, whose norm is `-1`.
    fn times_unit(self) -> Option<Self> {
        Some(Self {
            rational: self.rational.checked_add(2_i128.checked_mul(self.coeff)?)?,
            coeff: self.rational.checked_add(self.coeff)?,
        })
    }

    /// Multiplies by `√2-1`, the inverse of the fundamental unit.
    fn times_unit_inverse(self) -> Option<Self> {
        Some(Self {
            rational: 2_i128.checked_mul(self.coeff)?.checked_sub(self.rational)?,
            coeff: self.rational.checked_sub(self.coeff)?,
        })
    }

    /// Divides exactly when the quotient still lies in `Z[√2]`.
    fn exact_div(self, divisor: Self) -> Option<Self> {
        let norm = divisor.norm()?;
        if norm == 0 {
            return None;
        }
        let conjugate = Self {
            rational: divisor.rational,
            coeff: divisor.coeff.checked_neg()?,
        };
        let numerator = self.mul(conjugate)?;
        if numerator.rational % norm != 0 || numerator.coeff % norm != 0 {
            return None;
        }
        Some(Self {
            rational: numerator.rational / norm,
            coeff: numerator.coeff / norm,
        })
    }
}

/// A square root of two modulo an odd prime that splits in `Z[√2]`.
fn sqrt_two_mod(prime: u128) -> Option<u128> {
    match prime % 8 {
        // These are the primes for which `2` is a quadratic residue.
        7 => Some(pow_mod(2, (prime + 1) / 4, prime)),
        1 => {
            let mut odd = prime - 1;
            let mut shift = 0u32;
            while odd % 2 == 0 {
                odd /= 2;
                shift += 1;
            }
            let mut non_residue = 2u128;
            while pow_mod(non_residue, (prime - 1) / 2, prime) != prime - 1 {
                non_residue += 1;
                if non_residue >= prime {
                    return None;
                }
            }
            let mut c = pow_mod(non_residue, odd, prime);
            let mut x = pow_mod(2, (odd + 1) / 2, prime);
            let mut t = pow_mod(2, odd, prime);
            let mut m = shift;
            while t != 1 {
                let mut i = 1u32;
                let mut power = mul_mod(t, t, prime);
                while power != 1 && i < m {
                    power = mul_mod(power, power, prime);
                    i += 1;
                }
                if power != 1 {
                    return None;
                }
                let base = pow_mod(c, 1u128 << (m - i - 1), prime);
                x = mul_mod(x, base, prime);
                let square = mul_mod(base, base, prime);
                t = mul_mod(t, square, prime);
                c = square;
                m = i;
            }
            Some(x)
        }
        _ => None,
    }
}

/// Finds Maple's associate `a+b√2` of a split rational prime.
///
/// A prime `p = 1 (mod 8)` is represented with norm `-p`, while `p = 7
/// (mod 8)` has norm `+p`. Of the infinitely many associates under the unit
/// `1+√2`, the one with the smallest positive rational part is chosen: that is
/// what makes `17` print as `1+3*sqrt(2)` and `6673` as `17+59*sqrt(2)`.
fn split_prime_in_sqrt2(prime: u128) -> Option<(i128, i128)> {
    const SPLIT_PRIME_LIMIT: u128 = 1_000_000_000_000_000_000;
    if prime < 3 || prime > SPLIT_PRIME_LIMIT || prime % 2 == 0 {
        return None;
    }
    let target = if prime % 8 == 7 {
        i128::try_from(prime).ok()?
    } else {
        i128::try_from(prime).ok()?.checked_neg()?
    };
    let root = sqrt_two_mod(prime)?;

    // The Euclidean remainders of `prime` and `sqrt(2) mod prime`, tracked
    // with the coefficient of the root, give `r^2 - 2*k^2 = ±prime`.
    let mut bases = Vec::new();
    for root in [root, prime - root] {
        let mut previous = (i128::try_from(prime).ok()?, 0i128);
        let mut current = (i128::try_from(root).ok()?, 1i128);
        loop {
            let norm = current
                .0
                .checked_mul(current.0)?
                .checked_sub(2_i128.checked_mul(current.1.checked_mul(current.1)?)?)?;
            if norm == target || norm.checked_neg()? == target {
                bases.push(current);
                break;
            }
            if current.0 == 0 {
                break;
            }
            let quotient = previous.0 / current.0;
            let next = (
                previous.0.checked_sub(quotient.checked_mul(current.0)?)?,
                previous.1.checked_sub(quotient.checked_mul(current.1)?)?,
            );
            previous = current;
            current = next;
        }
    }

    let mut best: Option<Sqrt2Integer> = None;
    for (rational, coeff) in bases {
        for (rational, coeff) in [
            (rational, coeff),
            (rational, coeff.checked_neg()?),
            (rational.checked_neg()?, coeff),
            (rational.checked_neg()?, coeff.checked_neg()?),
        ] {
            for sign in [1i128, -1] {
                let start = Sqrt2Integer {
                    rational: rational.checked_mul(sign)?,
                    coeff: coeff.checked_mul(sign)?,
                };
                for step in [Sqrt2Integer::times_unit, Sqrt2Integer::times_unit_inverse] {
                    let mut value = start;
                    for _ in 0..256 {
                        if value.rational > 0
                            && value.coeff > 0
                            && value.norm() == Some(target)
                            && best.is_none_or(|current: Sqrt2Integer| {
                                value.rational < current.rational
                            })
                        {
                            best = Some(value);
                        }
                        let Some(next) = step(value) else {
                            break;
                        };
                        value = next;
                    }
                }
            }
        }
    }
    let best = best?;
    Some((best.rational, best.coeff))
}

/// Reads an exact element of `Z[√2]` (an integer counts as one with no radical).
fn sqrt2_argument(term: &Term) -> Option<Sqrt2Integer> {
    const COEFFICIENT_LIMIT: i128 = 1_000_000_000_000_000_000;
    let value = collapse(term).ok().flatten()?;
    let (rational, coeff) = match value {
        Value::Exact(rational) if rational.den == 1 => (rational.num, 0),
        Value::Radical(algebraic) if algebraic.radicand() == 2 => {
            let rational = algebraic.rational_part();
            let coeff = algebraic.surd_coefficient();
            if rational.den != 1 || coeff.den != 1 {
                return None;
            }
            (rational.num, coeff.num)
        }
        _ => return None,
    };
    if rational.checked_abs()? > COEFFICIENT_LIMIT || coeff.checked_abs()? > COEFFICIENT_LIMIT {
        return None;
    }
    Some(Sqrt2Integer { rational, coeff })
}

/// The symbolic `sqrt(2)` term, kept structural so a printer can parenthesise
/// sums and powers built around it.
fn sqrt_term() -> Term {
    Term::Call("sqrt".to_owned(), vec![integer_term_unchecked(2)])
}

/// Writes an element of `Z[√2]` as a Maple-style factor.
fn sqrt2_term(value: Sqrt2Integer) -> Option<Term> {
    if value.rational == -1 && value.coeff == 1 {
        // Maple writes the unit inverse as `sqrt(2)-1`, not `-1+sqrt(2)`.
        return Some(Term::Op(
            OpKind::Sub,
            vec![sqrt_term(), integer_term_unchecked(1)],
        ));
    }
    let radical = |coeff: i128| -> Option<Term> {
        let magnitude = coeff.checked_abs()?;
        if magnitude == 1 {
            Some(sqrt_term())
        } else {
            Some(Term::Op(
                OpKind::Mul,
                vec![integer_term_unchecked(magnitude), sqrt_term()],
            ))
        }
    };
    if value.coeff == 0 {
        return Some(integer_term_unchecked(value.rational));
    }
    if value.rational == 0 {
        return if value.coeff > 0 {
            radical(value.coeff)
        } else {
            Some(Term::Op(
                OpKind::Neg,
                vec![radical(value.coeff.checked_neg()?)?],
            ))
        };
    }
    Some(if value.coeff > 0 {
        Term::Op(
            OpKind::Add,
            vec![
                integer_term_unchecked(value.rational),
                radical(value.coeff)?,
            ],
        )
    } else {
        Term::Op(
            OpKind::Sub,
            vec![
                integer_term_unchecked(value.rational),
                radical(value.coeff.checked_neg()?)?,
            ],
        )
    })
}

/// Expresses a norm-one remainder as `±(1+√2)^k`.
fn unit_exponent(value: Sqrt2Integer) -> Option<(i128, i32)> {
    let mut value = value;
    let mut exponent = 0i32;
    loop {
        if value.rational == 1 && value.coeff == 0 {
            return Some((1, exponent));
        }
        if value.rational == -1 && value.coeff == 0 {
            return Some((-1, exponent));
        }
        let magnitude = value.rational as f64 + value.coeff as f64 * std::f64::consts::SQRT_2;
        if magnitude.abs() > 1.0 {
            value = value.times_unit_inverse()?;
            exponent = exponent.checked_add(1)?;
        } else {
            value = value.times_unit()?;
            exponent = exponent.checked_sub(1)?;
        }
        if exponent.unsigned_abs() > 10_000 {
            return None;
        }
    }
}

/// `sq2factor(z)` — the factorization of an element of `Z[√2]`.
///
/// Rational primes that split are replaced by the associate `a+b√2` that
/// actually divides the input; inert primes and the ramified prime `√2` stay
/// rational; the leftover unit is written as a power of `1+√2`. The held
/// marker keeps the displayed product from being multiplied back together.
fn sq2factor_command(children: &[Term]) -> Option<Term> {
    let [argument] = children else {
        return None;
    };
    let start = sqrt2_argument(argument)?;
    if start.rational == 0 && start.coeff == 0 {
        return None;
    }

    let mut current = start;
    let mut factors = Vec::new();
    let mut sqrt2_exponent = 0u32;
    // `√2` divides `a+b√2` exactly when `a` is even; after one division the
    // old real part becomes the radical coefficient, so this is not simply
    // the 2-adic valuation of either coefficient.
    while current.rational % 2 == 0 {
        current = Sqrt2Integer {
            rational: current.coeff,
            coeff: current.rational / 2,
        };
        sqrt2_exponent += 1;
    }
    if sqrt2_exponent > 0 {
        factors.push(power_term(sqrt_term(), sqrt2_exponent));
    }

    let norm = current.norm()?.unsigned_abs();
    if norm > 1 {
        for (prime, exponent) in factorize(norm)? {
            match prime {
                2 => return None,
                p if p % 8 == 1 || p % 8 == 7 => {
                    let (a, b) = split_prime_in_sqrt2(p)?;
                    let split = Sqrt2Integer {
                        rational: a,
                        coeff: b,
                    };
                    let conjugate = Sqrt2Integer {
                        rational: a,
                        coeff: b.checked_neg()?,
                    };
                    for _ in 0..exponent {
                        if let Some(quotient) = current.exact_div(split) {
                            factors.push(sqrt2_term(split)?);
                            current = quotient;
                        } else if let Some(quotient) = current.exact_div(conjugate) {
                            factors.push(sqrt2_term(conjugate)?);
                            current = quotient;
                        } else {
                            return None;
                        }
                    }
                }
                p => {
                    let divisor = i128::try_from(p).ok()?;
                    for _ in 0..exponent / 2 {
                        if current.rational % divisor != 0 || current.coeff % divisor != 0 {
                            return None;
                        }
                        current = Sqrt2Integer {
                            rational: current.rational / divisor,
                            coeff: current.coeff / divisor,
                        };
                        factors.push(power_term(integer_term(p)?, 1));
                    }
                }
            }
        }
    }

    let (sign, exponent) = unit_exponent(current)?;
    let mut unit = Vec::new();
    if sign < 0 {
        unit.push(integer_term_unchecked(-1));
    }
    if exponent > 0 {
        unit.push(power_term(
            sqrt2_term(Sqrt2Integer {
                rational: 1,
                coeff: 1,
            })?,
            u32::try_from(exponent).ok()?,
        ));
    } else if exponent < 0 {
        unit.push(power_term(
            sqrt2_term(Sqrt2Integer {
                rational: -1,
                coeff: 1,
            })?,
            u32::try_from(exponent.checked_neg()?).ok()?,
        ));
    }
    let insert_at = usize::from(sqrt2_exponent > 0);
    factors.splice(insert_at..insert_at, unit);

    Some(Term::Call(
        HOLD.to_owned(),
        vec![product_term(factors)],
    ))
}

/// Reads an exact integer rational coefficient.
fn rational_integer(value: Rat) -> Option<i128> {
    (value.den == 1).then_some(value.num)
}

/// Evaluates a polynomial expression at an integer pair. Only the arithmetic
/// used by Thue forms is accepted; anything else stays unevaluated.
fn evaluate_binary_form(term: &Term, x: &str, y: &str, x_value: i128, y_value: i128) -> Option<i128> {
    match term {
        Term::Num(Value::Exact(value)) => rational_integer(*value),
        Term::Var(name) if name == x => Some(x_value),
        Term::Var(name) if name == y => Some(y_value),
        Term::Op(OpKind::Neg, args) => evaluate_binary_form(&args[0], x, y, x_value, y_value)?.checked_neg(),
        Term::Op(OpKind::Add, args) => args.iter().try_fold(0i128, |sum, term| {
            sum.checked_add(evaluate_binary_form(term, x, y, x_value, y_value)?)
        }),
        Term::Op(OpKind::Mul, args) => args.iter().try_fold(1i128, |product, term| {
            product.checked_mul(evaluate_binary_form(term, x, y, x_value, y_value)?)
        }),
        Term::Op(kind, args) if args.len() == 2 => {
            let left = evaluate_binary_form(&args[0], x, y, x_value, y_value)?;
            let right = evaluate_binary_form(&args[1], x, y, x_value, y_value)?;
            match kind {
                OpKind::Sub => left.checked_sub(right),
                OpKind::Div if right != 0 && left % right == 0 => Some(left / right),
                OpKind::Pow if right >= 0 && right <= u32::MAX as i128 => {
                    left.checked_pow(u32::try_from(right).ok()?)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Recognizes `a*x^2 + b*x*y + c*y^2` and returns `(a, b, c)`.
fn positive_definite_coefficients(term: &Term, x: &str, y: &str) -> Option<(i128, i128, i128)> {
    let polynomial = SparsePoly::from_term(term)?;
    let mut coefficients = (0i128, 0i128, 0i128);
    for (x_power, y_power, coefficient) in polynomial.bivariate_terms(x, y)? {
        let value = rational_integer(coefficient)?;
        match (x_power, y_power) {
            (2, 0) => coefficients.0 = value,
            (1, 1) => coefficients.1 = value,
            (0, 2) => coefficients.2 = value,
            _ => return None,
        }
    }
    let (a, b, c) = coefficients;
    let discriminant = a.checked_mul(c)?.checked_mul(4)?.checked_sub(b.checked_mul(b)?)?;
    (a > 0 && c > 0 && discriminant > 0).then_some(coefficients)
}

/// For a positive definite quadratic form, every solution of `|f| <= m` has
/// `x^2 + y^2` bounded by this value. The bound comes from the smallest
/// eigenvalue being at least `det/trace`.
fn positive_definite_bound(a: i128, b: i128, c: i128, magnitude: u128) -> Option<u128> {
    let discriminant = a.checked_mul(c)?.checked_mul(4)?.checked_sub(b.checked_mul(b)?)?;
    let numerator = (a.checked_add(c)? as u128)
        .checked_mul(4)?
        .checked_mul(magnitude)?;
    let quotient = numerator / u128::try_from(discriminant).ok()?;
    Some(integer_sqrt(quotient))
}

struct ThueProblem<'a> {
    form: &'a Term,
    target: i128,
    inequality: bool,
    x: String,
    y: String,
    diagnostic: Option<String>,
}

fn thue_problem(children: &[Term]) -> Option<ThueProblem<'_>> {
    let [condition, variables, options @ ..] = children else {
        return None;
    };
    let Term::Call(kind, relation) = condition else {
        return None;
    };
    let (form, target, inequality) = match (kind.as_str(), relation.as_slice()) {
        ("eq", [left, right]) => {
            if matches!(right, Term::Num(_)) {
                (left, right, false)
            } else if matches!(left, Term::Num(_)) {
                (right, left, false)
            } else {
                return None;
            }
        }
        ("le", [Term::Call(name, absolute), right]) if name == "abs" && absolute.len() == 1 => {
            (&absolute[0], right, true)
        }
        ("ge", [left, Term::Call(name, absolute)]) if name == "abs" && absolute.len() == 1 => {
            (&absolute[0], left, true)
        }
        _ => return None,
    };
    let target = integer_argument(target)?;
    let Term::Call(list, names) = variables else {
        return None;
    };
    if list != "list" || names.len() != 2 {
        return None;
    }
    let (Term::Var(x), Term::Var(y)) = (&names[0], &names[1]) else {
        return None;
    };
    let mut diagnostic = None;
    for option in options {
        if let Some(k) = integer_argument(option) {
            let k = u32::try_from(k).ok()?;
            if k > 2 {
                return None;
            }
        } else {
            match option {
                Term::Var(name) => diagnostic = Some(name.clone()),
                Term::Call(name, args) if name == "uneval" => {
                    let Term::Var(name) = args.first()? else {
                        return None;
                    };
                    diagnostic = Some(name.clone());
                }
                _ => return None,
            }
        }
    }
    Some(ThueProblem {
        form,
        target,
        inequality,
        x: x.clone(),
        y: y.clone(),
        diagnostic,
    })
}

/// `thue(ex, [x,y], k)` — integer solutions of a Thue equation or of
/// `abs(form) <= m`, with `|y| <= 10^k`. Positive definite quadratic forms get
/// an exact finite bound from their coefficients; other forms are searched
/// only when a small explicit `k` is supplied.
fn thue_command(children: &[Term]) -> Option<Term> {
    let problem = thue_problem(children)?;
    let magnitude = problem.target.unsigned_abs();
    let bound = if let Some((a, b, c)) =
        positive_definite_coefficients(problem.form, &problem.x, &problem.y)
    {
        positive_definite_bound(a, b, c, magnitude)?
    } else {
        match children.get(2).and_then(integer_argument) {
            Some(k) => 10u128.checked_pow(u32::try_from(k).ok()?)?,
            None => return None,
        }
    };
    if bound > 500 {
        return None;
    }
    let mut solutions = Vec::new();
    let signed_bound = bound as i128;
    for x in -signed_bound..=signed_bound {
        for y in -signed_bound..=signed_bound {
            let value = evaluate_binary_form(problem.form, &problem.x, &problem.y, x, y)?;
            let matches = if problem.inequality {
                value.unsigned_abs() <= magnitude
            } else {
                value == problem.target
            };
            if matches {
                solutions.push(Term::Call(
                    "list".to_owned(),
                    vec![
                        Term::Call(
                            "eq".to_owned(),
                            vec![Term::Var(problem.x.clone()), integer_term_unchecked(x)],
                        ),
                        Term::Call(
                            "eq".to_owned(),
                            vec![Term::Var(problem.y.clone()), integer_term_unchecked(y)],
                        ),
                    ],
                ));
            }
        }
    }
    if solutions.is_empty() {
        return problem.diagnostic.map(Term::Var);
    }
    Some(Term::Call("exprseq".to_owned(), solutions))
}

fn rational_vector(term: &Term) -> Option<Vec<Rat>> {
    let Term::Call(name, terms) = term else {
        return None;
    };
    if name != "list" {
        return None;
    }
    terms.iter().map(rational_argument).collect()
}

fn rational_matrix(term: &Term) -> Option<Vec<Vec<Rat>>> {
    let Term::Call(name, rows) = term else {
        return None;
    };
    if name != "list" {
        return None;
    }
    rows.iter().map(rational_vector).collect()
}

fn rational_or_repeated(term: &Term, length: usize) -> Option<Vec<Rat>> {
    if let Some(value) = rational_argument(term) {
        return Some(vec![value; length]);
    }
    let values = rational_vector(term)?;
    (values.len() == length).then_some(values)
}

fn rational_dot(row: &[Rat], values: &[i128]) -> Option<Rat> {
    row.iter()
        .zip(values)
        .try_fold(Rat::from_int(0), |sum, (coefficient, value)| {
            sum.add(coefficient.mul(Rat::from_int(*value))?)
        })
}

fn nearest_integer(value: Rat) -> Option<i128> {
    let floor = value.num.div_euclid(value.den);
    let remainder = value.num.rem_euclid(value.den);
    if remainder.checked_mul(2)? >= value.den {
        floor.checked_add(1)
    } else {
        Some(floor)
    }
}

fn integer_list_term(values: &[i128]) -> Term {
    Term::Call(
        "list".to_owned(),
        values.iter().copied().map(integer_term_unchecked).collect(),
    )
}

fn bounded_integer_vectors(dimension: usize, bound: i128) -> Vec<Vec<i128>> {
    let mut vectors = Vec::new();
    let mut prefix = Vec::new();
    fill_integer_vectors(&mut prefix, dimension, bound, &mut vectors);
    vectors.sort_by(|left, right| {
        let left_norm: i128 = left.iter().map(|value| value * value).sum();
        let right_norm: i128 = right.iter().map(|value| value * value).sum();
        left_norm.cmp(&right_norm).then_with(|| left.cmp(right))
    });
    vectors
}

fn fill_integer_vectors(
    prefix: &mut Vec<i128>,
    remaining: usize,
    bound: i128,
    out: &mut Vec<Vec<i128>>,
) {
    if remaining == 0 {
        out.push(prefix.clone());
        return;
    }
    for value in -bound..=bound {
        prefix.push(value);
        fill_integer_vectors(prefix, remaining - 1, bound, out);
        prefix.pop();
    }
}

/// `kronecker(form, alpha, err)` — the implicit inhomogeneous Diophantine
/// approximation form. Rational data is searched deterministically; the
/// explicit inequality calling form stays unevaluated.
fn kronecker_command(children: &[Term]) -> Option<Term> {
    let [form, alpha, err] = children else {
        return None;
    };
    let matrix = rational_matrix(form)?;
    if matrix.is_empty() {
        return None;
    }
    let dimension = matrix[0].len();
    if dimension == 0 || matrix.iter().any(|row| row.len() != dimension) {
        return None;
    }
    let alpha = rational_or_repeated(alpha, matrix.len())?;
    let errors = rational_or_repeated(err, matrix.len())?;
    if errors.iter().any(|value| value.num < 0) {
        return None;
    }
    let bound = if dimension <= 2 { 40 } else { 8 };
    for candidate in bounded_integer_vectors(dimension, bound) {
        let mut ys = Vec::with_capacity(matrix.len());
        let mut fits = true;
        for (row, (offset, tolerance)) in matrix.iter().zip(alpha.iter().zip(&errors)) {
            let value = rational_dot(row, &candidate)?.sub(*offset)?;
            let y = nearest_integer(value)?;
            let residual = value.sub(Rat::from_int(y))?;
            let residual = if residual.num < 0 {
                residual.neg()?
            } else {
                residual
            };
            if residual.num * tolerance.den > tolerance.num * residual.den {
                fits = false;
                break;
            }
            ys.push(y);
        }
        if fits {
            return Some(Term::Call(
                "exprseq".to_owned(),
                vec![integer_list_term(&candidate), integer_list_term(&ys)],
            ));
        }
    }
    None
}

/// `minkowski(form, err)` — the implicit homogeneous Diophantine
/// approximation form. Rational data is searched deterministically; the
/// explicit inequality calling form stays unevaluated.
fn minkowski_command(children: &[Term]) -> Option<Term> {
    let [form, err] = children else {
        return None;
    };
    let matrix = rational_matrix(form)?;
    if matrix.is_empty() {
        return None;
    }
    let dimension = matrix[0].len();
    if dimension == 0 || matrix.iter().any(|row| row.len() != dimension) {
        return None;
    }
    let errors = rational_or_repeated(err, matrix.len())?;
    if errors.iter().any(|value| value.num < 0) {
        return None;
    }
    let bound = if dimension <= 2 { 40 } else { 8 };
    for candidate in bounded_integer_vectors(dimension, bound) {
        if candidate.iter().all(|value| *value == 0) {
            continue;
        }
        let mut ys = Vec::with_capacity(matrix.len());
        let mut fits = true;
        for (row, tolerance) in matrix.iter().zip(&errors) {
            let value = rational_dot(row, &candidate)?;
            let y = nearest_integer(value)?;
            let residual = value.sub(Rat::from_int(y))?;
            let residual = if residual.num < 0 {
                residual.neg()?
            } else {
                residual
            };
            if residual.num * tolerance.den > tolerance.num * residual.den {
                fits = false;
                break;
            }
            ys.push(y);
        }
        if fits {
            return Some(Term::Call(
                "exprseq".to_owned(),
                vec![integer_list_term(&candidate), integer_list_term(&ys)],
            ));
        }
    }
    None
}

fn rational_norm_squared(values: &[Rat]) -> Option<Rat> {
    values.iter().try_fold(Rat::from_int(0), |sum, value| {
        sum.add(value.mul(*value)?)
    })
}

fn rational_less(left: Rat, right: Rat) -> bool {
    left.num * right.den < right.num * left.den
}

fn lattice_point(basis: &[Vec<Rat>], coefficients: &[i128]) -> Option<Vec<Rat>> {
    (0..basis.first()?.len())
        .map(|coordinate| {
            basis.iter().zip(coefficients).try_fold(
                Rat::from_int(0),
                |sum, (vector, coefficient)| {
                    sum.add(vector[coordinate].mul(Rat::from_int(*coefficient))?)
                },
            )
        })
        .collect()
}

/// `nearestp(B, alpha)` — coefficients of a nearest lattice point in the
/// lattice generated by `B`, for rational basis vectors and target points.
fn nearestp_command(children: &[Term]) -> Option<Term> {
    let [basis_term, alpha_term] = children else {
        return None;
    };
    let basis = rational_matrix(basis_term)?;
    let alpha = rational_vector(alpha_term)?;
    if basis.is_empty() || alpha.is_empty() {
        return None;
    }
    let dimension = alpha.len();
    if basis.iter().any(|vector| vector.len() != dimension) {
        return None;
    }
    if basis.len() > 3 {
        return None;
    }
    let bound = if basis.len() <= 2 { 40 } else { 12 };
    let mut best_distance = rational_norm_squared(&alpha)?;
    let mut best = vec![0i128; basis.len()];
    for candidate in bounded_integer_vectors(basis.len(), bound) {
        let point = lattice_point(&basis, &candidate)?;
        let differences: Option<Vec<Rat>> = point
            .iter()
            .zip(&alpha)
            .map(|(value, target)| value.sub(*target))
            .collect();
        let distance = rational_norm_squared(&differences?)?;
        if rational_less(distance, best_distance)
            || (distance == best_distance && candidate < best)
        {
            best_distance = distance;
            best = candidate;
        }
    }
    Some(integer_list_term(&best))
}

fn least_common_multiple(a: u128, b: u128) -> Option<u128> {
    if a == 0 || b == 0 {
        return None;
    }
    a.checked_div(Rat::gcd(a, b))?.checked_mul(b)
}

fn integer_coefficients(coefficients: &[Rat]) -> Option<Vec<i128>> {
    let scale = coefficients
        .iter()
        .try_fold(1u128, |scale, value| {
            least_common_multiple(scale, value.den.unsigned_abs())
        })?;
    coefficients
        .iter()
        .map(|value| {
            let factor = scale / value.den.unsigned_abs();
            value
                .num
                .unsigned_abs()
                .checked_mul(factor)
                .and_then(|product| i128::try_from(product).ok())
                .and_then(|magnitude| {
                    if value.num < 0 {
                        magnitude.checked_neg()
                    } else {
                        Some(magnitude)
                    }
                })
        })
        .collect()
}

fn rational_continued_fraction(mut numerator: i128, mut denominator: i128) -> Option<Vec<i128>> {
    if denominator < 0 {
        numerator = numerator.checked_neg()?;
        denominator = denominator.checked_neg()?;
    }
    if denominator == 0 {
        return None;
    }
    let mut quotients = Vec::new();
    while denominator != 0 {
        quotients.push(numerator.div_euclid(denominator));
        let remainder = numerator.rem_euclid(denominator);
        numerator = denominator;
        denominator = remainder;
    }
    Some(quotients)
}

/// Sign of `offset + sqrt(radicand)`, where the radicand is positive and
/// nonsquare.
fn compare_sqrt_expression(offset: i128, radicand: i128) -> Option<i8> {
    if offset >= 0 {
        return Some(1);
    }
    let square = offset.checked_mul(offset)?;
    Some(match radicand.cmp(&square) {
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Less => -1,
    })
}

/// Floor of `(p + sqrt(d)) / q` for a quadratic irrational; the result is
/// corrected by exact comparisons after a floating-point first guess.
fn floor_quadratic_irrational(p: i128, q: i128, d: i128) -> Option<i128> {
    let approximation = (p as f64 + (d as f64).sqrt()) / q as f64;
    let mut quotient = approximation.floor() as i128;
    for _ in 0..1000 {
        let lower = compare_sqrt_expression(p.checked_sub(quotient.checked_mul(q)?)?, d)?;
        let lower_fits = if q > 0 { lower >= 0 } else { lower <= 0 };
        if !lower_fits {
            quotient = quotient.checked_sub(1)?;
            continue;
        }
        let upper = compare_sqrt_expression(
            p.checked_sub(quotient.checked_add(1)?.checked_mul(q)?)?,
            d,
        )?;
        let upper_fits = if q > 0 { upper < 0 } else { upper > 0 };
        if upper_fits {
            return Some(quotient);
        }
        quotient = quotient.checked_add(1)?;
    }
    None
}

/// The first `count` partial quotients and the repeating cycle of the
/// quadratic irrational `(p + sqrt(d)) / q`.
fn quadratic_continued_fraction(p: i128, q: i128, d: i128, count: usize) -> Option<Vec<i128>> {
    use std::collections::HashMap;

    let mut seen: HashMap<(i128, i128), usize> = HashMap::new();
    let mut state = (p, q);
    let mut quotients = Vec::new();
    let mut cycle = None;
    for index in 0..count {
        if cycle.is_none()
            && let Some(&start) = seen.get(&state)
        {
            cycle = Some((start, index - start));
        }
        let quotient = if let Some((start, length)) = cycle {
            let offset = start + (quotients.len() - start) % length;
            quotients[offset]
        } else {
            seen.insert(state, index);
            let quotient = floor_quadratic_irrational(state.0, state.1, d)?;
            let next_p = quotient.checked_mul(state.1)?.checked_sub(state.0)?;
            let next_q = d
                .checked_sub(next_p.checked_mul(next_p)?)?
                .checked_div(state.1)?;
            state = (next_p, next_q);
            quotients.push(quotient);
            continue;
        };
        quotients.push(quotient);
    }
    Some(quotients)
}

fn first_variable(term: &Term) -> Option<String> {
    match term {
        Term::Var(name) => Some(name.clone()),
        Term::Op(_, args) | Term::Call(_, args) => args.iter().find_map(first_variable),
        _ => None,
    }
}

fn continued_fraction_terms(quotients: &[i128], infinite: bool) -> Term {
    let mut terms: Vec<Term> = quotients.iter().copied().map(integer_term_unchecked).collect();
    if infinite {
        terms.push(Term::Var("...".to_owned()));
    }
    Term::Call("list".to_owned(), terms)
}

/// `cfracpol(pol, n)` — continued fractions of the real roots of a rational
/// polynomial. Quadratic polynomials are supported exactly; `n + 1` partial
/// quotients are reported for infinite expansions.
fn cfracpol_command(children: &[Term]) -> Option<Term> {
    let (polynomial, count) = match children {
        [polynomial] => (polynomial, 10usize),
        [polynomial, n] => (polynomial, usize::try_from(integer_argument(n)?).ok()?),
        _ => return None,
    };
    if count > 50 {
        return None;
    }
    let variable = first_variable(polynomial)?;
    let raw = trim(coefficients(polynomial, &variable)?);
    if raw.len() > 3 {
        return None;
    }
    let coefficients = integer_coefficients(&raw)?;
    let (mut a, mut b, mut c) = match coefficients.as_slice() {
        [constant] => {
            if *constant == 0 {
                return None;
            }
            return Some(Term::Call("list".to_owned(), vec![]));
        }
        [constant, linear] => {
            let roots = rational_continued_fraction(-constant, *linear)?;
            return Some(Term::Call(
                "list".to_owned(),
                vec![continued_fraction_terms(&roots, false)],
            ));
        }
        [constant, linear, quadratic] => (*quadratic, *linear, *constant),
        _ => return None,
    };
    if a == 0 {
        return None;
    }
    if a < 0 {
        a = a.checked_neg()?;
        b = b.checked_neg()?;
        c = c.checked_neg()?;
    }
    let discriminant = b.checked_mul(b)?.checked_sub(4i128.checked_mul(a)?.checked_mul(c)?)?;
    let mut roots: Vec<(f64, Term)> = Vec::new();
    if discriminant < 0 {
        return Some(Term::Call("list".to_owned(), vec![]));
    }
    if let Some(root) = is_square(discriminant.unsigned_abs()) {
        let root = i128::try_from(root).ok()?;
        let numerators = [b.checked_neg()?.checked_add(root)?, b.checked_neg()?.checked_sub(root)?];
        for numerator in numerators {
            let quotients = rational_continued_fraction(numerator, 2i128.checked_mul(a)?)?;
            let value = numerator as f64 / (2 * a) as f64;
            roots.push((value, continued_fraction_terms(&quotients, false)));
        }
    } else {
        let d = discriminant;
        for negative_root in [false, true] {
            let (p, q) = if negative_root {
                (b, 2i128.checked_mul(a)?.checked_neg()?)
            } else {
                (b.checked_neg()?, 2i128.checked_mul(a)?)
            };
            let quotients = quadratic_continued_fraction(p, q, d, count + 1)?;
            let value = (p as f64 + (d as f64).sqrt()) / q as f64;
            roots.push((value, continued_fraction_terms(&quotients, true)));
        }
    }
    roots.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(std::cmp::Ordering::Equal));
    Some(Term::Call(
        "list".to_owned(),
        roots.into_iter().map(|(_, term)| term).collect(),
    ))
}

/// The square-free `d` for which `Z[sqrt(d)]` is Euclidean.
const FACTOR_EQ_D: &[i128] = &[
    -1, -2, -3, -7, -11, 2, 3, 5, 6, 7, 11, 13, 17, 19, 21, 29, 33, 37, 41, 57, 73,
];

fn quadratic_integer_term(a: i128, b: i128, d: i128) -> Option<Term> {
    let a = Algebraic::rational(Rat::from_int(a));
    let b = Algebraic::surd(Rat::from_int(b), d.unsigned_abs() as u64);
    let value = if d > 0 {
        Value::algebraic(a.add(b)?)
    } else {
        Value::complex(a, b)
    };
    Some(Term::Num(value))
}

/// Finds small `a, b` with `a^2 - d*b^2 = +-p` for a rational prime `p`.
fn find_quadratic_norm_factor(prime: u128, d: i128) -> Option<(i128, i128, i8)> {
    if prime == 0 || prime > 10_000_000 {
        return None;
    }
    let p = i128::try_from(prime).ok()?;
    if d < 0 {
        let magnitude_u = d.unsigned_abs();
        let b_bound = integer_sqrt(prime / magnitude_u) + 1;
        let magnitude = i128::try_from(magnitude_u).ok()?;
        for b in 0..=b_bound {
            let b = i128::try_from(b).ok()?;
            let a_bound = integer_sqrt(prime) + 1;
            for a in 0..=i128::try_from(a_bound).ok()? {
                let a_squared = a.checked_mul(a)?;
                let d_squared = magnitude.checked_mul(b.checked_mul(b)?)?;
                if a_squared.checked_add(d_squared)? == p && a >= 0 {
                    return Some((a, b, 1));
                }
            }
        }
        return None;
    }
    let d = u128::try_from(d).ok()?;
    let b_bound = integer_sqrt(prime / d) + 1;
    for b in 0..=b_bound {
        let b_u = b;
        let b = i128::try_from(b).ok()?;
        let limit = prime.saturating_add(d.saturating_mul(b_u.saturating_mul(b_u))) + 1;
        let a_bound = integer_sqrt(limit) + 1;
        for a in 0..=i128::try_from(a_bound).ok()? {
            let norm = a
                .checked_mul(a)?
                .checked_sub(i128::try_from(d).ok()?.checked_mul(b.checked_mul(b)?)?)?;
            if norm == p {
                return Some((a, b, 1));
            }
            if norm.checked_add(p) == Some(0) {
                return Some((a, b, -1));
            }
        }
    }
    None
}

/// `factorEQ(n, d)` — factorization of an integer in `Z[sqrt(d)]`, returned
/// as a list of factors. Only exact integer inputs and Euclidean `d` values
/// are supported.
fn factor_eq_command(children: &[Term]) -> Option<Term> {
    let [value, d] = children else {
        return None;
    };
    let n = integer_argument(value)?;
    let d = integer_argument(d)?;
    if !FACTOR_EQ_D.contains(&d) || n == 0 {
        return None;
    }
    let mut factors = Vec::new();
    if n < 0 {
        factors.push(integer_term_unchecked(-1));
    }
    for (prime, exponent) in factorize(n.unsigned_abs())? {
        if let Some((a, b, sign)) = find_quadratic_norm_factor(prime, d) {
            factors.push(power_term(quadratic_integer_term(a, b, d)?, exponent));
            factors.push(power_term(quadratic_integer_term(a, -b, d)?, exponent));
            if sign < 0 && exponent % 2 == 1 {
                factors.push(integer_term_unchecked(-1));
            }
        } else {
            factors.push(power_term(integer_term(prime)?, exponent));
        }
    }
    Some(Term::Call("list".to_owned(), factors))
}

fn affine_fraction(alpha: Term, coefficient: i128, constant: i128, denominator: i128) -> Option<Term> {
    if denominator == 0 {
        return None;
    }
    let gcd = Rat::gcd(
        coefficient.unsigned_abs(),
        Rat::gcd(constant.unsigned_abs(), denominator.unsigned_abs()),
    );
    let gcd = if gcd == 0 { 1 } else { gcd };
    let coefficient = coefficient / i128::try_from(gcd).ok()?;
    let constant = constant / i128::try_from(gcd).ok()?;
    let denominator = denominator / i128::try_from(gcd).ok()?;
    let scaled = match coefficient {
        0 => None,
        1 => Some(alpha),
        -1 => Some(Term::Op(OpKind::Neg, vec![alpha])),
        value => Some(Term::Op(
            OpKind::Mul,
            vec![integer_term_unchecked(value), alpha],
        )),
    };
    let numerator = match (scaled, constant) {
        (None, value) => integer_term_unchecked(value),
        (Some(value), 0) => value,
        (Some(value), offset) => Term::Op(
            OpKind::Add,
            vec![value, integer_term_unchecked(offset)],
        ),
    };
    if denominator == 1 {
        Some(numerator)
    } else {
        Some(Term::Op(
            OpKind::Div,
            vec![numerator, integer_term_unchecked(denominator)],
        ))
    }
}

/// Splits an integer discriminant as `f^2 * squarefree`.
fn squarefree_discriminant(discriminant: i128) -> Option<(i128, i128)> {
    if discriminant == 0 {
        return None;
    }
    let mut square = 1u128;
    let mut squarefree = 1u128;
    for (prime, exponent) in factorize(discriminant.unsigned_abs())? {
        let pairs = exponent / 2;
        if pairs > 0 {
            square = square.checked_mul(prime.checked_pow(pairs)?)?;
        }
        if exponent % 2 == 1 {
            squarefree = squarefree.checked_mul(prime)?;
        }
    }
    let squarefree = i128::try_from(squarefree).ok()?;
    let squarefree = if discriminant < 0 {
        squarefree.checked_neg()?
    } else {
        squarefree
    };
    Some((i128::try_from(square).ok()?, squarefree))
}

fn integral_basis_from_discriminant(
    discriminant: i128,
    linear: i128,
    alpha: Term,
) -> Option<Term> {
    let (square, squarefree) = squarefree_discriminant(discriminant)?;
    let one = integer_term_unchecked(1);
    if squarefree == 1 {
        return Some(Term::Call("list".to_owned(), vec![one]));
    }
    let basis = if squarefree.rem_euclid(4) == 1 {
        affine_fraction(alpha, 2, linear + square, 2 * square)?
    } else {
        affine_fraction(alpha, 2, linear, square)?
    };
    Some(Term::Call("list".to_owned(), vec![one, basis]))
}

fn radical_input(term: &Term) -> Option<(i128, Term)> {
    match term {
        Term::Call(name, args) if name == "set" || name == "list" => {
            let [inner] = args.as_slice() else {
                return None;
            };
            radical_input(inner)
        }
        Term::Call(name, args) if name == "sqrt" => {
            let [argument] = args.as_slice() else {
                return None;
            };
            Some((integer_argument(argument)?, term.clone()))
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let exponent = rational_argument(&args[1])?;
            if exponent != Rat::new(1, 2)? {
                return None;
            }
            Some((integer_argument(&args[0])?, term.clone()))
        }
        Term::Const("I") | Term::Num(Value::I) => Some((-1, Term::Num(Value::I))),
        Term::Num(Value::Radical(value))
            if value.rational_part().num == 0
                && value.surd_coefficient().num == 1
                && value.surd_coefficient().den == 1 =>
        {
            let radicand = i128::try_from(value.radicand()).ok()?;
            let alpha = Term::Num(Value::algebraic(*value));
            Some((radicand, alpha))
        }
        _ => None,
    }
}

/// `integral_basis(f)` — the integral basis of a quadratic field, given by a
/// square-root generator or by a monic quadratic polynomial. Options and
/// higher-degree inputs stay unevaluated.
fn integral_basis_command(children: &[Term]) -> Option<Term> {
    let input = children.first()?;
    if let Some((radicand, alpha)) = radical_input(input) {
        if radicand == 0 || radicand == 1 {
            return Some(Term::Call(
                "list".to_owned(),
                vec![integer_term_unchecked(1)],
            ));
        }
        let discriminant = 4i128.checked_mul(radicand)?;
        return integral_basis_from_discriminant(discriminant, 0, alpha);
    }
    let variable = first_variable(input)?;
    let raw = trim(coefficients(input, &variable)?);
    let [constant, linear, leading] = raw.as_slice() else {
        return None;
    };
    if leading.den != 1 || leading.num != 1 {
        return None;
    }
    let (constant, linear) = (rational_integer(*constant)?, rational_integer(*linear)?);
    let discriminant = linear
        .checked_mul(linear)?
        .checked_sub(4i128.checked_mul(constant)?)?;
    integral_basis_from_discriminant(discriminant, linear, Term::Var(variable))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(value: i128) -> Term {
        integer_term_unchecked(value)
    }

    #[test]
    fn bigomega_counts_prime_factors_with_multiplicity() {
        assert_eq!(bigomega_command(&[int(1)]), Some(int(0)));
        assert_eq!(bigomega_command(&[int(12)]), Some(int(3)));
        assert_eq!(bigomega_command(&[int(97)]), Some(int(1)));
        assert_eq!(bigomega_command(&[int(962_500)]), Some(int(9)));
        assert_eq!(bigomega_command(&[int(-12)]), Some(int(3)));
        assert_eq!(bigomega_command(&[int(0)]), None);
    }

    #[test]
    fn factorset_returns_distinct_prime_factors() {
        assert_eq!(
            factorset_command(&[int(96)]),
            Some(Term::Call("set".to_owned(), vec![int(2), int(3)]))
        );
        assert_eq!(
            factorset_command(&[int(1)]),
            Some(Term::Call("set".to_owned(), vec![]))
        );
        assert_eq!(factorset_command(&[int(0)]), None);
    }

    #[test]
    fn issqrfree_detects_squared_prime_factors() {
        assert_eq!(issqrfree_command(&[int(1)]), Some(boolean(true)));
        assert_eq!(issqrfree_command(&[int(20)]), Some(boolean(false)));
        assert_eq!(issqrfree_command(&[int(21)]), Some(boolean(true)));
        assert_eq!(issqrfree_command(&[int(0)]), None);
    }

    #[test]
    fn prime_counting_matches_known_values() {
        assert_eq!(prime_counting_command(&[int(1)]), Some(int(0)));
        assert_eq!(prime_counting_command(&[int(10)]), Some(int(4)));
        assert_eq!(prime_counting_command(&[int(100)]), Some(int(25)));
        assert_eq!(prime_counting_command(&[int(1000)]), Some(int(168)));
    }

    #[test]
    fn safeprime_finds_prime_with_prime_half() {
        assert_eq!(safeprime_command(&[int(8)]), Some(int(11)));
        assert_eq!(safeprime_command(&[int(12)]), Some(int(23)));
    }

    #[test]
    fn mcombine_solves_chinese_remainder_congruences() {
        assert_eq!(
            mcombine_command(&[int(7), int(4), int(11), int(5)]),
            Some(int(60))
        );
        assert_eq!(
            mcombine_command(&[int(6), int(5), int(9), int(7)]),
            Some(Term::Var("FAIL".to_owned()))
        );
        assert_eq!(
            mcombine_command(&[int(4), int(1), int(6), int(3)]),
            Some(int(9))
        );
    }

    #[test]
    fn quadres_reports_existence_of_square_roots() {
        assert_eq!(quadres_command(&[int(74), int(101)]), Some(int(-1)));
        assert_eq!(quadres_command(&[int(3), int(7)]), Some(int(-1)));
        assert_eq!(quadres_command(&[int(0), int(73)]), Some(int(1)));
        assert_eq!(quadres_command(&[int(22), int(11)]), Some(int(1)));
        assert_eq!(quadres_command(&[int(5), int(256)]), Some(int(-1)));
    }

    #[test]
    fn nthpow_returns_largest_exact_power_divisor() {
        assert_eq!(nthpow_command(&[int(4), int(2)]), Some(int(4)));
        assert_eq!(nthpow_command(&[int(250), int(3)]), Some(int(125)));
        assert_eq!(nthpow_command(&[int(72), int(2)]), Some(int(36)));
        assert_eq!(nthpow_command(&[int(0), int(2)]), None);
    }

    #[test]
    fn imagunit_finds_square_roots_of_minus_one() {
        assert_eq!(imagunit_command(&[int(5)]), Some(int(2)));
        assert_eq!(
            imagunit_command(&[int(7)]),
            Some(Term::Var("FAIL".to_owned()))
        );
        assert_eq!(imagunit_command(&[int(1)]), None);
    }

    #[test]
    fn discrete_logs_match_known_values() {
        assert_eq!(discrete_log_command(&[int(9), int(4), int(11)]), Some(int(3)));
        assert_eq!(
            discrete_log_command(&[int(5), int(2), int(7)]),
            Some(Term::Var("FAIL".to_owned()))
        );
        assert_eq!(discrete_log_command(&[int(1), int(3), int(11)]), Some(int(0)));
        assert_eq!(
            index_command_alias(&[int(9), int(4), int(11)]),
            Some(int(3))
        );
    }

    fn index_command_alias(children: &[Term]) -> Option<Term> {
        command("index", children)
    }

    #[test]
    fn invphi_inverts_known_totient_values() {
        assert_eq!(
            invphi_command(&[int(1)]),
            Some(Term::Call("set".to_owned(), vec![int(1), int(2)]))
        );
        assert_eq!(
            invphi_command(&[int(2)]),
            Some(Term::Call("set".to_owned(), vec![int(3), int(4), int(6)]))
        );
        assert_eq!(
            invphi_command(&[int(4)]),
            Some(Term::Call(
                "set".to_owned(),
                vec![int(5), int(8), int(10), int(12)]
            ))
        );
    }

    #[test]
    fn mersenne_returns_prime_mersenne_numbers() {
        assert_eq!(mersenne_command(&[int(3)]), Some(int(7)));
        assert_eq!(mersenne_command(&[int(4)]), Some(boolean(false)));
        assert_eq!(
            mersenne_command(&[int(11)]),
            Some(Term::Var("FAIL".to_owned()))
        );
        let third = Term::Call("list".to_owned(), vec![int(3)]);
        assert_eq!(mersenne_command(&[third]), Some(int(31)));
    }

    #[test]
    fn fermat_returns_representable_fermat_numbers() {
        assert_eq!(fermat_command(&[int(0)]), Some(int(3)));
        assert_eq!(fermat_command(&[int(3)]), Some(int(257)));
        assert_eq!(
            fermat_command(&[int(3), int(0)]),
            Some(int(257))
        );
        assert_eq!(fermat_command(&[int(7)]), None);
        let all = fermat_command(&[]).unwrap();
        let Term::Call(name, terms) = all else {
            panic!("expected a list");
        };
        assert_eq!(name, "list");
        assert_eq!(terms.len(), 7);
        assert_eq!(terms[0], int(3));
        assert_eq!(terms[6], int(18_446_744_073_709_551_617i128));
    }

    #[test]
    fn pprimroot_finds_primitive_roots_and_pseudo_roots() {
        assert_eq!(pprimroot_command(&[int(1), int(41)]), Some(int(6)));
        assert_eq!(pprimroot_command(&[int(2), int(8)]), Some(int(3)));
        assert_eq!(pprimroot_command(&[int(24)]), Some(int(5)));
    }

    #[test]
    fn rootsunity_lists_prime_order_roots_modulo_r() {
        let fifth = Term::Call(
            "list".to_owned(),
            vec![int(1), int(3), int(4), int(5), int(9)],
        );
        assert_eq!(rootsunity_command(&[int(5), int(11)]), Some(fifth));
        assert_eq!(
            rootsunity_command(&[int(3), int(11)]),
            Some(Term::Call("list".to_owned(), vec![int(1)]))
        );
    }

    #[test]
    fn sum2sqr_returns_all_nonnegative_pairs() {
        let pair = |a, b| Term::Call("list".to_owned(), vec![int(a), int(b)]);
        assert_eq!(
            sum2sqr_command(&[int(17)]),
            Some(Term::Call("list".to_owned(), vec![pair(1, 4)]))
        );
        assert_eq!(
            sum2sqr_command(&[int(25)]),
            Some(Term::Call(
                "list".to_owned(),
                vec![pair(0, 5), pair(3, 4)]
            ))
        );
        assert_eq!(
            sum2sqr_command(&[int(3)]),
            Some(Term::Call("list".to_owned(), vec![]))
        );
    }

    #[test]
    fn pdexpand_splits_terminating_and_periodic_digits() {
        let fraction = |num, den| Term::Num(Value::Exact(Rat::new(num, den).unwrap()));
        let expansion = pdexpand_command(&[fraction(1, 7)]).unwrap();
        let expected = Term::Call(
            "PDEXPAND".to_owned(),
            vec![
                int(1),
                int(0),
                Term::Call("list".to_owned(), vec![]),
                Term::Call(
                    "list".to_owned(),
                    vec![int(1), int(4), int(2), int(8), int(5), int(7)],
                ),
            ],
        );
        assert_eq!(expansion, expected);
        assert_eq!(
            pdexpand_command(&[fraction(-83, 74)]),
            Some(Term::Call(
                "PDEXPAND".to_owned(),
                vec![
                    int(-1),
                    int(1),
                    Term::Call("list".to_owned(), vec![int(1)]),
                    Term::Call("list".to_owned(), vec![int(2), int(1), int(6)]),
                ]
            ))
        );
    }

    #[test]
    fn nthconver_builds_pi_convergents() {
        let cf = Term::Call("list".to_owned(), vec![int(3), int(7), int(15), int(1)]);
        assert_eq!(
            nthconver_command(&[cf.clone(), int(0)]),
            Some(Term::Num(Value::Exact(Rat::new(3, 1).unwrap())))
        );
        assert_eq!(
            nthconver_command(&[cf.clone(), int(2)]),
            Some(Term::Num(Value::Exact(Rat::new(333, 106).unwrap())))
        );
        assert_eq!(
            nthconver_command(&[cf, int(3)]),
            Some(Term::Num(Value::Exact(Rat::new(355, 113).unwrap())))
        );
    }

    #[test]
    fn nthnumer_returns_convergent_numerators() {
        let cf = Term::Call("list".to_owned(), vec![int(3), int(7), int(15), int(1)]);
        assert_eq!(nthnumer_command(&[cf.clone(), int(1)]), Some(int(22)));
        assert_eq!(nthnumer_command(&[cf, int(3)]), Some(int(355)));
    }

    #[test]
    fn nthdenom_returns_convergent_denominators() {
        let cf = Term::Call("list".to_owned(), vec![int(3), int(7), int(15), int(1)]);
        assert_eq!(nthdenom_command(&[cf.clone(), int(1)]), Some(int(7)));
        assert_eq!(nthdenom_command(&[cf, int(3)]), Some(int(113)));
    }

    #[test]
    fn cyclotomic_uses_divisor_recursion() {
        let coefficient = |value| Rat::from_int(value);
        assert_eq!(
            cyclotomic_polynomial(1),
            Some(vec![coefficient(-1), coefficient(1)])
        );
        assert_eq!(
            cyclotomic_polynomial(4),
            Some(vec![coefficient(1), coefficient(0), coefficient(1)])
        );
        assert_eq!(
            cyclotomic_polynomial(20),
            Some(
                [1i128, 0, -1, 0, 1, 0, -1, 0, 1]
                    .into_iter()
                    .map(coefficient)
                    .collect()
            )
        );
        assert_eq!(
            cyclotomic_command(&[int(1), Term::Var("x".to_owned())]),
            Some(poly_to_term(&[coefficient(-1), coefficient(1)], "x"))
        );
    }

    #[test]
    fn iscyclotomic_compares_against_generated_polynomials() {
        let x = Term::Var("x".to_owned());
        let tenth = poly_to_term(&cyclotomic_polynomial(10).unwrap(), "x");
        assert_eq!(
            iscyclotomic_command(&[tenth, x.clone()]),
            Some(boolean(true))
        );
        let not_cyclotomic = poly_to_term(
            &[1i128, 1, 1, 1, 1, 1]
                .into_iter()
                .map(Rat::from_int)
                .collect::<Vec<_>>(),
            "x",
        );
        assert_eq!(
            iscyclotomic_command(&[not_cyclotomic, x]),
            Some(boolean(false))
        );
    }

    #[test]
    fn ithrational_enumerates_positive_rationals() {
        let rational = |num, den| Term::Num(Value::Exact(Rat::new(num, den).unwrap()));
        assert_eq!(ithrational_command(&[int(0)]), Some(rational(1, 1)));
        assert_eq!(ithrational_command(&[int(1)]), Some(rational(1, 1)));
        assert_eq!(ithrational_command(&[int(2)]), Some(rational(1, 2)));
        assert_eq!(ithrational_command(&[int(3)]), Some(rational(2, 1)));
        assert_eq!(ithrational_command(&[int(4)]), Some(rational(1, 3)));
        assert_eq!(ithrational_command(&[int(7)]), Some(rational(3, 1)));
    }

    #[test]
    fn gigcd_returns_first_quadrant_associate() {
        assert_eq!(gi_gcd_command(&[int(24), int(12)]), Some(int(12)));
        assert_eq!(
            gi_gcd_command(&[
                Term::Op(
                    crate::dag::symbol::OpKind::Add,
                    vec![
                        int(-345),
                        Term::Op(
                            crate::dag::symbol::OpKind::Mul,
                            vec![int(515), Term::Const("I")]
                        ),
                    ]
                ),
                Term::Op(
                    crate::dag::symbol::OpKind::Add,
                    vec![
                        int(1574),
                        Term::Op(
                            crate::dag::symbol::OpKind::Mul,
                            vec![int(368), Term::Const("I")]
                        ),
                    ]
                ),
            ]),
            Some(gaussian_term((41, 117)))
        );
    }

    #[test]
    fn migcdex_finds_lexicographically_minimal_coefficients() {
        let list = |values: &[i128]| {
            Term::Call(
                "list".to_owned(),
                values.iter().copied().map(integer_term_unchecked).collect(),
            )
        };
        assert_eq!(
            migcdex_command(&[int(150), int(5), int(75), int(25)]),
            Some(list(&[0, 0]))
        );
        assert_eq!(
            migcdex_command(&[int(150), int(9), int(75), int(25)]),
            Some(list(&[1, 1]))
        );
    }

    #[test]
    fn sq2factor_factors_rational_primes_in_sqrt2() {
        let held = |term| Term::Call(HOLD.to_owned(), vec![term]);
        let factor = |rational, coeff| {
            sqrt2_term(Sqrt2Integer { rational, coeff }).unwrap()
        };
        assert_eq!(
            sq2factor_command(&[int(7)]),
            Some(held(Term::Op(
                OpKind::Mul,
                vec![factor(3, 1), factor(3, -1)]
            )))
        );
        assert_eq!(sq2factor_command(&[int(3)]), Some(held(int(3))));
        assert_eq!(
            sq2factor_command(&[int(2)]),
            Some(held(power_term(sqrt_term(), 2)))
        );
        assert_eq!(
            split_prime_in_sqrt2(83424959),
            Some((9503, 1855))
        );
        assert_eq!(split_prime_in_sqrt2(17), Some((1, 3)));
        assert_eq!(split_prime_in_sqrt2(6673), Some((17, 59)));
    }

    #[test]
    fn thue_solves_positive_definite_quadratic_equations() {
        let x = Term::Var("x".to_owned());
        let y = Term::Var("y".to_owned());
        let form = Term::Op(
            OpKind::Add,
            vec![
                power_term(x.clone(), 2),
                Term::Op(OpKind::Mul, vec![x.clone(), y.clone()]),
                power_term(y.clone(), 2),
            ],
        );
        let variables = Term::Call("list".to_owned(), vec![x, y]);
        let solutions = Term::Call(
            "exprseq".to_owned(),
            [
                (-5, 2),
                (-5, 3),
                (-3, -2),
                (-3, 5),
                (-2, -3),
                (-2, 5),
                (2, -5),
                (2, 3),
                (3, -5),
                (3, 2),
                (5, -3),
                (5, -2),
            ]
            .into_iter()
            .map(|(x, y)| {
                Term::Call(
                    "list".to_owned(),
                    vec![
                        Term::Call(
                            "eq".to_owned(),
                            vec![Term::Var("x".to_owned()), int(x as i128)],
                        ),
                        Term::Call(
                            "eq".to_owned(),
                            vec![Term::Var("y".to_owned()), int(y as i128)],
                        ),
                    ],
                )
            })
            .collect(),
        );
        assert_eq!(
            thue_command(&[
                Term::Call("eq".to_owned(), vec![form, int(19)]),
                variables
            ]),
            Some(solutions)
        );
    }

    #[test]
    fn kronecker_finds_rational_inhomogeneous_solutions() {
        let rational = |num, den| Term::Num(Value::Exact(Rat::new(num, den).unwrap()));
        let list = |terms| Term::Call("list".to_owned(), terms);
        let form = list(vec![
            list(vec![rational(1, 2), rational(1, 3)]),
            list(vec![rational(1, 2), rational(1, 5)]),
        ]);
        let alpha = list(vec![rational(1, 6), rational(1, 10)]);
        let errors = list(vec![rational(1, 1000), rational(1, 1000)]);
        let expected = Term::Call(
            "exprseq".to_owned(),
            vec![
                list(vec![int(-1), int(-7)]),
                list(vec![int(-3), int(-2)]),
            ],
        );
        assert_eq!(kronecker_command(&[form, alpha, errors]), Some(expected));
    }

    #[test]
    fn minkowski_finds_rational_homogeneous_solutions() {
        let rational = |num, den| Term::Num(Value::Exact(Rat::new(num, den).unwrap()));
        let list = |terms| Term::Call("list".to_owned(), terms);
        let form = list(vec![
            list(vec![rational(1, 2), rational(1, 3)]),
            list(vec![rational(1, 2), rational(1, 5)]),
        ]);
        let errors = list(vec![rational(1, 1000), rational(1, 1000)]);
        let expected = Term::Call(
            "exprseq".to_owned(),
            vec![list(vec![int(-2), int(0)]), list(vec![int(-1), int(-1)])],
        );
        assert_eq!(minkowski_command(&[form, errors]), Some(expected));
    }

    #[test]
    fn nearestp_finds_nearest_rational_lattice_point() {
        let rational = |num, den| Term::Num(Value::Exact(Rat::new(num, den).unwrap()));
        let list = |terms| Term::Call("list".to_owned(), terms);
        let basis = list(vec![
            list(vec![rational(1, 1), rational(0, 1)]),
            list(vec![rational(1, 2), rational(1, 1)]),
        ]);
        let target = list(vec![rational(3, 4), rational(1, 1)]);
        assert_eq!(
            nearestp_command(&[basis, target]),
            Some(list(vec![int(0), int(1)]))
        );
    }

    #[test]
    fn cfracpol_expands_quadratic_roots() {
        let x = Term::Var("x".to_owned());
        let polynomial = Term::Op(
            OpKind::Sub,
            vec![power_term(x, 2), integer_term_unchecked(2)],
        );
        let expected = Term::Call(
            "list".to_owned(),
            vec![
                continued_fraction_terms(&[-2, 1, 1, 2], true),
                continued_fraction_terms(&[1, 2, 2, 2], true),
            ],
        );
        assert_eq!(cfracpol_command(&[polynomial, int(3)]), Some(expected));
    }

    #[test]
    fn factor_eq_splits_primes_in_quadratic_rings() {
        let factors = Term::Call(
            "list".to_owned(),
            vec![
                quadratic_integer_term(2, 1, -1).unwrap(),
                quadratic_integer_term(2, -1, -1).unwrap(),
                quadratic_integer_term(3, 2, -1).unwrap(),
                quadratic_integer_term(3, -2, -1).unwrap(),
            ],
        );
        assert_eq!(factor_eq_command(&[int(65), int(-1)]), Some(factors));
        assert_eq!(
            factor_eq_command(&[int(7), int(2)]),
            Some(Term::Call(
                "list".to_owned(),
                vec![
                    quadratic_integer_term(3, 1, 2).unwrap(),
                    quadratic_integer_term(3, -1, 2).unwrap(),
                ]
            ))
        );
    }

    #[test]
    fn integral_basis_handles_quadratic_fields() {
        let x = Term::Var("x".to_owned());
        let polynomial = Term::Op(
            OpKind::Sub,
            vec![
                Term::Op(
                    OpKind::Sub,
                    vec![power_term(x.clone(), 2), x.clone()],
                ),
                int(1),
            ],
        );
        assert_eq!(
            integral_basis_command(&[polynomial]),
            Some(Term::Call("list".to_owned(), vec![int(1), x.clone()]))
        );
        let polynomial = Term::Op(
            OpKind::Sub,
            vec![power_term(x.clone(), 2), int(5)],
        );
        let half = Term::Op(
            OpKind::Div,
            vec![
                Term::Op(OpKind::Add, vec![x, int(1)]),
                int(2),
            ],
        );
        assert_eq!(
            integral_basis_command(&[polynomial]),
            Some(Term::Call("list".to_owned(), vec![int(1), half]))
        );
    }
}
