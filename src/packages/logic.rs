//! Conservative `Logic` package.
//!
//! Boolean operators are evaluated only for explicit boolean literals
//! (`true`/`false`) and simple list/set forms where Maple's meaning is clear.
//! Symbolic, ambiguous, or unsupported optioned forms stay unevaluated.

use crate::symbolic::pipeline::Term;

/// Unqualified exports owned by this package.
pub const COMMANDS: &[&str] = &[
    "And",
    "Or",
    "Not",
    "Xor",
    "Equivalent",
    "Implies",
    "TruthTable",
    "Satisfy",
    "Tautology",
    "SimplifyBoolean",
    "CNF",
    "DNF",
];

/// Dispatches a `Logic` command, returning `None` for unsupported forms.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "And" => and_cmd(children),
        "Or" => or_cmd(children),
        "Not" => not_cmd(children),
        "Xor" => xor_cmd(children),
        "Equivalent" => equivalent_cmd(children),
        "Implies" => implies_cmd(children),
        _ => None,
    }
}

fn bool_lit(term: &Term) -> Option<bool> {
    match term {
        Term::Var(name) if name == "true" => Some(true),
        Term::Var(name) if name == "false" => Some(false),
        _ => None,
    }
}

fn bool_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

fn bool_list_items(term: &Term) -> Option<Vec<bool>> {
    match term {
        Term::Call(name, items) if name == "list" || name == "set" => {
            if items.is_empty() {
                return None;
            }
            items.iter().map(bool_lit).collect()
        }
        _ => None,
    }
}

fn and_cmd(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    if children.len() == 1 {
        let vals = bool_list_items(&children[0])?;
        return Some(bool_term(vals.into_iter().all(|v| v)));
    }
    let mut vals = Vec::new();
    for c in children {
        vals.push(bool_lit(c)?);
    }
    Some(bool_term(vals.into_iter().all(|v| v)))
}

fn or_cmd(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    if children.len() == 1 {
        let vals = bool_list_items(&children[0])?;
        return Some(bool_term(vals.into_iter().any(|v| v)));
    }
    let mut vals = Vec::new();
    for c in children {
        vals.push(bool_lit(c)?);
    }
    Some(bool_term(vals.into_iter().any(|v| v)))
}

fn not_cmd(children: &[Term]) -> Option<Term> {
    let [arg] = children else { return None; };
    Some(bool_term(!bool_lit(arg)?))
}

fn xor_cmd(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    if children.len() == 1 {
        let vals = bool_list_items(&children[0])?;
        return Some(bool_term(vals.into_iter().fold(false, |a, b| a ^ b)));
    }
    let mut vals = Vec::new();
    for c in children {
        vals.push(bool_lit(c)?);
    }
    Some(bool_term(vals.into_iter().fold(false, |a, b| a ^ b)))
}

fn equivalent_cmd(children: &[Term]) -> Option<Term> {
    let vals = if children.len() == 1 {
        let vals = bool_list_items(&children[0])?;
        if vals.len() < 2 {
            return None;
        }
        vals
    } else {
        if children.len() < 2 {
            return None;
        }
        let mut vals = Vec::new();
        for c in children {
            vals.push(bool_lit(c)?);
        }
        vals
    };
    let first = vals[0];
    Some(bool_term(vals.into_iter().all(|v| v == first)))
}

fn implies_cmd(children: &[Term]) -> Option<Term> {
    let [antecedent, consequent] = children else { return None; };
    let antecedent = bool_lit(antecedent)?;
    let consequent = bool_lit(consequent)?;
    Some(bool_term(!antecedent || consequent))
}


