//! Lowercase `gcd` and `lcm` over polynomial coefficient domains.
//!
//! Maple's lowercase `gcd`/`lcm` compute instead of staying inert:
//!
//! ```text
//! gcd(6, -8, a, b)          -> 2, with a = 3 and b = -4
//! gcd(x^2-y^2, x^3-y^3, c, d) -> x-y, with c = x+y and d = x^2+x*y+y^2
//! lcm(6, -8, 3, 4, 12)      -> 24
//! gcd(x^2-x*3^(1/2)-2^(1/2)*x+2^(1/2)*3^(1/2), x^2-2) -> x-2^(1/2)
//! gcd(y^2-1/x, y-1/sqrt(x)) -> y-1/sqrt(x)
//! ```
//!
//! The computation picks a polynomial variable, treats the remaining names as
//! elements of a coefficient field, and runs the Euclidean algorithm. The
//! coefficient field is a recursive tower of quadratic extensions, so numeric
//! radicals such as `2^(1/2)` and `3^(1/2)`, symbolic radicals such as
//! `sqrt(x)`, and quadratic `RootOf` generators all stay exact. Objects that
//! are not algebraic (for example `sin(x)`) are frozen into fresh variables and
//! restored afterwards, matching Maple's `frontend` treatment.
//!
//! Integer-coefficient answers are normalized to the primitive integer
//! polynomial multiplied by the GCD of the input contents; rational and
//! algebraic answers are monic.

use std::collections::BTreeSet;

use crate::dag::symbol::OpKind;
use crate::symbolic::calculus::{assignment_name, queue_assignment};
use crate::symbolic::factor::free_variables;
use crate::symbolic::identity;
use crate::symbolic::normal;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::poly::SparsePoly;
use crate::symbolic::render::render;
use crate::symbolic::value::{Algebraic, Rat, Value};

// ---------------------------------------------------------------------------
// Command entry points
// ---------------------------------------------------------------------------

/// `gcd(a, b)` / `gcd(a, b, 'cofa', 'cofb')`.
pub fn gcd_command(children: &[Term]) -> Option<Term> {
    let (left, right, names) = match children {
        [left, right] => (left, right, None),
        [left, right, cofa, cofb] => (
            left,
            right,
            Some((assignment_name(cofa)?, assignment_name(cofb)?)),
        ),
        _ => return None,
    };
    match gcd_pair(left, right) {
        Ok(Some((gcd, left_cofactor, right_cofactor))) => {
            if let Some((cofa, cofb)) = names {
                queue_assignment(cofa, format_result(left_cofactor));
                queue_assignment(cofb, format_result(right_cofactor));
            }
            Some(format_result(gcd))
        }
        Ok(None) => None,
        Err(message) => Some(error_term(&message)),
    }
}

/// `lcm(a, b, ...)`, with Maple's arbitrary arity.
pub fn lcm_command(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    if children.iter().all(numeric_term) {
        let mut accumulator = collapse(children.first()?).ok().flatten()?;
        for child in &children[1..] {
            let value = collapse(child).ok().flatten()?;
            accumulator =
                crate::symbolic::builtins::call_builtin("lcm", &[accumulator, value]).ok()?;
        }
        return Some(Term::Num(accumulator));
    }

    let mut accumulator = children.first()?.clone();
    for child in &children[1..] {
        match lcm_pair(&accumulator, child) {
            Ok(Some((term, _, _))) => accumulator = term,
            Ok(None) => return None,
            Err(message) => return Some(error_term(&message)),
        }
    }
    Some(accumulator)
}

fn error_term(message: &str) -> Term {
    Term::Call(
        "__error".to_owned(),
        vec![Term::Var(message.to_owned())],
    )
}

// ---------------------------------------------------------------------------
// Pairwise gcd / lcm
// ---------------------------------------------------------------------------

type GcdResult = Result<Option<(Term, Term, Term)>, String>;

fn gcd_pair(left: &Term, right: &Term) -> GcdResult {
    let mut freezer = Freezer::new(&[left, right]);
    let left = freezer.freeze(left);
    let right = freezer.freeze(right);
    let poly_vars = polynomial_variables(&[&left, &right]);

    if poly_vars.is_empty() {
        let result = if numeric_term(&left) && numeric_term(&right) {
            numeric_gcd(&left, &right)
        } else {
            let left_zero = is_zero_term(&clean(&left));
            let right_zero = is_zero_term(&clean(&right));
            match (left_zero, right_zero) {
                (true, true) => Some((num(0), num(0), num(0))),
                (true, false) => {
                    normalize_single(&right, &poly_vars).map(|gcd| (gcd, num(0), num(1)))
                }
                (false, true) => {
                    normalize_single(&left, &poly_vars).map(|gcd| (gcd, num(1), num(0)))
                }
                (false, false) => Some((num(1), left.clone(), right.clone())),
            }
        };
        return Ok(result.map(|(gcd, left_cofactor, right_cofactor)| {
            (
                freezer.restore(&gcd),
                freezer.restore(&left_cofactor),
                freezer.restore(&right_cofactor),
            )
        }));
    }

    if !is_polynomial(&left, &poly_vars) || !is_polynomial(&right, &poly_vars) {
        return Err("arguments should be polynomials".to_owned());
    }

    let left_zero = is_zero_term(&clean(&left));
    let right_zero = is_zero_term(&clean(&right));
    if left_zero || right_zero {
        let result = match (left_zero, right_zero) {
            (true, true) => Some((num(0), num(0), num(0))),
            (true, false) => {
                normalize_single(&right, &poly_vars).map(|gcd| (gcd, num(0), num(1)))
            }
            (false, true) => {
                normalize_single(&left, &poly_vars).map(|gcd| (gcd, num(1), num(0)))
            }
            (false, false) => unreachable!(),
        };
        let Some((gcd, left_cofactor, right_cofactor)) = result else {
            return Ok(None);
        };
        return Ok(Some((
            freezer.restore(&gcd),
            freezer.restore(&left_cofactor),
            freezer.restore(&right_cofactor),
        )));
    }

    let mut generators = Vec::new();
    collect_generators(&left, &mut generators);
    collect_generators(&right, &mut generators);
    let Some(field) = Field::build(generators) else {
        return Ok(None);
    };
    let level = field.levels.len();

    let mut best: Option<(u32, Term, Term, Term)> = None;
    for variable in &poly_vars {
        let Some(left_poly) = TowerPoly::from_term(&field, &left, variable, level) else {
            continue;
        };
        let Some(right_poly) = TowerPoly::from_term(&field, &right, variable, level) else {
            continue;
        };
        let Some(gcd_poly) = TowerPoly::gcd(&left_poly, &right_poly, &field) else {
            continue;
        };
        let degree = gcd_poly.degree().unwrap_or(0);
        let Some((gcd, left_cofactor, right_cofactor)) = normalize_candidate(
            &field,
            variable,
            &left_poly,
            &right_poly,
            &gcd_poly,
            &left,
            &right,
        ) else {
            continue;
        };
        let replace = best
            .as_ref()
            .is_none_or(|(best_degree, ..)| degree > *best_degree);
        if replace {
            best = Some((degree, gcd, left_cofactor, right_cofactor));
        }
    }

    let Some((_, gcd, left_cofactor, right_cofactor)) = best else {
        return Ok(None);
    };
    Ok(Some((
        freezer.restore(&gcd),
        freezer.restore(&left_cofactor),
        freezer.restore(&right_cofactor),
    )))
}

