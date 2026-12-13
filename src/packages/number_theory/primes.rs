//! Prime, root, and integer-arithmetic commands: `isprime`, `issqr`,
//! `ithprime`, `isqrt`, `iroot`, `nextprime`, `prevprime`, `igcd`, `ilcm`, and
//! `ifactor`.

use crate::dag::symbol::OpKind;
use super::factorization::{MAX_EXACT, is_prime_u128, pollard_rho};
use crate::symbolic::builtins::{integer_sqrt, next_prime, nth_prime, prev_prime};
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// Routes the prime and integer-arithmetic names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    if name == "ifactor" {
        return ifactor_command(children);
    }
    if name == "isqrt" {
        return isqrt_command(children);
    }
    if name == "iroot" {
        return iroot_command(children);
    }
    number_theory_command(name, children)
}

/// `ifactor(n [, method [, opts]])` — integer factorization.
///
/// The answer is rendered as `u * (f1)^e1 * ... * (fn)^en`, with negative
/// multiplicities for denominator factors of a rational. `method` selects the
/// fallback factorizer name accepted by Maple; `easy`/`easyfunc` leave unfactored
/// composites as placeholders.
fn ifactor_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() || children.len() > 3 {
        return None;
    }
    let value = collapse(&children[0])
        .ok()
        .flatten()
        .and_then(|value| match value {
            Value::Exact(r) => Some(r),
            _ => None,
        })
        .or_else(|| exact_rational_arg(&children[0]))?;
    let method = if children.len() >= 2 {
        method_name(&children[1])?
    } else {
        IfactorMethod::Default
    };
    let pollard_k = if children.len() >= 3 {
        match method {
            IfactorMethod::Pollard => Some(positive_integer_arg(&children[2])?),
            _ => return None,
        }
    } else {
        None
    };

    let sign = if value.num < 0 { -1i128 } else { 1i128 };
    let numer = value.num.unsigned_abs();
    let denom = value.den.unsigned_abs();

    if numer == 0 {
        return Some(Term::Num(Value::from_int(0)));
    }

    let numer_parts = factor_parts(numer, method, pollard_k)?;
    let denom_parts = if denom == 1 {
        Vec::new()
    } else {
        factor_parts(denom, method, pollard_k)?
    };

    if numer == 1 && sign > 0 && denom_parts.is_empty() {
        return Some(Term::Num(Value::from_int(1)));
    }
    if numer == 1 && sign < 0 && denom_parts.is_empty() {
        return Some(Term::Num(Value::from_int(-1)));
    }

    let numer_text = render_factor_parts(&numer_parts);
    let denom_text = render_factor_parts(&denom_parts);
    let rendered = match (sign < 0, numer == 1, denom_parts.is_empty()) {
        (false, true, true) => "1".to_owned(),
        (true, true, true) => "-1".to_owned(),
        (false, false, true) => numer_text,
        (true, false, true) => format!("-{numer_text}"),
        (false, true, false) => format!("1/{denom_text}"),
        (true, true, false) => format!("-1/{denom_text}"),
        (false, false, false) => format!("{numer_text}/{denom_text}"),
        (true, false, false) => format!("-{numer_text}/{denom_text}"),
    };

    Some(Term::Var(rendered))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum IfactorMethod {
    Default,
    Mpqs,
    Morrbril,
    Squfof,
    Pollard,
    Lenstra,
    MpqsMixed,
    Mixed,
    Easy,
    EasyFunc,
}

#[derive(Clone, Debug)]
enum FactorPart {
    Prime { prime: u128, exponent: u32 },
    Composite { value: u128, label: usize },
    CompositeFunc { value: u128, label: usize },
}

fn exact_rational_arg(term: &Term) -> Option<Rat> {
    match term {
        Term::Num(Value::Exact(r)) => Some(*r),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => match &args[0] {
            Term::Num(Value::Exact(r)) => r.neg(),
            _ => None,
        },
        _ => None,
    }
}

