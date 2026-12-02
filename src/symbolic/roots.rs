//! Maple's `roots`: exact roots of a polynomial with multiplicities.
//!
//! ```text
//! roots(2*x^3+11*x^2+12*x-9)          -> [[-3, 2], [1/2, 1]]
//! roots(x^4-4)                        -> [[-sqrt(2), 1], [-I*sqrt(2), 1],
//!                                         [I*sqrt(2), 1], [sqrt(2), 1]]
//! roots(x^4-4, sqrt(2))               -> [[-sqrt(2), 1], [sqrt(2), 1]]
//! roots(x^4-4, {I, sqrt(2)})          -> [[-sqrt(2), 1], [-I*sqrt(2), 1],
//!                                         [sqrt(2), 1], [I*sqrt(2), 1]]
//! ```
//!
//! The answer is a list of `[root, multiplicity]` pairs, ordered by the numeric
//! value of the root (real part first, then imaginary part). Rational roots
//! come from the rational-root theorem, with repeated division by `x - root`
//! counting the multiplicity. Every quadratic factor is solved in radicals,
//! including irrational and complex roots, so `roots(x^2-2)` reports
//! `[[-sqrt(2), 1], [sqrt(2), 1]]`; an explicit algebraic field restricts the
//! answer to roots in that field. A higher-degree irreducible factor is still
//! unsolved, so the list holds the roots that could be established exactly.
//!
//! An algebraic field is given as a square root, `I`, a quadratic `RootOf`, or
//! a list/set of those generators. Coefficients may contain other variables;
//! those are treated as parameters, and only roots independent of the
//! parameters are reported, matching Maple's "ignoring symbolic roots" rule.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::dag::symbol::OpKind;
use crate::symbolic::convert::coefficients_term;
use crate::symbolic::factor::{self, free_variables, poly_to_term, trim};
use crate::symbolic::identity;
use crate::symbolic::normal;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::render::render;
use crate::symbolic::value::{Algebraic, Rat, Value};

/// One generator of a multiquadratic extension: `generator^2 = radicand`.
struct Generator {
    /// The term used when the generator appears in a root, such as `sqrt(2)`
    /// or `RootOf(x^2-2)`.
    term: Term,
    /// The rational radicand, `2` for `sqrt(2)` and `-2` for `RootOf(x^2+2)`.
    radicand: Rat,
}

/// One root together with the numeric value used to sort the answer.
struct Root {
    /// The exact root term.
    term: Term,
    /// How many times `x - root` divides the polynomial.
    multiplicity: u32,
    /// Real part of the numeric value, `INFINITY` when it cannot be estimated.
    re: f64,
    /// Imaginary part of the numeric value.
    im: f64,
}

/// Dispatches `roots(a)`, `roots(a, x)`, `roots(a, K)` and `roots(a, x, K)`.
pub fn command(children: &[Term]) -> Option<Term> {
    let (polynomial, variable, extension) = arguments(children)?;
    let generators = match extension {
        Some(extension) => parse_generators(extension)?,
        None => Vec::new(),
    };
    Some(roots_term(polynomial, variable.as_deref(), &generators))
}

/// Splits the arguments into the polynomial, the optional variable and the
/// optional algebraic field. A bare name in the second position is the
/// polynomial variable; anything else there is an extension.
fn arguments(children: &[Term]) -> Option<(&Term, Option<String>, Option<&Term>)> {
    match children {
        [polynomial] => {
            let variable = inferred_variable(polynomial)?;
            Some((polynomial, variable, None))
        }
        [polynomial, second] => {
            if let Term::Var(name) = second
                && !is_imaginary(second)
            {
                Some((polynomial, Some(name.clone()), None))
            } else {
                let variable = inferred_variable(polynomial)?;
                Some((polynomial, variable, Some(second)))
            }
        }
        [polynomial, variable, extension] => {
            let Term::Var(name) = variable else {
                return None;
            };
            Some((polynomial, Some(name.clone()), Some(extension)))
        }
        _ => None,
    }
}

/// The only free variable of `term`, or `None` for a constant. More than one
/// variable makes the univariate form ambiguous, so the call stays inert.
fn inferred_variable(term: &Term) -> Option<Option<String>> {
    match free_variables(term).as_slice() {
        [] => Some(None),
        [variable] => Some(Some(variable.clone())),
        _ => None,
    }
}

fn roots_term(polynomial: &Term, variable: Option<&str>, generators: &[Generator]) -> Term {
    match compute(polynomial, variable, generators) {
        Ok(roots) => roots_list(roots),
        Err(message) => error_term(&message),
    }
}