fn lcm_pair(left: &Term, right: &Term) -> GcdResult {
    if is_zero_term(&clean(left)) || is_zero_term(&clean(right)) {
        return Ok(Some((num(0), num(0), num(0))));
    }
    if numeric_term(left) && numeric_term(right) {
        let (Some(a), Some(b)) = (collapse(left).ok().flatten(), collapse(right).ok().flatten())
        else {
            return Ok(None);
        };
        let Ok(value) = crate::symbolic::builtins::call_builtin("lcm", &[a, b]) else {
            return Ok(None);
        };
        return Ok(Some((
            Term::Num(value),
            Term::Num(Value::from_int(1)),
            Term::Num(Value::from_int(1)),
        )));
    }
    let Some((_, left_cofactor, _)) = gcd_pair(left, right)? else {
        return Ok(None);
    };
    let product = identity::simplify(&Term::Op(OpKind::Mul, vec![left_cofactor, right.clone()]));
    // Maple's primitive unit convention gives lcm a positive leading
    // coefficient, so a product such as -6*x becomes 6*x. Rebuild the
    // polynomial rather than wrapping it in another negation marker.
    let product = if let Some(poly) = SparsePoly::from_term(&strip_expand(&product))
        && poly.leading_coefficient_is_negative() == Some(true)
        && let Some(negated) = poly.neg()
    {
        negated.to_term()
    } else {
        product
    };
    Ok(Some((
        product,
        Term::Num(Value::from_int(1)),
        Term::Num(Value::from_int(1)),
    )))
}

fn numeric_gcd(left: &Term, right: &Term) -> Option<(Term, Term, Term)> {
    let a = collapse(left).ok().flatten()?;
    let b = collapse(right).ok().flatten()?;
    let gcd = crate::symbolic::builtins::call_builtin("gcd", &[a, b]).ok()?;
    let left_cofactor = if gcd.is_zero() {
        Value::from_int(0)
    } else {
        a.div(gcd)
    };
    let right_cofactor = if gcd.is_zero() {
        Value::from_int(0)
    } else {
        b.div(gcd)
    };
    Some((
        Term::Num(gcd),
        Term::Num(left_cofactor),
        Term::Num(right_cofactor),
    ))
}

/// Normalizes a single polynomial, used for `gcd(0, p)`.
fn normalize_single(term: &Term, poly_vars: &BTreeSet<String>) -> Option<Term> {
    if let Some(poly) = SparsePoly::from_term(term)
        && poly.is_integer()
    {
        let content = poly.integer_content()?;
        let primitive = poly.primitive_unit_integer()?;
        let content = i128::try_from(content).ok()?;
        return Some(primitive.scale(Rat::from_int(content))?.to_term());
    }

    if poly_vars.is_empty() {
        return Some(num(1));
    }

    let mut generators = Vec::new();
    collect_generators(term, &mut generators);
    let field = Field::build(generators)?;
    let level = field.levels.len();
    let mut best: Option<(u32, Term)> = None;
    for variable in poly_vars {
        let Some(poly) = TowerPoly::from_term(&field, term, variable, level) else {
            continue;
        };
        let Some(monic) = poly.monic(&field) else {
            continue;
        };
        let degree = monic.degree().unwrap_or(0);
        let replace = best
            .as_ref()
            .is_none_or(|(best_degree, _)| degree > *best_degree);
        if replace {
            best = Some((degree, monic.to_term(&field, variable)));
        }
    }
    best.map(|(_, term)| term)
}

fn normalize_candidate(
    field: &Field,
    variable: &str,
    left_poly: &TowerPoly,
    right_poly: &TowerPoly,
    gcd_poly: &TowerPoly,
    left_term: &Term,
    right_term: &Term,
) -> Option<(Term, Term, Term)> {
    // Integer inputs: primitive unit-normal result times the GCD of contents.
    if let (Some(left_sparse), Some(right_sparse), Some(gcd_sparse)) = (
        SparsePoly::from_term(left_term),
        SparsePoly::from_term(right_term),
        SparsePoly::from_term(&strip_expand(&gcd_poly.to_term(field, variable))),
    ) && left_sparse.is_integer()
        && right_sparse.is_integer()
        && gcd_sparse.is_integer()
    {
        let left_content = left_sparse.integer_content()?;
        let right_content = right_sparse.integer_content()?;
        let content = gcd_u128(left_content, right_content);
        let content = i128::try_from(content).ok()?;
        let normalized = gcd_sparse
            .primitive_unit_integer()?
            .scale(Rat::from_int(content))?;
        let left_cofactor = left_sparse.divide_exact(&normalized)?;
        let right_cofactor = right_sparse.divide_exact(&normalized)?;
        return Some((
            normalized.to_term(),
            left_cofactor.to_term(),
            right_cofactor.to_term(),
        ));
    }

    // Rational or algebraic coefficients: the Euclidean algorithm already
    // produced a monic result.
    let (left_cofactor, left_remainder) = left_poly.divrem(gcd_poly, field)?;
    if !left_remainder.is_zero(field) {
        return None;
    }
    let (right_cofactor, right_remainder) = right_poly.divrem(gcd_poly, field)?;
    if !right_remainder.is_zero(field) {
        return None;
    }
    Some((
        gcd_poly.to_term(field, variable),
        left_cofactor.to_term(field, variable),
        right_cofactor.to_term(field, variable),
    ))
}

// ---------------------------------------------------------------------------
// Freezing non-algebraic objects
// ---------------------------------------------------------------------------

struct Freezer {
    originals: Vec<(String, Term)>,
    used_names: BTreeSet<String>,
}

impl Freezer {
    fn new(terms: &[&Term]) -> Self {
        let mut used_names = BTreeSet::new();
        for term in terms {
            used_names.extend(free_variables(term));
        }
        Self {
            originals: Vec::new(),
            used_names,
        }
    }

    fn fresh_name(&mut self) -> String {
        let mut index = 0usize;
        loop {
            let name = format!("_F{index}");
            if self.used_names.insert(name.clone()) {
                return name;
            }
            index += 1;
        }
    }

