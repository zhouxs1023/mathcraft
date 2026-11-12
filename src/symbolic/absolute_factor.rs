//! Absolute factorization: `AFactor` and `evala`.
//!
//! `AFactor(p)` is an inert placeholder. [`evala`] turns it into a
//! factorization over the complex numbers, writing algebraic roots as
//! `RootOf(_Z^2-d)`. The implementation is deliberately conservative: it
//! handles constants, linear polynomials, products that the rational `factor`
//! command can split, univariate quadratics and homogeneous bivariate
//! quadratics. Anything else leaves `evala(AFactor(...))` unevaluated.
//!
//! ```text
//! evala(AFactor(x^2-2*y^2)) -> (x-RootOf(_Z^2-2)*y)*(x+RootOf(_Z^2-2)*y)
//! evala(AFactor(x^2+1))     -> (x-RootOf(_Z^2+1))*(x+RootOf(_Z^2+1))
//! ```

use crate::dag::symbol::OpKind;
use crate::symbolic::convert::coefficients_term;
use crate::symbolic::factor::{self, free_variables};
use crate::symbolic::pipeline::Term;
use crate::symbolic::render::{raw_at, raw_render, PREC_ADD};
use crate::symbolic::value::{Rat, Value};

/// The largest prime tried when pulling a square factor out of a discriminant.
const SQUARE_FACTOR_LIMIT: u128 = 1_000_000;

const AFACTOR: &str = "AFactor";

/// The printer marker that keeps an absolute factorization in Maple's factor
/// order. It carries one product operand.
pub(crate) const MARKER: &str = "__absolute_factor";

/// `evala(expr)` — evaluates the inert `AFactor` forms inside `expr`.
///
/// The answer is `None` when an `AFactor` cannot be computed, so the caller
/// keeps the whole `evala(...)` call unevaluated instead of returning a
/// partial factorization.
#[must_use]
pub fn evala(term: &Term) -> Option<Term> {
    match term {
        Term::Call(name, args) if name == AFACTOR && args.len() == 1 => {
            absolute_factor(args.first()?)
        }
        Term::Call(name, args) => {
            let mut rebuilt = Vec::with_capacity(args.len());
            for arg in args {
                rebuilt.push(evala(arg)?);
            }
            Some(Term::Call(name.clone(), rebuilt))
        }
        Term::Op(op, args) => {
            let mut rebuilt = Vec::with_capacity(args.len());
            for arg in args {
                rebuilt.push(evala(arg)?);
            }
            Some(Term::Op(*op, rebuilt))
        }
        _ => Some(term.clone()),
    }
}

/// Factors `p` over the complex numbers, or returns `None` when this
/// conservative implementation cannot do it exactly.
fn absolute_factor(term: &Term) -> Option<Term> {
    // Constants and linear polynomials are already absolutely irreducible.
    if degree_of(term)? <= 1 {
        return Some(term.clone());
    }

    // Reuse the rational factorization first: a product splits recursively.
    if let Term::Op(OpKind::Mul, args) = &factor::factor(term) {
        let mut factors = Vec::with_capacity(args.len());
        for arg in args {
            factors.push(absolute_factor(arg)?);
        }
        return Some(assemble(factors));
    }

    quadratic(term)
}

/// A univariate quadratic becomes two linear factors. A homogeneous binary
/// quadratic `A*x^2+B*x*y+C*y^2` becomes `A*(x-r1*y)*(x-r2*y)`.
fn quadratic(term: &Term) -> Option<Term> {
    let variables = free_variables(term);
    match variables.as_slice() {
        [variable] => univariate_quadratic(term, variable),
        [main, second] => binary_quadratic(term, main, second),
        _ => None,
    }
}

/// `a*x^2+b*x+c` over the rationals, split at its complex roots.
fn univariate_quadratic(term: &Term, variable: &str) -> Option<Term> {
    let coefficients = factor::coefficients(term, variable)?;
    if coefficients.len() != 3 {
        return None;
    }
    let a = *coefficients.last()?;
    let b = *coefficients.get(1)?;
    let c = *coefficients.first()?;
    let factors = quadratic_factors(a, b, c, variable, None)?;
    Some(assemble(factors))
}

