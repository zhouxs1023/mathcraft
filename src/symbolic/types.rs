//! Surface type checks for Maple's `type`, `whattype`, `evalb` and `ifelse`.
//!
//! `type` is deliberately structural: it does not consult session assumptions.
//! Only terms that already carry a type (`1`, `1/2`, `1.0`, a name, a list, …)
//! are inspected. The one structured type expression handled here is the
//! Maple form `complex(float)`, plus element-wise `list(t)` / `set(t)`.

use std::cmp::Ordering;

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

#[derive(Clone, Debug)]
enum Spec {
    Name(String),
    Call(String, Box<Spec>),
}

/// Normalises a quoted type name such as `'integer'` or `` `+` ``.
fn normalize(name: &str) -> String {
    name.trim()
        .trim_matches(|c: char| c == '\'' || c == '`')
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn parse_spec(term: &Term) -> Option<Spec> {
    match term {
        Term::Var(name) => Some(Spec::Name(normalize(name))),
        Term::Call(name, args) if name == "uneval" => match args.as_slice() {
            [inner] => parse_spec(inner),
            _ => None,
        },
        Term::Call(name, args)
            if args.len() == 1
                && matches!(name.as_str(), "complex" | "list" | "set" | "not") =>
        {
            Some(Spec::Call(
                normalize(name),
                Box::new(parse_spec(&args[0])?),
            ))
        }
        _ => None,
    }
}

/// The numeric value of a term, without treating a named constant such as
/// `Pi` as a number. `type` looks at the object, not at its decimal value.
fn numeric(term: &Term) -> Option<Value> {
    match term {
        Term::Num(value) => Some(*value),
        // `I` is an extended numeric constant, so `2+4*I` is a numeric
        // object; `Pi` remains a symbol until it is evaluated explicitly.
        Term::Const("I") => Some(Value::I),
        Term::Op(_, _) | Term::Call(_, _) if !has_symbolic_const(term) => {
            collapse(term).ok().flatten()
        }
        _ => None,
    }
}

fn has_symbolic_const(term: &Term) -> bool {
    match term {
        Term::Const("I") => false,
        Term::Const(_) => true,
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(has_symbolic_const),
        _ => false,
    }
}

fn exact_integer(term: &Term) -> Option<i128> {
    match numeric(term)? {
        Value::Exact(rational) if rational.den == 1 => Some(rational.num),
        _ => None,
    }
}

fn is_reserved(name: &str) -> bool {
    matches!(
        name,
        "true" | "false" | "FAIL" | "undefined" | "infinity" | "-infinity"
    )
}

/// Whether `term` has Maple type `t`.
#[must_use]
pub fn is_type(term: &Term, t: &Term) -> bool {
    let Some(spec) = parse_spec(t) else {
        return false;
    };
    match spec {
        Spec::Name(name) => matches_name(term, &name),
        Spec::Call(name, inner) => match name.as_str() {
            "complex" => match numeric(term) {
                Some(Value::Float(_) | Value::FloatComplex(_, _)) => true,
                _ => is_type(term, &inner_as_term(&inner)),
            },
            "list" => matches!(term, Term::Call(list, args) if list == "list" && args.iter().all(|a| is_type(a, &inner_as_term(&inner)))),
            "set" => matches!(term, Term::Call(set, args) if set == "set" && args.iter().all(|a| is_type(a, &inner_as_term(&inner)))),
            "not" => !is_type(term, &inner_as_term(&inner)),
            _ => false,
        },
    }
}

/// Reconstructs a term for a parsed inner type, so the shared recursive check
/// can be reused without duplicating it for every structured type.
fn inner_as_term(spec: &Spec) -> Term {
    match spec {
        Spec::Name(name) => Term::Var(name.clone()),
        Spec::Call(name, inner) => Term::Call(name.clone(), vec![inner_as_term(inner)]),
    }
}

fn matches_name(term: &Term, name: &str) -> bool {
    match name {
        "anything" => true,
        "type" => parse_spec(term).is_some(),
        "integer" => exact_integer(term).is_some(),
        "posint" => exact_integer(term).is_some_and(|n| n > 0),
        "negint" => exact_integer(term).is_some_and(|n| n < 0),
        "nonnegint" => exact_integer(term).is_some_and(|n| n >= 0),
        "nonposint" => exact_integer(term).is_some_and(|n| n <= 0),
        "even" => exact_integer(term).is_some_and(|n| n % 2 == 0),
        "odd" => exact_integer(term).is_some_and(|n| n % 2 != 0),
        "prime" => exact_integer(term).is_some_and(crate::symbolic::builtins::is_prime),
        "fraction" => matches!(numeric(term), Some(Value::Exact(r)) if r.den != 1),
        "rational" => matches!(numeric(term), Some(Value::Exact(_))),
        "float" => matches!(numeric(term), Some(Value::Float(_))),
        "numeric" | "complexcons" => numeric(term).is_some(),
        "complex" => numeric(term).is_some(),
        "real" => numeric(term).is_some_and(|v| !v.is_complex()),
        "nonreal" => numeric(term).is_some_and(Value::is_complex),
        "positive" => numeric_sign(term).is_some_and(|n| n > 0.0),
        "negative" => numeric_sign(term).is_some_and(|n| n < 0.0),
        "nonnegative" => numeric_sign(term).is_some_and(|n| n >= 0.0),
        "nonpositive" => numeric_sign(term).is_some_and(|n| n <= 0.0),
        "zero" => numeric(term).is_some_and(Value::is_zero),
        "nonzero" => numeric(term).is_some_and(|v| !v.is_zero()),
        "symbol" | "name" => match term {
            Term::Var(bound) => !is_reserved(bound),
            Term::Const(_) => true,
            _ => false,
        },
        "string" => matches!(term, Term::Call(name, _) if name == "__string"),
        "list" => matches!(term, Term::Call(name, _) if name == "list"),
        "set" => matches!(term, Term::Call(name, _) if name == "set"),
        "equation" => is_relation(term, "eq"),
        "boolean" => match term {
            Term::Var(bound) => matches!(bound.as_str(), "true" | "false"),
            Term::Call(name, _) => matches!(name.as_str(), "and" | "or" | "not"),
            _ => false,
        },
        "function" => matches!(term, Term::Call(name, _) if !is_structural(name)),
        _ => false,
    }
}

fn numeric_sign(term: &Term) -> Option<f64> {
    let value = numeric(term)?;
    let (re, im) = value.float_parts();
    (im == 0.0).then_some(re)
}

fn is_relation(term: &Term, expected: &str) -> bool {
    matches!(term, Term::Call(name, _) if name == expected)
}

fn is_structural(name: &str) -> bool {
    matches!(
        name,
        "list"
            | "set"
            | "exprseq"
            | "eq"
            | "lt"
            | "le"
            | "gt"
            | "ge"
            | "ne"
            | "::"
            | "and"
            | "or"
            | "not"
            | "uneval"
            | "__string"
            | "__hold"
            | "RootOf"
    )
}

/// The basic data type Maple's `whattype` reports.
#[must_use]
pub fn whattype_name(term: &Term) -> &'static str {
    match term {
        Term::Num(value) => match value {
            Value::Exact(rational) if rational.den == 1 => "integer",
            Value::Exact(_) => "fraction",
            Value::Float(_) | Value::FloatComplex(_, _) => "float",
            Value::Complex(_, _) => "complex(extended_numeric)",
            Value::Radical(_) => "radalgnum",
        },
        Term::Const(_) | Term::Var(_) => "symbol",
        Term::Op(kind, _) => match kind {
            OpKind::Add | OpKind::Sub => "`+`",
            OpKind::Mul | OpKind::Neg | OpKind::Mod => "`*`",
            OpKind::Div | OpKind::Pow => "`^`",
        },
        Term::Call(name, _) => match name.as_str() {
            "list" => "list",
            "set" => "set",
            "exprseq" => "exprseq",
            "__string" => "string",
            "uneval" => "uneval",
            "eq" => "`=`",
            "lt" => "`<`",
            "le" => "`<=`",
            "gt" => "`>`",
            "ge" => "`>=`",
            "ne" => "`<>`",
            "and" => "`and`",
            "or" => "`or`",
            "not" => "`not`",
            _ => "function",
        },
    }
}