    fn freeze(&mut self, term: &Term) -> Term {
        match term {
            Term::Var(_) | Term::Num(_) => term.clone(),
            Term::Const(_) => self.freeze_opaque(term),
            Term::Op(op, args) => Term::Op(
                *op,
                args.iter().map(|arg| self.freeze(arg)).collect(),
            ),
            Term::Call(name, args) if name == "RootOf" || name == "sqrt" => Term::Call(
                name.clone(),
                args.iter().map(|arg| self.freeze(arg)).collect(),
            ),
            Term::Call(name, args) if name == "Power" || name == "&^" => Term::Call(
                name.clone(),
                args.iter().map(|arg| self.freeze(arg)).collect(),
            ),
            Term::Call(_, _) => {
                if collapse(term).ok().flatten().is_some() {
                    term.clone()
                } else {
                    self.freeze_opaque(term)
                }
            }
        }
    }

    fn freeze_opaque(&mut self, term: &Term) -> Term {
        if let Some((name, _)) = self
            .originals
            .iter()
            .find(|(_, original)| original == term)
        {
            return Term::Var(name.clone());
        }
        let name = self.fresh_name();
        self.originals.push((name.clone(), term.clone()));
        Term::Var(name)
    }

    fn restore(&self, term: &Term) -> Term {
        match term {
            Term::Var(name) => self
                .originals
                .iter()
                .find(|(candidate, _)| candidate == name)
                .map_or_else(|| term.clone(), |(_, original)| original.clone()),
            Term::Op(op, args) => Term::Op(
                *op,
                args.iter().map(|arg| self.restore(arg)).collect(),
            ),
            Term::Call(name, args) => Term::Call(
                name.clone(),
                args.iter().map(|arg| self.restore(arg)).collect(),
            ),
            _ => term.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Variable classification and polynomial checks
// ---------------------------------------------------------------------------

fn polynomial_variables(terms: &[&Term]) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    for term in terms {
        all.extend(free_variables(term));
    }
    let mut algebraic = BTreeSet::new();
    let mut bound = BTreeSet::new();
    for term in terms {
        collect_algebraic_names(term, &mut algebraic);
        collect_bound_root_vars(term, &mut bound);
    }
    all.retain(|name| !algebraic.contains(name) && !bound.contains(name));
    all
}

fn collect_algebraic_names(term: &Term, out: &mut BTreeSet<String>) {
    match term {
        Term::Call(name, _) if name == "RootOf" => {
            if let Some((modulus, variable)) = as_root_of(term) {
                for name in free_variables(&modulus) {
                    if name != variable {
                        out.insert(name);
                    }
                }
            }
        }
        Term::Call(name, _) if name == "sqrt" => {
            out.extend(free_variables(term));
        }
        Term::Op(OpKind::Pow, args) if is_half_power(args) => {
            out.extend(free_variables(term));
        }
        Term::Call(name, args)
            if (name == "Power" || name == "&^") && args.len() == 2 && is_half_power(args) =>
        {
            out.extend(free_variables(term));
        }
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                collect_algebraic_names(arg, out);
            }
        }
        _ => {}
    }
}

fn collect_bound_root_vars(term: &Term, out: &mut BTreeSet<String>) {
    match term {
        Term::Call(name, _) if name == "RootOf" => {
            if let Some((modulus, variable)) = as_root_of(term) {
                out.insert(variable);
                collect_bound_root_vars(&modulus, out);
            }
        }
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                collect_bound_root_vars(arg, out);
            }
        }
        _ => {}
    }
}

fn is_polynomial(term: &Term, poly_vars: &BTreeSet<String>) -> bool {
    match term {
        Term::Num(_) | Term::Var(_) | Term::Const(_) => true,
        Term::Op(OpKind::Add | OpKind::Sub | OpKind::Mul, args) => args
            .iter()
            .all(|arg| is_polynomial(arg, poly_vars)),
        Term::Op(OpKind::Neg, args) => args.iter().all(|arg| is_polynomial(arg, poly_vars)),
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let denominator_is_coefficient = free_variables(&args[1])
                .iter()
                .all(|name| !poly_vars.contains(name));
            denominator_is_coefficient && is_polynomial(&args[0], poly_vars)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            polynomial_power_is_valid(&args[0], &args[1], poly_vars)
        }
        Term::Call(name, _) if name == "RootOf" || name == "sqrt" => true,
        Term::Call(name, args)
            if (name == "Power" || name == "&^") && args.len() == 2 =>
        {
            polynomial_power_is_valid(&args[0], &args[1], poly_vars)
        }
        Term::Call(_, _) => true,
        Term::Op(_, args) => args.iter().all(|arg| is_polynomial(arg, poly_vars)),
    }
}

fn polynomial_power_is_valid(
    base: &Term,
    exponent: &Term,
    poly_vars: &BTreeSet<String>,
) -> bool {
    match collapse(exponent).ok().flatten() {
        Some(Value::Exact(value)) if value.den == 1 && value.num >= 0 => {
            is_polynomial(base, poly_vars)
        }
        Some(Value::Exact(_)) => !mentions_polynomial_variable(base, poly_vars),
        _ => !mentions_polynomial_variable(base, poly_vars),
    }
}

fn mentions_polynomial_variable(term: &Term, poly_vars: &BTreeSet<String>) -> bool {
    free_variables(term)
        .iter()
        .any(|name| poly_vars.contains(name))
}

// ---------------------------------------------------------------------------
// Algebraic generators
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum GeneratorKind {
    /// `sqrt(p)` for a prime `p` coming from a numeric radical.
    NumericPrime(u64),
    /// `sqrt(radicand)` for a symbolic radicand.
    Pure { radicand: Term },
    /// A quadratic `RootOf(modulus)`, canonicalised to the root variable `_Z`.
    RootOf { modulus: Term },
}

#[derive(Clone, Debug)]
struct GeneratorDesc {
    key: String,
    kind: GeneratorKind,
}

fn collect_generators(term: &Term, out: &mut Vec<GeneratorDesc>) {
    match term {
        Term::Num(Value::Radical(algebraic)) if !algebraic.is_rational() => {
            add_numeric_radical(*algebraic, out);
        }
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            if let Some(Value::Radical(algebraic)) = collapse(term).ok().flatten() {
                add_numeric_radical(algebraic, out);
                return;
            }
            collect_generators(&args[0], out);
            add_pure(&args[0], out);
        }
        Term::Op(OpKind::Pow, args) if is_half_power(args) => {
            if let Some(Value::Radical(algebraic)) = collapse(term).ok().flatten() {
                add_numeric_radical(algebraic, out);
                return;
            }
            collect_generators(&args[0], out);
            add_pure(&args[0], out);
        }
        Term::Call(name, args)
            if (name == "Power" || name == "&^") && args.len() == 2 && is_half_power(args) =>
        {
            if let Some(Value::Radical(algebraic)) = collapse(term).ok().flatten() {
                add_numeric_radical(algebraic, out);
                return;
            }
            collect_generators(&args[0], out);
            add_pure(&args[0], out);
        }
        Term::Call(name, _) if name == "RootOf" => {
            if let Some((modulus, variable)) = as_root_of(term) {
                collect_generators(&modulus, out);
                add_root_of(&modulus, &variable, out);
            }
        }
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                collect_generators(arg, out);
            }
        }
        _ => {}
    }
}

