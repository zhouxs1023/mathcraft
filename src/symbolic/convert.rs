#![allow(missing_docs)]
//! Converting an expression to another form: `convert`.
//!
//! [`convert`] rewrites an expression the way Maple's `convert` does, for the
//! forms a calculator reaches for most: `exp` and `trig` move between
//! trigonometry and (complex) exponentials, `tan` writes everything through
//! `tan`, `parfrac` splits a rational function into partial fractions,
//! `horner` nests a polynomial so it evaluates with few operations, and
//! `rational` turns decimals back into exact fractions.
//!
//! ```text
//! convert(sin(x), exp)                 -> (exp(I*x)-exp(-I*x))/(2*I)
//! convert(exp(I*x), trig)              -> cos(x)+I*sin(x)
//! convert(sin(x), tan)                 -> cos(x)*tan(x)
//! convert(x^3/(x^2-1), parfrac, x)     -> x+1/(2*(x-1))-1/(2*(x+1))
//! convert(x^3-3*x^2+7*x+9, horner, x)  -> 9+(7+(-3+x)*x)*x
//! convert(1.25, rational)              -> 5/4
//! convert(32, base, 16)                -> [0, 2]
//! convert([2, 2, 1], base, 3, 10)      -> [7, 1]
//! convert(123, binary)                 -> 1111011
//! convert(12.34, binary)               -> 1100.010101
//! convert("1A.C", decimal, hex)         -> 26.75000000
//! convert("1A.C", decimal, 16)          -> 26.75000000
//! convert(1/2, float)                   -> 0.5000000000
//! convert(Pi, float, 3)                 -> 3.14
//! convert(123456, hex)                  -> 1E240
//! convert(100, hexadecimal)             -> 64
//! convert(12345, octal)                 -> 30071
//! convert(12.34, octal, 8)              -> 14.256050
//! convert(100.0, units, ft, m)           -> 30.48000000
//! convert(46145, units, yards, km)       -> 10548747/250000
//! ```
//!
//! The answer is wrapped in the `collect` marker the printer reads
//! structurally, so the form convert built survives printing: without it the
//! printer would factor `cos(x)*tan(x)+cos(x)` straight back into
//! `cos(x)*(tan(x)+1)`.

use std::collections::{BTreeMap, BTreeSet};

use bigdecimal::num_bigint::{BigInt, Sign};
use bigdecimal::num_traits::{One, Signed, ToPrimitive, Zero};
use bigdecimal::BigDecimal;

use crate::dag::symbol::OpKind;
use crate::symbolic::collect::NAME as COLLECT;
use crate::symbolic::factor::{
    self, coefficients, free_variables, poly_divmod, poly_pow, poly_scale, poly_to_term,
};
use crate::symbolic::pipeline::{collapse, pi_multiple, Term};
use crate::symbolic::value::{Algebraic, Rat, Value};

/// `convert(expr, form[, var])` — rewrites `expr` into `form`. An unknown
/// form, or a conversion that does not apply (a partial fraction of something
/// that is not a rational function), hands the expression back unchanged.
#[must_use]
pub fn convert(term: &Term, form: &str, variable: Option<&str>) -> Term {
    match form {
        "exp" => pin(to_exp(term)),
        "RootOf" => pin(to_root_of(term)),
        "radical" => pin(to_radical(term)),
        "surd" => pin(to_surd(term)),
        "power" => pin(to_power(term)),
        "trig" => pin(to_trig(term)),
        "tan" => pin(to_tan(term)),
        "parfrac" => pin(to_parfrac(term, variable)),
        "horner" => pin(to_horner(term, variable)),
        "rational" => to_rational(term),
        // The string-based API has room for one extra argument only; a numeric
        // string is read as the output base (e.g. `convert(n, "base", "16")`).
        "base" => variable
            .and_then(|name| name.parse::<i128>().ok())
            .and_then(|beta| convert_base(term, &[num(beta)]))
            .unwrap_or_else(|| term.clone()),
        "binary" => convert_binary(term, variable.and_then(|name| name.parse::<usize>().ok())),
        "decimal" => variable.map_or_else(
            || term.clone(),
            |base| convert_decimal(term, &Term::Var(base.to_owned())),
        ),
        "float" | "sfloat" => convert_float(term, variable.and_then(|name| name.parse().ok())),
        "hex" | "hexadecimal" => convert_hex(term),
        "octal" => convert_octal(term, variable.and_then(|name| name.parse().ok())),
        "MeijerG" => pin(to_meijer_g(term)),
        "ModifiedMeijerG" => pin(to_modified_meijer_g(term)),
        "Degrees" => pin(to_degrees(term)),
        "polar" => pin(to_polar(term)),
        "piecewise" => crate::symbolic::extrema::piecewise_command(term, variable)
            .unwrap_or_else(|| term.clone()),
        "radians" => pin(to_radians(term)),
        "exponential_integral" => pin(to_exponential_integral(term)),
        _ => term.clone(),
    }
}

// ---------------------------------------------------------------------------
// exp: trigonometric and hyperbolic functions in terms of exp
// ---------------------------------------------------------------------------

/// `convert(e, exp)`.
fn to_exp(term: &Term) -> Term {
    match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_exp).collect()),
        Term::Call(name, args) if args.len() == 1 => {
            let argument = to_exp(&args[0]);
            match name.as_str() {
                "sin" => {
                    let (plus, minus) = exponentials(&argument);
                    div(sub(plus, minus), mul(num(2), imaginary()))
                }
                "cos" => {
                    let (plus, minus) = exponentials(&argument);
                    div(add(plus, minus), num(2))
                }
                "tan" => {
                    let (plus, minus) = exponentials(&argument);
                    let ratio = div(sub(plus.clone(), minus.clone()), add(plus, minus));
                    mul(neg(imaginary()), ratio)
                }
                "sec" => {
                    let (plus, minus) = exponentials(&argument);
                    div(num(2), add(plus, minus))
                }
                "csc" => {
                    let (plus, minus) = exponentials(&argument);
                    div(mul(num(2), imaginary()), sub(plus, minus))
                }
                "cot" => {
                    let (plus, minus) = exponentials(&argument);
                    div(
                        mul(imaginary(), add(plus.clone(), minus.clone())),
                        sub(plus, minus),
                    )
                }
                "sinh" => hyperbolic(argument, false),
                "cosh" => hyperbolic(argument, true),
                "tanh" => {
                    let pair = real_exponentials(&argument);
                    quotient(pair, false)
                }
                "coth" => {
                    let pair = real_exponentials(&argument);
                    quotient(pair, true)
                }
                "sech" => {
                    let (plus, minus) = real_exponentials(&argument);
                    div(num(2), add(plus, minus))
                }
                "csch" => {
                    let (plus, minus) = real_exponentials(&argument);
                    div(num(2), sub(plus, minus))
                }
                _ => Term::Call(name.clone(), vec![argument]),
            }
        }
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(to_exp).collect()),
        _ => term.clone(),
    }
}

/// `exp(I*u)` and `exp(-I*u)`, the pair every circular formula needs.
fn exponentials(argument: &Term) -> (Term, Term) {
    let product = mul(imaginary(), argument.clone());
    (exponential(product.clone()), exponential(neg(product)))
}

/// `exp(u)` and `exp(-u)`, the pair every hyperbolic formula needs.
fn real_exponentials(argument: &Term) -> (Term, Term) {
    (
        exponential(argument.clone()),
        exponential(neg(argument.clone())),
    )
}

/// `sinh` or `cosh` written with `exp`.
fn hyperbolic(argument: Term, even: bool) -> Term {
    let (plus, minus) = real_exponentials(&argument);
    if even {
        div(add(plus, minus), num(2))
    } else {
        div(sub(plus, minus), num(2))
    }
}

/// `tanh` or `coth` written with `exp`: the difference over the sum, or the
/// other way around.
fn quotient(pair: (Term, Term), flipped: bool) -> Term {
    let (plus, minus) = pair;
    if flipped {
        div(add(plus.clone(), minus.clone()), sub(plus, minus))
    } else {
        div(sub(plus.clone(), minus.clone()), add(plus, minus))
    }
}

fn exponential(argument: Term) -> Term {
    Term::Call("exp".to_owned(), vec![argument])
}

// ---------------------------------------------------------------------------
// trig: exponentials back into circular or hyperbolic pairs
// ---------------------------------------------------------------------------

/// `convert(e, trig)`. `exp(I*u)` becomes `cos(u)+I*sin(u)`, with the `I`
/// factored out of the argument; a purely real argument goes hyperbolic.
fn to_trig(term: &Term) -> Term {
    match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_trig).collect()),
        Term::Call(name, args) if name == "exp" && args.len() == 1 => {
            exponential_to_trig(to_trig(&args[0]))
        }
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(to_trig).collect()),
        _ => term.clone(),
    }
}

/// One `exp` argument rewritten: circular when it carries `I`, hyperbolic
/// when it does not.
fn exponential_to_trig(argument: Term) -> Term {
    if !contains_imaginary(&argument) {
        return add(call("cosh", argument.clone()), call("sinh", argument));
    }
    if let Some(real) = strip_imaginary(&argument) {
        return add(
            call("cos", real.clone()),
            mul(imaginary(), call("sin", real)),
        );
    }
    let split = contains_imaginary(&argument)
        .then(|| split_add(&argument))
        .flatten();
    if let Some((real, imaginary_part)) = split {
        let pair = add(
            call("cos", imaginary_part.clone()),
            mul(imaginary(), call("sin", imaginary_part)),
        );
        return if is_zero(&real) {
            pair
        } else {
            mul(exponential(real), pair)
        };
    }
    add(
        call("cos", argument.clone()),
        mul(imaginary(), call("sin", argument)),
    )
}

/// The `u` in `I*u`, when the term is `I` times something, or `None`.
fn strip_imaginary(term: &Term) -> Option<Term> {
    match term {
        Term::Const(name) if *name == "I" => Some(num(1)),
        Term::Num(Value::Complex(re, im)) if re.to_f64() == 0.0 && im.to_f64() == 1.0 => {
            Some(num(1))
        }
        Term::Op(OpKind::Mul, args) => {
            let mut rest = Vec::with_capacity(args.len());
            let mut found = false;
            for arg in args {
                if !found && is_imaginary_unit(arg) {
                    found = true;
                } else {
                    rest.push(arg.clone());
                }
            }
            found.then(|| product(rest))
        }
        _ => None,
    }
}

/// Whether `term` is exactly the imaginary unit.
fn is_imaginary_unit(term: &Term) -> bool {
    matches!(term, Term::Const(name) if *name == "I")
        || matches!(
            term,
            Term::Num(Value::Complex(re, im)) if re.to_f64() == 0.0 && im.to_f64() == 1.0
        )
}

/// Splits a sum into `(real, imaginary)` where every imaginary summand carries
/// a factor of `I` that [`strip_imaginary`] takes off, or `None`.
fn split_add(term: &Term) -> Option<(Term, Term)> {
    let mut summands = Vec::new();
    flatten_add(term, &mut summands);
    if summands.len() < 2 {
        return None;
    }
    let mut real = Vec::new();
    let mut imaginary_part = Vec::new();
    for summand in summands {
        if contains_imaginary(&summand) {
            imaginary_part.push(strip_imaginary(&summand)?);
        } else {
            real.push(summand);
        }
    }
    if imaginary_part.is_empty() {
        return None;
    }
    Some((sum_list(real), sum_list(imaginary_part)))
}

fn flatten_add(term: &Term, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten_add(arg, out);
            }
        }
        _ => out.push(term.clone()),
    }
}

fn sum_list(terms: Vec<Term>) -> Term {
    let mut iterator = terms.into_iter();
    let Some(first) = iterator.next() else {
        return num(0);
    };
    iterator.fold(first, add)
}

const fn is_zero(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 0)
}

/// Whether `term` carries the imaginary unit anywhere inside.
fn contains_imaginary(term: &Term) -> bool {
    match term {
        Term::Const(name) => *name == "I",
        Term::Num(value) => match value {
            Value::Complex(_, im) => im.to_f64() != 0.0,
            Value::FloatComplex(_, im) => *im != 0.0,
            _ => false,
        },
        Term::Var(name) => name == "I",
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(contains_imaginary),
    }
}

