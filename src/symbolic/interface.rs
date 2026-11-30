//! A small Maple-compatible `interface` variable registry.
//!
//! Maple's `interface` command queries or changes options that affect display,
//! not computation. The calculator only has a text REPL, so this module keeps
//! the handful of settings that can be represented here: a query returns the
//! current value and an assignment returns the previous one.

use std::cell::Cell;

use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

thread_local! {
    static DISPLAY_PRECISION: Cell<i64> = const { Cell::new(-1) };
    static SHOW_ASSUMED: Cell<bool> = const { Cell::new(true) };
    static QUIET: Cell<bool> = const { Cell::new(false) };
    static SCREEN_WIDTH: Cell<i64> = const { Cell::new(80) };
}

fn normalize(name: &str) -> String {
    name.trim()
        .trim_matches(|c: char| c == '\'' || c == '`')
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn int_term(value: i64) -> Term {
    Term::Num(Value::from_int(i128::from(value)))
}

fn bool_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

/// The value Maple reports for a supported interface variable.
#[must_use]
pub fn query(name: &str) -> Option<Term> {
    match normalize(name).as_str() {
        "displayprecision" => Some(int_term(DISPLAY_PRECISION.with(Cell::get))),
        "showassumed" => Some(int_term(i64::from(SHOW_ASSUMED.with(Cell::get)))),
        "quiet" => Some(bool_term(QUIET.with(Cell::get))),
        "screenwidth" => Some(int_term(SCREEN_WIDTH.with(Cell::get))),
        "ansi" => Some(bool_term(false)),
        "echo" => Some(int_term(1)),
        "version" => Some(Term::Var(env!("CARGO_PKG_VERSION").to_owned())),
        _ => None,
    }
}

fn int_value(term: &Term) -> Option<i64> {
    match term {
        Term::Num(Value::Exact(rational)) if rational.den == 1 => i64::try_from(rational.num).ok(),
        _ => None,
    }
}

fn bool_value(term: &Term) -> Option<bool> {
    match term {
        Term::Var(name) if name == "true" => Some(true),
        Term::Var(name) if name == "false" => Some(false),
        Term::Num(value) if value.is_zero() => Some(false),
        Term::Num(_) => Some(true),
        _ => None,
    }
}

/// Sets a supported interface variable and returns the value it had before.
#[must_use]
pub fn set(name: &str, value: &Term) -> Option<Term> {
    match normalize(name).as_str() {
        "displayprecision" => {
            let next = int_value(value)?;
            Some(int_term(DISPLAY_PRECISION.replace(next)))
        }
        "showassumed" => {
            let next = bool_value(value)?;
            Some(int_term(i64::from(SHOW_ASSUMED.replace(next))))
        }
        "quiet" => {
            let next = bool_value(value)?;
            Some(bool_term(QUIET.replace(next)))
        }
        "screenwidth" => {
            let next = int_value(value)?;
            Some(int_term(SCREEN_WIDTH.replace(next)))
        }
        // Read-only options report their value and ignore an assignment.
        "ansi" | "echo" | "version" => query(name),
        _ => None,
    }
}