/// The operand head Maple's `op(0, e)` reports.
#[must_use]
pub fn head_name(term: &Term) -> String {
    match term {
        Term::Call(name, _) if !is_structural(name) => name.clone(),
        Term::Call(name, _) => name.clone(),
        Term::Op(_, _) => whattype_name(term).to_owned().replace('`', ""),
        Term::Num(Value::Float(_) | Value::FloatComplex(_, _)) => "Float".to_owned(),
        Term::Num(_) => "integer".to_owned(),
        Term::Const(_) | Term::Var(_) => "symbol".to_owned(),
    }
}

/// Flattens chains of the same additive or multiplicative operator, which is
/// how Maple counts the operands of `x^3+3*x^2+5*x-6`.
pub fn operands(term: &Term) -> Vec<Term> {
    match term {
        Term::Op(OpKind::Add | OpKind::Sub | OpKind::Mul, args) => {
            let mut out = Vec::new();
            for arg in args {
                match arg {
                    Term::Op(inner, nested)
                        if matches!(inner, OpKind::Add | OpKind::Sub | OpKind::Mul) =>
                    {
                        out.extend(operands(&Term::Op(*inner, nested.clone())));
                    }
                    _ => out.push(arg.clone()),
                }
            }
            out
        }
        Term::Op(_, args) | Term::Call(_, args) => args.clone(),
        _ => Vec::new(),
    }
}