// ---------------------------------------------------------------------------
// tan: everything through tan
// ---------------------------------------------------------------------------

/// `convert(e, tan)`: `sin` written through `tan`, and even powers of `sin`
/// and `cos` through `1+tan^2`.
fn to_tan(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            // The power rules read the untouched base: `sin(x)` is rewritten
            // to `cos*tan` the moment it is converted, which would hide it.
            if let Some(result) = cosine_power(&args[0], &args[1]) {
                return result;
            }
            if let Some(result) = sine_power(&args[0], &args[1]) {
                return result;
            }
            let base = to_tan(&args[0]);
            Term::Op(OpKind::Pow, vec![base, args[1].clone()])
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_tan).collect()),
        Term::Call(name, args) if args.len() == 1 => {
            let argument = to_tan(&args[0]);
            match name.as_str() {
                "sin" => mul(call("cos", argument.clone()), call("tan", argument)),
                _ => Term::Call(name.clone(), vec![argument]),
            }
        }
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(to_tan).collect()),
        _ => term.clone(),
    }
}

/// `cos(u)^(2k)` as `1/(1+tan(u)^2)^k`, or `None` for any other power.
fn cosine_power(base: &Term, exponent: &Term) -> Option<Term> {
    let Term::Call(name, args) = base else {
        return None;
    };
    if name != "cos" || args.len() != 1 {
        return None;
    }
    let Term::Num(Value::Exact(power)) = exponent else {
        return None;
    };
    if power.den != 1 || power.num <= 0 || power.num % 2 != 0 {
        return None;
    }
    let tangent = call("tan", to_tan(&args[0]));
    let base = add(num(1), pow(tangent, 2));
    let denominator = if power.num == 2 {
        base
    } else {
        pow(base, power.num / 2)
    };
    Some(div(num(1), denominator))
}

/// `sin(u)^(2k)` as `tan(u)^(2k)/(1+tan(u)^2)^k`, or `None` for any other
/// power. Odd powers keep a `cos` and are left alone.
fn sine_power(base: &Term, exponent: &Term) -> Option<Term> {
    let Term::Call(name, args) = base else {
        return None;
    };
    if name != "sin" || args.len() != 1 {
        return None;
    }
    let Term::Num(Value::Exact(power)) = exponent else {
        return None;
    };
    if power.den != 1 || power.num <= 0 || power.num % 2 != 0 {
        return None;
    }
    let tangent = call("tan", to_tan(&args[0]));
    let squared = pow(tangent, 2);
    let denominator = if power.num == 2 {
        add(num(1), squared.clone())
    } else {
        pow(add(num(1), squared.clone()), power.num / 2)
    };
    let numerator = if power.num == 2 {
        squared
    } else {
        pow(squared, power.num / 2)
    };
    Some(div(numerator, denominator))
}

// ---------------------------------------------------------------------------
// parfrac: partial fraction decomposition over the rationals
// ---------------------------------------------------------------------------

/// `convert(f, parfrac, x)`. A sum of fractions is first gathered over one
/// denominator the way `normal` does, then the single fraction is split.
pub(crate) fn to_parfrac(term: &Term, variable: Option<&str>) -> Term {
    let combined = crate::symbolic::normal::normal(term);
    let (numerator, denominator) = as_fraction(&combined);
    let shared = variable
        .map(str::to_owned)
        .or_else(|| single_variable(&[&numerator, &denominator]));
    let Some(variable) = shared else {
        return term.clone();
    };
    let Some(dividend) = coefficients(&numerator, &variable) else {
        return term.clone();
    };
    let Some(divisor) = coefficients(&denominator, &variable) else {
        return term.clone();
    };
    if divisor.len() < 2 {
        return term.clone();
    }
    let Some((quotient, remainder)) = poly_divmod(&dividend, &divisor) else {
        return term.clone();
    };
    let factored = factor::factor(&poly_to_term(&divisor, &variable));
    let Some((content, factors)) = denominator_factors(&factored, &variable) else {
        return term.clone();
    };
    let Some(scale) = Rat::from_int(1).div(content) else {
        return term.clone();
    };
    let Some(remainder) = poly_scale(&remainder, scale) else {
        return term.clone();
    };
    let Some(columns) = factor_columns(&divisor, &factors) else {
        return term.clone();
    };
    let Some(system) = coefficient_system(&columns, &remainder) else {
        return term.clone();
    };
    let Some(solution) = solve(&system.0, &system.1) else {
        return term.clone();
    };
    assemble(quotient, &solution, &columns, &variable)
}

/// `a/b` as `(numerator, denominator)`, flattening nested fractions and
/// unwrapping the markers `normal` and `expand` leave behind.
fn as_fraction(term: &Term) -> (Term, Term) {
    if let Some(content) = crate::symbolic::expand::expanded(term) {
        return as_fraction(content);
    }
    match term {
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let (top, bottom) = as_fraction(&args[0]);
            let (other, inverse) = as_fraction(&args[1]);
            (product(vec![top, inverse]), product(vec![bottom, other]))
        }
        _ => (term.clone(), num(1)),
    }
}

/// The one free variable the terms share, or `None` when they share none or
/// more than one.
fn single_variable(terms: &[&Term]) -> Option<String> {
    let mut names = BTreeSet::new();
    for term in terms {
        names.extend(free_variables(term));
    }
    if names.len() == 1 {
        names.into_iter().next()
    } else {
        None
    }
}

/// One denominator factor: its term, polynomial coefficients, and power.
type FactorEntry = (Term, Vec<Rat>, usize);

/// The factored denominator as `(content, [(term, coefficients, power)])`,
/// reading the product `factor` produced. `None` when a factor is not a
/// polynomial in `variable`.
fn denominator_factors(factored: &Term, variable: &str) -> Option<(Rat, Vec<FactorEntry>)> {
    let mut flat = Vec::new();
    flatten_product(&binarize(factored), &mut flat);
    let mut content = Rat::from_int(1);
    let mut factors = Vec::new();
    for piece in flat {
        match piece {
            Term::Num(Value::Exact(value)) => content = content.mul(value)?,
            Term::Op(OpKind::Pow, args) if args.len() == 2 => {
                let Term::Num(Value::Exact(power)) = &args[1] else {
                    return None;
                };
                if power.den != 1 || power.num < 1 {
                    return None;
                }
                let base = &args[0];
                let coefficients = coefficients(base, variable)?;
                factors.push((binarize(base), coefficients, power.num.try_into().ok()?));
            }
            other => {
                let coefficients = coefficients(&other, variable)?;
                factors.push((other, coefficients, 1));
            }
        }
    }
    if factors.is_empty() {
        return None;
    }
    Some((content, factors))
}

/// One column per partial fraction unknown: the cofactor `den/f^k` and how
/// many unknowns that factor carries.
struct Column {
    cofactor: Vec<Rat>,
    unknowns: usize,
    factor: Term,
    power: usize,
}

fn factor_columns(divisor: &[Rat], factors: &[FactorEntry]) -> Option<Vec<Column>> {
    let mut columns = Vec::with_capacity(factors.len());
    for (term, coefficients, power) in factors {
        let powered = poly_pow(coefficients, (*power).try_into().ok()?)?;
        let (cofactor, rest) = poly_divmod(divisor, &powered)?;
        if rest.iter().any(|value| value.num != 0) {
            return None;
        }
        let unknowns = coefficients.len().saturating_sub(1).saturating_mul(*power);
        columns.push(Column {
            cofactor,
            unknowns,
            factor: term.clone(),
            power: *power,
        });
    }
    Some(columns)
}

/// The linear system `remainder = Σ N_j * cofactor_j`, one row per power.
/// The remainder is padded with the zero coefficients its degree does not
/// reach — `1/(x^2-1)` leaves `remainder = [1]` but the system still has a
/// row for `x`.
fn coefficient_system(columns: &[Column], remainder: &[Rat]) -> Option<(Vec<Vec<Rat>>, Vec<Rat>)> {
    let rows = columns.iter().map(|column| column.unknowns).sum();
    if rows == 0 || remainder.len() > rows {
        return None;
    }
    let mut matrix = vec![vec![Rat::from_int(0); rows]; rows];
    let mut right = vec![Rat::from_int(0); rows];
    for (index, value) in remainder.iter().enumerate() {
        right[index] = *value;
    }
    let mut column = 0;
    for entry in columns {
        for shift in 0..entry.unknowns {
            for (power, value) in entry.cofactor.iter().enumerate() {
                if let Some(row) = matrix.get_mut(power + shift) {
                    row[column] = *value;
                }
            }
            column += 1;
        }
    }
    Some((matrix, right))
}

/// The quotient plus the pieces, each constant numerator folded the way
/// Maple prints it: `1/(2*(x-1))`.
fn assemble(quotient: Vec<Rat>, solution: &[Rat], columns: &[Column], variable: &str) -> Term {
    let mut pieces: Vec<(bool, Term)> = Vec::new();
    if quotient.iter().any(|value| value.num != 0) {
        pieces.push((true, binary_polynomial(&quotient, variable)));
    }
    let mut start = 0;
    for column in columns {
        let numerator = &solution[start..start + column.unknowns];
        start += column.unknowns;
        if numerator.iter().all(|value| value.num == 0) {
            continue;
        }
        pieces.push(assemble_piece(
            numerator,
            &column.factor,
            column.power,
            variable,
        ));
    }
    if pieces.is_empty() {
        return num(0);
    }
    let mut pieces = pieces.into_iter();
    let Some((positive, first)) = pieces.next() else {
        return num(0);
    };
    let mut accumulator = if positive { first } else { neg(first) };
    for (positive, piece) in pieces {
        accumulator = if positive {
            add(accumulator, piece)
        } else {
            sub(accumulator, piece)
        };
    }
    accumulator
}

/// One piece: the numerator over the factor's power.
fn assemble_piece(numerator: &[Rat], factor: &Term, power: usize, variable: &str) -> (bool, Term) {
    let powered = if power == 1 {
        factor.clone()
    } else {
        pow(factor.clone(), i128::try_from(power).unwrap_or(1))
    };
    if numerator.len() > 1 {
        return (true, div(binary_polynomial(numerator, variable), powered));
    }
    let value = numerator
        .first()
        .copied()
        .unwrap_or_else(|| Rat::from_int(0));
    let (positive, magnitude) = if value.num < 0 {
        (false, value.neg().unwrap_or(value))
    } else {
        (true, value)
    };
    let mut factors = Vec::new();
    if magnitude.den != 1 {
        factors.push(num(magnitude.den));
    }
    factors.push(powered);
    let top = num(magnitude.num);
    (positive, div(top, product(factors)))
}

// ---------------------------------------------------------------------------
// horner: a polynomial nested for evaluation
// ---------------------------------------------------------------------------

/// `convert(p, horner, x)`. Coefficients are terms, so `x*y+x+3` nests in `x`
/// as `3+(1+y)*x` the way Maple writes it.
fn to_horner(term: &Term, variable: Option<&str>) -> Term {
    let shared = variable
        .map(str::to_owned)
        .or_else(|| single_variable(&[term]));
    let Some(variable) = shared else {
        return term.clone();
    };
    let Some(mut coefficients) = coefficients_term(term, &variable) else {
        return term.clone();
    };
    while coefficients.len() > 1 && coefficients.last().is_some_and(is_zero) {
        coefficients.pop();
    }
    let degree = coefficients.len() - 1;
    if degree < 1 {
        return term.clone();
    }
    let variable_term = Term::Var(variable);
    let leading = coefficients[degree].clone();
    let mut accumulator = if is_one(&leading) {
        variable_term.clone()
    } else {
        mul(leading, variable_term.clone())
    };
    let next = coefficients[degree - 1].clone();
    if !is_zero(&next) {
        accumulator = add(next, accumulator);
    }
    for index in (0..degree.saturating_sub(1)).rev() {
        accumulator = mul(accumulator, variable_term.clone());
        let coefficient = coefficients[index].clone();
        if !is_zero(&coefficient) {
            accumulator = add(coefficient, accumulator);
        }
    }
    accumulator
}