fn compute(
    polynomial: &Term,
    variable: Option<&str>,
    generators: &[Generator],
) -> Result<Vec<Root>, String> {
    let Some(variable) = variable else {
        // A constant polynomial has no roots to report.
        return Ok(Vec::new());
    };

    let polynomial = crate::symbolic::expand::strip_markers(polynomial.clone());
    let mut factors = Vec::new();
    flatten_factors(&polynomial, 1, &mut factors);

    let mut roots = Vec::new();
    for (factor, multiplier) in factors {
        if multiplier == 0 {
            continue;
        }
        if let Some(coefficients) = factor::coefficients(&factor, variable) {
            roots.extend(dense_roots(&coefficients, variable, generators, multiplier));
        } else if let Some(coefficients) = coefficients_term(&factor, variable) {
            let coefficients = trim_term_coefficients(coefficients);
            if coefficients.len() == 2 {
                // A linear factor `c1*x + c0` has the single root `-c0/c1`.
                // When a parameter survives, the root is symbolic and Maple
                // ignores it; a constant coefficient may still name an
                // algebraic generator.
                if !has_parameters(&coefficients, variable) {
                    let numerator = term_neg(coefficients[0].clone());
                    let root = term_div(numerator, coefficients[1].clone());
                    if root_allowed(&root, generators) {
                        let (re, im) =
                            numeric_of_term(&root, generators).unwrap_or((f64::INFINITY, 0.0));
                        roots.push(Root {
                            term: root,
                            multiplicity: multiplier,
                            re,
                            im,
                        });
                    }
                }
            } else if coefficients.len() > 2 {
                roots.extend(symbolic_roots(&factor, variable, multiplier));
            }
        } else {
            return Err(format!(
                "roots: argument should be a polynomial in {variable}"
            ));
        }
    }
    Ok(normalize_roots(roots))
}

/// Splits a product (and integer powers) into factors with multiplicities.
fn flatten_factors(term: &Term, multiplier: u32, out: &mut Vec<(Term, u32)>) {
    match term {
        Term::Op(OpKind::Mul, args) => {
            for arg in args {
                flatten_factors(arg, multiplier, out);
            }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            if let Some(arg) = args.first() {
                flatten_factors(arg, multiplier, out);
            }
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if let Term::Num(Value::Exact(exponent)) = &args[1]
                && exponent.den == 1
                && exponent.num >= 0
                && let Ok(exponent) = u32::try_from(exponent.num)
            {
                if exponent > 0 {
                    flatten_factors(&args[0], multiplier.saturating_mul(exponent), out);
                }
                return;
            }
            out.push((term.clone(), multiplier));
        }
        _ => out.push((term.clone(), multiplier)),
    }
}

// ---------------------------------------------------------------------------
// Rational coefficients
// ---------------------------------------------------------------------------

/// Roots of a polynomial with rational coefficients. Rational roots are
/// deflated exactly; the remaining factor is factored over the rationals, and
/// every quadratic piece is solved over the requested extension.
fn dense_roots(
    coefficients: &[Rat],
    variable: &str,
    generators: &[Generator],
    multiplier: u32,
) -> Vec<Root> {
    let mut current = trim(coefficients.to_vec());
    let mut roots = Vec::new();
    if current.len() <= 1 {
        return roots;
    }

    while current.len() > 1 {
        let Some(root) = factor::rational_root(&current) else {
            break;
        };
        let Some(deflated) = factor::deflate(&current, root) else {
            break;
        };
        roots.push(rational_entry(root, multiplier));
        current = trim(deflated);
    }

    if current.len() == 2 {
        if let Some(root) = rational_linear_root(&current) {
            roots.push(rational_entry(root, multiplier));
        }
        return roots;
    }
    if current.len() < 2 {
        return roots;
    }

    let remaining = poly_to_term(&current, variable);
    let factored = factor::factor(&remaining);
    let mut factors = Vec::new();
    flatten_factors(&factored, 1, &mut factors);
    for (factor, count) in factors {
        let Some(piece) = factor::coefficients(&factor, variable) else {
            continue;
        };
        let piece = trim(piece);
        let multiplicity = multiplier.saturating_mul(count);
        match piece.len() {
            2 => {
                if let Some(root) = rational_linear_root(&piece) {
                    roots.push(rational_entry(root, multiplicity));
                }
            }
            3 => roots.extend(quadratic_roots(&piece, generators, multiplicity)),
            _ => {}
        }
    }
    roots
}

fn rational_linear_root(coefficients: &[Rat]) -> Option<Rat> {
    coefficients.first()?.neg()?.div(*coefficients.get(1)?)
}

