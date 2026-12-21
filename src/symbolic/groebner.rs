//! Conservative `Groebner` package support.
//!
//! This is intentionally partial: it only handles cases that can be computed
//! exactly without a general multivariate Buchberger engine. Univariate
//! bases/normal forms are exact over the rationals. Multivariate calls are
//! accepted only for trivial shapes (empty/zero systems or a single
//! polynomial) and otherwise stay unevaluated.

use std::collections::BTreeSet;

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::poly::SparsePoly;
use crate::symbolic::value::{Rat, Value};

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

fn order_variables(term: &Term) -> Option<Vec<String>> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if !matches!(name.as_str(), "plex" | "grlex" | "tdeg" | "lexdeg") || args.is_empty() {
        return None;
    }
    let mut vars = Vec::new();
    for arg in args {
        match arg {
            Term::Var(name) => vars.push(name.clone()),
            Term::Call(list_name, items) if list_name == "list" || list_name == "set" => {
                for item in items {
                    let Term::Var(name) = item else {
                        return None;
                    };
                    vars.push(name.clone());
                }
            }
            _ => return None,
        }
    }
    if vars.is_empty() {
        return None;
    }
    let unique: BTreeSet<_> = vars.iter().cloned().collect();
    (unique.len() == vars.len()).then_some(vars)
}

fn infer_variables(polys: &[SparsePoly], order: Option<&Term>) -> Option<Vec<String>> {
    if let Some(order) = order {
        let vars = order_variables(order)?;
        let allowed: BTreeSet<_> = vars.iter().cloned().collect();
        if polys
            .iter()
            .any(|poly| poly.variables().iter().any(|name| !allowed.contains(name)))
        {
            return None;
        }
        return Some(vars);
    }
    let mut vars = BTreeSet::new();
    for poly in polys {
        vars.extend(poly.variables());
    }
    Some(vars.into_iter().collect())
}

fn normalize_poly(poly: SparsePoly) -> Option<SparsePoly> {
    if poly.is_zero() {
        return Some(poly);
    }
    if let Some(normalized) = poly.primitive_unit_integer() {
        return Some(normalized);
    }
    Some(poly)
}

fn univariate_var(poly: &SparsePoly) -> Option<Option<String>> {
    let vars = poly.variables();
    match vars.len() {
        0 => Some(None),
        1 => Some(vars.into_iter().next()),
        _ => None,
    }
}

fn normalize_univariate_monic(poly: SparsePoly, var: &str) -> Option<SparsePoly> {
    if poly.is_zero() {
        return Some(poly);
    }
    let coeffs = poly.univariate_coefficients(var)?;
    let lead = coeffs.last().copied()?;
    if lead.num == 0 {
        return Some(poly);
    }
    poly.scale(Rat::new(lead.den, lead.num)?)
}

fn poly_rat_gcd(mut a: SparsePoly, mut b: SparsePoly, var: &str) -> Option<SparsePoly> {
    while !b.is_zero() {
        let (_, remainder) = a.divrem(&b)?;
        a = b;
        b = remainder;
    }
    if a.is_zero() {
        return Some(a);
    }
    normalize_univariate_monic(a, var)
}

fn univariate_basis(mut polys: Vec<SparsePoly>, var: &str) -> Option<Vec<SparsePoly>> {
    polys.retain(|poly| !poly.is_zero());
    if polys.is_empty() {
        return Some(Vec::new());
    }
    let mut basis = polys.remove(0);
    for poly in polys {
        basis = poly_rat_gcd(basis, poly, var)?;
        if basis.is_constant() && !basis.is_zero() {
            return Some(vec![SparsePoly::constant(Rat::from_int(1))]);
        }
    }
    let normalized = normalize_univariate_monic(basis, var)?;
    if normalized.is_zero() {
        Some(Vec::new())
    } else {
        Some(vec![normalized])
    }
}

fn reduce_once(poly: &SparsePoly, basis: &[SparsePoly]) -> Option<SparsePoly> {
    let mut current = poly.clone();
    for _ in 0..256 {
        let mut changed = false;
        for divisor in basis {
            if divisor.is_zero() {
                continue;
            }
            let (_, remainder) = current.divrem(divisor)?;
            if remainder != current {
                current = remainder;
                changed = true;
                if current.is_zero() {
                    return Some(current);
                }
            }
        }
        if !changed {
            return Some(current);
        }
    }
    None
}

fn basis_command(children: &[Term]) -> Option<Term> {
    let [system, rest @ ..] = children else {
        return None;
    };
    let items = list_items(system)?;
    let order = rest.first();
    let polys = items.iter().map(polynomial).collect::<Option<Vec<_>>>()?;
    let vars = infer_variables(&polys, order)?;

    if vars.len() > 1 {
        let nonzero_count = polys.iter().filter(|p| !p.is_zero()).count();
        if let Some(order) = order {
            let name = match order {
                Term::Call(name, _) => name.as_str(),
                _ => return None,
            };
            if !matches!(name, "tdeg" | "grlex") && nonzero_count > 1 {
                return None;
            }
        } else if nonzero_count > 1 {
            return None;
        }
    }

    let mut nonzero: Vec<SparsePoly> = polys.into_iter().filter(|p| !p.is_zero()).collect();
    if nonzero.is_empty() {
        return Some(Term::Call("list".to_owned(), Vec::new()));
    }
    if vars.len() <= 1 {
        let var = vars
            .first()
            .cloned()
            .or_else(|| nonzero.iter().find_map(|p| univariate_var(p).flatten()));
        let Some(var) = var else {
            return Some(Term::Call(
                "list".to_owned(),
                vec![Term::Num(Value::from_int(1))],
            ));
        };
        let basis = univariate_basis(nonzero, &var)?;
        return Some(Term::Call(
            "list".to_owned(),
            basis.into_iter().map(|p| p.to_term()).collect(),
        ));
    }

    if nonzero.len() == 1 {
        let poly = normalize_poly(nonzero.remove(0))?;
        return Some(Term::Call("list".to_owned(), vec![poly.to_term()]));
    }
    None
}