/// Coefficients of `term` by powers of `variable`, lowest power first, where
/// each coefficient is a term: everything not containing the variable (a
/// number, another variable, a call) stands for itself.
pub(crate) fn coefficients_term(term: &Term, variable: &str) -> Option<Vec<Term>> {
    if !contains_variable(term, variable) {
        return Some(vec![term.clone()]);
    }
    match term {
        Term::Var(name) if name == variable => Some(vec![num(0), num(1)]),
        Term::Op(OpKind::Add, args) => {
            let mut accumulator = vec![num(0)];
            for arg in args {
                accumulator = poly_add_term(&accumulator, &coefficients_term(arg, variable)?);
            }
            Some(accumulator)
        }
        Term::Op(OpKind::Sub, args) => {
            let mut iterator = args.iter();
            let mut accumulator = coefficients_term(iterator.next()?, variable)?;
            for arg in iterator {
                accumulator = poly_add_term(
                    &accumulator,
                    &poly_neg_term(&coefficients_term(arg, variable)?),
                );
            }
            Some(accumulator)
        }
        Term::Op(OpKind::Neg, args) => {
            Some(poly_neg_term(&coefficients_term(args.first()?, variable)?))
        }
        Term::Op(OpKind::Mul, args) => {
            let mut accumulator = vec![num(1)];
            for arg in args {
                accumulator = poly_mul_term(&accumulator, &coefficients_term(arg, variable)?);
            }
            Some(accumulator)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let numerator = coefficients_term(&args[0], variable)?;
            if contains_variable(&args[1], variable) {
                return None;
            }
            let denominator = args[1].clone();
            Some(
                numerator
                    .into_iter()
                    .map(|coefficient| coefficient_div(coefficient, denominator.clone()))
                    .collect(),
            )
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = coefficients_term(&args[0], variable)?;
            let Term::Num(Value::Exact(exact)) = &args[1] else {
                return None;
            };
            if exact.den != 1 || exact.num < 0 {
                return None;
            }
            let exponent = u32::try_from(exact.num).ok()?;
            let mut accumulator = vec![num(1)];
            for _ in 0..exponent {
                accumulator = poly_mul_term(&accumulator, &base);
            }
            Some(accumulator)
        }
        _ => None,
    }
}

/// Whether `term` carries `variable` anywhere inside.
fn contains_variable(term: &Term, variable: &str) -> bool {
    match term {
        Term::Var(name) => name == variable,
        Term::Op(_, args) | Term::Call(_, args) => {
            args.iter().any(|arg| contains_variable(arg, variable))
        }
        Term::Num(_) | Term::Const(_) => false,
    }
}

const fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 1 && value.den == 1)
}

/// Adds two coefficients, folding the arithmetic of two numbers and keeping
/// the number in front so a sum reads `1+y`, not `y+1`.
fn coefficient_add(left: Term, right: Term) -> Term {
    if let (Term::Num(a), Term::Num(b)) = (&left, &right) {
        return Term::Num(a.add(*b));
    }
    if is_zero(&left) {
        return right;
    }
    if is_zero(&right) {
        return left;
    }
    if matches!(right, Term::Num(_)) && !matches!(left, Term::Num(_)) {
        return add(right, left);
    }
    add(left, right)
}

fn coefficient_mul(left: Term, right: Term) -> Term {
    if is_zero(&left) || is_zero(&right) {
        return num(0);
    }
    if let (Term::Num(a), Term::Num(b)) = (&left, &right) {
        return Term::Num(a.mul(*b));
    }
    if is_one(&left) {
        return right;
    }
    if is_one(&right) {
        return left;
    }
    mul(left, right)
}

fn coefficient_div(numerator: Term, denominator: Term) -> Term {
    if let (Term::Num(a), Term::Num(b)) = (&numerator, &denominator)
        && !is_zero(&denominator)
    {
        return Term::Num(a.div(*b));
    }
    div(numerator, denominator)
}

fn poly_neg_term(coefficients: &[Term]) -> Vec<Term> {
    coefficients
        .iter()
        .map(|coefficient| {
            if let Term::Num(value) = coefficient {
                return Term::Num(value.neg());
            }
            neg(coefficient.clone())
        })
        .collect()
}

fn poly_add_term(left: &[Term], right: &[Term]) -> Vec<Term> {
    let size = left.len().max(right.len());
    (0..size)
        .map(|index| {
            let left = left.get(index).cloned().unwrap_or_else(|| num(0));
            let right = right.get(index).cloned().unwrap_or_else(|| num(0));
            coefficient_add(left, right)
        })
        .collect()
}

fn poly_mul_term(left: &[Term], right: &[Term]) -> Vec<Term> {
    let mut accumulator = vec![num(0); left.len() + right.len() - 1];
    for (left_index, left_coefficient) in left.iter().enumerate() {
        for (right_index, right_coefficient) in right.iter().enumerate() {
            let index = left_index + right_index;
            let product = coefficient_mul(left_coefficient.clone(), right_coefficient.clone());
            accumulator[index] = coefficient_add(accumulator[index].clone(), product);
        }
    }
    accumulator
}

// ---------------------------------------------------------------------------
// rational: decimals back into exact fractions
// ---------------------------------------------------------------------------

/// `convert(e, rational)`. A constant expression is evaluated first the way
/// Maple does — `sin(1.5)` becomes the fraction its float stands for.
fn to_rational(term: &Term) -> Term {
    if let Ok(Some(Value::Float(float))) = crate::symbolic::pipeline::collapse(term) {
        return exact_rational(float).map_or(Term::Num(Value::Float(float)), |exact| {
            Term::Num(Value::Exact(exact))
        });
    }
    match term {
        Term::Num(Value::Float(value)) => exact_rational(*value)
            .map_or_else(|| term.clone(), |exact| Term::Num(Value::Exact(exact))),
        Term::Num(Value::FloatComplex(re, im)) => {
            match (exact_rational(*re), exact_rational(*im)) {
                (Some(re), Some(im)) => Term::Num(Value::Complex(
                    Algebraic::rational(re),
                    Algebraic::rational(im),
                )),
                _ => term.clone(),
            }
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_rational).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(to_rational).collect()),
        _ => term.clone(),
    }
}

/// The fraction a decimal stands for: `1.25` is `5/4` and `0.333` is
/// `333/1000`, the shortest digits that print back as the same double.
fn exact_rational(value: f64) -> Option<Rat> {
    if !value.is_finite() {
        return None;
    }
    if value == 0.0 {
        return Rat::new(0, 1);
    }
    let text = format!("{value:e}");
    let (mantissa, exponent) = text.split_once('e')?;
    let exponent: i64 = exponent.parse().ok()?;
    let (sign, mantissa) = mantissa
        .strip_prefix('-')
        .map_or((1_i128, mantissa), |rest| (-1_i128, rest));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let mantissa = i128::try_from(digits.parse::<u128>().ok()?).ok()?;
    // The value is `sign*mantissa*10^(exponent-fraction length)`.
    let scale = i64::try_from(fraction.len()).ok()? - exponent;
    let (numerator, denominator) = if scale >= 0 {
        (
            sign * mantissa,
            10_i128.checked_pow(u32::try_from(scale).ok()?)?,
        )
    } else {
        (
            sign * mantissa.checked_mul(10_i128.checked_pow(u32::try_from(-scale).ok()?)?)?,
            1,
        )
    };
    Rat::new(numerator, denominator)
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Wraps an answer in the marker that keeps the printer from re-collecting
/// what the conversion just wrote out.
fn pin(term: Term) -> Term {
    if matches!(term, Term::Num(_)) {
        return term;
    }
    Term::Call(COLLECT.to_owned(), vec![term])
}

/// A polynomial as a term whose sums and products are binary, the shapes the
/// raw printer keeps intact.
fn binary_polynomial(coefficients: &[Rat], variable: &str) -> Term {
    binarize(&poly_to_term(coefficients, variable))
}

/// Rebuilds a term so every sum and product is binary.
fn binarize(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Add, args) => args
            .iter()
            .map(binarize)
            .reduce(add)
            .unwrap_or_else(|| num(0)),
        Term::Op(OpKind::Mul, args) => args
            .iter()
            .map(binarize)
            .reduce(mul)
            .unwrap_or_else(|| num(1)),
        Term::Op(op, args) => Term::Op(*op, args.iter().map(binarize).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(binarize).collect()),
        _ => term.clone(),
    }
}

fn flatten_product(term: &Term, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Mul, args) => {
            for arg in args {
                flatten_product(arg, out);
            }
        }
        _ => out.push(term.clone()),
    }
}

/// Multiplies factors into one binary product, dropping the ones equal to 1.
fn product(factors: Vec<Term>) -> Term {
    let mut kept = Vec::new();
    for factor in factors {
        match factor {
            Term::Num(Value::Exact(value)) if value.num == 1 && value.den == 1 => {}
            other => kept.push(other),
        }
    }
    let mut iterator = kept.into_iter();
    let Some(first) = iterator.next() else {
        return num(1);
    };
    iterator.fold(first, mul)
}

/// Gaussian elimination over the rationals: the unique solution of the
/// square system, or `None` when it has none.
fn solve(matrix: &[Vec<Rat>], right: &[Rat]) -> Option<Vec<Rat>> {
    let size = right.len();
    let mut rows = Vec::with_capacity(size);
    for (row, value) in matrix.iter().zip(right) {
        let mut augmented = row.clone();
        augmented.resize(size, Rat::from_int(0));
        augmented.push(*value);
        rows.push(augmented);
    }
    for column in 0..size {
        let pivot = (column..size).find(|row| rows[*row][column].num != 0)?;
        rows.swap(column, pivot);
        let lead = rows[column][column];
        for entry in &mut rows[column] {
            *entry = entry.div(lead)?;
        }
        for row in 0..size {
            if row == column {
                continue;
            }
            let factor = rows[row][column];
            if factor.num == 0 {
                continue;
            }
            let pivot_row = rows[column].clone();
            for (entry, pivot_entry) in pivot_row.iter().enumerate() {
                let reduced = factor.mul(*pivot_entry)?;
                rows[row][entry] = rows[row][entry].sub(reduced)?;
            }
        }
    }
    Some(rows.iter().map(|row| row[size]).collect())
}

const fn num(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

const fn imaginary() -> Term {
    Term::Num(Value::I)
}

fn add(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Add, vec![left, right])
}

fn sub(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Sub, vec![left, right])
}

fn mul(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Mul, vec![left, right])
}

fn div(left: Term, right: Term) -> Term {
    Term::Op(OpKind::Div, vec![left, right])
}

fn neg(term: Term) -> Term {
    Term::Op(OpKind::Neg, vec![term])
}

fn pow(base: Term, exponent: i128) -> Term {
    Term::Op(OpKind::Pow, vec![base, num(exponent)])
}

fn call(name: &str, argument: Term) -> Term {
    Term::Call(name.to_owned(), vec![argument])
}

// ---------------------------------------------------------------------------
// base: integers and digit lists between radices
// ---------------------------------------------------------------------------

/// `convert(n, 'base', beta)` and `convert(L, 'base', alpha, beta)`.
///
/// `bases` holds the arguments after the `base` marker: one output base for an
/// integer, or an input base followed by an output base for a digit list.
/// Digits come back least significant first. Unsupported inputs (non-integral
/// values, bad bases, or digits outside the input base) return `None`, so the
/// caller can leave the `convert` call unevaluated like Maple does.
#[must_use]
pub fn convert_base(input: &Term, bases: &[Term]) -> Option<Term> {
    let beta = base_of(bases.last()?)?;
    match input {
        Term::Num(Value::Exact(rational)) if rational.den == 1 => {
            let digits = digits_of_integer(rational.num, beta)?;
            digit_list(&digits, rational.num < 0)
        }
        Term::Call(name, terms) if name == "list" => {
            let alpha = base_of(bases.first()?)?;
            if bases.len() != 2 {
                return None;
            }
            let source = source_digits(terms, alpha)?;
            digit_list(&convert_digits(&source, alpha, beta)?, false)
        }
        _ => None,
    }
}

/// A usable radix: an exact integer greater than one.
fn base_of(term: &Term) -> Option<u128> {
    match term {
        Term::Num(Value::Exact(rational)) if rational.den == 1 && rational.num > 1 => {
            u128::try_from(rational.num).ok()
        }
        _ => None,
    }
}