/// Solves `a*x^2 + b*x + c` over the rationals or the given extension.
fn quadratic_roots(coefficients: &[Rat], generators: &[Generator], multiplier: u32) -> Vec<Root> {
    let (Some(constant), Some(linear), Some(quadratic)) = (
        coefficients.first().copied(),
        coefficients.get(1).copied(),
        coefficients.get(2).copied(),
    ) else {
        return Vec::new();
    };

    let Some(discriminant) = discriminant(linear, quadratic, constant) else {
        return Vec::new();
    };
    if discriminant.num == 0 {
        let Some(denominator) = quadratic.mul(Rat::from_int(2)) else {
            return Vec::new();
        };
        let Some(root) = linear.neg().and_then(|value| value.div(denominator)) else {
            return Vec::new();
        };
        return vec![rational_entry(root, multiplier.saturating_mul(2))];
    }

    let square_root = if let Some(root) = rational_sqrt(discriminant) {
        rat_term(root)
    } else if let Some(root) = sqrt_in_extension(discriminant, generators) {
        root
    } else if generators.is_empty() {
        // With no requested field, report the exact radical roots the way
        // Maple does: `roots(x^2-2)` gives `[-sqrt(2), sqrt(2)]` rather than
        // silently dropping the quadratic. An explicit extension still limits
        // the answer to roots that lie in that field.
        symbolic_square_root(discriminant)
    } else {
        return Vec::new();
    };

    let a = quadratic.to_f64();
    let b = linear.to_f64();
    let (sqrt_re, sqrt_im) = complex_sqrt(discriminant.to_f64(), 0.0);

    let mut roots = Vec::new();
    for sign in [1.0, -1.0] {
        if let Some(root) = quadratic_root(linear, quadratic, &square_root, sign) {
            let re = (-b + sign * sqrt_re) / (2.0 * a);
            let im = (sign * sqrt_im) / (2.0 * a);
            roots.push(Root {
                term: root,
                multiplicity: multiplier,
                re,
                im,
            });
        }
    }
    roots
}

fn discriminant(linear: Rat, quadratic: Rat, constant: Rat) -> Option<Rat> {
    let square = linear.mul(linear)?;
    let product = quadratic.mul(constant)?.mul(Rat::from_int(4))?;
    square.sub(product)
}

/// `(-b ± sqrt(D)) / (2a)`, simplified so `(2*sqrt(2))/2` reads `sqrt(2)`.
fn quadratic_root(linear: Rat, quadratic: Rat, square_root: &Term, sign: f64) -> Option<Term> {
    let negative_linear = rat_term(linear.neg()?);
    let numerator = if sign >= 0.0 {
        term_add(negative_linear, square_root.clone())
    } else {
        term_sub(negative_linear, square_root.clone())
    };
    let denominator = rat_term(quadratic.mul(Rat::from_int(2))?);
    Some(term_div(numerator, denominator))
}

/// The exact principal square root of a rational, normalised through the
/// ordinary evaluator so `sqrt(8)` becomes `2*sqrt(2)` and `sqrt(-3)` becomes
/// `I*sqrt(3)`.
fn symbolic_square_root(value: Rat) -> Term {
    let term = Term::Call("sqrt".to_owned(), vec![rat_term(value)]);
    match collapse(&term) {
        Ok(Some(value)) => Term::Num(value),
        _ => term,
    }
}


/// Every exact root of a univariate polynomial with rational coefficients, for
/// `solve`. Returns `None` when a factor of degree three or more does not split
/// over the rationals, so `solve` leaves the equation unevaluated instead of
/// reporting an incomplete solution set.
pub(crate) fn solve_polynomial_roots(polynomial: &Term, variable: &str) -> Option<Vec<Term>> {
    let polynomial = crate::symbolic::expand::strip_markers(polynomial.clone());
    let mut factors = Vec::new();
    flatten_factors(&polynomial, 1, &mut factors);

    let mut roots = Vec::new();
    for (factor, multiplier) in factors {
        let coefficients = trim(factor::coefficients(&factor, variable)?);
        if coefficients.len() <= 1 {
            continue;
        }

        let mut current = coefficients;
        while current.len() > 1 {
            let Some(root) = factor::rational_root(&current) else {
                break;
            };
            let Some(deflated) = factor::deflate(&current, root) else {
                break;
            };
            for _ in 0..multiplier {
                push_unique(&mut roots, rat_term(root));
            }
            current = trim(deflated);
        }

        match current.len() {
            0 | 1 => {}
            2 => {
                let root = rational_linear_root(&current)?;
                for _ in 0..multiplier {
                    push_unique(&mut roots, rat_term(root));
                }
            }
            3 => {
                for root in quadratic_roots(&current, &[], multiplier) {
                    push_unique(&mut roots, root.term);
                }
            }
            _ => {
                let remaining = poly_to_term(&current, variable);
                let factored = factor::factor(&remaining);
                let mut pieces = Vec::new();
                flatten_factors(&factored, 1, &mut pieces);
                if pieces.len() <= 1 {
                    // Irreducible over the rationals and above quadratic: no
                    // complete radical answer is available.
                    return None;
                }
                for (piece, count) in pieces {
                    let piece = trim(factor::coefficients(&piece, variable)?);
                    let multiplicity = multiplier.saturating_mul(count);
                    match piece.len() {
                        0 | 1 => {}
                        2 => {
                            let root = rational_linear_root(&piece)?;
                            for _ in 0..multiplicity {
                                push_unique(&mut roots, rat_term(root));
                            }
                        }
                        3 => {
                            for root in quadratic_roots(&piece, &[], multiplicity) {
                                push_unique(&mut roots, root.term);
                            }
                        }
                        _ => return None,
                    }
                }
            }
        }
    }
    Some(roots)
}