fn add_numeric_radical(algebraic: Algebraic, out: &mut Vec<GeneratorDesc>) {
    for (prime, exponent) in factor_primes(algebraic.radicand()) {
        if exponent % 2 == 1 {
            add_generator(
                GeneratorDesc {
                    key: format!("sqrt:{prime}"),
                    kind: GeneratorKind::NumericPrime(prime),
                },
                out,
            );
        }
    }
}

fn add_pure(radicand: &Term, out: &mut Vec<GeneratorDesc>) {
    let radicand = strip_expand(&clean(radicand));
    let key = format!("sqrt:{}", render(&radicand, 10));
    add_generator(
        GeneratorDesc {
            key,
            kind: GeneratorKind::Pure { radicand },
        },
        out,
    );
}

fn add_root_of(modulus: &Term, variable: &str, out: &mut Vec<GeneratorDesc>) {
    let modulus = strip_expand(&clean(&rename_variable(modulus, variable, "_Z")));
    let key = format!("RootOf:{}", render(&modulus, 10));
    add_generator(
        GeneratorDesc {
            key,
            kind: GeneratorKind::RootOf { modulus },
        },
        out,
    );
}

fn add_generator(generator: GeneratorDesc, out: &mut Vec<GeneratorDesc>) {
    if out.iter().all(|existing| existing.key != generator.key) {
        out.push(generator);
    }
}

/// Prime factorization of a `u64`. Large leftover factors are kept as one
/// generator, which is exact even when the factor is not prime.
fn factor_primes(mut value: u64) -> Vec<(u64, u32)> {
    let mut factors = Vec::new();
    if value <= 1 {
        return factors;
    }
    let mut prime = 2u64;
    while prime <= 1_000_000 && prime.saturating_mul(prime) <= value {
        let mut exponent = 0u32;
        while value % prime == 0 {
            value /= prime;
            exponent += 1;
        }
        if exponent > 0 {
            factors.push((prime, exponent));
        }
        prime = if prime == 2 { 3 } else { prime + 2 };
    }
    if value > 1 {
        factors.push((value, 1));
    }
    factors
}

fn as_pure_sqrt(term: &Term) -> Option<Term> {
    match term {
        Term::Call(name, args) if name == "sqrt" && args.len() == 1 => Some(args[0].clone()),
        Term::Op(OpKind::Pow, args) if args.len() == 2 && is_half_power(args) => {
            Some(args[0].clone())
        }
        Term::Call(name, args)
            if (name == "Power" || name == "&^") && args.len() == 2 && is_half_power(args) =>
        {
            Some(args[0].clone())
        }
        _ => None,
    }
}

fn as_root_of(term: &Term) -> Option<(Term, String)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "RootOf" || !matches!(args.len(), 1 | 2) {
        return None;
    }
    let modulus = args.first()?.clone();
    let variable = match args.as_slice() {
        [_, Term::Var(variable)] => variable.clone(),
        [_] => {
            let variables = free_variables(&modulus);
            if variables.iter().any(|name| name == "_Z") {
                "_Z".to_owned()
            } else {
                match variables.as_slice() {
                    [variable] => variable.clone(),
                    _ => return None,
                }
            }
        }
        _ => return None,
    };
    Some((modulus, variable))
}

fn rename_variable(term: &Term, from: &str, to: &str) -> Term {
    match term {
        Term::Var(name) if name == from => Term::Var(to.to_owned()),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter().map(|arg| rename_variable(arg, from, to)).collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter().map(|arg| rename_variable(arg, from, to)).collect(),
        ),
        _ => term.clone(),
    }
}

// ---------------------------------------------------------------------------
// Recursive quadratic tower field
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Elem {
    /// An element of the base field: an exact rational function of parameters.
    Scalar(Term),
    /// `a + b*r` at the current tower level.
    Pair(Box<Elem>, Box<Elem>),
}

impl Elem {
    fn zero(level: usize) -> Self {
        if level == 0 {
            Self::Scalar(num(0))
        } else {
            Self::Pair(
                Box::new(Self::zero(level - 1)),
                Box::new(Self::zero(level - 1)),
            )
        }
    }

    fn one(level: usize) -> Self {
        if level == 0 {
            Self::Scalar(num(1))
        } else {
            Self::Pair(
                Box::new(Self::one(level - 1)),
                Box::new(Self::zero(level - 1)),
            )
        }
    }

    fn generator(level: usize) -> Self {
        debug_assert!(level > 0);
        Self::Pair(
            Box::new(Self::zero(level - 1)),
            Box::new(Self::one(level - 1)),
        )
    }

    fn scalar_at(level: usize, term: Term) -> Self {
        Self::Scalar(clean(&term)).lift(0, level)
    }

    fn lift(self, from: usize, to: usize) -> Self {
        if from >= to {
            self
        } else {
            Self::Pair(
                Box::new(self.lift(from, to - 1)),
                Box::new(Self::zero(to - 1)),
            )
        }
    }
}

#[derive(Clone, Debug)]
struct Level {
    kind: GeneratorKind,
    /// The relation `r^2 = u + v*r` in the previous field.
    u: Elem,
    v: Elem,
}

#[derive(Clone, Debug)]
struct Field {
    levels: Vec<Level>,
}

impl Field {
    fn build(generators: Vec<GeneratorDesc>) -> Option<Self> {
        let mut field = Self { levels: Vec::new() };
        for generator in generators {
            let level = field.levels.len();
            let (u, v) = match &generator.kind {
                GeneratorKind::NumericPrime(prime) => (
                    Elem::scalar_at(level, Term::Num(Value::from_int(i128::from(*prime)))),
                    Elem::zero(level),
                ),
                GeneratorKind::Pure { radicand } => (
                    field.from_term(radicand, level)?,
                    Elem::zero(level),
                ),
                GeneratorKind::RootOf { modulus } => {
                    let polynomial = TowerPoly::from_term(&field, modulus, "_Z", level)?;
                    let coefficients = polynomial.coefficients;
                    if coefficients.len() != 3 {
                        return None;
                    }
                    let constant = coefficients[0].clone();
                    let linear = coefficients[1].clone();
                    let quadratic = coefficients[2].clone();
                    let inverse = field.inv(&quadratic, level)?;
                    let u = field.neg(&field.mul(&constant, &inverse, level)?);
                    let v = field.neg(&field.mul(&linear, &inverse, level)?);
                    (u, v)
                }
            };
            field.levels.push(Level {
                kind: generator.kind,
                u,
                v,
            });
        }
        Some(field)
    }

