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
        "SimplifyBoolean" => simplify_boolean_cmd(children),
        "CNF" => cnf_cmd(children),
        "DNF" => dnf_cmd(children),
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

fn is_bool(term: &Term, value: bool) -> bool {
    bool_lit(term) == Some(value)
}

fn complement(term: &Term) -> Term {
    match term {
        Term::Var(name) if name == "true" => bool_term(false),
        Term::Var(name) if name == "false" => bool_term(true),
        Term::Call(name, args) if name == "Not" && args.len() == 1 => args[0].clone(),
        other => Term::Call("Not".to_owned(), vec![other.clone()]),
    }
}

fn is_complement(left: &Term, right: &Term) -> bool {
    match (left, right) {
        (Term::Var(a), Term::Var(b)) => {
            (a == "true" && b == "false") || (a == "false" && b == "true")
        }
        (Term::Call(name, args), other) | (other, Term::Call(name, args))
            if name == "Not" && args.len() == 1 =>
        {
            args[0].eq(other)
        }
        _ => false,
    }
}

fn dedup_terms(args: Vec<Term>) -> Vec<Term> {
    let mut unique = Vec::with_capacity(args.len());
    for arg in args {
        if !unique.contains(&arg) {
            unique.push(arg);
        }
    }
    unique
}

fn simplify_boolean_args(args: &[Term], flatten: Option<&str>) -> Option<Vec<Term>> {
    let mut out = Vec::new();
    for arg in args {
        if let Some(head) = flatten {
            if let Term::Call(name, inner) = arg {
                let same = (head == "And" && matches!(name.as_str(), "And" | "and"))
                    || (head == "Or" && matches!(name.as_str(), "Or" | "or"))
                    || (head == "Xor" && name == "Xor");
                if same {
                    for sub in inner {
                        out.push(simplify_boolean_term(sub)?);
                    }
                    continue;
                }
            }
        }
        out.push(simplify_boolean_term(arg)?);
    }
    Some(out)
}

fn simplify_boolean_term(term: &Term) -> Option<Term> {
    match term {
        Term::Var(_) => Some(term.clone()),
        Term::Call(name, args) if boolean_call(name) => match name.as_str() {
            "And" | "and" => simplify_and(args),
            "Or" | "or" => simplify_or(args),
            "Not" => simplify_not(args),
            "Xor" => simplify_xor(args),
            "Equivalent" => simplify_equivalent(args),
            "Implies" => simplify_implies(args),
            _ => None,
        },
        _ => None,
    }
}

fn simplify_and(args: &[Term]) -> Option<Term> {
    let args = simplify_boolean_args(args, Some("And"))?;
    if args.iter().any(|arg| is_bool(arg, false)) {
        return Some(bool_term(false));
    }
    let args: Vec<_> = args
        .into_iter()
        .filter(|arg| !is_bool(arg, true))
        .collect();
    for (i, left) in args.iter().enumerate() {
        for right in &args[i + 1..] {
            if is_complement(left, right) {
                return Some(bool_term(false));
            }
        }
    }
    let args = dedup_terms(args);
    match args.len() {
        0 => Some(bool_term(true)),
        1 => Some(args.into_iter().next().expect("one argument")),
        _ => Some(Term::Call("And".to_owned(), args)),
    }
}

fn simplify_or(args: &[Term]) -> Option<Term> {
    let args = simplify_boolean_args(args, Some("Or"))?;
    if args.iter().any(|arg| is_bool(arg, true)) {
        return Some(bool_term(true));
    }
    let args: Vec<_> = args
        .into_iter()
        .filter(|arg| !is_bool(arg, false))
        .collect();
    for (i, left) in args.iter().enumerate() {
        for right in &args[i + 1..] {
            if is_complement(left, right) {
                return Some(bool_term(true));
            }
        }
    }
    let args = dedup_terms(args);
    match args.len() {
        0 => Some(bool_term(false)),
        1 => Some(args.into_iter().next().expect("one argument")),
        _ => Some(Term::Call("Or".to_owned(), args)),
    }
}

fn simplify_not(args: &[Term]) -> Option<Term> {
    let [arg] = args else { return None; };
    let arg = simplify_boolean_term(arg)?;
    Some(complement(&arg))
}

fn simplify_xor(args: &[Term]) -> Option<Term> {
    let args = simplify_boolean_args(args, Some("Xor"))?;
    let mut kept = Vec::with_capacity(args.len());
    for arg in args {
        if let Some(pos) = kept.iter().position(|existing| existing == &arg) {
            kept.remove(pos);
        } else {
            kept.push(arg);
        }
    }
    let mut negate = false;
    kept.retain(|arg| match bool_lit(arg) {
        Some(false) => false,
        Some(true) => {
            negate = !negate;
            false
        }
        None => true,
    });
    match kept.len() {
        0 => Some(bool_term(negate)),
        1 => {
            let arg = kept.remove(0);
            Some(if negate { complement(&arg) } else { arg })
        }
        _ => {
            let inner = Term::Call("Xor".to_owned(), kept);
            Some(if negate { complement(&inner) } else { inner })
        }
    }
}