/// Adds a root once; `solve` reports a set, so repeated factors must not print
/// the same solution several times.
fn push_unique(roots: &mut Vec<Term>, term: Term) {
    let key = render(&term, 10);
    if !roots.iter().any(|existing| render(existing, 10) == key) {
        roots.push(term);
    }
}

// ---------------------------------------------------------------------------
// Algebraic extensions
// ---------------------------------------------------------------------------

/// Parses a square root, `I`, a quadratic `RootOf`, or a list/set of those.
fn parse_generators(term: &Term) -> Option<Vec<Generator>> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" => {
            let mut generators = Vec::new();
            for arg in args {
                generators.extend(parse_generators(arg)?);
            }
            Some(generators)
        }
        _ => Some(vec![parse_generator(term)?]),
    }
}

fn parse_generator(term: &Term) -> Option<Generator> {
    if is_imaginary(term) {
        return Some(Generator {
            term: term.clone(),
            radicand: Rat::from_int(-1),
        });
    }

    if let Term::Num(Value::Radical(algebraic)) = term {
        let coefficient = algebraic.surd_coefficient();
        if algebraic.rational_part().num == 0
            && coefficient.num == 1
            && coefficient.den == 1
            && algebraic.radicand() > 1
        {
            return Some(Generator {
                term: term.clone(),
                radicand: Rat::from_int(i128::from(algebraic.radicand())),
            });
        }
        return None;
    }

    match term {
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            let radicand = exact_rational(&args[0])?;
            Some(Generator {
                term: term.clone(),
                radicand,
            })
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let exponent = exact_rational(&args[1])?;
            if exponent.num != 1 || exponent.den != 2 {
                return None;
            }
            let radicand = exact_rational(&args[0])?;
            Some(Generator {
                term: term.clone(),
                radicand,
            })
        }
        Term::Call(name, args) if name == "RootOf" => root_of_generator(term, args),
        _ => None,
    }
}

fn root_of_generator(term: &Term, args: &[Term]) -> Option<Generator> {
    let polynomial = args.first()?;
    let variable = match args {
        [_, Term::Var(name)] => name.clone(),
        [_] => {
            let variables = free_variables(polynomial);
            let [variable] = variables.as_slice() else {
                return None;
            };
            variable.clone()
        }
        _ => return None,
    };
    let coefficients = trim(factor::coefficients(polynomial, &variable)?);
    // Only `a*x^2 + c` describes a quadratic generator `x^2 = -c/a`.
    if coefficients.len() != 3 || coefficients[1].num != 0 {
        return None;
    }
    let radicand = coefficients[0].neg()?.div(coefficients[2])?;
    Some(Generator {
        term: term.clone(),
        radicand,
    })
}

fn is_imaginary(term: &Term) -> bool {
    match term {
        Term::Num(value) => *value == Value::I,
        Term::Const(name) => *name == "I",
        Term::Var(name) => name == "I",
        _ => false,
    }
}

fn exact_rational(term: &Term) -> Option<Rat> {
    match collapse(term).ok().flatten() {
        Some(Value::Exact(value)) => Some(value),
        _ => None,
    }
}

/// A square root of `value` in the multiquadratic field generated by
/// `generators`, if it can be written as a product of those generators times a
/// rational square root.
fn sqrt_in_extension(value: Rat, generators: &[Generator]) -> Option<Term> {
    let mut used = vec![false; generators.len()];
    sqrt_with_used(value, generators, &mut used)
}

fn sqrt_with_used(value: Rat, generators: &[Generator], used: &mut [bool]) -> Option<Term> {
    if let Some(root) = rational_sqrt(value) {
        return Some(rat_term(root));
    }
    for (index, generator) in generators.iter().enumerate() {
        if used[index] {
            continue;
        }
        let Some(quotient) = value.div(generator.radicand) else {
            continue;
        };
        used[index] = true;
        let rest = sqrt_with_used(quotient, generators, used);
        used[index] = false;
        if let Some(rest) = rest {
            return Some(term_mul(rest, generator.term.clone()));
        }
    }
    None
}

fn rational_sqrt(value: Rat) -> Option<Rat> {
    if value.num < 0 {
        return None;
    }
    let numerator = integer_sqrt(value.num.unsigned_abs())?;
    let denominator = integer_sqrt(value.den.unsigned_abs())?;
    Rat::new(
        i128::try_from(numerator).ok()?,
        i128::try_from(denominator).ok()?,
    )
}