    fn find_generator(&self, term: &Term) -> Option<usize> {
        self.levels
            .iter()
            .position(|level| match &level.kind {
                GeneratorKind::NumericPrime(prime) => as_pure_sqrt(term)
                    .and_then(|radicand| collapse(&radicand).ok().flatten())
                    .is_some_and(|value| {
                        matches!(value, Value::Exact(r) if r.den == 1 && r.num == i128::from(*prime))
                    }),
                GeneratorKind::Pure { radicand } => as_pure_sqrt(term)
                    .is_some_and(|candidate| terms_equal(&clean(&candidate), radicand)),
                GeneratorKind::RootOf { modulus } => as_root_of(term).is_some_and(
                    |(candidate, variable)| {
                        terms_equal(
                            &clean(&rename_variable(&candidate, &variable, "_Z")),
                            modulus,
                        )
                    },
                ),
            })
    }

    fn find_numeric_prime(&self, prime: u64) -> Option<usize> {
        self.levels.iter().position(|level| {
            matches!(level.kind, GeneratorKind::NumericPrime(candidate) if candidate == prime)
        })
    }

    fn add(&self, left: &Elem, right: &Elem, level: usize) -> Elem {
        if level == 0 {
            return match (left, right) {
                (Elem::Scalar(left), Elem::Scalar(right)) => {
                    Elem::Scalar(add_terms(left.clone(), right.clone()))
                }
                _ => Elem::zero(0),
            };
        }
        match (left, right) {
            (Elem::Pair(left_a, left_b), Elem::Pair(right_a, right_b)) => Elem::Pair(
                Box::new(self.add(left_a, right_a, level - 1)),
                Box::new(self.add(left_b, right_b, level - 1)),
            ),
            _ => Elem::zero(level),
        }
    }

    fn neg(&self, value: &Elem) -> Elem {
        match value {
            Elem::Scalar(term) => Elem::Scalar(neg_term(term.clone())),
            Elem::Pair(a, b) => Elem::Pair(Box::new(self.neg(a)), Box::new(self.neg(b))),
        }
    }

    fn sub(&self, left: &Elem, right: &Elem, level: usize) -> Elem {
        self.add(left, &self.neg(right), level)
    }

    fn mul(&self, left: &Elem, right: &Elem, level: usize) -> Option<Elem> {
        if level == 0 {
            let (Elem::Scalar(left), Elem::Scalar(right)) = (left, right) else {
                return None;
            };
            return Some(Elem::Scalar(mul_terms(left.clone(), right.clone())));
        }
        let (Elem::Pair(left_a, left_b), Elem::Pair(right_a, right_b)) = (left, right) else {
            return None;
        };
        let relation = &self.levels[level - 1];
        let constant_product = self.mul(left_a, right_a, level - 1)?;
        let root_product = self.mul(left_b, right_b, level - 1)?;
        let u_part = self.mul(&root_product, &relation.u, level - 1)?;
        let constant = self.add(&constant_product, &u_part, level - 1);
        let cross_one = self.mul(left_a, right_b, level - 1)?;
        let cross_two = self.mul(left_b, right_a, level - 1)?;
        let v_part = self.mul(&root_product, &relation.v, level - 1)?;
        let linear = self.add(
            &self.add(&cross_one, &cross_two, level - 1),
            &v_part,
            level - 1,
        );
        Some(Elem::Pair(Box::new(constant), Box::new(linear)))
    }

    fn inv(&self, value: &Elem, level: usize) -> Option<Elem> {
        if self.is_zero(value, level) {
            return None;
        }
        if level == 0 {
            let Elem::Scalar(term) = value else {
                return None;
            };
            return Some(Elem::Scalar(div_terms(num(1), term.clone())));
        }
        let Elem::Pair(a, b) = value else {
            return None;
        };
        let relation = &self.levels[level - 1];
        let a_squared = self.mul(a, a, level - 1)?;
        let ab = self.mul(a, b, level - 1)?;
        let abv = self.mul(&ab, &relation.v, level - 1)?;
        let b_squared = self.mul(b, b, level - 1)?;
        let b_squared_u = self.mul(&b_squared, &relation.u, level - 1)?;
        let determinant = self.sub(&self.add(&a_squared, &abv, level - 1), &b_squared_u, level - 1);
        if self.is_zero(&determinant, level - 1) {
            return None;
        }
        let bv = self.mul(b, &relation.v, level - 1)?;
        let numerator = self.add(a, &bv, level - 1);
        let constant = self.mul(&numerator, &self.inv(&determinant, level - 1)?, level - 1)?;
        let linear = self.mul(&self.neg(b), &self.inv(&determinant, level - 1)?, level - 1)?;
        Some(Elem::Pair(Box::new(constant), Box::new(linear)))
    }

    fn is_zero(&self, value: &Elem, level: usize) -> bool {
        if level == 0 {
            return matches!(value, Elem::Scalar(term) if is_zero_term(term));
        }
        match value {
            Elem::Pair(a, b) => self.is_zero(a, level - 1) && self.is_zero(b, level - 1),
            Elem::Scalar(term) => is_zero_term(term),
        }
    }

    fn from_term(&self, term: &Term, level: usize) -> Option<Elem> {
        if level == 0 {
            if self.mentions_generator(term) {
                return None;
            }
            return Some(Elem::Scalar(clean(term)));
        }

        if let Ok(Some(value)) = collapse(term) {
            match value {
                Value::Exact(rational) => {
                    return Some(Elem::scalar_at(level, Term::Num(Value::Exact(rational))));
                }
                Value::Radical(algebraic) => return self.from_radical(algebraic, level),
                _ => return None,
            }
        }

        if let Some(index) = self.find_generator(term) {
            let generator_level = index + 1;
            if generator_level > level {
                return None;
            }
            return Some(Elem::generator(generator_level).lift(generator_level, level));
        }

        match term {
            Term::Op(OpKind::Add, args) => {
                let mut sum = Elem::zero(level);
                for arg in args {
                    sum = self.add(&sum, &self.from_term(arg, level)?, level);
                }
                Some(sum)
            }
            Term::Op(OpKind::Sub, args) => {
                let mut iterator = args.iter();
                let mut difference = self.from_term(iterator.next()?, level)?;
                for arg in iterator {
                    difference = self.sub(&difference, &self.from_term(arg, level)?, level);
                }
                Some(difference)
            }
            Term::Op(OpKind::Neg, args) => Some(self.neg(&self.from_term(args.first()?, level)?)),
            Term::Op(OpKind::Mul, args) => {
                let mut product = Elem::one(level);
                for arg in args {
                    product = self.mul(&product, &self.from_term(arg, level)?, level)?;
                }
                Some(product)
            }
            Term::Op(OpKind::Div, args) if args.len() == 2 => {
                let numerator = self.from_term(&args[0], level)?;
                let denominator = self.from_term(&args[1], level)?;
                self.mul(&numerator, &self.inv(&denominator, level)?, level)
            }
            Term::Op(OpKind::Pow, args) if args.len() == 2 => {
                let base = self.from_term(&args[0], level)?;
                self.power(base, &args[1], level)
            }
            Term::Call(name, args)
                if (name == "Power" || name == "&^") && args.len() == 2 =>
            {
                let base = self.from_term(&args[0], level)?;
                self.power(base, &args[1], level)
            }
            _ => {
                if self.mentions_generator(term) {
                    None
                } else {
                    Some(Elem::Scalar(clean(term)).lift(0, level))
                }
            }
        }
    }

