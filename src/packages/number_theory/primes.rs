//! Prime, root, and integer-arithmetic commands: `isprime`, `ithprime`,
//! `isqrt`, `iroot`, `nextprime`, `prevprime`, `igcd`, `ilcm`, and `ifactor`.

use crate::dag::symbol::OpKind;
use crate::symbolic::builtins::{integer_sqrt, is_prime, next_prime, nth_prime, prev_prime};
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Routes the prime and integer-arithmetic names accepted by this module.
pub(super) fn command(name: &str, children: &[Term]) -> Option<Term> {
    if name == "ifactor" {
        return ifactor_command(children);
    }
    number_theory_command(name, children)
}

/// `ifactor(n)` — integer factorization.  Returns a product of prime powers,
/// e.g. `ifactor(360)` is `2^3*3^2*5`.  Negative arguments are negated first
/// and the sign is carried as a leading `-1` factor.
fn ifactor_command(children: &[Term]) -> Option<Term> {
    let [argument] = children else {
        return None;
    };
    let n = match argument {
        Term::Num(Value::Exact(r)) if r.den == 1 => r.num,
        // Unary negation: `-12` parses as `-(12)`, not `(-12)`.
        Term::Op(OpKind::Neg, args) if args.len() == 1 => match &args[0] {
            Term::Num(Value::Exact(r)) if r.den == 1 => r.num.checked_neg()?,
            _ => return None,
        },
        _ => return None,
    };

    if n == 0 {
        return Some(Term::Num(Value::from_int(0)));
    }
    if n == 1 || n == -1 {
        return Some(Term::Num(Value::from_int(n)));
    }

    let factors = super::factorization::factorize(n.unsigned_abs())?;

    // Build the product of prime powers as a display string so that the
    // printer's constant-folding (`simplify`) does not collapse it back to n.
    let mut parts: Vec<String> = Vec::with_capacity(factors.len());
    for (prime, exponent) in factors {
        if exponent == 1 {
            parts.push(prime.to_string());
        } else {
            parts.push(format!("{}^{}", prime, exponent));
        }
    }
    let factored = if n < 0 {
        format!("-1*{}", parts.join("*"))
    } else {
        parts.join("*")
    };

    Some(Term::Var(factored))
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

/// `isprime(n)`, `ithprime(n)`, `isqrt(n)`, `iroot(n,k)`, `nextprime(n)`,
/// `prevprime(n)`, `igcd(a,b)`, `ilcm(a,b)` — number-theoretic commands that
/// work on exact integer arguments and return exact integer results.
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
            if r.den == 1 {
                Some(Term::Num(Value::from_int(if is_prime(r.num) {
                    1
                } else {
                    0
                })))
            } else {
                None
            }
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
        "isqrt" => {
            let [Value::Exact(r)] = args.as_slice() else {
                return None;
            };
            if r.den == 1 && r.num >= 0 {
                Some(Term::Num(Value::from_int(integer_sqrt(r.num) as i128)))
            } else {
                None
            }
        }
        "iroot" => {
            let [Value::Exact(n), Value::Exact(k)] = args.as_slice() else {
                return None;
            };
            if n.den == 1 && k.den == 1 && k.num > 0 {
                let k = k.num as u32;
                // Exact integer k-th root if it exists; otherwise floor via
                // floating-point approximation (correct for small integers).
                if let Some(root) = n.nth_root(k) {
                    Some(Term::Num(Value::Exact(root)))
                } else if n.num >= 0 {
                    let root = (n.to_f64()).powf(1.0 / k as f64).floor() as i128;
                    Some(Term::Num(Value::from_int(root)))
                } else {
                    // Odd root of negative number: -((-n)^(1/k))
                    let pos = (n.num.abs() as f64).powf(1.0 / k as f64).floor() as i128;
                    Some(Term::Num(Value::from_int(-pos)))
                }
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
            if r.den == 1 {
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