fn integer_sqrt(value: u128) -> Option<u128> {
    if value == 0 {
        return Some(0);
    }
    let mut low = 1u128;
    let mut high = 1u128 << 64;
    while low <= high {
        let middle = low + (high - low) / 2;
        match middle.checked_mul(middle) {
            Some(square) if square == value => return Some(middle),
            Some(square) if square < value => low = middle + 1,
            _ => high = middle - 1,
        }
    }
    None
}

/// Whether a linear factor's root may be reported. With no requested field the
/// coefficient field is the one implied by the polynomial, so any algebraic
/// constant qualifies; with an explicit field the root must lie in it.
fn root_allowed(root: &Term, generators: &[Generator]) -> bool {
    if generators.is_empty() {
        constant_algebraic(root)
    } else {
        in_extension(root, generators)
    }
}

fn constant_algebraic(term: &Term) -> bool {
    match term {
        Term::Num(value) => !matches!(value, Value::Float(_) | Value::FloatComplex(..)),
        Term::Const(name) => *name == "I",
        Term::Var(name) => name == "I",
        Term::Op(OpKind::Neg, args) => args.iter().all(constant_algebraic),
        Term::Op(OpKind::Add | OpKind::Sub | OpKind::Mul | OpKind::Div, args) => {
            args.iter().all(constant_algebraic)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            constant_algebraic(&args[0])
                && matches!(&args[1], Term::Num(Value::Exact(exponent)) if exponent.den == 1)
        }
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            matches!(exact_rational(&args[0]), Some(radicand) if radicand.num >= 0)
        }
        Term::Call(name, _) if name == "RootOf" => true,
        _ => false,
    }
}

fn in_extension(term: &Term, generators: &[Generator]) -> bool {
    if !constant_algebraic(term) {
        return false;
    }
    match term {
        Term::Num(value) => value_in_extension(*value, generators),
        Term::Const(name) => *name == "I" && has_imaginary(generators),
        Term::Var(name) => name == "I" && has_imaginary(generators),
        Term::Op(OpKind::Neg, args) => args.iter().all(|arg| in_extension(arg, generators)),
        Term::Op(OpKind::Add | OpKind::Sub | OpKind::Mul | OpKind::Div, args) => {
            args.iter().all(|arg| in_extension(arg, generators))
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            in_extension(&args[0], generators)
                && matches!(&args[1], Term::Num(Value::Exact(exponent)) if exponent.den == 1)
        }
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            let Some(radicand) = exact_rational(&args[0]) else {
                return false;
            };
            radicand.num >= 0 && sqrt_in_extension(radicand, generators).is_some()
        }
        Term::Call(name, _) if name == "RootOf" => generators
            .iter()
            .any(|generator| render(&generator.term, 10) == render(term, 10)),
        _ => false,
    }
}

fn value_in_extension(value: Value, generators: &[Generator]) -> bool {
    match value {
        Value::Exact(_) => true,
        Value::Radical(algebraic) => {
            algebraic.is_rational() || radical_in_extension(algebraic, generators)
        }
        Value::Complex(re, im) => {
            algebraic_in_extension(re, generators)
                && algebraic_in_extension(im, generators)
                && (im.is_zero() || has_imaginary(generators))
        }
        Value::Float(_) | Value::FloatComplex(..) => false,
    }
}

fn algebraic_in_extension(value: Algebraic, generators: &[Generator]) -> bool {
    value.is_rational() || radical_in_extension(value, generators)
}

fn radical_in_extension(value: Algebraic, generators: &[Generator]) -> bool {
    sqrt_in_extension(Rat::from_int(i128::from(value.radicand())), generators).is_some()
}

fn has_imaginary(generators: &[Generator]) -> bool {
    generators
        .iter()
        .any(|generator| generator.radicand == Rat::from_int(-1))
}

// ---------------------------------------------------------------------------
// Symbolic coefficients
// ---------------------------------------------------------------------------

/// Roots independent of the parameters in a polynomial with symbolic
/// coefficients.
///
/// The rational-root theorem needs numbers, so the polynomial is specialised
/// at a few rational parameter values; candidates that survive every
/// specialisation are then checked against the original symbolic polynomial.
/// This keeps the answer sound and finds the constant roots Maple reports,
/// while roots that genuinely depend on a parameter are ignored.
fn symbolic_roots(polynomial: &Term, variable: &str, multiplier: u32) -> Vec<Root> {
    let parameters: Vec<String> = free_variables(polynomial)
        .into_iter()
        .filter(|name| name != variable)
        .collect();
    if parameters.is_empty() {
        return Vec::new();
    }

    let mut candidates: Option<Vec<Rat>> = None;
    for values in specialisations(parameters.len()) {
        let Some(roots) = specialised_roots(polynomial, variable, &parameters, &values) else {
            continue;
        };
        candidates = Some(match candidates {
            None => roots,
            Some(previous) => previous
                .into_iter()
                .filter(|candidate| roots.contains(candidate))
                .collect(),
        });
    }

    let mut roots = Vec::new();
    for candidate in candidates.unwrap_or_default() {
        let point = rat_term(candidate);
        let value = expand_simplify(substitute(polynomial, variable, &point));
        if !term_is_zero(&value) {
            continue;
        }
        let multiplicity = symbolic_multiplicity(polynomial, variable, candidate).max(1);
        roots.push(rational_entry(
            candidate,
            multiplier.saturating_mul(multiplicity),
        ));
    }
    roots
}

