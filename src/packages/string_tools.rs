//! Conservative `StringTools` string operations.
//!
//! String literals arrive from the parser as `__string(text)` calls. Only
//! literal strings are decoded: symbolic or otherwise optioned arguments stay
//! unevaluated rather than being guessed.

use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

/// Unqualified exports owned by this package.
pub const COMMANDS: &[&str] = &["Length"];

/// Dispatches a `StringTools` command, returning `None` for unsupported forms.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Length" => length(children),
        _ => None,
    }
}

fn text(term: &Term) -> Option<&str> {
    match term {
        Term::Call(name, args) if name == "__string" => match args.as_slice() {
            [Term::Var(s)] => Some(s),
            [Term::Const(s)] => Some(*s),
            _ => None,
        },
        _ => None,
    }
}

fn number(value: i64) -> Term {
    Term::Num(Value::from_int(i128::from(value)))
}

fn length(children: &[Term]) -> Option<Term> {
    let [input] = children else {
        return None;
    };
    let chars = text(input)?.chars().count();
    i64::try_from(chars).ok().map(number)
}
