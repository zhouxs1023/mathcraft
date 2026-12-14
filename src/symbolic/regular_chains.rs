//! Conservative `RegularChains` package support.
//!
//! The calculator has no full triangular-decomposition engine. This module
//! exposes the polynomial-ring and triangular-chain descriptor surface, plus
//! exact inspection/reduction helpers for chains that are already triangular.
//! Systems whose main variables are not distinct, and commands that need real
//! regular-chain arithmetic, stay unevaluated instead of guessing.

use std::collections::BTreeSet;

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::poly::SparsePoly;
use crate::symbolic::value::Value;

const MAX_REDUCTION_STEPS: usize = 256;

fn list_items(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" => Some(args),
        _ => None,
    }
}

fn polynomial(term: &Term) -> Option<SparsePoly> {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            let left = SparsePoly::from_term(&args[0])?;
            let right = SparsePoly::from_term(&args[1])?;
            left.sub(&right)
        }
        _ => SparsePoly::from_term(term),
    }
}

fn ring_variables(ring: Option<&Term>, polys: &[SparsePoly]) -> Option<Vec<String>> {
    if let Some(Term::Call(name, args)) = ring
        && name == "PolynomialRing"
    {
        let items = list_items(args.first()?)?;
        let variables = items
            .iter()
            .map(|term| match term {
                Term::Var(name) => Some(name.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        if variables.is_empty() {
            return None;
        }
        let unique: BTreeSet<_> = variables.iter().cloned().collect();
        if unique.len() != variables.len() {
            return None;
        }
        if polys.iter().any(|poly| {
            poly.variables()
                .iter()
                .any(|name| !unique.contains(name))
        }) {
            return None;
        }
        return Some(variables);
    }

    let mut variables = BTreeSet::new();
    for poly in polys {
        variables.extend(poly.variables());
    }
    Some(variables.into_iter().collect())
}

fn main_variable(poly: &SparsePoly, variables: &[String]) -> Option<(String, usize)> {
    let occurring = poly.variables();
    variables
        .iter()
        .enumerate()
        .filter(|(_, name)| occurring.contains(*name))
        .max_by_key(|(index, _)| *index)
        .map(|(index, name)| (name.clone(), index))
}

fn polynomial_and_variables(children: &[Term]) -> Option<(SparsePoly, Vec<String>)> {
    let (term, ring) = match children {
        [term] => (term, None),
        [term, ring, ..] => (term, Some(ring)),
        _ => return None,
    };
    let poly = polynomial(term)?;
    let variables = ring_variables(ring, std::slice::from_ref(&poly))?;
    Some((poly, variables))
}

fn leading_coefficient(poly: &SparsePoly, variable: &str) -> Option<SparsePoly> {
    let coefficients = poly.coefficients_in(variable)?;
    coefficients.last().cloned()
}

fn power_term(variable: &str, degree: u32) -> Term {
    if degree == 0 {
        return Term::Num(Value::from_int(1));
    }
    if degree == 1 {
        return Term::Var(variable.to_owned());
    }
    Term::Op(
        OpKind::Pow,
        vec![
            Term::Var(variable.to_owned()),
            Term::Num(Value::from_int(i128::from(degree))),
        ],
    )
}

fn reduce_by(poly: &SparsePoly, divisors: &[SparsePoly]) -> Option<SparsePoly> {
    let mut current = poly.clone();
    for _ in 0..MAX_REDUCTION_STEPS {
        let mut changed = false;
        for divisor in divisors {
            if divisor.is_zero() {
                return None;
            }
            let (_, remainder) = current.divrem(divisor)?;
            if remainder != current {
                current = remainder;
                changed = true;
            }
        }
        if !changed {
            return Some(current);
        }
    }
    None
}

fn chain_polynomials(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if name == "regular_chain" && args.len() == 1 => list_items(&args[0]),
        _ => None,
    }
}

/// `PolynomialRing([x, y, ...])` — an inert ring descriptor fixing the order.
pub fn polynomial_ring_command(children: &[Term]) -> Option<Term> {
    let [variables, ..] = children else { return None; };
    let items = list_items(variables)?;
    if items.is_empty()
        || !items
            .iter()
            .all(|term| matches!(term, Term::Var(_)))
    {
        return None;
    }
    let mut unique = BTreeSet::new();
    if !items.iter().all(|term| {
        let Term::Var(name) = term else { return false; };
        unique.insert(name.as_str())
    }) {
        return None;
    }
    Some(Term::Call(
        "PolynomialRing".to_owned(),
        vec![Term::Call("list".to_owned(), items.to_vec())],
    ))
}

/// `Triangularize([polys], R)` — one triangular chain when the system is
/// already triangular under the ring order; otherwise unevaluated.
pub fn triangularize_command(children: &[Term]) -> Option<Term> {
    let (system, ring) = match children {
        [system] => (system, None),
        [system, ring, ..] => (system, Some(ring)),
        _ => return None,
    };
    let items = list_items(system)?;
    if items.is_empty() {
        return None;
    }
    let polys = items
        .iter()
        .map(polynomial)
        .collect::<Option<Vec<_>>>()?;
    let variables = ring_variables(ring, &polys)?;
    let mut seen = BTreeSet::new();
    for poly in &polys {
        if poly.is_zero() || poly.is_constant() {
            return None;
        }
        let (main, _) = main_variable(poly, &variables)?;
        if !seen.insert(main) {
            return None;
        }
    }
    let chain = Term::Call(
        "regular_chain".to_owned(),
        vec![Term::Call("list".to_owned(), items.to_vec())],
    );
    Some(Term::Call("list".to_owned(), vec![chain]))
}

/// `Equations(rc, R)` — the equations of a triangular-chain descriptor.
pub fn equations_command(children: &[Term]) -> Option<Term> {
    let [chain, ..] = children else { return None; };
    Some(Term::Call(
        "list".to_owned(),
        chain_polynomials(chain)?.to_vec(),
    ))
}

/// `Inequations(rc, R)` — nonconstant initials of the chain equations.
pub fn inequations_command(children: &[Term]) -> Option<Term> {
    let [chain, ..] = children else { return None; };
    let equations = chain_polynomials(chain)?;
    let polys = equations
        .iter()
        .map(polynomial)
        .collect::<Option<Vec<_>>>()?;
    let variables = ring_variables(children.get(1), &polys)?;
    let mut inequations = Vec::new();
    for poly in &polys {
        let (main, _) = main_variable(poly, &variables)?;
        let initial = leading_coefficient(poly, &main)?;
        if !initial.is_constant() {
            inequations.push(initial.to_term());
        }
    }
    Some(Term::Call("list".to_owned(), inequations))
}

/// `MainVariable(p, R)` — the greatest variable of `p` in the ring order.
pub fn main_variable_command(children: &[Term]) -> Option<Term> {
    let (poly, variables) = polynomial_and_variables(children)?;
    if poly.is_zero() || poly.is_constant() {
        return None;
    }
    Some(Term::Var(main_variable(&poly, &variables)?.0))
}

/// `Initial(p, R)` — the leading coefficient in the main variable.
pub fn initial_command(children: &[Term]) -> Option<Term> {
    let (poly, variables) = polynomial_and_variables(children)?;
    if poly.is_zero() || poly.is_constant() {
        return None;
    }
    let (main, _) = main_variable(&poly, &variables)?;
    Some(leading_coefficient(&poly, &main)?.to_term())
}

/// `MainDegree(p, R)` — the degree of `p` in its main variable.
pub fn main_degree_command(children: &[Term]) -> Option<Term> {
    let (poly, variables) = polynomial_and_variables(children)?;
    if poly.is_zero() || poly.is_constant() {
        return None;
    }
    let (main, _) = main_variable(&poly, &variables)?;
    let degree = poly.coefficients_in(&main)?.len().checked_sub(1)?;
    Some(Term::Num(Value::from_int(i128::try_from(degree).ok()?)))
}

/// `Rank(p, R)` — `[mainVariable^mainDegree]`.
pub fn rank_command(children: &[Term]) -> Option<Term> {
    let (poly, variables) = polynomial_and_variables(children)?;
    if poly.is_zero() || poly.is_constant() {
        return None;
    }
    let (main, _) = main_variable(&poly, &variables)?;
    let degree = poly.coefficients_in(&main)?.len().checked_sub(1)?;
    Some(Term::Call(
        "list".to_owned(),
        vec![power_term(&main, u32::try_from(degree).ok()?)],
    ))
}

/// `Tail(p, R)` — every term except the leading one in the main variable.
pub fn tail_command(children: &[Term]) -> Option<Term> {
    let (poly, variables) = polynomial_and_variables(children)?;
    if poly.is_zero() || poly.is_constant() {
        return None;
    }
    let (main, _) = main_variable(&poly, &variables)?;
    let degree = u32::try_from(poly.coefficients_in(&main)?.len().checked_sub(1)?).ok()?;
    let initial = leading_coefficient(&poly, &main)?;
    let leading = initial.mul(&SparsePoly::variable(&main).pow(degree)?)?;
    Some(poly.sub(&leading)?.to_term())
}

/// `Separant(p, R)` — the derivative with respect to the main variable.
pub fn separant_command(children: &[Term]) -> Option<Term> {
    let (poly, variables) = polynomial_and_variables(children)?;
    if poly.is_zero() || poly.is_constant() {
        return None;
    }
    let (main, _) = main_variable(&poly, &variables)?;
    Some(poly.derivative(&main)?.to_term())
}

/// `NormalForm(p, rc, R)` — repeated exact reduction by the chain equations.
pub fn normal_form_command(children: &[Term]) -> Option<Term> {
    let [term, chain, ..] = children else { return None; };
    let poly = polynomial(term)?;
    let divisors = chain_polynomials(chain)?
        .iter()
        .map(polynomial)
        .collect::<Option<Vec<_>>>()?;
    Some(reduce_by(&poly, &divisors)?.to_term())
}

/// `SparsePseudoRemainder(p, q, R)` — exact polynomial remainder over `Q`.
pub fn sparse_pseudo_remainder_command(children: &[Term]) -> Option<Term> {
    let [term, divisor, ..] = children else { return None; };
    let poly = polynomial(term)?;
    let divisor = polynomial(divisor)?;
    let (_, remainder) = poly.divrem(&divisor)?;
    Some(remainder.to_term())
}

/// Dispatcher for the `RegularChains` package.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "PolynomialRing" => polynomial_ring_command(children),
        "Triangularize" => triangularize_command(children),
        "Equations" => equations_command(children),
        "Inequations" => inequations_command(children),
        "MainVariable" => main_variable_command(children),
        "Initial" => initial_command(children),
        "MainDegree" => main_degree_command(children),
        "Rank" => rank_command(children),
        "Tail" => tail_command(children),
        "Separant" => separant_command(children),
        "NormalForm" => normal_form_command(children),
        "SparsePseudoRemainder" => sparse_pseudo_remainder_command(children),
        _ => None,
    }
}