/// A small set of rational parameter assignments. Exhaustive for up to three
/// parameters, then a handful of representative assignments.
fn specialisations(count: usize) -> Vec<Vec<i128>> {
    if count == 0 {
        return vec![Vec::new()];
    }
    if count > 3 {
        let mut out = vec![vec![0; count], vec![1; count], vec![-1; count]];
        for index in 0..count {
            let mut assignment = vec![0; count];
            assignment[index] = 1;
            out.push(assignment);
        }
        return out;
    }

    let mut out = Vec::new();
    let mut current = vec![0i128; count];
    loop {
        out.push(current.clone());
        let mut position = count;
        loop {
            if position == 0 {
                return out;
            }
            position -= 1;
            let next = match current[position] {
                0 => Some(1),
                1 => Some(-1),
                _ => None,
            };
            if let Some(next) = next {
                current[position] = next;
                break;
            }
            current[position] = 0;
        }
    }
}

fn specialised_roots(
    polynomial: &Term,
    variable: &str,
    parameters: &[String],
    values: &[i128],
) -> Option<Vec<Rat>> {
    let mut term = polynomial.clone();
    for (name, value) in parameters.iter().zip(values) {
        term = substitute(&term, name, &rat_term(Rat::from_int(*value)));
    }
    term = expand_simplify(term);
    let mut coefficients = trim(factor::coefficients(&term, variable)?);
    if coefficients.len() <= 1 {
        return Some(Vec::new());
    }

    let mut roots = Vec::new();
    while coefficients.len() > 1 {
        let Some(root) = factor::rational_root(&coefficients) else {
            break;
        };
        let Some(deflated) = factor::deflate(&coefficients, root) else {
            break;
        };
        if !roots.contains(&root) {
            roots.push(root);
        }
        coefficients = trim(deflated);
    }
    Some(roots)
}

/// How many times `x - root` divides the symbolic polynomial.
fn symbolic_multiplicity(polynomial: &Term, variable: &str, root: Rat) -> u32 {
    let Some(mut coefficients) = coefficients_term(polynomial, variable) else {
        return 1;
    };
    let mut count = 0;
    while coefficients.len() > 1 {
        let Some((quotient, remainder)) = symbolic_deflate(&coefficients, root) else {
            break;
        };
        if !term_is_zero(&remainder) {
            break;
        }
        count += 1;
        coefficients = quotient;
    }
    count
}

/// Synthetic division by `x - root` over symbolic coefficients.
fn symbolic_deflate(coefficients: &[Term], root: Rat) -> Option<(Vec<Term>, Term)> {
    let coefficients = trim_term_coefficients(coefficients.to_vec());
    let length = coefficients.len();
    if length <= 1 {
        return None;
    }
    let root = rat_term(root);
    let mut quotient = vec![zero_term(); length - 1];
    quotient[length - 2] = coefficients[length - 1].clone();
    for index in (1..length - 1).rev() {
        quotient[index - 1] = term_add(
            coefficients[index].clone(),
            term_mul(root.clone(), quotient[index].clone()),
        );
    }
    let remainder = term_add(coefficients[0].clone(), term_mul(root, quotient[0].clone()));
    Some((trim_term_coefficients(quotient), remainder))
}

fn trim_term_coefficients(mut coefficients: Vec<Term>) -> Vec<Term> {
    while coefficients.last().is_some_and(term_is_zero) {
        coefficients.pop();
    }
    if coefficients.is_empty() {
        coefficients.push(zero_term());
    }
    coefficients
}

/// Whether any coefficient names a variable other than the polynomial
/// variable. Variables inside `RootOf` belong to the generator, not to the
/// polynomial.
fn has_parameters(coefficients: &[Term], variable: &str) -> bool {
    let mut names = BTreeSet::new();
    for coefficient in coefficients {
        collect_parameters(coefficient, variable, &mut names);
    }
    !names.is_empty()
}

fn collect_parameters(term: &Term, variable: &str, out: &mut BTreeSet<String>) {
    match term {
        Term::Call(name, _) if name == "RootOf" => {}
        Term::Var(name) if name != variable && name != "I" => {
            out.insert(name.clone());
        }
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                collect_parameters(arg, variable, out);
            }
        }
        _ => {}
    }
}

fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(variable) if variable == name => value.clone(),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter()
                .map(|arg| substitute(arg, name, value))
                .collect(),
        ),
        Term::Call(function, args) => Term::Call(
            function.clone(),
            args.iter()
                .map(|arg| substitute(arg, name, value))
                .collect(),
        ),
        _ => term.clone(),
    }
}