/// Resolves a positional operand selector, including Maple's negative indices.
fn position(index: i64, len: usize) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let index = if index < 0 { len + index + 1 } else { index };
    (index >= 1 && index <= len).then_some(usize::try_from(index - 1).ok()?)
}

fn integer_selector(term: &Term) -> Option<i64> {
    match exact_integer(term) {
        Some(n) => i64::try_from(n).ok(),
        None => None,
    }
}

fn select_one(term: &Term, selector: &Term) -> Option<Term> {
    let ops = operands(term);
    let index = integer_selector(selector)?;
    if index == 0 {
        return Some(Term::Var(head_name(term)));
    }
    ops.get(position(index, ops.len())?).cloned()
}

/// Applies an `op` selector to a term. The selector may be a position, a
/// range, or a list of nested positions.
#[must_use]
pub fn select(term: &Term, selector: &Term) -> Option<Term> {
    match selector {
        Term::Call(name, args) if name == "list" => {
            let mut current = term.clone();
            for item in args {
                current = select(&current, item)?;
            }
            Some(current)
        }
        Term::Call(name, args) if name == ".." && args.len() == 2 => {
            let ops = operands(term);
            let first = integer_selector(&args[0])?;
            let last = integer_selector(&args[1])?;
            let first = position(first, ops.len())?;
            let last = position(last, ops.len())?;
            if first > last {
                return None;
            }
            Some(Term::Call(
                "exprseq".to_owned(),
                ops[first..=last].to_vec(),
            ))
        }
        _ => select_one(term, selector),
    }
}

