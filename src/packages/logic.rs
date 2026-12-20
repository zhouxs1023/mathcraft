//! Conservative `Logic` package.
//!
//! Boolean operators are evaluated only for explicit boolean literals
//! (`true`/`false`) and simple list/set forms where Maple's meaning is clear.
//! Symbolic, ambiguous, or unsupported optioned forms stay unevaluated.

use crate::symbolic::pipeline::Term;
use crate::symbolic::render::render;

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
        "TruthTable" => truth_table_cmd(children),
        "Satisfy" => satisfy_cmd(children),
        "Tautology" => tautology_cmd(children),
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

fn boolean_call(name: &str) -> bool {
    matches!(
        name,
        "And" | "Or" | "Not" | "Xor" | "Equivalent" | "Implies" | "and" | "or"
    )
}

fn free_boolean_vars(term: &Term, vars: &mut Vec<String>) -> Option<()> {
    match term {
        Term::Var(name) if name == "true" || name == "false" => Some(()),
        Term::Var(name) => {
            if !vars.contains(name) {
                vars.push(name.clone());
            }
            Some(())
        }
        Term::Call(name, args) if boolean_call(name) => {
            for arg in args {
                free_boolean_vars(arg, vars)?;
            }
            Some(())
        }
        _ => None,
    }
}

fn eval_boolean(term: &Term, vars: &[String], bits: &[bool]) -> Option<bool> {
    match term {
        Term::Var(name) if name == "true" => Some(true),
        Term::Var(name) if name == "false" => Some(false),
        Term::Var(name) => {
            let pos = vars.iter().position(|v| v == name)?;
            bits.get(pos).copied()
        }
        Term::Call(name, args) if boolean_call(name) => match name.as_str() {
            "Not" => {
                let [arg] = args.as_slice() else { return None; };
                Some(!eval_boolean(arg, vars, bits)?)
            }
            "Implies" => {
                let [antecedent, consequent] = args.as_slice() else { return None; };
                let antecedent = eval_boolean(antecedent, vars, bits)?;
                let consequent = eval_boolean(consequent, vars, bits)?;
                Some(!antecedent || consequent)
            }
            "Equivalent" => {
                let (first, rest) = args.split_first()?;
                let first = eval_boolean(first, vars, bits)?;
                for arg in rest {
                    if eval_boolean(arg, vars, bits)? != first {
                        return Some(false);
                    }
                }
                Some(true)
            }
            "Xor" => {
                let mut value = false;
                for arg in args {
                    value ^= eval_boolean(arg, vars, bits)?;
                }
                (!args.is_empty()).then_some(value)
            }
            "And" | "and" => {
                for arg in args {
                    if !eval_boolean(arg, vars, bits)? {
                        return Some(false);
                    }
                }
                (!args.is_empty()).then_some(true)
            }
            "Or" | "or" => {
                for arg in args {
                    if eval_boolean(arg, vars, bits)? {
                        return Some(true);
                    }
                }
                (!args.is_empty()).then_some(false)
            }
            _ => None,
        },
        _ => None,
    }
}

fn written_variables(term: &Term) -> Option<Vec<String>> {
    let Term::Call(name, items) = term else { return None; };
    if name != "list" && name != "set" || items.is_empty() {
        return None;
    }
    let mut names = Vec::new();
    for item in items {
        let Term::Var(name) = item else { return None; };
        if name == "true" || name == "false" || names.contains(name) {
            return None;
        }
        names.push(name.clone());
    }
    Some(names)
}

fn boolean_problem(children: &[Term]) -> Option<(&Term, Vec<String>)> {
    match children {
        [expr] => {
            let mut vars = Vec::new();
            free_boolean_vars(expr, &mut vars)?;
            Some((expr, vars))
        }
        [expr, written] => {
            let vars = written_variables(written)?;
            let mut inferred = Vec::new();
            free_boolean_vars(expr, &mut inferred)?;
            let mut supplied = vars.clone();
            supplied.sort();
            inferred.sort();
            if supplied != inferred {
                return None;
            }
            Some((expr, vars))
        }
        _ => None,
    }
}

fn truth_table_cmd(children: &[Term]) -> Option<Term> {
    let (expr, vars) = boolean_problem(children)?;
    if vars.is_empty() || vars.len() > 8 {
        return None;
    }

    let mut header = Vec::with_capacity(vars.len() + 1);
    for name in &vars {
        header.push(Term::Var(name.clone()));
    }
    header.push(Term::Var(render(expr, 10)));

    let mut rows = vec![Term::Call("Vector".to_owned(), header)];
    for mask in 0..(1usize << vars.len()) {
        let bits: Vec<bool> = (0..vars.len())
            .map(|i| (mask >> (vars.len() - 1 - i)) & 1 == 1)
            .collect();
        let value = eval_boolean(expr, &vars, &bits)?;
        let mut row = Vec::with_capacity(vars.len() + 1);
        row.extend(bits.into_iter().map(bool_term));
        row.push(bool_term(value));
        rows.push(Term::Call("Vector".to_owned(), row));
    }
    Some(Term::Call("Matrix".to_owned(), rows))
}

fn satisfy_cmd(children: &[Term]) -> Option<Term> {
    let (expr, vars) = boolean_problem(children)?;
    if vars.is_empty() || vars.len() > 8 {
        return None;
    }

    for mask in 0..(1usize << vars.len()) {
        let bits: Vec<bool> = (0..vars.len())
            .map(|i| (mask >> (vars.len() - 1 - i)) & 1 == 1)
            .collect();
        if eval_boolean(expr, &vars, &bits)? {
            let bindings = vars
                .iter()
                .zip(bits)
                .map(|(name, value)| {
                    Term::Var(format!("{name} = {}", if value { "true" } else { "false" }))
                })
                .collect();
            return Some(Term::Call("set".to_owned(), bindings));
        }
    }
    Some(bool_term(false))
}

fn tautology_cmd(children: &[Term]) -> Option<Term> {
    let (expr, vars) = boolean_problem(children)?;
    if vars.len() > 8 {
        return None;
    }

    for mask in 0..(1usize << vars.len()) {
        let bits: Vec<bool> = (0..vars.len())
            .map(|i| (mask >> (vars.len() - 1 - i)) & 1 == 1)
            .collect();
        if !eval_boolean(expr, &vars, &bits)? {
            return Some(bool_term(false));
        }
    }
    Some(bool_term(true))
}