fn positive_integer_arg(term: &Term) -> Option<u128> {
    let Rat { num, den } = exact_rational_arg(term)?;
    if den != 1 || num <= 0 {
        return None;
    }
    u128::try_from(num).ok()
}

fn method_name(term: &Term) -> Option<IfactorMethod> {
    let name = match term {
        Term::Var(name) => name.as_str(),
        Term::Call(name, args) if name == "uneval" && args.len() == 1 => match &args[0] {
            Term::Var(name) => name.as_str(),
            _ => return None,
        },
        _ => return None,
    };
    match name {
        "mpqs" => Some(IfactorMethod::Mpqs),
        "morrbril" => Some(IfactorMethod::Morrbril),
        "squfof" => Some(IfactorMethod::Squfof),
        "pollard" => Some(IfactorMethod::Pollard),
        "lenstra" => Some(IfactorMethod::Lenstra),
        "mpqsmixed" => Some(IfactorMethod::MpqsMixed),
        "mixed" => Some(IfactorMethod::Mixed),
        "easy" => Some(IfactorMethod::Easy),
        "easyfunc" => Some(IfactorMethod::EasyFunc),
        _ => None,
    }
}

fn factor_parts(n: u128, method: IfactorMethod, pollard_k: Option<u128>) -> Option<Vec<FactorPart>> {
    if n == 0 {
        return Some(Vec::new());
    }
    if matches!(method, IfactorMethod::Easy | IfactorMethod::EasyFunc) {
        return Some(easy_factor_parts(n, matches!(method, IfactorMethod::EasyFunc)));
    }

    let factors = match method {
        IfactorMethod::Pollard => factorize_pollard(n, pollard_k.unwrap_or(1))?,
        _ => super::factorization::factorize(n)?,
    };
    Some(
        factors
            .into_iter()
            .map(|(prime, exponent)| FactorPart::Prime { prime, exponent })
            .collect(),
    )
}

fn easy_factor_parts(mut n: u128, as_func: bool) -> Vec<FactorPart> {
    let mut parts = Vec::new();
    let label = 1usize;
    for prime in 2u128..10_000u128 {
        if prime * prime > n {
            break;
        }
        if !is_easy_prime(prime) {
            continue;
        }
        if n % prime == 0 {
            let mut exponent = 0u32;
            while n % prime == 0 {
                n /= prime;
                exponent += 1;
            }
            parts.push(FactorPart::Prime { prime, exponent });
        }
    }
    if n > 1 {
        if super::factorization::is_prime_u128(n) {
            parts.push(FactorPart::Prime { prime: n, exponent: 1 });
        } else if as_func {
            parts.push(FactorPart::CompositeFunc { value: n, label });
        } else {
            parts.push(FactorPart::Composite { value: n, label });
        }
    }
    parts
}

fn is_easy_prime(n: u128) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut d = 5u128;
    while d * d <= n {
        if n % d == 0 || n % (d + 2) == 0 {
            return false;
        }
        d += 6;
    }
    true
}

fn render_factor_parts(parts: &[FactorPart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            FactorPart::Prime { prime, exponent } if *exponent == 1 => format!("({prime})"),
            FactorPart::Prime { prime, exponent } => format!("({prime})^{exponent}"),
            FactorPart::Composite { value, label } => {
                let digits = value.to_string().len();
                format!("_c{digits}_{label}")
            }
            FactorPart::CompositeFunc { value, label } => format!("_c_{label}({value})"),
        })
        .collect::<Vec<_>>()
        .join("*")
}