// ---------------------------------------------------------------------------
// Numeric values used for ordering
// ---------------------------------------------------------------------------

/// The nearest `f64` value of a root term, as a complex pair.
fn numeric_of_term(term: &Term, generators: &[Generator]) -> Option<(f64, f64)> {
    match term {
        Term::Num(value) => Some(value_parts(*value)),
        Term::Const(name) if *name == "I" => Some((0.0, 1.0)),
        Term::Var(name) if name == "I" => Some((0.0, 1.0)),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let (re, im) = numeric_of_term(args.first()?, generators)?;
            Some((-re, -im))
        }
        Term::Op(OpKind::Add, args) => {
            let mut accumulator = (0.0, 0.0);
            for arg in args {
                accumulator = complex_add(accumulator, numeric_of_term(arg, generators)?);
            }
            Some(accumulator)
        }
        Term::Op(OpKind::Sub, args) => {
            let mut iterator = args.iter();
            let mut accumulator = numeric_of_term(iterator.next()?, generators)?;
            for arg in iterator {
                accumulator = complex_sub(accumulator, numeric_of_term(arg, generators)?);
            }
            Some(accumulator)
        }
        Term::Op(OpKind::Mul, args) => {
            let mut accumulator = (1.0, 0.0);
            for arg in args {
                accumulator = complex_mul(accumulator, numeric_of_term(arg, generators)?);
            }
            Some(accumulator)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => complex_div(
            numeric_of_term(&args[0], generators)?,
            numeric_of_term(&args[1], generators)?,
        ),
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = numeric_of_term(&args[0], generators)?;
            let (exponent, imaginary) = numeric_of_term(&args[1], generators)?;
            if imaginary.abs() > 1e-12 {
                return None;
            }
            let rounded = exponent.round();
            if (exponent - rounded).abs() > 1e-9 {
                return None;
            }
            complex_pow_int(base, rounded as i64)
        }
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            let (re, im) = numeric_of_term(&args[0], generators)?;
            Some(complex_sqrt(re, im))
        }
        Term::Call(name, _) if name == "RootOf" => {
            let key = render(term, 10);
            let generator = generators
                .iter()
                .find(|generator| render(&generator.term, 10) == key)?;
            Some(complex_sqrt(generator.radicand.to_f64(), 0.0))
        }
        _ => None,
    }
}

fn value_parts(value: Value) -> (f64, f64) {
    match value {
        Value::Exact(value) => (value.to_f64(), 0.0),
        Value::Radical(value) => (value.to_f64(), 0.0),
        Value::Float(value) => (value, 0.0),
        Value::Complex(re, im) => (re.to_f64(), im.to_f64()),
        Value::FloatComplex(re, im) => (re, im),
    }
}

fn complex_add(left: (f64, f64), right: (f64, f64)) -> (f64, f64) {
    (left.0 + right.0, left.1 + right.1)
}

fn complex_sub(left: (f64, f64), right: (f64, f64)) -> (f64, f64) {
    (left.0 - right.0, left.1 - right.1)
}

fn complex_mul(left: (f64, f64), right: (f64, f64)) -> (f64, f64) {
    (
        left.0 * right.0 - left.1 * right.1,
        left.0 * right.1 + left.1 * right.0,
    )
}

fn complex_div(left: (f64, f64), right: (f64, f64)) -> Option<(f64, f64)> {
    let denominator = right.0 * right.0 + right.1 * right.1;
    if denominator == 0.0 {
        return None;
    }
    Some((
        (left.0 * right.0 + left.1 * right.1) / denominator,
        (left.1 * right.0 - left.0 * right.1) / denominator,
    ))
}

fn complex_sqrt(re: f64, im: f64) -> (f64, f64) {
    if im == 0.0 {
        if re >= 0.0 {
            return (re.sqrt(), 0.0);
        }
        return (0.0, (-re).sqrt());
    }
    let magnitude = re.hypot(im);
    let real = ((magnitude + re) / 2.0).max(0.0).sqrt();
    let imaginary = ((magnitude - re) / 2.0).max(0.0).sqrt().copysign(im);
    (real, imaginary)
}

fn complex_pow_int(base: (f64, f64), exponent: i64) -> Option<(f64, f64)> {
    if exponent == 0 {
        return Some((1.0, 0.0));
    }
    if exponent < 0 {
        let inverse = complex_div((1.0, 0.0), base)?;
        return complex_pow_int(inverse, -exponent);
    }
    let mut result = (1.0, 0.0);
    for _ in 0..exponent {
        result = complex_mul(result, base);
    }
    Some(result)
}

// ---------------------------------------------------------------------------
// Term arithmetic and formatting
// ---------------------------------------------------------------------------

fn rational_entry(value: Rat, multiplicity: u32) -> Root {
    Root {
        term: rat_term(value),
        multiplicity,
        re: value.to_f64(),
        im: 0.0,
    }
}