/// The truth of a Maple boolean expression, when the object itself decides it.
/// `None` means the call must stay unevaluated; assumptions are not consulted.
#[must_use]
pub fn predicate(term: &Term) -> Option<bool> {
    match term {
        Term::Var(name) if name == "true" => Some(true),
        Term::Var(name) if name == "false" => Some(false),
        Term::Call(name, args) if name == "type" && args.len() == 2 => {
            Some(is_type(&args[0], &args[1]))
        }
        Term::Call(name, args) if name == "::" && args.len() == 2 => {
            Some(is_type(&args[0], &args[1]))
        }
        Term::Call(name, args) if name == "evalb" && args.len() == 1 => predicate(&args[0]),
        Term::Call(name, args)
            if args.len() == 2 && matches!(name.as_str(), "eq" | "ne" | "lt" | "le" | "gt" | "ge") =>
        {
            match name.as_str() {
                "eq" => Some(equal(&args[0], &args[1])),
                "ne" => Some(!equal(&args[0], &args[1])),
                "lt" | "le" | "gt" | "ge" => {
                    let ordering = compare(&args[0], &args[1])?;
                    Some(match name.as_str() {
                        "lt" => ordering.is_lt(),
                        "le" => ordering.is_le(),
                        "gt" => ordering.is_gt(),
                        _ => ordering.is_ge(),
                    })
                }
                _ => None,
            }
        }
        Term::Call(name, args) if name == "and" => {
            let mut answer = Some(true);
            for arg in args {
                match (answer, predicate(arg)) {
                    (Some(true), Some(value)) => answer = Some(value),
                    (Some(false), _) => {}
                    (_, Some(false)) => answer = Some(false),
                    _ => answer = None,
                }
            }
            answer
        }
        Term::Call(name, args) if name == "or" => {
            let mut answer = Some(false);
            for arg in args {
                match (answer, predicate(arg)) {
                    (Some(false), Some(value)) => answer = Some(value),
                    (Some(true), _) => {}
                    (_, Some(true)) => answer = Some(true),
                    _ => answer = None,
                }
            }
            answer
        }
        Term::Call(name, args) if name == "not" && args.len() == 1 => {
            predicate(&args[0]).map(|value| !value)
        }
        _ => None,
    }
}

fn equal(left: &Term, right: &Term) -> bool {
    if left == right {
        return true;
    }
    match (numeric(left), numeric(right)) {
        (Some(a), Some(b)) => {
            a == b
                || (!a.is_complex()
                    && !b.is_complex()
                    && a.to_f64().total_cmp(&b.to_f64()) == Ordering::Equal)
        }
        _ => false,
    }
}

fn compare(left: &Term, right: &Term) -> Option<Ordering> {
    let a = numeric(left)?;
    let b = numeric(right)?;
    if a.is_complex() || b.is_complex() {
        return None;
    }
    a.to_f64().partial_cmp(&b.to_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_types_follow_the_object() {
        let integer = Term::Num(Value::from_int(3));
        let fraction = Term::Num(Value::Exact(crate::symbolic::value::Rat {
            num: 1,
            den: 2,
        }));
        let float = Term::Num(Value::from_f64(1.0));
        let name = Term::Var("x".to_owned());
        let list = Term::Call("list".to_owned(), vec![integer.clone(), float.clone()]);

        assert!(is_type(&integer, &Term::Var("integer".to_owned())));
        assert!(is_type(&integer, &Term::Var("posint".to_owned())));
        assert!(is_type(&fraction, &Term::Var("rational".to_owned())));
        assert!(is_type(&fraction, &Term::Var("fraction".to_owned())));
        assert!(is_type(&float, &Term::Var("float".to_owned())));
        assert!(is_type(&name, &Term::Var("symbol".to_owned())));
        assert!(is_type(
            &list,
            &Term::Call("list".to_owned(), vec![Term::Var("numeric".to_owned())])
        ));
        assert!(!is_type(
            &list,
            &Term::Call("list".to_owned(), vec![Term::Var("integer".to_owned())])
        ));
    }

    #[test]
    fn whattype_reports_the_top_level_node() {
        assert_eq!(whattype_name(&Term::Var("x".to_owned())), "symbol");
        assert_eq!(whattype_name(&Term::Op(OpKind::Add, Vec::new())), "`+`");
        assert_eq!(
            whattype_name(&Term::Call("sin".to_owned(), Vec::new())),
            "function"
        );
    }
}