/// Repeated division by `beta`, so the first digit is the least significant.
/// Negative integers keep their sign in every digit, the way Maple's `irem`
/// does for a negative dividend.
fn digits_of_integer(value: i128, beta: u128) -> Option<Vec<u128>> {
    let mut magnitude = value.unsigned_abs();
    if magnitude == 0 {
        return Some(vec![0]);
    }
    let mut digits = Vec::new();
    while magnitude > 0 {
        digits.push(magnitude % beta);
        magnitude /= beta;
    }
    Some(digits)
}

/// Validates base-`alpha` digits (including the leading zeros Maple accepts).
fn source_digits(terms: &[Term], alpha: u128) -> Option<Vec<u128>> {
    terms
        .iter()
        .map(|term| match term {
            Term::Num(Value::Exact(rational))
                if rational.den == 1 && rational.num >= 0 =>
            {
                let digit = u128::try_from(rational.num).ok()?;
                (digit < alpha).then_some(digit)
            }
            _ => None,
        })
        .collect()
}

/// Divides the little-endian base-`alpha` number by `beta` until nothing is
/// left, collecting the remainders as the base-`beta` digits. Working on the
/// digit vector rather than one `i128` means long inputs do not overflow.
fn convert_digits(source: &[u128], alpha: u128, beta: u128) -> Option<Vec<u128>> {
    let mut work = source.to_vec();
    trim_zeros(&mut work);
    let mut digits = Vec::new();
    while !work.is_empty() {
        let mut remainder = 0u128;
        for digit in work.iter_mut().rev() {
            let current = remainder.checked_mul(alpha)?.checked_add(*digit)?;
            *digit = current / beta;
            remainder = current % beta;
        }
        digits.push(remainder);
        trim_zeros(&mut work);
    }
    Some(if digits.is_empty() { vec![0] } else { digits })
}

fn trim_zeros(digits: &mut Vec<u128>) {
    while digits.last() == Some(&0) {
        digits.pop();
    }
}