/// `A*x^2+B*x*y+C*y^2`, split into linear factors in `x` over the rationals
/// extended by the square root of its discriminant.
fn binary_quadratic(term: &Term, main: &str, second: &str) -> Option<Term> {
    let coefficients = coefficients_term(term, main)?;
    if coefficients.len() != 3 {
        return None;
    }
    let (degree_constant, c) = monomial_coefficient(coefficients.first()?, second)?;
    let (degree_linear, b) = monomial_coefficient(coefficients.get(1)?, second)?;
    let (degree_quadratic, a) = monomial_coefficient(coefficients.get(2)?, second)?;

    // Reject a constant or linear term in `main` that is not part of the
    // homogeneous quadratic shape.
    if a.num == 0 || degree_quadratic != 0 {
        return None;
    }
    if (c.num != 0 && degree_constant != 2) || (b.num != 0 && degree_linear != 1) {
        return None;
    }

    let factors = quadratic_factors(a, b, c, main, Some(second))?;
    Some(assemble(factors))
}

/// The factors `A*(x-r1)*(x-r2)` of `A*x^2+B*x+C`, with `root` multiplying
/// `y` when it is given (the binary homogeneous case).
fn quadratic_factors(
    a: Rat,
    b: Rat,
    c: Rat,
    main: &str,
    root_variable: Option<&str>,
) -> Option<Vec<Term>> {
    let discriminant = b.mul(b)?.sub(Rat::from_int(4).mul(a)?.mul(c)?)?;
    let surd = square_root(discriminant)?;
    let two_a = Rat::from_int(2).mul(a)?;
    let rational = b.neg()?.div(two_a)?;
    let root_coefficient = surd.coefficient.div(two_a)?;

    let mut factors = Vec::new();
    if a != Rat::from_int(1) {
        factors.push(Term::Num(Value::Exact(a)));
    }

    if surd.radicand == 1 || root_coefficient.num == 0 {
        // The discriminant is a rational square: both roots are rational.
        if root_coefficient.num == 0 {
            let linear = linear_factor(main, rational, root_variable);
            factors.push(Term::Op(
                OpKind::Pow,
                vec![linear, Term::Num(Value::from_int(2))],
            ));
        } else {
            let first = rational.add(root_coefficient)?;
            let second = rational.sub(root_coefficient)?;
            factors.push(linear_factor(main, first, root_variable));
            factors.push(linear_factor(main, second, root_variable));
        }
        return Some(factors);
    }

    // `sqrt(discriminant) = magnitude*RootOf(_Z^2-radicand)`; the two roots
    // are `rational ± root_coefficient*RootOf(...)`.
    let (magnitude, sign) = if root_coefficient.num < 0 {
        (root_coefficient.neg()?, -1)
    } else {
        (root_coefficient, 1)
    };
    factors.push(linear_factor_with_root(
        main,
        rational,
        magnitude,
        surd.radicand,
        sign,
        root_variable,
    ));
    factors.push(linear_factor_with_root(
        main,
        rational,
        magnitude,
        surd.radicand,
        -sign,
        root_variable,
    ));
    Some(factors)
}