    fn power(&self, base: Elem, exponent: &Term, level: usize) -> Option<Elem> {
        let exponent = integer_exponent(exponent)?;
        if exponent == 0 {
            return Some(Elem::one(level));
        }
        let negative = exponent < 0;
        let mut power = u32::try_from(exponent.unsigned_abs()).ok()?;
        if power > 1024 {
            return None;
        }
        let mut accumulator = Elem::one(level);
        let mut square = base;
        while power > 0 {
            if power & 1 == 1 {
                accumulator = self.mul(&accumulator, &square, level)?;
            }
            power >>= 1;
            if power > 0 {
                square = self.mul(&square, &square, level)?;
            }
        }
        if negative {
            self.inv(&accumulator, level)
        } else {
            Some(accumulator)
        }
    }

    fn from_radical(&self, algebraic: Algebraic, level: usize) -> Option<Elem> {
        let rational = Elem::scalar_at(
            level,
            Term::Num(Value::Exact(algebraic.rational_part())),
        );
        if algebraic.is_rational() {
            return Some(rational);
        }
        let mut coefficient = algebraic.surd_coefficient();
        let mut product = Elem::one(level);
        for (prime, exponent) in factor_primes(algebraic.radicand()) {
            for _ in 0..(exponent / 2) {
                coefficient = coefficient.mul(Rat::from_int(i128::from(prime)))?;
            }
            if exponent % 2 == 1 {
                let index = self.find_numeric_prime(prime)?;
                let generator = Elem::generator(index + 1).lift(index + 1, level);
                product = self.mul(&product, &generator, level)?;
            }
        }
        let coefficient = Elem::scalar_at(level, Term::Num(Value::Exact(coefficient)));
        product = self.mul(&product, &coefficient, level)?;
        Some(self.add(&rational, &product, level))
    }

    fn mentions_generator(&self, term: &Term) -> bool {
        if self.find_generator(term).is_some() {
            return true;
        }
        if let Ok(Some(Value::Radical(algebraic))) = collapse(term)
            && !algebraic.is_rational()
        {
            return true;
        }
        match term {
            Term::Op(_, args) | Term::Call(_, args) => {
                args.iter().any(|arg| self.mentions_generator(arg))
            }
            _ => false,
        }
    }

    fn generator_term(&self, index: usize) -> Term {
        match &self.levels[index].kind {
            GeneratorKind::NumericPrime(prime) => {
                Term::Call("sqrt".to_owned(), vec![Term::Num(Value::from_int(i128::from(*prime)))])
            }
            GeneratorKind::Pure { radicand } => {
                Term::Call("sqrt".to_owned(), vec![radicand.clone()])
            }
            GeneratorKind::RootOf { modulus } => {
                Term::Call("RootOf".to_owned(), vec![modulus.clone()])
            }
        }
    }

    fn to_term(&self, value: &Elem, level: usize) -> Term {
        if level == 0 {
            return match value {
                Elem::Scalar(term) => term.clone(),
                Elem::Pair(a, _) => self.to_term(a, 0),
            };
        }
        match value {
            Elem::Scalar(term) => term.clone(),
            Elem::Pair(a, b) => {
                if self.is_zero(b, level - 1) {
                    return self.to_term(a, level - 1);
                }
                let constant = self.to_term(a, level - 1);
                let coefficient = self.to_term(b, level - 1);
                let generator = self.generator_term(level - 1);
                let linear = self.linear_term(&coefficient, &generator, level - 1);
                if self.is_zero(a, level - 1) {
                    linear
                } else {
                    add_terms(constant, linear)
                }
            }
        }
    }

    /// Renders `coefficient * r`. For a symbolic square root `r^2 = u`, a
    /// coefficient such as `-1/x` is written as `-1/sqrt(x)` when the rewrite
    /// is simpler, matching Maple's output for `gcd(y^2-1/x, y-1/sqrt(x))`.
    fn linear_term(&self, coefficient: &Term, generator: &Term, level: usize) -> Term {
        if let GeneratorKind::Pure { radicand } = &self.levels[level].kind
            && !free_variables(radicand).is_empty()
        {
            let u = self.to_term(&self.levels[level].u, level);
            let rewritten = clean(&Term::Op(
                OpKind::Mul,
                vec![coefficient.clone(), u],
            ));
            if !is_zero_term(&rewritten) && complexity(&rewritten) < complexity(coefficient) {
                return div_terms(rewritten, generator.clone());
            }
        }
        mul_terms(coefficient.clone(), generator.clone())
    }
}

// ---------------------------------------------------------------------------
// Dense univariate polynomials over the tower field
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct TowerPoly {
    coefficients: Vec<Elem>,
    level: usize,
}

impl TowerPoly {
    fn zero(level: usize) -> Self {
        Self {
            coefficients: Vec::new(),
            level,
        }
    }

    fn constant(value: Elem, level: usize) -> Self {
        Self {
            coefficients: vec![value],
            level,
        }
    }

    fn variable(level: usize) -> Self {
        Self {
            coefficients: vec![Elem::zero(level), Elem::one(level)],
            level,
        }
    }

    fn new(field: &Field, mut coefficients: Vec<Elem>, level: usize) -> Self {
        while coefficients
            .last()
            .is_some_and(|coefficient| field.is_zero(coefficient, level))
        {
            coefficients.pop();
        }
        Self {
            coefficients,
            level,
        }
    }

    fn is_zero(&self, field: &Field) -> bool {
        self.coefficients
            .iter()
            .all(|coefficient| field.is_zero(coefficient, self.level))
    }

    fn degree(&self) -> Option<u32> {
        u32::try_from(self.coefficients.len().checked_sub(1)?).ok()
    }

    fn leading(&self) -> Option<&Elem> {
        self.coefficients.last()
    }