fn simplify_equivalent(args: &[Term]) -> Option<Term> {
    let args = simplify_boolean_args(args, None)?;
    if args.iter().any(|arg| is_bool(arg, true)) && args.iter().any(|arg| is_bool(arg, false)) {
        return Some(bool_term(false));
    }
    let has_false = args.iter().any(|arg| is_bool(arg, false));
    let args: Vec<_> = args
        .into_iter()
        .filter(|arg| !is_bool(arg, true) && !is_bool(arg, false))
        .collect();
    let args = dedup_terms(args);
    for (i, left) in args.iter().enumerate() {
        for right in &args[i + 1..] {
            if is_complement(left, right) {
                return Some(bool_term(false));
            }
        }
    }
    if has_false {
        let negated: Vec<_> = args.iter().map(complement).collect();
        return match negated.len() {
            0 => Some(bool_term(false)),
            1 => Some(negated.into_iter().next().expect("one argument")),
            _ => Some(Term::Call("And".to_owned(), negated)),
        };
    }
    match args.len() {
        0 => Some(bool_term(true)),
        1 => Some(args.into_iter().next().expect("one argument")),
        _ => Some(Term::Call("Equivalent".to_owned(), args)),
    }
}

fn simplify_implies(args: &[Term]) -> Option<Term> {
    let args = simplify_boolean_args(args, None)?;
    let [antecedent, consequent] = args.as_slice() else {
        return None;
    };
    if is_bool(antecedent, false)
        || is_bool(consequent, true)
        || antecedent == consequent
    {
        return Some(bool_term(true));
    }
    if is_bool(antecedent, true) {
        return Some(consequent.clone());
    }
    if is_bool(consequent, false) {
        return Some(complement(antecedent));
    }
    Some(Term::Call(
        "Implies".to_owned(),
        vec![antecedent.clone(), consequent.clone()],
    ))
}

fn simplify_boolean_cmd(children: &[Term]) -> Option<Term> {
    let (expr, vars) = boolean_problem(children)?;
    if vars.len() > 8 {
        return None;
    }

    let mut saw_true = false;
    let mut saw_false = false;
    for mask in 0..(1usize << vars.len()) {
        let bits: Vec<bool> = (0..vars.len())
            .map(|i| (mask >> (vars.len() - 1 - i)) & 1 == 1)
            .collect();
        if eval_boolean(expr, &vars, &bits)? {
            saw_true = true;
        } else {
            saw_false = true;
        }
    }
    if !saw_false {
        return Some(bool_term(true));
    }
    if !saw_true {
        return Some(bool_term(false));
    }
    simplify_boolean_term(expr)
}

fn cnf_cmd(children: &[Term]) -> Option<Term> {
    let (expr, vars) = boolean_problem(children)?;
    if vars.len() > 8 {
        return None;
    }
    if vars.is_empty() {
        return Some(bool_term(eval_boolean(expr, &vars, &[])?));
    }

    let mut clauses = Vec::new();
    let mut saw_true = false;
    for mask in 0..(1usize << vars.len()) {
        let bits: Vec<bool> = (0..vars.len())
            .map(|i| (mask >> (vars.len() - 1 - i)) & 1 == 1)
            .collect();
        let value = eval_boolean(expr, &vars, &bits)?;
        saw_true |= value;
        if !value {
            let literals = vars
                .iter()
                .zip(&bits)
                .map(|(name, value)| {
                    if *value {
                        complement(&Term::Var(name.clone()))
                    } else {
                        Term::Var(name.clone())
                    }
                })
                .collect();
            clauses.push(Term::Call("Or".to_owned(), literals));
        }
    }
    if !saw_true {
        return Some(bool_term(false));
    }

    match clauses.len() {
        0 => Some(bool_term(true)),
        1 => Some(clauses.into_iter().next().expect("one clause")),
        _ => Some(Term::Call("And".to_owned(), clauses)),
    }
}

fn dnf_cmd(children: &[Term]) -> Option<Term> {
    let (expr, vars) = boolean_problem(children)?;
    if vars.len() > 8 {
        return None;
    }
    if vars.is_empty() {
        return Some(bool_term(eval_boolean(expr, &vars, &[])?));
    }

    let mut terms = Vec::new();
    let mut saw_false = false;
    for mask in 0..(1usize << vars.len()) {
        let bits: Vec<bool> = (0..vars.len())
            .map(|i| (mask >> (vars.len() - 1 - i)) & 1 == 1)
            .collect();
        let value = eval_boolean(expr, &vars, &bits)?;
        saw_false |= !value;
        if value {
            let literals = vars
                .iter()
                .zip(&bits)
                .map(|(name, value)| {
                    let literal = Term::Var(name.clone());
                    if *value {
                        literal
                    } else {
                        complement(&literal)
                    }
                })
                .collect();
            terms.push(Term::Call("And".to_owned(), literals));
        }
    }
    if !saw_false {
        return Some(bool_term(true));
    }

    match terms.len() {
        0 => Some(bool_term(false)),
        1 => Some(terms.into_iter().next().expect("one term")),
        _ => Some(Term::Call("Or".to_owned(), terms)),
    }
}