/// The coefficient of `var^degree` when `term` is a single monomial in `var`,
/// or `(0, 0)` for the zero term.
fn monomial_coefficient(term: &Term, variable: &str) -> Option<(usize, Rat)> {
    let coefficients = factor::coefficients(term, variable)?;
    let mut found = None;
    for (degree, coefficient) in coefficients.iter().enumerate() {
        if coefficient.num == 0 {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some((degree, *coefficient));
    }
    Some(found.unwrap_or((0, Rat::from_int(0))))
}

/// `amount * var`, `var`, `-var`, or just `amount` when there is no variable.
fn scaled_variable(amount: Rat, variable: Option<&str>) -> Term {
    let value = Term::Num(Value::Exact(amount));
    let Some(variable) = variable else {
        return value;
    };
    let variable = Term::Var(variable.to_owned());
    if amount == Rat::from_int(1) {
        variable
    } else if amount == Rat::from_int(-1) {
        Term::Op(OpKind::Neg, vec![variable])
    } else {
        Term::Op(OpKind::Mul, vec![value, variable])
    }
}

/// `x-rational` (or `x-rational*y`), with the sign placed on the sum so the
/// printed form never reads `x--...`.
fn linear_factor(main: &str, rational: Rat, root_variable: Option<&str>) -> Term {
    let base = Term::Var(main.to_owned());
    if rational.num == 0 {
        return base;
    }
    if rational.num > 0 {
        return Term::Op(
            OpKind::Sub,
            vec![base, scaled_variable(rational, root_variable)],
        );
    }
    let magnitude = rational.neg().unwrap_or(rational);
    Term::Op(
        OpKind::Add,
        vec![base, scaled_variable(magnitude, root_variable)],
    )
}

/// `x-rational ± magnitude*RootOf(...)` (multiplying the `RootOf` by `y` in
/// the binary case). `sign` is the sign of the root's radical part, so a
/// negative sign subtracts the radical term.
fn linear_factor_with_root(
    main: &str,
    rational: Rat,
    magnitude: Rat,
    radicand: i128,
    sign: i32,
    root_variable: Option<&str>,
) -> Term {
    let base = linear_factor(main, rational, root_variable);
    let mut radical = scaled_root(magnitude, radicand);
    if let Some(variable) = root_variable {
        radical = Term::Op(OpKind::Mul, vec![radical, Term::Var(variable.to_owned())]);
    }
    if sign > 0 {
        Term::Op(OpKind::Sub, vec![base, radical])
    } else {
        Term::Op(OpKind::Add, vec![base, radical])
    }
}

/// `amount*RootOf(_Z^2-radicand)`, with `amount = 1` left implicit.
fn scaled_root(amount: Rat, radicand: i128) -> Term {
    let root = root_of(radicand);
    if amount == Rat::from_int(1) {
        root
    } else {
        Term::Op(OpKind::Mul, vec![Term::Num(Value::Exact(amount)), root])
    }
}

/// `RootOf(_Z^2-radicand)`: `_Z^2+1` for a negative radicand.
fn root_of(radicand: i128) -> Term {
    let power = Term::Op(
        OpKind::Pow,
        vec![Term::Var("_Z".to_owned()), Term::Num(Value::from_int(2))],
    );
    let modulus = if radicand < 0 {
        Term::Op(
            OpKind::Add,
            vec![power, Term::Num(Value::from_int(-radicand))],
        )
    } else {
        Term::Op(
            OpKind::Sub,
            vec![power, Term::Num(Value::from_int(radicand))],
        )
    };
    Term::Call("RootOf".to_owned(), vec![modulus])
}

/// A square root `coefficient*RootOf(_Z^2-radicand)` of a rational.
struct Surd {
    coefficient: Rat,
    radicand: i128,
}

/// Writes `sqrt(value)` as `coefficient*RootOf(_Z^2-radicand)`, pulling the
/// largest square factor out of the radicand.
fn square_root(value: Rat) -> Option<Surd> {
    if value.num == 0 {
        return Some(Surd {
            coefficient: Rat::from_int(0),
            radicand: 1,
        });
    }
    let negative = value.num < 0;
    let product = value
        .num
        .unsigned_abs()
        .checked_mul(value.den.unsigned_abs())?;
    let (square, remainder) = extract_square(product)?;
    let coefficient = Rat::new(i128::try_from(square).ok()?, value.den)?;
    let magnitude = i128::try_from(remainder).ok()?;
    let radicand = if negative {
        magnitude.checked_neg()?
    } else {
        magnitude
    };
    Some(Surd {
        coefficient,
        radicand,
    })
}

/// Splits `value` into `square^2 * rest`, trying the small primes only so a
/// hostile coefficient cannot make the calculator spin.
fn extract_square(mut value: u128) -> Option<(u128, u128)> {
    let mut square = 1u128;
    let mut factor = 2u128;
    while factor <= SQUARE_FACTOR_LIMIT && factor <= value / factor {
        if value % factor == 0 {
            let mut exponent = 0u32;
            while value % factor == 0 {
                value /= factor;
                exponent += 1;
            }
            if exponent >= 2 {
                square = square.checked_mul(factor.checked_pow(exponent / 2)?)?;
            }
            if exponent % 2 == 1 {
                value = value.checked_mul(factor)?;
            }
        }
        factor += if factor == 2 { 1 } else { 2 };
    }
    Some((square, value))
}

/// The total degree of a polynomial term, or `None` when the term is not one.
fn degree_of(term: &Term) -> Option<usize> {
    match term {
        Term::Num(_) | Term::Const(_) => Some(0),
        Term::Var(_) => Some(1),
        Term::Op(op, args) => match op {
            OpKind::Add | OpKind::Sub => args
                .iter()
                .try_fold(0usize, |degree, arg| Some(degree.max(degree_of(arg)?))),
            OpKind::Neg => args.first().and_then(degree_of),
            OpKind::Mul => args
                .iter()
                .try_fold(0usize, |degree, arg| degree.checked_add(degree_of(arg)?)),
            OpKind::Div => {
                let (numerator, denominator) = (args.first()?, args.get(1)?);
                if degree_of(denominator)? != 0 {
                    return None;
                }
                degree_of(numerator)
            }
            OpKind::Pow => {
                let (base, exponent) = (args.first()?, args.get(1)?);
                let base_degree = degree_of(base)?;
                if base_degree == 0 {
                    return Some(0);
                }
                let Term::Num(Value::Exact(exact)) = exponent else {
                    return None;
                };
                if exact.den != 1 || exact.num < 0 {
                    return None;
                }
                base_degree.checked_mul(usize::try_from(exact.num).ok()?)
            }
            OpKind::Mod => None,
        },
        Term::Call(_, args) => {
            if args.iter().all(|arg| free_variables(arg).is_empty()) {
                Some(0)
            } else {
                None
            }
        }
    }
}

/// Builds the product, wrapping an algebraic answer in the printer marker so
/// the factors keep the order Maple shows them in.
fn assemble(mut factors: Vec<Term>) -> Term {
    if factors.is_empty() {
        return Term::Num(Value::from_int(1));
    }
    let algebraic = factors.iter().any(contains_root_of);
    let product = if factors.len() == 1 {
        factors
            .pop()
            .unwrap_or_else(|| Term::Num(Value::from_int(1)))
    } else {
        Term::Op(OpKind::Mul, factors)
    };
    if algebraic {
        Term::Call(MARKER.to_owned(), vec![product])
    } else {
        product
    }
}

/// The product carried by a [`MARKER`], or `None` for every other term.
pub(crate) fn inert(term: &Term) -> Option<&Term> {
    match term {
        Term::Call(name, args) if name == MARKER && args.len() == 1 => args.first(),
        _ => None,
    }
}

/// Prints a marked product without letting the general simplifier reorder its
/// factors: the order is the one the absolute factorization produced.
pub(crate) fn render_marked(content: &Term, digits: usize) -> String {
    let Term::Op(OpKind::Mul, factors) = content else {
        return raw_render(content, digits);
    };
    factors
        .iter()
        .map(|factor| render_factor(factor, digits))
        .collect::<Vec<_>>()
        .join("*")
}

/// One factor of a marked product, parenthesised when it is a sum.
fn render_factor(term: &Term, digits: usize) -> String {
    match term {
        Term::Op(OpKind::Add | OpKind::Sub | OpKind::Neg, _) => {
            format!("({})", render_sum(term, digits))
        }
        _ => raw_render(term, digits),
    }
}

/// A sum printed left to right, flattening nested `+`/`-` so a factor such as
/// `x+1/2-1/2*RootOf(...)` does not grow redundant parentheses.
fn render_sum(term: &Term, digits: usize) -> String {
    let mut parts = Vec::new();
    flatten_sum(term, true, &mut parts);
    let mut out = String::new();
    for (index, (positive, part)) in parts.iter().enumerate() {
        if index == 0 {
            if !*positive {
                out.push('-');
            }
        } else if *positive {
            out.push('+');
        } else {
            out.push('-');
        }
        out.push_str(&raw_at(part, PREC_ADD + 1, digits));
    }
    out
}

/// Splits a nested sum into signed pieces, in order.
fn flatten_sum<'a>(term: &'a Term, positive: bool, out: &mut Vec<(bool, &'a Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten_sum(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            flatten_sum(&args[0], positive, out);
            flatten_sum(&args[1], !positive, out);
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            flatten_sum(&args[0], !positive, out);
        }
        _ => out.push((positive, term)),
    }
}

/// Whether `term` carries an algebraic `RootOf`.
fn contains_root_of(term: &Term) -> bool {
    match term {
        Term::Call(name, args) => name == "RootOf" || args.iter().any(contains_root_of),
        Term::Op(_, args) => args.iter().any(contains_root_of),
        _ => false,
    }
}