    fn from_term(field: &Field, term: &Term, variable: &str, level: usize) -> Option<Self> {
        if !mentions_variable(term, variable) {
            return Some(Self::constant(field.from_term(term, level)?, level));
        }
        match term {
            Term::Var(name) if name == variable => Some(Self::variable(level)),
            Term::Op(OpKind::Add, args) => {
                let mut sum = Self::zero(level);
                for arg in args {
                    sum = sum.add(&Self::from_term(field, arg, variable, level)?, field);
                }
                Some(sum)
            }
            Term::Op(OpKind::Sub, args) => {
                let mut iterator = args.iter();
                let mut difference = Self::from_term(field, iterator.next()?, variable, level)?;
                for arg in iterator {
                    difference = difference.sub(
                        &Self::from_term(field, arg, variable, level)?,
                        field,
                    );
                }
                Some(difference)
            }
            Term::Op(OpKind::Neg, args) => Some(
                Self::from_term(field, args.first()?, variable, level)?.neg(field),
            ),
            Term::Op(OpKind::Mul, args) => {
                let mut product = Self::constant(Elem::one(level), level);
                for arg in args {
                    product = product.mul(
                        &Self::from_term(field, arg, variable, level)?,
                        field,
                    )?;
                }
                Some(product)
            }
            Term::Op(OpKind::Div, args) if args.len() == 2 => {
                if mentions_variable(&args[1], variable) {
                    return None;
                }
                let numerator = Self::from_term(field, &args[0], variable, level)?;
                let denominator = field.from_term(&args[1], level)?;
                let inverse = field.inv(&denominator, level)?;
                numerator.scale(&inverse, field)
            }
            Term::Op(OpKind::Pow, args) if args.len() == 2 => {
                let exponent = integer_exponent(&args[1])?;
                if exponent < 0 {
                    return None;
                }
                let exponent = u32::try_from(exponent).ok()?;
                Self::from_term(field, &args[0], variable, level)?.pow(exponent, field)
            }
            Term::Call(name, args)
                if (name == "Power" || name == "&^") && args.len() == 2 =>
            {
                let exponent = integer_exponent(&args[1])?;
                if exponent < 0 {
                    return None;
                }
                let exponent = u32::try_from(exponent).ok()?;
                Self::from_term(field, &args[0], variable, level)?.pow(exponent, field)
            }
            _ => None,
        }
    }

    fn add(&self, other: &Self, field: &Field) -> Self {
        let length = self.coefficients.len().max(other.coefficients.len());
        let mut coefficients = Vec::with_capacity(length);
        for index in 0..length {
            let left = self
                .coefficients
                .get(index)
                .cloned()
                .unwrap_or_else(|| Elem::zero(self.level));
            let right = other
                .coefficients
                .get(index)
                .cloned()
                .unwrap_or_else(|| Elem::zero(self.level));
            coefficients.push(field.add(&left, &right, self.level));
        }
        Self::new(field, coefficients, self.level)
    }

    fn sub(&self, other: &Self, field: &Field) -> Self {
        self.add(&other.neg(field), field)
    }

    fn neg(&self, field: &Field) -> Self {
        Self::new(
            field,
            self.coefficients
                .iter()
                .map(|coefficient| field.neg(coefficient))
                .collect(),
            self.level,
        )
    }

    fn scale(&self, factor: &Elem, field: &Field) -> Option<Self> {
        let mut coefficients = Vec::with_capacity(self.coefficients.len());
        for coefficient in &self.coefficients {
            coefficients.push(field.mul(coefficient, factor, self.level)?);
        }
        Some(Self::new(field, coefficients, self.level))
    }

    fn mul(&self, other: &Self, field: &Field) -> Option<Self> {
        if self.is_zero(field) || other.is_zero(field) {
            return Some(Self::zero(self.level));
        }
        let mut coefficients =
            vec![Elem::zero(self.level); self.coefficients.len() + other.coefficients.len() - 1];
        for (left_index, left) in self.coefficients.iter().enumerate() {
            for (right_index, right) in other.coefficients.iter().enumerate() {
                let product = field.mul(left, right, self.level)?;
                coefficients[left_index + right_index] =
                    field.add(&coefficients[left_index + right_index], &product, self.level);
            }
        }
        Some(Self::new(field, coefficients, self.level))
    }

    fn pow(&self, mut exponent: u32, field: &Field) -> Option<Self> {
        if exponent > 1024 {
            return None;
        }
        let mut accumulator = Self::constant(Elem::one(self.level), self.level);
        let mut square = self.clone();
        while exponent > 0 {
            if exponent & 1 == 1 {
                accumulator = accumulator.mul(&square, field)?;
            }
            exponent >>= 1;
            if exponent > 0 {
                square = square.mul(&square, field)?;
            }
        }
        Some(accumulator)
    }

    fn divrem(&self, divisor: &Self, field: &Field) -> Option<(Self, Self)> {
        let divisor_degree = divisor.degree()?;
        let leading_inverse = field.inv(divisor.leading()?, self.level)?;
        let mut remainder = self.clone();
        let mut quotient = vec![
            Elem::zero(self.level);
            self.degree()
                .unwrap_or(0)
                .saturating_sub(divisor_degree) as usize
                + 1
        ];
        let mut steps = 0usize;
        while let Some(remainder_degree) = remainder.degree() {
            if remainder_degree < divisor_degree {
                break;
            }
            steps += 1;
            if steps > 4096 {
                return None;
            }
            let shift = (remainder_degree - divisor_degree) as usize;
            let coefficient = field.mul(
                remainder.coefficients.get(remainder_degree as usize)?,
                &leading_inverse,
                self.level,
            )?;
            quotient[shift] = field.add(&quotient[shift], &coefficient, self.level);
            for (index, divisor_coefficient) in divisor.coefficients.iter().enumerate() {
                let product = field.mul(&coefficient, divisor_coefficient, self.level)?;
                let target = index + shift;
                if target < remainder.coefficients.len() {
                    remainder.coefficients[target] = field.sub(
                        &remainder.coefficients[target],
                        &product,
                        self.level,
                    );
                }
            }
            remainder = Self::new(field, remainder.coefficients, self.level);
        }
        Some((Self::new(field, quotient, self.level), remainder))
    }

    fn gcd(left: &Self, right: &Self, field: &Field) -> Option<Self> {
        let mut left = left.clone();
        let mut right = right.clone();
        let mut steps = 0usize;
        while !right.is_zero(field) {
            steps += 1;
            if steps > 4096 {
                return None;
            }
            let (_, remainder) = left.divrem(&right, field)?;
            left = right;
            right = remainder;
        }
        left.monic(field)
    }

    fn monic(&self, field: &Field) -> Option<Self> {
        if self.is_zero(field) {
            return Some(Self::zero(self.level));
        }
        let inverse = field.inv(self.leading()?, self.level)?;
        self.scale(&inverse, field)
    }