fn factorize_pollard(n: u128, k: u128) -> Option<Vec<(u128, u32)>> {
    if n == 0 || n > super::factorization::MAX_EXACT {
        return None;
    }
    let mut factors = Vec::new();
    let mut rest = n;
    for prime in [2u128, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41] {
        if rest % prime == 0 {
            let mut exponent = 0u32;
            while rest % prime == 0 {
                rest /= prime;
                exponent += 1;
            }
            factors.push((prime, exponent));
        }
    }
    if rest > 1 {
        let mut primes = Vec::new();
        factor_rec_pollard(rest, k.max(1), &mut primes)?;
        primes.sort_unstable();
        let mut index = 0;
        while index < primes.len() {
            let prime = primes[index];
            let mut exponent = 0u32;
            while index < primes.len() && primes[index] == prime {
                exponent += 1;
                index += 1;
            }
            factors.push((prime, exponent));
        }
    }
    factors.sort_unstable_by_key(|(prime, _)| *prime);
    Some(factors)
}

fn factor_rec_pollard(n: u128, k: u128, out: &mut Vec<u128>) -> Option<()> {
    if n == 1 {
        return Some(());
    }
    if super::factorization::is_prime_u128(n) {
        out.push(n);
        return Some(());
    }
    let divisor = pollard_rho_k(n, k)?;
    factor_rec_pollard(divisor, k, out)?;
    factor_rec_pollard(n / divisor, k, out)?;
    Some(())
}

fn pollard_rho_k(n: u128, _k: u128) -> Option<u128> {
    pollard_rho(n)
}

/// `igcd(...)` — greatest common divisor of any number of integers. With no
/// arguments Maple returns `0`; symbolic arguments stay unevaluated.
fn integer_gcd_command(args: &[Value]) -> Option<Term> {
    let mut result = 0i128;
    for value in args {
        let Value::Exact(rational) = value else {
            return None;
        };
        if rational.den != 1 {
            return None;
        }
        result = crate::symbolic::builtins::integer_gcd(
            result.unsigned_abs(),
            rational.num.unsigned_abs(),
        )
        .try_into()
        .ok()?;
    }
    Some(Term::Num(Value::from_int(result)))
}

/// `ilcm(...)` — least common multiple of any number of integers. With no
/// arguments Maple returns `1`; symbolic arguments stay unevaluated.
fn integer_lcm_command(args: &[Value]) -> Option<Term> {
    let mut result = 1u128;
    for value in args {
        let Value::Exact(rational) = value else {
            return None;
        };
        if rational.den != 1 {
            return None;
        }
        if rational.num == 0 {
            return Some(Term::Num(Value::from_int(0)));
        }
        result = result
            .checked_div(crate::symbolic::builtins::integer_gcd(
                result,
                rational.num.unsigned_abs(),
            ))?
            .checked_mul(rational.num.unsigned_abs())?;
    }
    let result = i128::try_from(result).ok()?;
    Some(Term::Num(Value::from_int(result)))
}

/// `isqrt(n)` — the square root rounded to the nearest integer. Maple answers
/// `0` for negative inputs instead of leaving the call unevaluated.
fn isqrt_command(children: &[Term]) -> Option<Term> {
    let [n] = children else {
        return None;
    };
    let Value::Exact(r) = collapse(n).ok().flatten()? else {
        return None;
    };
    if r.den != 1 {
        return None;
    }
    Some(Term::Num(Value::from_int(nearest_integer_sqrt(r.num))))
}

/// Rounds `sqrt(n)` to the nearest integer, with halves rounded away from the
/// smaller integer. For a floor root `s`, the switch happens when the remainder
/// `n - s^2` exceeds `s`.
fn nearest_integer_sqrt(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    let floor = integer_sqrt(n) as u128;
    let remainder = n as u128 - floor * floor;
    if remainder > floor {
        (floor + 1) as i128
    } else {
        floor as i128
    }
}