fn digit_list(digits: &[u128], negative: bool) -> Option<Term> {
    let terms = digits
        .iter()
        .map(|digit| {
            let value = i128::try_from(*digit).ok()?;
            Some(num(if negative { -value } else { value }))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Term::Call("list".to_owned(), terms))
}

// ---------------------------------------------------------------------------
// binary: decimal numbers written with base-2 digits
// ---------------------------------------------------------------------------

/// `convert(n, binary)` and `convert(n, binary, digits)`.
///
/// The answer is the binary numeral written with decimal digits, the way Maple
/// prints it: `1111011`, `-101`, `1100.010101`. `digits` counts all the digits
/// on both sides of the point; Maple's default is `Digits`, ten here. A term
/// that has no real decimal value is left alone.
#[must_use]
pub fn convert_binary(term: &Term, digits: Option<usize>) -> Term {
    radix_text(term, 2, digits.unwrap_or(10)).map_or_else(|| term.clone(), Term::Var)
}

/// Writes `term` in base `base`, keeping `digits` digits in total.
///
/// The source is obtained at a higher decimal precision than the requested
/// number of radix digits, so constants such as `pi` do not run out of bits
/// halfway through the answer. Integer literals use their exact value.
fn radix_text(term: &Term, base: u32, digits: usize) -> Option<String> {
    let value = radix_value(term, digits)?;
    radix_text_from_value(&value, base, digits, true)
}

/// Writes `term` in base `base`, refusing a negative value.
fn nonnegative_radix_text(term: &Term, base: u32, digits: usize) -> Option<String> {
    let value = radix_value(term, digits)?;
    radix_text_from_value(&value, base, digits, false)
}

/// The decimal value used as the source of a radix conversion.
fn radix_value(term: &Term, digits: usize) -> Option<BigDecimal> {
    match term {
        Term::Num(Value::Exact(rational)) if rational.den == 1 => {
            Some(BigDecimal::from(rational.num))
        }
        _ => crate::symbolic::bigfloat::to_decimal(term, decimal_digits(digits)?),
    }
}

fn radix_text_from_value(
    value: &BigDecimal,
    base: u32,
    digits: usize,
    allow_negative: bool,
) -> Option<String> {
    // `bigdecimal` reports a positive scale for digits after the point: the
    // value is `mantissa / 10^scale`. A negative scale means trailing zeros.
    let (parts, scale) = value.as_bigint_and_exponent();
    let negative = parts.sign() == Sign::Minus;
    if negative && !allow_negative {
        return None;
    }
    let mantissa = parts.abs();
    let (integer, fraction, divisor) = if scale >= 0 {
        let divisor = BigInt::from(10).pow(u32::try_from(scale).ok()?);
        let whole = &mantissa / &divisor;
        let rest = &mantissa % &divisor;
        (whole, rest, divisor)
    } else {
        (
            mantissa * BigInt::from(10).pow(u32::try_from(-scale).ok()?),
            BigInt::zero(),
            BigInt::one(),
        )
    };

    let whole = integer_digits(&integer, base);
    let mut text = String::new();
    if negative {
        text.push('-');
    }
    text.push_str(&whole);
    if !fraction.is_zero() {
        let places = digits.saturating_sub(whole.chars().count().max(1));
        let mut rest = fraction;
        let mut tail = String::new();
        for _ in 0..places {
            if rest.is_zero() {
                break;
            }
            rest *= BigInt::from(base);
            let digit = &rest / &divisor;
            rest %= &divisor;
            tail.push(radix_digit(digit.to_u32().unwrap_or(0)));
        }
        if !tail.is_empty() {
            text.push('.');
            text.push_str(&tail);
        }
    }
    Some(text)
}

/// Decimal digits needed to determine `bits` correct binary digits, with a
/// few extra digits so the last bit is not decided by a rounded decimal.
fn decimal_digits(bits: usize) -> Option<usize> {
    let significant = (f64::from(u32::try_from(bits).ok()?) * 0.30103).ceil() as usize;
    significant.checked_add(10)
}

/// Repeated division, least significant digit first.
fn integer_digits(value: &BigInt, base: u32) -> String {
    if value.is_zero() {
        return "0".to_owned();
    }
    let radix = BigInt::from(base);
    let mut work = value.clone();
    let mut reversed = Vec::new();
    while !work.is_zero() {
        let digit = (&work % &radix).to_u32().unwrap_or(0);
        work /= &radix;
        reversed.push(radix_digit(digit));
    }
    reversed.iter().rev().collect()
}

fn radix_digit(value: u32) -> char {
    char::from_digit(value, 16)
        .unwrap_or('0')
        .to_ascii_uppercase()
}

/// Maple's default `Digits` setting, used when a conversion has no explicit
/// precision argument.
const MAPLE_DIGITS: usize = 10;

/// Writes `numerator / denominator` the way Maple prints a software float.
///
/// `digits` significant digits are kept, including trailing zeros. Maple switches
/// to a `* 10^e` suffix once the decimal exponent reaches six, as in
/// `5.023690538 * 10^6`. Integers are handled by the caller so they stay exact.
fn format_scaled_decimal(
    numerator: &BigInt,
    denominator: &BigInt,
    digits: usize,
) -> Option<String> {
    if numerator.is_zero() {
        return Some("0".to_owned());
    }
    let denominator = denominator.abs();
    if denominator.is_zero() {
        return None;
    }
    let negative = numerator.sign() == Sign::Minus;
    let magnitude = numerator.abs();
    let mut exponent = decimal_exponent(&magnitude, &denominator)?;
    let shift = i64::try_from(digits).ok()?.saturating_sub(1).saturating_sub(exponent);
    let scaled = if shift >= 0 {
        let factor = pow10(shift)?;
        round_div(&(&magnitude * factor), &denominator)
    } else {
        let factor = pow10(-shift)?;
        round_div(&magnitude, &(&denominator * factor))
    };
    if scaled.is_zero() {
        return Some("0".to_owned());
    }
    let mut text = scaled.abs().to_str_radix(10);
    if text.len() > digits {
        text.truncate(digits);
        exponent = exponent.saturating_add(1);
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if exponent >= 6 {
        let mut chars = text.chars();
        out.push(chars.next()?);
        if text.len() > 1 {
            out.push('.');
            out.extend(chars);
        }
        out.push_str(" * 10^");
        out.push_str(&exponent.to_string());
        return Some(out);
    }
    let point = exponent.saturating_add(1);
    if point <= 0 {
        out.push_str("0.");
        for _ in 0..(-point) {
            out.push('0');
        }
        out.push_str(&text);
    } else if usize::try_from(point).ok()? >= text.len() {
        out.push_str(&text);
        for _ in text.len()..usize::try_from(point).ok()? {
            out.push('0');
        }
    } else {
        let split = usize::try_from(point).ok()?;
        for ch in text.chars().take(split) {
            out.push(ch);
        }
        out.push('.');
        for ch in text.chars().skip(split) {
            out.push(ch);
        }
    }
    Some(out)
}

/// Renders a high-precision decimal with Maple's float conventions.
#[must_use]
pub fn format_decimal_value(value: &BigDecimal, digits: usize) -> Option<String> {
    let (mantissa, scale) = value.as_bigint_and_exponent();
    if scale >= 0 {
        format_scaled_decimal(&mantissa, &pow10(scale)?, digits)
    } else {
        let numerator = &mantissa * pow10(-scale)?;
        format_scaled_decimal(&numerator, &BigInt::one(), digits)
    }
}

/// The decimal exponent of `numerator / denominator`: the `e` in
/// `10^e <= value < 10^(e+1)`.
fn decimal_exponent(numerator: &BigInt, denominator: &BigInt) -> Option<i64> {
    let mut exponent = i64::try_from(numerator.to_str_radix(10).len()).ok()?
        - i64::try_from(denominator.to_str_radix(10).len()).ok()?;
    while at_least_power(numerator, denominator, exponent.saturating_add(1))? {
        exponent = exponent.saturating_add(1);
    }
    while !at_least_power(numerator, denominator, exponent)? {
        exponent = exponent.saturating_sub(1);
    }
    Some(exponent)
}

/// Whether `numerator / denominator >= 10^exponent`.
fn at_least_power(numerator: &BigInt, denominator: &BigInt, exponent: i64) -> Option<bool> {
    if exponent >= 0 {
        Some(numerator >= &(denominator * pow10(exponent)?))
    } else {
        Some(&(numerator * pow10(-exponent)?) >= denominator)
    }
}

fn pow10(exponent: i64) -> Option<BigInt> {
    Some(BigInt::from(10).pow(u32::try_from(exponent).ok()?))
}

/// Divides, rounding the last digit half-up the way Maple's floats do.
fn round_div(numerator: &BigInt, denominator: &BigInt) -> BigInt {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if &remainder * 2 >= *denominator {
        quotient + 1
    } else {
        quotient
    }
}

// ---------------------------------------------------------------------------
// float: the arbitrary-precision value written as a Maple software float
// ---------------------------------------------------------------------------

/// `convert(expr, float[, digits])` and the identical `sfloat` spelling.
///
/// The value is evaluated through the same high-precision path as `evalf`, then
/// printed with Maple's significant-digit rules. Keeping the text as a variable
/// preserves the trailing zeros a software float carries (`0.5000000000`).
#[must_use]
pub fn convert_float(term: &Term, digits: Option<usize>) -> Term {
    let digits = digits.unwrap_or(MAPLE_DIGITS);
    crate::symbolic::bigfloat::to_decimal(term, digits)
        .and_then(|value| format_decimal_value(&value, digits))
        .map_or_else(|| term.clone(), Term::Var)
}

// ---------------------------------------------------------------------------
// hex: non-negative integers written with hexadecimal digits
// ---------------------------------------------------------------------------

/// `convert(n, hex)` and the identical `hexadecimal` spelling.
///
/// Maple returns a symbol made of `0` through `9` and `A` through `F`, so the
/// whole numeral is produced from the exact integer. Non-integers, negative
/// values, and non-numeric terms are left alone.
#[must_use]
pub fn convert_hex(term: &Term) -> Term {
    integer_radix_text(term, 16).map_or_else(|| term.clone(), Term::Var)
}

/// Exact non-negative integer `term` written with the digits of `base`.
fn integer_radix_text(term: &Term, base: u32) -> Option<String> {
    match term {
        Term::Num(Value::Exact(rational)) if rational.den == 1 && rational.num >= 0 => {
            Some(integer_digits(&BigInt::from(rational.num), base))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// octal: non-negative numbers written with base-8 digits
// ---------------------------------------------------------------------------

/// `convert(n, octal[, digits])`.
///
/// Unlike `hex`, Maple's octal form also accepts floating-point numbers, with
/// an optional total digit count. Negative inputs are left unchanged.
#[must_use]
pub fn convert_octal(term: &Term, digits: Option<usize>) -> Term {
    nonnegative_radix_text(term, 8, digits.unwrap_or(MAPLE_DIGITS))
        .map_or_else(|| term.clone(), Term::Var)
}

// ---------------------------------------------------------------------------
// units: multiplication by an exact conversion factor
// ---------------------------------------------------------------------------

/// A unit expressed as rational factors of base dimensions.
#[derive(Clone, Debug)]
struct UnitFactor {
    dimensions: BTreeMap<String, i32>,
    factor: Rat,
}

impl UnitFactor {
    fn plain() -> Self {
        Self {
            dimensions: BTreeMap::new(),
            factor: Rat::from_int(1),
        }
    }
}

fn unit_rat(numerator: i128, denominator: i128) -> Rat {
    Rat::new(numerator, denominator).expect("literal unit factor")
}

fn base_unit(dimension: &str, factor: Rat) -> UnitFactor {
    let mut dimensions = BTreeMap::new();
    dimensions.insert(dimension.to_owned(), 1);
    UnitFactor {
        dimensions,
        factor,
    }
}

fn derived_unit(parts: &[(&str, i32)], factor: Rat) -> UnitFactor {
    let mut dimensions = BTreeMap::new();
    for (name, exponent) in parts {
        dimensions.insert((*name).to_owned(), *exponent);
    }
    UnitFactor {
        dimensions,
        factor,
    }
}

fn merge_dimensions(
    left: &BTreeMap<String, i32>,
    right: &BTreeMap<String, i32>,
    sign: i32,
) -> Option<BTreeMap<String, i32>> {
    let mut out = left.clone();
    for (name, exponent) in right {
        let step = exponent.checked_mul(sign)?;
        let combined = out.get(name).copied().unwrap_or(0).checked_add(step)?;
        if combined == 0 {
            out.remove(name);
        } else {
            out.insert(name.clone(), combined);
        }
    }
    Some(out)
}

fn multiply_units(left: &UnitFactor, right: &UnitFactor) -> Option<UnitFactor> {
    Some(UnitFactor {
        dimensions: merge_dimensions(&left.dimensions, &right.dimensions, 1)?,
        factor: left.factor.mul(right.factor)?,
    })
}

fn divide_units(left: &UnitFactor, right: &UnitFactor) -> Option<UnitFactor> {
    Some(UnitFactor {
        dimensions: merge_dimensions(&left.dimensions, &right.dimensions, -1)?,
        factor: left.factor.div(right.factor)?,
    })
}

fn power_unit(unit: &UnitFactor, exponent: i128) -> Option<UnitFactor> {
    let exponent = i32::try_from(exponent).ok()?;
    let mut dimensions = BTreeMap::new();
    for (name, power) in &unit.dimensions {
        let powered = power.checked_mul(exponent)?;
        if powered != 0 {
            dimensions.insert(name.clone(), powered);
        }
    }
    Some(UnitFactor {
        dimensions,
        factor: unit.factor.pow_int(i64::from(exponent))?,
    })
}

fn energy_dimensions() -> BTreeMap<String, i32> {
    derived_unit(&[("length", 2), ("mass", 1), ("time", -2)], Rat::from_int(1)).dimensions
}

/// Looks up a unit by name, abbreviation, or symbol.
fn lookup_unit(name: &str, symbolic: bool) -> Option<UnitFactor> {
    let known = match name {
        "m" | "meter" | "metre" | "meters" | "metres" => {
            Some(base_unit("length", Rat::from_int(1)))
        }
        "cm" | "centimeter" | "centimetre" | "centimeters" | "centimetres" => {
            Some(base_unit("length", unit_rat(1, 100)))
        }
        "mm" | "millimeter" | "millimetre" | "millimeters" | "millimetres" => {
            Some(base_unit("length", unit_rat(1, 1000)))
        }
        "km" | "kilometer" | "kilometre" | "kilometers" | "kilometres" => {
            Some(base_unit("length", Rat::from_int(1000)))
        }
        "ft" | "foot" | "feet" => Some(base_unit("length", unit_rat(381, 1250))),
        "in" | "inch" | "inches" => Some(base_unit("length", unit_rat(127, 5000))),
        "yd" | "yard" | "yards" => Some(base_unit("length", unit_rat(1143, 1250))),
        "mi" | "mile" | "miles" => Some(base_unit("length", unit_rat(201168, 125))),
        "kg" | "kilogram" | "kilograms" => Some(base_unit("mass", Rat::from_int(1))),
        "g" | "gram" | "grams" => Some(base_unit("mass", unit_rat(1, 1000))),
        "lb" | "pound" | "pounds" => Some(base_unit("mass", unit_rat(45359237, 100000000))),
        "s" | "sec" | "second" | "seconds" => Some(base_unit("time", Rat::from_int(1))),
        "min" | "minute" | "minutes" => Some(base_unit("time", Rat::from_int(60))),
        "h" | "hr" | "hour" | "hours" => Some(base_unit("time", Rat::from_int(3600))),
        "N" | "n" | "newton" | "newtons" => Some(derived_unit(
            &[("length", 1), ("mass", 1), ("time", -2)],
            Rat::from_int(1),
        )),
        "J" | "j" | "joule" | "joules" => Some(derived_unit(
            &[("length", 2), ("mass", 1), ("time", -2)],
            Rat::from_int(1),
        )),
        "W" | "w" | "watt" | "watts" => Some(derived_unit(
            &[("length", 2), ("mass", 1), ("time", -3)],
            Rat::from_int(1),
        )),
        "hp" | "horsepower" => Some(derived_unit(
            &[("length", 2), ("mass", 1), ("time", -3)],
            // Maple's mechanical horsepower: 745.69987158227022 watts.
            unit_rat(74569987158227022, 100000000000000),
        )),
        "K" | "k" | "kelvin" | "degC" | "celsius" => {
            Some(base_unit("temperature", Rat::from_int(1)))
        }
        "permittivityAtomic" | "permittivityatomic" => Some(UnitFactor {
            dimensions: energy_dimensions()
                .into_iter()
                .map(|(name, exponent)| (name, -exponent))
                .collect(),
            factor: Rat::from_int(1),
        }),
        _ => None,
    };
    known.or_else(|| {
        if symbolic {
            // `symbolic=true` drops annotations such as `radius`.
            Some(UnitFactor::plain())
        } else {
            None
        }
    })
}

fn unit_name(term: &Term) -> Option<String> {
    match term {
        Term::Var(name) => Some(name.clone()),
        Term::Call(marker, args) if marker == "uneval" || marker == "__string" => {
            match args.first() {
                Some(Term::Var(name)) => Some(name.clone()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn exact_integer(term: &Term) -> Option<i128> {
    match collapse(term).ok().flatten()? {
        Value::Exact(rational) if rational.den == 1 => Some(rational.num),
        _ => None,
    }
}

fn is_numeric_term(term: &Term) -> bool {
    matches!(collapse(term), Ok(Some(_)))
}

fn unit_expr(term: &Term, symbolic: bool) -> Option<UnitFactor> {
    match term {
        Term::Num(_) if exact_integer(term) == Some(1) => Some(UnitFactor::plain()),
        Term::Var(_) => lookup_unit(&unit_name(term)?, symbolic),
        Term::Call(name, _) if name == "uneval" || name == "__string" => {
            lookup_unit(&unit_name(term)?, symbolic)
        }
        Term::Call(name, args) if name == "Unit" && args.len() == 1 => {
            unit_expr(&args[0], symbolic)
        }
        Term::Op(OpKind::Mul, args) => args
            .iter()
            .try_fold(UnitFactor::plain(), |acc, arg| {
                let next = unit_expr(arg, symbolic)?;
                multiply_units(&acc, &next)
            }),
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let numerator = unit_expr(&args[0], symbolic)?;
            let denominator = unit_expr(&args[1], symbolic)?;
            divide_units(&numerator, &denominator)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = unit_expr(&args[0], symbolic)?;
            power_unit(&base, exact_integer(&args[1])?)
        }
        _ => None,
    }
}

fn collect_unit_mul(
    term: &Term,
    symbolic: bool,
    numbers: &mut Vec<Term>,
    units: &mut Vec<Term>,
) {
    match term {
        Term::Op(OpKind::Mul, args) => {
            for arg in args {
                collect_unit_mul(arg, symbolic, numbers, units);
            }
        }
        _ if is_numeric_term(term) => numbers.push(term.clone()),
        _ => units.push(term.clone()),
    }
}

/// Splits `5*Unit('cm')` into its numeric value and its unit.
fn split_unitized(term: &Term, symbolic: bool) -> Option<(Term, UnitFactor)> {
    let mut numbers = Vec::new();
    let mut units = Vec::new();
    collect_unit_mul(term, symbolic, &mut numbers, &mut units);
    if units.is_empty() {
        return None;
    }
    let value = match numbers.as_slice() {
        [] => num(1),
        [only] => only.clone(),
        many => Term::Op(OpKind::Mul, many.to_vec()),
    };
    let unit = units.iter().try_fold(UnitFactor::plain(), |acc, item| {
        let next = unit_expr(item, symbolic)?;
        multiply_units(&acc, &next)
    })?;
    Some((value, unit))
}

fn contains_unit(term: &Term) -> bool {
    match term {
        Term::Call(name, _) if name == "Unit" => true,
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(contains_unit),
        _ => false,
    }
}

fn option_bool(term: &Term, key: &str) -> Option<bool> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "eq" || args.len() != 2 || unit_name(&args[0])?.as_str() != key {
        return None;
    }
    match &args[1] {
        Term::Var(value) if value == "true" => Some(true),
        Term::Var(value) if value == "false" => Some(false),
        _ => None,
    }
}

fn energy_convertible(dimensions: &BTreeMap<String, i32>) -> bool {
    let energy = energy_dimensions();
    let inverse: BTreeMap<_, _> = energy
        .iter()
        .map(|(name, exponent)| (name.clone(), -exponent))
        .collect();
    *dimensions == energy || *dimensions == inverse
}

fn scaled_value(value: &Term, factor: &Rat) -> Option<Term> {
    match collapse(value).ok().flatten()? {
        Value::Exact(rational) => rational
            .mul(*factor)
            .map(|exact| Term::Num(Value::Exact(exact))),
        Value::Float(number) => {
            let product = number * factor.to_f64();
            if !product.is_finite() {
                return None;
            }
            let decimal =
                crate::symbolic::bigfloat::to_decimal(&Term::Num(Value::from_f64(product)), MAPLE_DIGITS)?;
            format_decimal_value(&decimal, MAPLE_DIGITS).map(Term::Var)
        }
        _ => None,
    }
}

fn attach_unit(value: Term, target: &Term) -> Term {
    let unit = match target {
        Term::Call(name, _) if name == "Unit" => target.clone(),
        _ => Term::Call("Unit".to_owned(), vec![target.clone()]),
    };
    if value == num(1) {
        unit
    } else {
        Term::Op(OpKind::Mul, vec![value, unit])
    }
}

/// `convert(expr, 'units', from, to[, options])` and the shorter form where
/// `expr` already carries a `Unit(...)`.
///
/// The factor table is exact, so integer inputs keep Maple's rational answers;
/// decimal inputs are printed with Maple's ten significant digits. `energy=true`
/// permits conversion to `1`, and `symbolic=true` ignores annotations such as
/// `radius` inside a compound unit. Unsupported units or dimensions leave the
/// call unevaluated.
#[must_use]
pub fn convert_units(args: &[Term]) -> Option<Term> {
    if args.len() < 4 || unit_name(&args[1])?.as_str() != "units" {
        return None;
    }
    let symbolic = args
        .iter()
        .filter_map(|arg| option_bool(arg, "symbolic"))
        .last()
        .unwrap_or(false);
    let energy = args
        .iter()
        .filter_map(|arg| option_bool(arg, "energy"))
        .last()
        .unwrap_or(false);

    let attached = contains_unit(&args[0]);
    let (value, from, target) = if attached {
        let (value, from) = split_unitized(&args[0], symbolic)?;
        (value, from, args.get(2)?)
    } else {
        (
            args[0].clone(),
            unit_expr(&args[2], symbolic)?,
            args.get(3)?,
        )
    };
    let to = unit_expr(target, symbolic)?;
    let factor = if from.dimensions == to.dimensions {
        from.factor.div(to.factor)?
    } else if energy && exact_integer(target) == Some(1) && energy_convertible(&from.dimensions) {
        from.factor
    } else {
        return None;
    };
    let scaled = scaled_value(&value, &factor)?;
    Some(if attached {
        attach_unit(scaled, target)
    } else {
        scaled
    })
}

// ---------------------------------------------------------------------------
// decimal: a numeral in another base read back into base ten
// ---------------------------------------------------------------------------

/// `convert(n, decimal, b)`.
///
/// `n` can be a literal number, a name, or a double-quoted string. Letters stand
/// for digit values 10 through 35; a digit is not required to be smaller than
/// the base, matching Maple's positional reading (`38B` in base 4 is 91).
#[must_use]
pub fn convert_decimal(term: &Term, base: &Term) -> Term {
    let parsed = (|| {
        let radix = base_of_term(base)?;
        let digits = digit_text(term)?;
        let radix_big = BigInt::from(radix);
        let mut whole = BigInt::zero();
        let mut part = BigInt::zero();
        let mut scale = BigInt::one();
        let mut after_point = false;
        let mut negative = false;
        let mut seen = false;
        for (index, character) in digits.chars().enumerate() {
            match character {
                '-' if index == 0 => negative = true,
                '+' if index == 0 => {}
                '.' if !after_point => after_point = true,
                _ => {
                    let digit = character.to_digit(36)?;
                    seen = true;
                    if after_point {
                        part = part * &radix_big + BigInt::from(digit);
                        scale *= &radix_big;
                    } else {
                        whole = whole * &radix_big + BigInt::from(digit);
                    }
                }
            }
        }
        if !seen {
            return None;
        }
        if part.is_zero() {
            let integer = if negative { -whole } else { whole };
            return Some(
                i128::try_from(integer.clone())
                    .map(Value::from_int)
                    .map_or_else(|_| Term::Var(integer.to_string()), Term::Num),
            );
        }
        let numerator = whole * &scale + part;
        let numerator = if negative { -numerator } else { numerator };
        format_scaled_decimal(&numerator, &scale, MAPLE_DIGITS).map(Term::Var)
    })();
    parsed.unwrap_or_else(|| term.clone())
}

/// Reads a radix from a number, a name, or a quoted name.
fn base_of_term(term: &Term) -> Option<u32> {
    let name = match term {
        Term::Num(Value::Exact(rational)) if rational.den == 1 => {
            return u32::try_from(rational.num)
                .ok()
                .filter(|base| (2..=36).contains(base));
        }
        Term::Var(name) => name.as_str(),
        Term::Call(marker, args)
            if matches!(marker.as_str(), "uneval" | "__string")
                && let [Term::Var(name)] = args.as_slice() =>
        {
            name.as_str()
        }
        _ => return None,
    };
    match name.to_ascii_lowercase().as_str() {
        "binary" => Some(2),
        "octal" => Some(8),
        "hex" | "hexadecimal" => Some(16),
        other => other
            .parse::<u32>()
            .ok()
            .filter(|base| (2..=36).contains(base)),
    }
}

/// The source digits of a `convert(..., decimal, ...)` call.
fn digit_text(term: &Term) -> Option<String> {
    match term {
        // The parser lowers a leading `-` as an operator, while a caller using
        // the Rust API can pass a signed number directly.
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            digit_text(&args[0]).map(|text| format!("-{text}"))
        }
        Term::Num(Value::Exact(rational)) if rational.den == 1 => Some(rational.num.to_string()),
        Term::Var(name) => Some(name.clone()),
        Term::Call(marker, args)
            if matches!(marker.as_str(), "uneval" | "__string")
                && let [Term::Var(name)] = args.as_slice() =>
        {
            Some(name.clone())
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// M4: Extended convert forms matching Maple help content
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// RootOf: radicals and I to indexed RootOf notation
// ---------------------------------------------------------------------------

fn indexed_root(polynomial: Term, index: i128) -> Term {
    Term::Call(
        "RootOf".to_owned(),
        vec![polynomial, Term::Var(format!("index={index}"))],
    )
}

fn exact_rational_term(term: &Term) -> Option<Rat> {
    match term {
        Term::Num(Value::Exact(value)) => Some(*value),
        Term::Op(OpKind::Div, args)
            if args.len() == 2
                && let Term::Num(Value::Exact(a)) = &args[0]
                && let Term::Num(Value::Exact(b)) = &args[1] =>
        {
            a.div(*b)
        }
        _ => None,
    }
}

/// `z^m - base`, with the power built structurally so a symbolic base keeps
/// working (`RootOf(_Z^2-x, index=1)`).
fn binomial_polynomial(base: &Term, degree: u32) -> Term {
    let variable = Term::Var("_Z".to_owned());
    let power = if degree == 1 {
        variable
    } else {
        Term::Op(
            OpKind::Pow,
            vec![variable, num(i128::from(degree))],
        )
    };
    if let Term::Num(Value::Exact(value)) = base
        && value.num < 0
    {
        let positive = Rat {
            num: value.num.checked_neg().unwrap_or(value.num),
            den: value.den,
        };
        return Term::Op(OpKind::Add, vec![power, Term::Num(Value::Exact(positive))]);
    }
    Term::Op(OpKind::Sub, vec![power, base.clone()])
}

fn radical_to_root_of(value: Algebraic) -> Option<Term> {
    let radicand = value.radicand();
    if radicand <= 1 {
        return None;
    }
    let coefficient = value.surd_coefficient();
    let index = if coefficient.num < 0 { 2 } else { 1 };
    let radicand = i128::try_from(radicand).ok()?;
    let mut term = indexed_root(binomial_polynomial(&num(radicand), 2), index);
    if coefficient.num != 1 || coefficient.den != 1 {
        let magnitude = Rat {
            num: coefficient.num.unsigned_abs() as i128,
            den: coefficient.den,
        };
        term = Term::Op(
            OpKind::Mul,
            vec![Term::Num(Value::Exact(magnitude)), term],
        );
    }
    let rational = value.rational_part();
    if rational.num != 0 {
        Some(Term::Op(
            OpKind::Add,
            vec![Term::Num(Value::Exact(rational)), term],
        ))
    } else {
        Some(term)
    }
}

/// `convert(e, RootOf)` — replaces `I`, radicals and rational powers by
/// indexed `RootOf` objects, recursively.
fn to_root_of(term: &Term) -> Term {
    match term {
        Term::Num(value) if *value == Value::I => {
            indexed_root(binomial_polynomial(&num(-1), 2), 1)
        }
        Term::Num(Value::Radical(algebraic)) => {
            radical_to_root_of(*algebraic).unwrap_or_else(|| term.clone())
        }
        Term::Const(name) if *name == "I" => {
            indexed_root(binomial_polynomial(&num(-1), 2), 1)
        }
        Term::Var(name) if name == "I" => {
            indexed_root(binomial_polynomial(&num(-1), 2), 1)
        }
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            indexed_root(binomial_polynomial(&to_root_of(&args[0]), 2), 1)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if let Some(exponent) = exact_rational_term(&args[1])
                && exponent.num != 0
                && exponent.den > 1
                && let Ok(degree) = u32::try_from(exponent.den)
            {
                let root = indexed_root(binomial_polynomial(&to_root_of(&args[0]), degree), 1);
                let powered = if exponent.num == 1 {
                    root
                } else {
                    Term::Op(OpKind::Pow, vec![root, num(exponent.num)])
                };
                return if exponent.num > 0 {
                    powered
                } else {
                    div(num(1), powered)
                };
            }
            Term::Op(OpKind::Pow, args.iter().map(to_root_of).collect())
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_root_of).collect()),
        Term::Call(name, args) if name != "RootOf" => {
            Term::Call(name.clone(), args.iter().map(to_root_of).collect())
        }
        _ => term.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbolic::render::render;

    #[test]
    fn polar_builds_radius_and_argument() {
        let z = Value::complex(
            Algebraic::rational(Rat::from_int(3)),
            Algebraic::rational(Rat::from_int(4)),
        );
        assert_eq!(
            render(&to_polar(&Term::Num(z)), 10),
            "polar(5, arctan(4/3))"
        );
        assert_eq!(
            render(&to_polar(&Term::Var("x".to_owned())), 10),
            "polar(x, arg(x))"
        );
    }

    #[test]
    fn convert_radical_handles_indexed_rootof_and_trig() {
        let root = Term::Call(
            "RootOf".to_owned(),
            vec![
                Term::Op(
                    OpKind::Sub,
                    vec![
                        Term::Op(OpKind::Pow, vec![Term::Var("_Z".to_owned()), num(2)]),
                        num(2),
                    ],
                ),
                Term::Var("index=1".to_owned()),
            ],
        );
        assert_eq!(render(&to_radical(&root), 10), "sqrt(2)");
        let sin = Term::Call(
            "sin".to_owned(),
            vec![Term::Op(OpKind::Div, vec![Term::Const("pi"), num(12)])],
        );
        assert_eq!(render(&to_radical(&sin), 10), "(-sqrt(2)+sqrt(6))/4");
    }

    #[test]
    fn convert_base_rewrites_integers_and_digit_lists() {
        let list = |digits: &[i128]| {
            Term::Call("list".to_owned(), digits.iter().copied().map(num).collect())
        };
        let cases = [
            (num(32), vec![num(16)], "[0, 2]"),
            (num(17), vec![num(3)], "[2, 2, 1]"),
            (num(0), vec![num(2)], "[0]"),
            (num(-17), vec![num(3)], "[-2, -2, -1]"),
            (list(&[2, 2, 1]), vec![num(3), num(10)], "[7, 1]"),
            (list(&[0, 0, 0, 1]), vec![num(2), num(8)], "[0, 1]"),
            (list(&[0, 1]), vec![num(8), num(16)], "[8]"),
            (
                list(&[0, 2]),
                vec![num(16), num(2)],
                "[0, 0, 0, 0, 0, 1]",
            ),
            (list(&[0, 2]), vec![num(16), num(32)], "[0, 1]"),
        ];
        for (input, bases, expected) in cases {
            assert_eq!(
                render(
                    &convert_base(&input, &bases).expect("valid base conversion"),
                    10
                ),
                expected
            );
        }
        assert_eq!(render(&convert(&num(32), "base", Some("16")), 10), "[0, 2]");
    }

    #[test]
    fn convert_binary_writes_numbers_with_binary_digits() {
        assert_eq!(render(&convert_binary(&num(123), None), 10), "1111011");
        assert_eq!(render(&convert_binary(&num(-5), None), 10), "-101");
        assert_eq!(render(&convert(&num(123), "binary", None), 10), "1111011");
        let decimal = Term::Num(Value::from_f64(12.34));
        assert_eq!(render(&convert_binary(&decimal, None), 10), "1100.010101");
        assert_eq!(
            render(&convert_binary(&Term::Const("pi"), Some(53)), 10),
            "11.001001000011111101101010100010001000010110100011000"
        );
        assert_eq!(
            render(&convert_binary(&Term::Var("x".to_owned()), None), 10),
            "x"
        );
    }

    #[test]
    fn convert_hex_writes_non_negative_integers() {
        assert_eq!(render(&convert_hex(&num(123456)), 10), "1E240");
        assert_eq!(render(&convert_hex(&num(100)), 10), "64");
        assert_eq!(render(&convert_hex(&num(0)), 10), "0");
        assert_eq!(
            render(&convert(&num(100), "hexadecimal", None), 10),
            "64"
        );
        assert_eq!(render(&convert_hex(&num(-1)), 10), "-1");
        assert_eq!(
            render(&convert_hex(&Term::Var("x".to_owned())), 10),
            "x"
        );
    }

    #[test]
    fn convert_octal_writes_non_negative_numbers() {
        assert_eq!(render(&convert_octal(&num(12345), None), 10), "30071");
        assert_eq!(render(&convert_octal(&num(100), None), 10), "144");
        assert_eq!(render(&convert(&num(12345), "octal", None), 10), "30071");
        let decimal = Term::Num(Value::from_f64(12.34));
        assert_eq!(render(&convert_octal(&decimal, Some(8)), 10), "14.256050");
        assert_eq!(render(&convert_octal(&num(-5), None), 10), "-5");
        assert_eq!(
            render(&convert_octal(&Term::Var("x".to_owned()), None), 10),
            "x"
        );
    }

    #[test]
    fn convert_float_uses_the_requested_precision() {
        let half = div(num(1), num(2));
        assert_eq!(render(&convert_float(&half, None), 10), "0.5000000000");
        assert_eq!(
            render(&convert_float(&Term::Const("pi"), None), 10),
            "3.141592654"
        );
        assert_eq!(
            render(&convert_float(&Term::Const("pi"), Some(3)), 10),
            "3.14"
        );
        assert_eq!(
            render(&convert_float(&Term::Call("sin".to_owned(), vec![num(1)]), None), 10),
            "0.8414709848"
        );
        assert_eq!(
            render(&convert_float(&Term::Var("x".to_owned()), None), 10),
            "x"
        );
    }

    #[test]
    fn convert_decimal_reads_digits_in_another_base() {
        let string = |text: &str| Term::Call("__string".to_owned(), vec![Term::Var(text.to_owned())]);
        let cases = [
            (num(101), Term::Var("binary".to_owned()), "5"),
            (num(-23), Term::Var("octal".to_owned()), "-19"),
            (
                string("1A.C"),
                Term::Var("hex".to_owned()),
                "26.75000000",
            ),
            (
                string("1A.C"),
                Term::Var("hexadecimal".to_owned()),
                "26.75000000",
            ),
            (string("38B"), num(4), "91"),
            (string("HELLO"), num(36), "29234652"),
            (
                string("F39GA.CLH"),
                num(24),
                "5.023690538 * 10^6",
            ),
            (
                string("HELLO.WORLD"),
                num(36),
                "2.923465291 * 10^7",
            ),
        ];
        for (input, base, expected) in cases {
            assert_eq!(
                render(&convert_decimal(&input, &base), 10),
                expected,
                "input {input:?}, base {base:?}"
            );
        }
        assert_eq!(
            render(&convert_decimal(&num(12), &num(1)), 10),
            "12",
            "an unusable base leaves the call alone"
        );
    }

    #[test]
    fn convert_units_multiplies_exact_factors() {
        let quoted = |text: &str| {
            Term::Call("uneval".to_owned(), vec![Term::Var(text.to_owned())])
        };
        let name = |text: &str| Term::Var(text.to_owned());
        let option = |key: &str, value: &str| {
            Term::Call(
                "eq".to_owned(),
                vec![quoted(key), Term::Var(value.to_owned())],
            )
        };
        let float = |value: f64| Term::Num(Value::from_f64(value));

        let feet_to_metres = convert_units(&[
            float(100.0),
            quoted("units"),
            quoted("ft"),
            quoted("m"),
        ])
        .expect("feet to metres");
        assert_eq!(render(&feet_to_metres, 10), "30.48000000");

        let yards_to_km = convert_units(&[
            num(46145),
            name("units"),
            name("yards"),
            name("kilometers"),
        ])
        .expect("yards to kilometres");
        assert_eq!(render(&yards_to_km, 10), "10548747/250000");

        let watts_to_horsepower = convert_units(&[
            num(120),
            name("units"),
            name("W"),
            name("hp"),
        ])
        .expect("watts to horsepower");
        assert_eq!(
            render(&watts_to_horsepower, 10),
            "2000000000000000/12428331193037837"
        );

        let atomic = convert_units(&[
            num(1),
            name("units"),
            name("permittivityAtomic"),
            num(1),
            option("energy", "true"),
        ])
        .expect("energy option");
        assert_eq!(render(&atomic, 10), "1");

        let annotated = Term::Call(
            "Unit".to_owned(),
            vec![div(mul(name("N"), name("m")), name("radius"))],
        );
        let symbolic = convert_units(&[
            mul(num(5), annotated),
            name("units"),
            mul(name("N"), name("m")),
            option("symbolic", "true"),
        ])
        .expect("symbolic option");
        assert_eq!(render(&symbolic, 10), "5*Unit(N*m)");

        assert!(convert_units(&[num(1), name("units"), name("m"), name("s")]).is_none());
    }

    #[test]
    fn convert_base_leaves_invalid_arguments_unevaluated() {
        assert!(convert_base(&num(17), &[num(1)]).is_none());
        assert!(convert_base(&Term::Var("x".to_owned()), &[num(2)]).is_none());
        assert!(convert_base(
            &Term::Call("list".to_owned(), vec![num(3)]),
            &[num(3), num(10)]
        )
        .is_none());
        assert!(convert_base(&num(17), &[num(10), num(2)]).is_some());
    }

    #[test]
    fn convert_root_of_rewrites_radicals_and_i() {
        let cases = [
            (
                Term::Call("sqrt".to_owned(), vec![num(2)]),
                "RootOf(_Z^2-2, index=1)",
            ),
            (Term::Num(Value::I), "RootOf(_Z^2+1, index=1)"),
            (
                Term::Op(
                    OpKind::Pow,
                    vec![
                        Term::Var("x".to_owned()),
                        Term::Op(OpKind::Div, vec![num(1), num(3)]),
                    ],
                ),
                "RootOf(_Z^3-x, index=1)",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(render(&to_root_of(&input), 10), expected);
        }
    }
}

// ---------------------------------------------------------------------------
// radical: indexed RootOf and selected trig constants to radicals
// ---------------------------------------------------------------------------

fn root_of_radical(args: &[Term]) -> Option<Term> {
    let polynomial = args.first()?;
    let index = args.get(1).and_then(root_of_index).unwrap_or(1);
    let variable = match args {
        [_, Term::Var(name)] if name == "index" || name.starts_with("index=") || name == "_Z" => "_Z",
        [_, Term::Var(name)] => name.as_str(),
        [_, Term::Call(name, _)] if name == "eq" => "_Z",
        [_, _] | [_] => "_Z",
        _ => return None,
    };
    let mut coefficients = factor::coefficients(polynomial, variable)?;
    while coefficients.last().is_some_and(|c| c.num == 0) {
        coefficients.pop();
    }
    if coefficients.is_empty() {
        coefficients.push(Rat::from_int(0));
    }
    if coefficients.len() != 3 || coefficients[1].num != 0 {
        return None;
    }
    let radicand = coefficients[0].neg()?.div(coefficients[2])?;
    if radicand.num == 0 {
        return Some(num(0));
    }
    let magnitude = sqrt_rational(if radicand.num < 0 { radicand.neg()? } else { radicand })?;
    if radicand.num > 0 {
        Some(if index == 2 { neg(magnitude) } else { magnitude })
    } else if index == 1 {
        Some(imaginary_term(magnitude))
    } else if index == 2 {
        Some(neg(imaginary_term(magnitude)))
    } else {
        None
    }
}

fn root_of_index(term: &Term) -> Option<i128> {
    match term {
        Term::Num(Value::Exact(value)) if value.den == 1 => Some(value.num),
        Term::Var(name) => name.strip_prefix("index=").and_then(|n| n.parse().ok()),
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            if matches!(&args[0], Term::Var(name) if name == "index") {
                exact_rational_term(&args[1]).filter(|r| r.den == 1).map(|r| r.num)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn imaginary_term(magnitude: Term) -> Term {
    if matches!(magnitude, Term::Num(Value::Exact(r)) if r.num == 1 && r.den == 1) {
        imaginary()
    } else {
        Term::Op(OpKind::Mul, vec![magnitude, imaginary()])
    }
}

fn sqrt_rational(value: Rat) -> Option<Term> {
    if value.num == 0 {
        return Some(num(0));
    }
    let numerator = exact_nonnegative_sqrt(value.num.unsigned_abs())?;
    let denominator = exact_nonnegative_sqrt(u128::try_from(value.den).ok()?)?;
    let mut term = numerator;
    if !matches!(denominator, Term::Num(Value::Exact(r)) if r.num == 1 && r.den == 1) {
        term = div(term, denominator);
    }
    Some(term)
}

fn exact_nonnegative_sqrt(value: u128) -> Option<Term> {
    let root = integer_sqrt_u128(value);
    if root.saturating_mul(root) == value {
        return Some(num(i128::try_from(root).ok()?));
    }
    let factor = squarefree_factor(value);
    let rest = value / (factor * factor);
    let root = Term::Call("sqrt".to_owned(), vec![num(i128::try_from(rest).ok()?)]);
    if factor == 1 {
        Some(root)
    } else {
        Some(Term::Op(
            OpKind::Mul,
            vec![num(i128::try_from(factor).ok()?), root],
        ))
    }
}

fn integer_sqrt_u128(value: u128) -> u128 {
    let mut root = (value as f64).sqrt() as u128;
    while (root + 1).saturating_mul(root + 1) <= value {
        root += 1;
    }
    while root.saturating_mul(root) > value {
        root -= 1;
    }
    root
}

fn squarefree_factor(mut value: u128) -> u128 {
    let mut factor = 1u128;
    let mut p = 2u128;
    while p.saturating_mul(p) <= value {
        let square = p * p;
        while value % square == 0 {
            value /= square;
            factor *= p;
        }
        p += if p == 2 { 1 } else { 2 };
    }
    factor
}

fn radical_trig(name: &str, arg: &Term) -> Option<Term> {
    let multiple = pi_multiple(arg)?;
    let sign = multiple.num < 0;
    let abs = Rat {
        num: multiple.num.unsigned_abs() as i128,
        den: multiple.den,
    };
    let reduced = reduce_pi_multiple(abs)?;
    let value = match name {
        "sin" => {
            let mut value = sin_pi_multiple(reduced)?;
            if sign {
                value = neg(value);
            }
            value
        }
        "cos" => cos_pi_multiple(reduced)?,
        "tan" => {
            let mut value = tan_pi_multiple(reduced)?;
            if sign {
                value = neg(value);
            }
            value
        }
        "csc" => {
            let mut value = div(num(1), sin_pi_multiple(reduced)?);
            if sign {
                value = neg(value);
            }
            value
        }
        "sec" => div(num(1), cos_pi_multiple(reduced)?),
        "cot" => {
            let mut value = div(num(1), tan_pi_multiple(reduced)?);
            if sign {
                value = neg(value);
            }
            value
        }
        _ => return None,
    };
    Some(value)
}

fn reduce_pi_multiple(multiple: Rat) -> Option<Rat> {
    let rem = multiple.num.checked_rem_euclid(multiple.den.checked_mul(2)?)?;
    Rat::new(rem, multiple.den)
}

fn sin_pi_multiple(multiple: Rat) -> Option<Term> {
    let (numr, denr) = (multiple.num, multiple.den);
    match (numr, denr) {
        (0, 1) | (1, 1) => Some(num(0)),
        (1, 2) => Some(num(1)),
        (1, 6) | (5, 6) => Some(div(num(1), num(2))),
        (1, 4) | (3, 4) => Some(div(Term::Call("sqrt".to_owned(), vec![num(2)]), num(2))),
        (1, 3) | (2, 3) => Some(div(Term::Call("sqrt".to_owned(), vec![num(3)]), num(2))),
        (1, 12) | (11, 12) => Some(div(
            sub(Term::Call("sqrt".to_owned(), vec![num(6)]), Term::Call("sqrt".to_owned(), vec![num(2)])),
            num(4),
        )),
        (5, 12) | (7, 12) => Some(div(
            add(Term::Call("sqrt".to_owned(), vec![num(6)]), Term::Call("sqrt".to_owned(), vec![num(2)])),
            num(4),
        )),
        _ if denr == 12 => sin_pi_multiple(Rat::new(numr.rem_euclid(24), 12)?),
        _ if denr == 8 => sin_pi_eighth(numr),
        _ => None,
    }
}

fn cos_pi_multiple(multiple: Rat) -> Option<Term> {
    let (numr, denr) = (multiple.num, multiple.den);
    match (numr, denr) {
        (0, 1) => Some(num(1)),
        (1, 1) => Some(num(-1)),
        (1, 2) | (3, 2) => Some(num(0)),
        (1, 3) | (5, 3) => Some(div(num(1), num(2))),
        (2, 3) | (4, 3) => Some(div(num(-1), num(2))),
        (1, 4) | (7, 4) => Some(div(Term::Call("sqrt".to_owned(), vec![num(2)]), num(2))),
        (3, 4) | (5, 4) => Some(neg(div(Term::Call("sqrt".to_owned(), vec![num(2)]), num(2)))),
        (1, 6) | (11, 6) => Some(div(Term::Call("sqrt".to_owned(), vec![num(3)]), num(2))),
        (5, 6) | (7, 6) => Some(neg(div(Term::Call("sqrt".to_owned(), vec![num(3)]), num(2)))),
        (1, 12) | (23, 12) => Some(div(
            add(Term::Call("sqrt".to_owned(), vec![num(6)]), Term::Call("sqrt".to_owned(), vec![num(2)])),
            num(4),
        )),
        (11, 12) | (13, 12) => Some(neg(div(
            add(Term::Call("sqrt".to_owned(), vec![num(6)]), Term::Call("sqrt".to_owned(), vec![num(2)])),
            num(4),
        ))),
        (5, 12) | (19, 12) => Some(div(
            sub(Term::Call("sqrt".to_owned(), vec![num(6)]), Term::Call("sqrt".to_owned(), vec![num(2)])),
            num(4),
        )),
        (7, 12) | (17, 12) => Some(neg(div(
            sub(Term::Call("sqrt".to_owned(), vec![num(6)]), Term::Call("sqrt".to_owned(), vec![num(2)])),
            num(4),
        ))),
        _ if denr == 8 => cos_pi_eighth(numr),
        _ => None,
    }
}

fn sin_pi_eighth(numr: i128) -> Option<Term> {
    let inner = Term::Call("sqrt".to_owned(), vec![num(2)]);
    let value = match numr.rem_euclid(16) {
        1 | 7 => div(Term::Call("sqrt".to_owned(), vec![sub(num(2), inner)]), num(2)),
        3 | 5 => div(Term::Call("sqrt".to_owned(), vec![add(num(2), inner.clone())]), num(2)),
        9 | 15 => neg(div(Term::Call("sqrt".to_owned(), vec![sub(num(2), inner)]), num(2))),
        11 | 13 => neg(div(Term::Call("sqrt".to_owned(), vec![add(num(2), inner)]), num(2))),
        0 | 8 => num(0),
        2 | 6 => num(1),
        4 | 12 => num(0),
        10 | 14 => num(-1),
        _ => return None,
    };
    Some(value)
}

fn cos_pi_eighth(numr: i128) -> Option<Term> {
    let inner = Term::Call("sqrt".to_owned(), vec![num(2)]);
    let value = match numr.rem_euclid(16) {
        1 | 15 => div(Term::Call("sqrt".to_owned(), vec![add(num(2), inner.clone())]), num(2)),
        3 | 13 => div(Term::Call("sqrt".to_owned(), vec![sub(num(2), inner.clone())]), num(2)),
        5 | 11 => neg(div(Term::Call("sqrt".to_owned(), vec![sub(num(2), inner.clone())]), num(2))),
        7 | 9 => neg(div(Term::Call("sqrt".to_owned(), vec![add(num(2), inner)]), num(2))),
        0 => num(1),
        4 | 12 => num(-1),
        2 | 14 => div(Term::Call("sqrt".to_owned(), vec![num(2)]), num(2)),
        6 | 10 => neg(div(Term::Call("sqrt".to_owned(), vec![num(2)]), num(2))),
        8 => num(-1),
        _ => return None,
    };
    Some(value)
}

fn tan_pi_multiple(multiple: Rat) -> Option<Term> {
    let sin = sin_pi_multiple(multiple)?;
    let cos = cos_pi_multiple(multiple)?;
    if matches!(cos, Term::Num(Value::Exact(r)) if r.num == 0) {
        return None;
    }
    Some(div(sin, cos))
}

/// `convert(expr, surd)` — write rational powers of symbolic bases as Maple
/// `surd` nodes. Numeric bases keep their fractional exponents, as in Maple's
/// help example where `(-2)^(1/5)` is not converted.
fn to_surd(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if let Some(degree) = surd_degree(&args[1]) {
                return surd_power_with_degree(&args[0], &degree);
            }
            Term::Op(OpKind::Pow, args.iter().map(to_surd).collect())
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_surd).collect()),
        Term::Call(name, args) => {
            let args: Vec<Term> = args.iter().map(to_surd).collect();
            if name == "surd" || name == "root" {
                let degree = match args.get(1) {
                    Some(Term::Num(Value::Exact(value))) if value.den == 1 => value.num,
                    _ => 2,
                };
                return surd_node(&args[0], num(degree));
            }
            Term::Call(name.clone(), args)
        }
        _ => term.clone(),
    }
}

/// The degree of a power that Maple writes with `surd`: an exact fraction
/// `1/q` or a written `1/n` with a symbolic denominator.
fn surd_degree(term: &Term) -> Option<Term> {
    if let Some(value) = exact_rational_term(term)
        && value.num == 1
        && value.den > 1
    {
        return Some(num(i128::from(value.den)));
    }
    if let Term::Op(OpKind::Div, args) = term
        && args.len() == 2
        && is_one(&args[0])
    {
        return Some(args[1].clone());
    }
    None
}

/// The `surd` form of a power whose denominator may be a symbol.
fn surd_power_with_degree(base: &Term, degree: &Term) -> Term {
    if let Some(value) = exact_rational_term(degree)
        && value.den == 1
        && value.num > 1
        && let Some(exponent) = Rat::new(1, value.num)
    {
        return surd_power(base, exponent);
    }
    match base {
        Term::Op(OpKind::Mul, factors) => factors
            .iter()
            .map(|factor| surd_power_with_degree(factor, degree))
            .reduce(mul)
            .unwrap_or_else(|| num(1)),
        _ if *degree == Term::Num(Value::from_int(2)) => sqrt_node(base),
        _ => surd_node(base, degree.clone()),
    }
}

/// The `surd` form of a single rational power.
fn surd_power(base: &Term, exponent: Rat) -> Term {
    match base {
        Term::Op(OpKind::Mul, factors) => factors
            .iter()
            .map(|factor| surd_power(factor, exponent))
            .reduce(mul)
            .unwrap_or_else(|| num(1)),
        Term::Op(OpKind::Neg, args)
            if args.len() == 1 && matches!(args[0], Term::Num(Value::Exact(_))) =>
        {
            power_rat(base, exponent)
        }
        Term::Num(Value::Exact(value)) if value.num < 0 => power_rat(base, exponent),
        Term::Num(Value::Exact(value)) => {
            crate::symbolic::simplify_options::radical_numeric(*value, exponent)
                .unwrap_or_else(|| power_rat(base, exponent))
        }
        _ if exponent.num == 1 && exponent.den == 2 => sqrt_node(base),
        _ if exponent.num == 1 => surd_node(base, num(i128::from(exponent.den))),
        _ => Term::Op(
            OpKind::Pow,
            vec![
                surd_node(base, num(i128::from(exponent.den))),
                num(exponent.num),
            ],
        ),
    }
}

fn sqrt_node(arg: &Term) -> Term {
    Term::Call("sqrt".to_owned(), vec![arg.clone()])
}

fn surd_node(base: &Term, degree: Term) -> Term {
    Term::Call("surd".to_owned(), vec![base.clone(), degree])
}

fn power_rat(base: &Term, exponent: Rat) -> Term {
    Term::Op(
        OpKind::Pow,
        vec![base.clone(), Term::Num(Value::Exact(exponent))],
    )
}

/// `convert(expr, power)` — the inverse conversion, turning a written `surd`
/// into a fractional power.
fn to_power(term: &Term) -> Term {
    match term {
        Term::Call(name, args)
            if (name == "surd" || name == "root") && args.len() == 2 =>
        {
            let base = to_power(&args[0]);
            let degree = to_power(&args[1]);
            Term::Op(OpKind::Pow, vec![base, div(num(1), degree)])
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_power).collect()),
        Term::Call(name, args) => {
            Term::Call(name.clone(), args.iter().map(to_power).collect())
        }
        _ => term.clone(),
    }
}

/// `convert(e, radical)` — replace indexed quadratic `RootOf` and selected
/// `sin/cos/tan` constants by radical expressions.
fn to_radical(term: &Term) -> Term {
    match term {
        Term::Call(name, args) if name == "RootOf" => {
            root_of_radical(args).unwrap_or_else(|| Term::Call(name.clone(), args.iter().map(to_radical).collect()))
        }
        Term::Call(name, args) if args.len() == 1 => {
            let arg = to_radical(&args[0]);
            if let Some(value) = radical_trig(name, &arg) {
                return value;
            }
            Term::Call(name.clone(), vec![arg])
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(to_radical).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(to_radical).collect()),
        _ => term.clone(),
    }
}

/// `MeijerG` form descriptor (simplified approximation).
pub fn to_meijer_g(term: &Term) -> Term {
    Term::Call("MeijerG".to_owned(), vec![term.clone()])
}

/// `ModifiedMeijerG` form descriptor.
pub fn to_modified_meijer_g(term: &Term) -> Term {
    Term::Call("ModifiedMeijerG".to_owned(), vec![term.clone()])
}

/// `Degrees` form: convert radians to degrees.
pub fn to_degrees(term: &Term) -> Term {
    Term::Call("Degrees".to_owned(), vec![term.clone()])
}

// ---------------------------------------------------------------------------
// polar: rectangular form to polar(r, theta)
// ---------------------------------------------------------------------------

fn rational_term(value: Rat) -> Term {
    Term::Num(Value::Exact(value))
}

fn pi_term() -> Term {
    Term::Const("pi")
}

fn arctan_term(value: Rat) -> Term {
    Term::Call("arctan".to_owned(), vec![rational_term(value)])
}

fn half_pi(positive: bool) -> Term {
    let half = Term::Op(OpKind::Div, vec![pi_term(), num(2)]);
    if positive { half } else { Term::Op(OpKind::Neg, vec![half]) }
}

/// Exact argument of an exact complex value, using Maple's `arctan` notation
/// instead of a decimal whenever both coordinates are rational.
fn exact_argument(value: Value) -> Option<Term> {
    let (re, im) = match value {
        Value::Complex(re, im) => (re.to_rational()?, im.to_rational()?),
        Value::Exact(r) => {
            return if r.num < 0 {
                Some(pi_term())
            } else {
                Some(num(0))
            };
        }
        _ => return None,
    };
    if re.num == 0 {
        return Some(if im.num > 0 { half_pi(true) } else { half_pi(false) });
    }
    if im.num == 0 {
        return Some(if re.num < 0 { pi_term() } else { num(0) });
    }
    let ratio = im.div(re)?;
    if re.num > 0 {
        return Some(arctan_term(ratio));
    }
    if im.num > 0 {
        Some(Term::Op(
            OpKind::Sub,
            vec![pi_term(), arctan_term(ratio)],
        ))
    } else {
        Some(Term::Op(
            OpKind::Add,
            vec![arctan_term(ratio), pi_term()],
        ))
    }
}

/// `polar(expr)` and `convert(expr, polar)` — `polar(r, theta)` where `r` is
/// the modulus and `theta` the principal argument. Symbolic values keep
/// `arg` unevaluated, just as Maple does.
pub fn to_polar(term: &Term) -> Term {
    let radius = collapse(term).ok().flatten().map(|value| Term::Num(value.abs()));
    if let Some(radius) = radius {
        let value = collapse(term).ok().flatten().unwrap();
        let angle = exact_argument(value).unwrap_or_else(|| Term::Num(value.arg()));
        return Term::Call("polar".to_owned(), vec![radius, angle]);
    }
    Term::Call(
        "polar".to_owned(),
        vec![term.clone(), Term::Call("arg".to_owned(), vec![term.clone()])],
    )
}

/// `radians` form descriptor.
pub fn to_radians(term: &Term) -> Term {
    Term::Call("radians".to_owned(), vec![term.clone()])
}

/// `exponential integral` form descriptor.
pub fn to_exponential_integral(term: &Term) -> Term {
    Term::Call("exponential_integral".to_owned(), vec![term.clone()])
}