    fn to_term(&self, field: &Field, variable: &str) -> Term {
        let mut out: Option<Term> = None;
        for (power, coefficient) in self.coefficients.iter().enumerate().rev() {
            if field.is_zero(coefficient, self.level) {
                continue;
            }
            let coefficient = field.to_term(coefficient, self.level);
            let piece = if power == 0 {
                coefficient
            } else {
                mul_terms(coefficient, power_term(variable, power as u32))
            };
            out = Some(match out {
                None => piece,
                Some(previous) => output_add(previous, piece),
            });
        }
        out.unwrap_or_else(|| num(0))
    }
}

// ---------------------------------------------------------------------------
// Term helpers
// ---------------------------------------------------------------------------

fn numeric_term(term: &Term) -> bool {
    collapse(term).ok().flatten().is_some()
}

fn is_half_power(args: &[Term]) -> bool {
    let [_, exponent] = args else {
        return false;
    };
    matches!(
        collapse(exponent).ok().flatten(),
        Some(Value::Exact(value)) if value.num == 1 && value.den == 2
    )
}

fn integer_exponent(term: &Term) -> Option<i128> {
    let Value::Exact(value) = collapse(term).ok().flatten()? else {
        return None;
    };
    if value.den != 1 {
        return None;
    }
    Some(value.num)
}

fn mentions_variable(term: &Term, variable: &str) -> bool {
    match term {
        Term::Var(name) => name == variable,
        Term::Call(name, _) if name == "RootOf" || name == "sqrt" => false,
        Term::Op(OpKind::Pow, args) if is_half_power(args) => false,
        Term::Call(name, args)
            if (name == "Power" || name == "&^") && args.len() == 2 && is_half_power(args) =>
        {
            false
        }
        Term::Op(_, args) | Term::Call(_, args) => {
            args.iter().any(|arg| mentions_variable(arg, variable))
        }
        _ => false,
    }
}

fn terms_equal(left: &Term, right: &Term) -> bool {
    left == right || render(&clean(left), 10) == render(&clean(right), 10)
}

fn clean(term: &Term) -> Term {
    identity::simplify(&normal::normal(term))
}

fn add_terms(left: Term, right: Term) -> Term {
    clean(&Term::Op(OpKind::Add, vec![left, right]))
}

/// Combines output pieces without putting them over a common denominator.
/// `normal` would rewrite `y - 1/sqrt(x)` as `(y*sqrt(x)-1)/sqrt(x)`; Maple
/// keeps the first form for a GCD result.
fn output_add(left: Term, right: Term) -> Term {
    let combined = match negated_form(&right) {
        Some(positive) => Term::Op(OpKind::Sub, vec![left, positive]),
        None => Term::Op(OpKind::Add, vec![left, right]),
    };
    identity::simplify(&combined)
}

/// The positive counterpart of a syntactically negative term, or `None` when
/// the sign is not visible in the structure.
fn negated_form(term: &Term) -> Option<Term> {
    if let Some(inner) = crate::symbolic::expand::expanded(term) {
        return negated_form(inner);
    }
    match term {
        Term::Num(Value::Exact(value)) if value.num < 0 => {
            Some(Term::Num(Value::Exact(value.neg()?)))
        }
        Term::Num(Value::Float(value)) if *value < 0.0 => {
            Some(Term::Num(Value::Float(-value)))
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => Some(args[0].clone()),
        Term::Op(OpKind::Div, args) if args.len() == 2 => Some(Term::Op(
            OpKind::Div,
            vec![negated_form(&args[0])?, args[1].clone()],
        )),
        Term::Op(OpKind::Mul, args) => {
            for (index, arg) in args.iter().enumerate() {
                if let Some(positive) = negated_form(arg) {
                    let mut factors = args.clone();
                    if is_one(&positive) {
                        factors.remove(index);
                    } else {
                        factors[index] = positive;
                    }
                    return match factors.len() {
                        0 => Some(num(1)),
                        1 => factors.pop(),
                        _ => Some(Term::Op(OpKind::Mul, factors)),
                    };
                }
            }
            None
        }
        _ => None,
    }
}

fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if *value == Rat::from_int(1))
}

/// Maple prints a GCD result in its expansion order (`x^2+x*y+y^2`, and
/// `y-1/sqrt(x)` rather than `-1/sqrt(x)+y`), which the `expand` marker gives
/// the printer. A result carrying a `RootOf` keeps the engine's order so
/// `sin(x)-RootOf(_Z^2-2)` reads with the frozen object first.
fn format_result(term: Term) -> Term {
    if is_sum(&term) {
        if contains_root_of(&term) {
            // Print a `RootOf` sum in the order the algorithm built it, so
            // `sin(x)-RootOf(_Z^2-2)` keeps the frozen object first instead of
            // the printer's `-RootOf(_Z^2-2)+sin(x)`.
            return Term::Call(
                crate::symbolic::simplify_options::HOLD.to_owned(),
                vec![term],
            );
        }
        return crate::symbolic::expand::expand(&term);
    }
    term
}

fn is_sum(term: &Term) -> bool {
    matches!(term, Term::Op(OpKind::Add | OpKind::Sub, _))
}

fn contains_root_of(term: &Term) -> bool {
    match term {
        Term::Call(name, args) => {
            name == "RootOf" || args.iter().any(contains_root_of)
        }
        Term::Op(_, args) => args.iter().any(contains_root_of),
        _ => false,
    }
}

/// Removes the `expand(...)` markers that [`clean`] leaves behind, so a term
/// can be read back into [`SparsePoly`].
fn strip_expand(term: &Term) -> Term {
    match term {
        Term::Call(name, args)
            if name == crate::symbolic::expand::NAME && args.len() == 1 =>
        {
            strip_expand(&args[0])
        }
        Term::Op(op, args) => Term::Op(*op, args.iter().map(strip_expand).collect()),
        Term::Call(name, args) => {
            Term::Call(name.clone(), args.iter().map(strip_expand).collect())
        }
        _ => term.clone(),
    }
}

fn mul_terms(left: Term, right: Term) -> Term {
    clean(&Term::Op(OpKind::Mul, vec![left, right]))
}

fn div_terms(left: Term, right: Term) -> Term {
    clean(&Term::Op(OpKind::Div, vec![left, right]))
}

fn neg_term(term: Term) -> Term {
    clean(&Term::Op(OpKind::Neg, vec![term]))
}

fn power_term(variable: &str, power: u32) -> Term {
    let base = Term::Var(variable.to_owned());
    if power == 1 {
        base
    } else {
        Term::Op(OpKind::Pow, vec![base, num(i128::from(power))])
    }
}

fn num(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

fn is_zero_term(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 0)
}

fn complexity(term: &Term) -> usize {
    match term {
        Term::Op(_, args) | Term::Call(_, args) => {
            1 + args.iter().map(complexity).sum::<usize>()
        }
        _ => 1,
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}