fn roots_list(roots: Vec<Root>) -> Term {
    let entries = roots
        .into_iter()
        .map(|root| {
            Term::Call(
                "list".to_owned(),
                vec![
                    root.term,
                    Term::Num(Value::from_int(i128::from(root.multiplicity))),
                ],
            )
        })
        .collect();
    Term::Call("list".to_owned(), entries)
}

/// Merges duplicate roots and orders them by their numeric value.
fn normalize_roots(roots: Vec<Root>) -> Vec<Root> {
    let mut merged: Vec<Root> = Vec::new();
    for root in roots {
        if root.multiplicity == 0 {
            continue;
        }
        let key = render(&root.term, 10);
        if let Some(entry) = merged
            .iter_mut()
            .find(|entry| render(&entry.term, 10) == key)
        {
            entry.multiplicity = entry.multiplicity.saturating_add(root.multiplicity);
        } else {
            merged.push(root);
        }
    }
    merged
        .sort_by(|left, right| cmp_f64(left.re, right.re).then_with(|| cmp_f64(left.im, right.im)));
    merged
}

fn cmp_f64(left: f64, right: f64) -> Ordering {
    left.partial_cmp(&right).unwrap_or(Ordering::Equal)
}

fn rat_term(value: Rat) -> Term {
    Term::Num(Value::Exact(value))
}

fn zero_term() -> Term {
    Term::Num(Value::from_int(0))
}

fn is_one_term(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 1 && value.den == 1)
}

fn term_is_zero(term: &Term) -> bool {
    if let Term::Num(value) = term {
        return value.is_zero();
    }
    if matches!(collapse(term), Ok(Some(value)) if value.is_zero()) {
        return true;
    }
    render(term, 10) == "0"
}

fn simplify_term(term: Term) -> Term {
    identity::simplify(&normal::normal(&term))
}

/// Simplifies after distributing products, so a substituted parameter value
/// can cancel against every term of an expanded polynomial.
fn expand_simplify(term: Term) -> Term {
    let expanded = identity::simplify(&normal::normal(&crate::symbolic::expand::expand(&term)));
    crate::symbolic::expand::strip_markers(expanded)
}

fn term_neg(term: Term) -> Term {
    if let Term::Num(Value::Exact(value)) = &term
        && let Some(negated) = value.neg()
    {
        return rat_term(negated);
    }
    if term_is_zero(&term) {
        return term;
    }
    simplify_term(Term::Op(OpKind::Neg, vec![term]))
}

fn term_add(left: Term, right: Term) -> Term {
    if let (Term::Num(Value::Exact(a)), Term::Num(Value::Exact(b))) = (&left, &right)
        && let Some(sum) = a.add(*b)
    {
        return rat_term(sum);
    }
    if term_is_zero(&left) {
        return right;
    }
    if term_is_zero(&right) {
        return left;
    }
    simplify_term(Term::Op(OpKind::Add, vec![left, right]))
}

fn term_sub(left: Term, right: Term) -> Term {
    if let (Term::Num(Value::Exact(a)), Term::Num(Value::Exact(b))) = (&left, &right)
        && let Some(difference) = a.sub(*b)
    {
        return rat_term(difference);
    }
    if term_is_zero(&right) {
        return left;
    }
    simplify_term(Term::Op(OpKind::Sub, vec![left, right]))
}

fn term_mul(left: Term, right: Term) -> Term {
    if let (Term::Num(Value::Exact(a)), Term::Num(Value::Exact(b))) = (&left, &right)
        && let Some(product) = a.mul(*b)
    {
        return rat_term(product);
    }
    if term_is_zero(&left) || term_is_zero(&right) {
        return zero_term();
    }
    if is_one_term(&left) {
        return right;
    }
    if is_one_term(&right) {
        return left;
    }
    simplify_term(Term::Op(OpKind::Mul, vec![left, right]))
}

fn term_div(numerator: Term, denominator: Term) -> Term {
    if let (Term::Num(Value::Exact(a)), Term::Num(Value::Exact(b))) = (&numerator, &denominator)
        && let Some(quotient) = a.div(*b)
    {
        return rat_term(quotient);
    }
    if is_one_term(&denominator) {
        return numerator;
    }
    // Radicals and exact complex numbers can be divided by a rational
    // directly, which keeps `(-2*sqrt(2))/2` as `-sqrt(2)` instead of a
    // fraction that the simplifier may leave alone.
    if let (Ok(Some(left)), Ok(Some(right))) = (collapse(&numerator), collapse(&denominator))
        && !right.is_zero()
    {
        let quotient = left.div(right);
        if quotient.is_exact() {
            return Term::Num(quotient);
        }
    }
    simplify_term(Term::Op(OpKind::Div, vec![numerator, denominator]))
}

fn error_term(message: &str) -> Term {
    Term::Call("__error".to_owned(), vec![Term::Var(message.to_owned())])
}