/// `iroot(n, k, 'exact')` — the nearest integer to the `k`-th root of `n`.
///
/// The optional name receives Maple's `true`/`false` exactness flag. Negative
/// `n` with an even `k` answers `0`; negative odd roots keep the sign.
fn iroot_command(children: &[Term]) -> Option<Term> {
    if ![2, 3].contains(&children.len()) {
        return None;
    }
    let bound = children
        .get(2)
        .and_then(crate::symbolic::calculus::assignment_name);
    if children.len() == 3 && bound.is_none() {
        return None;
    }

    let (Value::Exact(n), Value::Exact(k)) = (
        collapse(&children[0]).ok().flatten()?,
        collapse(&children[1]).ok().flatten()?,
    ) else {
        return None;
    };
    if n.den != 1 || k.den != 1 || k.num < 1 || k.num > u32::MAX as i128 {
        return None;
    }
    let k = k.num as u32;
    let negative_even = n.num < 0 && k % 2 == 0;
    let (root, exact) = if negative_even {
        (0, false)
    } else if let Some(root) = n.nth_root(k) {
        (root.num, true)
    } else {
        let magnitude = if n.num < 0 {
            n.num.unsigned_abs() as f64
        } else {
            n.num as f64
        };
        let approx = magnitude.powf(1.0 / f64::from(k)).round() as i128;
        let root = if n.num < 0 { -approx } else { approx };
        let exact = root.checked_pow(k) == Some(n.num);
        (root, exact)
    };

    if let Some(bound) = bound {
        crate::symbolic::calculus::queue_assignment(
            bound,
            Term::Var(if exact { "true" } else { "false" }.to_owned()),
        );
    }
    Some(Term::Num(Value::from_int(root)))
}

/// `isprime(n)`, `issqr(n)`, `ithprime(n)`, `nextprime(n)`, `prevprime(n)`,
/// `igcd(a,b)`, `ilcm(a,b)` — number-theoretic commands on exact integer
/// arguments. The tests return Maple booleans; the remaining commands return
/// exact integers.
fn number_theory_command(name: &str, children: &[Term]) -> Option<Term> {
    // Extract all arguments as exact integers.
    let args: Vec<Value> = children
        .iter()
        .filter_map(|t| collapse(t).ok().flatten())
        .collect();
    if args.len() != children.len() {
        return None;
    }

    match name {
        "isprime" => {
            let [Value::Exact(r)] = args.as_slice() else {
                return None;
            };
            if r.den != 1 {
                return None;
            }
            let magnitude = r.num.unsigned_abs();
            if magnitude <= MAX_EXACT {
                Some(Term::Var(if is_prime_u128(magnitude) {
                    "true"
                } else {
                    "false"
                }
                .to_owned()))
            } else {
                None
            }
        }
        "issqr" => {
            let [Value::Exact(r)] = args.as_slice() else {
                return None;
            };
            if r.den != 1 {
                return None;
            }
            let root = integer_sqrt(r.num);
            Some(Term::Var(if root.checked_mul(root) == Some(r.num) {
                "true"
            } else {
                "false"
            }
            .to_owned()))
        }
        "ithprime" => {
            let [Value::Exact(r)] = args.as_slice() else {
                return None;
            };
            if r.den == 1 && r.num > 0 {
                Some(Term::Num(
                    Value::from_int(nth_prime(r.num as usize) as i128),
                ))
            } else {
                None
            }
        }
        "nextprime" => {
            let [Value::Exact(r)] = args.as_slice() else {
                return None;
            };
            if r.den == 1 {
                Some(Term::Num(Value::from_int(next_prime(r.num) as i128)))
            } else {
                None
            }
        }
        "prevprime" => {
            let [Value::Exact(r)] = args.as_slice() else {
                return None;
            };
            // Maple raises an error when there is no smaller prime; keep the
            // call unevaluated rather than inventing a value.
            if r.den == 1 && r.num >= 3 {
                Some(Term::Num(Value::from_int(prev_prime(r.num) as i128)))
            } else {
                None
            }
        }
        "igcd" => integer_gcd_command(&args),
        "ilcm" => integer_lcm_command(&args),
        _ => None,
    }
}