fn normal_form_command(children: &[Term]) -> Option<Term> {
    let [poly_term, basis_term, rest @ ..] = children else {
        return None;
    };
    let order = rest.first();
    let poly = polynomial(poly_term)?;
    let basis_items = list_items(basis_term)?;
    let basis = basis_items
        .iter()
        .map(polynomial)
        .collect::<Option<Vec<_>>>()?;
    let mut all = vec![poly.clone()];
    all.extend(basis.iter().cloned());
    let vars = infer_variables(&all, order)?;
    if vars.len() > 1 {
        let Some(order) = order else {
            return None;
        };
        let name = match order {
            Term::Call(name, _) => name.as_str(),
            _ => return None,
        };
        if !matches!(name, "tdeg" | "grlex") {
            return None;
        }
    }
    let reduced = reduce_once(&poly, &basis)?;
    Some(reduced.to_term())
}

/// Leading `(variable, degree, coefficient)` of a univariate polynomial.
fn univariate_leading(poly: &SparsePoly, order: Option<&Term>) -> Option<(String, u32, Rat)> {
    let vars = infer_variables(std::slice::from_ref(poly), order)?;
    if vars.len() != 1 {
        return None;
    }
    let variable = vars.into_iter().next()?;
    let coefficients = poly.univariate_coefficients(&variable)?;
    let degree = u32::try_from(coefficients.len().checked_sub(1)?).ok()?;
    let coefficient = *coefficients.last()?;
    Some((variable, degree, coefficient))
}

/// The monomial part of a leading term, without its coefficient.
fn monomial_term(variable: &str, degree: u32) -> Term {
    let base = Term::Var(variable.to_owned());
    match degree {
        0 => Term::Num(Value::from_int(1)),
        1 => base,
        _ => Term::Op(
            OpKind::Pow,
            vec![base, Term::Num(Value::from_int(i128::from(degree)))],
        ),
    }
}

/// Attaches an exact rational coefficient to a monomial term.
fn scaled_term(coefficient: Rat, monomial: Term) -> Term {
    if coefficient == Rat::from_int(1) {
        monomial
    } else if coefficient == Rat::from_int(-1) {
        Term::Op(OpKind::Neg, vec![monomial])
    } else {
        Term::Op(
            OpKind::Mul,
            vec![Term::Num(Value::Exact(coefficient)), monomial],
        )
    }
}

fn leading_term_command(children: &[Term]) -> Option<Term> {
    let [poly_term, rest @ ..] = children else {
        return None;
    };
    let poly = polynomial(poly_term)?;
    let (variable, degree, coefficient) = univariate_leading(&poly, rest.first())?;
    Some(scaled_term(coefficient, monomial_term(&variable, degree)))
}

fn leading_coefficient_command(children: &[Term]) -> Option<Term> {
    let [poly_term, rest @ ..] = children else {
        return None;
    };
    let poly = polynomial(poly_term)?;
    let (_, _, coefficient) = univariate_leading(&poly, rest.first())?;
    Some(Term::Num(Value::Exact(coefficient)))
}

fn leading_monomial_command(children: &[Term]) -> Option<Term> {
    let [poly_term, rest @ ..] = children else {
        return None;
    };
    let poly = polynomial(poly_term)?;
    let (variable, degree, _) = univariate_leading(&poly, rest.first())?;
    Some(monomial_term(&variable, degree))
}

/// Dispatcher for the `Groebner` package.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Basis" => basis_command(children),
        "NormalForm" | "Reduce" => normal_form_command(children),
        "InterReduce" => inert_command("InterReduce", children),
        "LeadingTerm" => leading_term_command(children),
        "LeadingCoefficient" => leading_coefficient_command(children),
        "LeadingMonomial" => leading_monomial_command(children),
        "HilbertDimension" => inert_command("HilbertDimension", children),
        "HilbertPolynomial" => inert_command("HilbertPolynomial", children),
        "IsZeroDimensional" => inert_command("IsZeroDimensional", children),
        "IsRadical" => inert_command("IsRadical", children),
        "Radical" => inert_command("Radical", children),
        "EliminationIdeal" => inert_command("EliminationIdeal", children),
        "TestOrder" => inert_command("TestOrder", children),
        "MonomialOrder" => inert_command("MonomialOrder", children),
        _ => None,
    }
}

/// Keeps an unsupported Groebner call inert, preserving its arguments.
fn inert_command(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}
