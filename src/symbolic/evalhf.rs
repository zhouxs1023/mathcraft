//! Queries about Maple's hardware-float evaluator.
//!
//! Maple documents the functions handled directly by `evalhf` in the
//! `evalhf/fcnlist` help topic. Keeping the list here lets the calculator
//! answer that topic without reading the slash as division.

use crate::symbolic::pipeline::Term;

/// Function names handled directly by Maple's `evalhf`.
///
/// The operator spellings keep their Maple backticks, so the list prints the
/// same way the help page writes them.
pub const HANDLED_FUNCTIONS: &[&str] = &[
    "abs",
    "add",
    "arccos",
    "arccosh",
    "arccot",
    "arccoth",
    "arccsc",
    "arccsch",
    "arcsec",
    "arcsech",
    "arcsin",
    "arcsinh",
    "arctan",
    "arctanh",
    "array",
    "BesselI",
    "BesselJ",
    "BesselK",
    "BesselY",
    "binomial",
    "ceil",
    "cos",
    "cosh",
    "cot",
    "coth",
    "csc",
    "csch",
    "csgn",
    "Dirac",
    "erf",
    "erfc",
    "error",
    "evalb",
    "evalf",
    "evalhf",
    "exp",
    "factorial",
    "Float",
    "floor",
    "frac",
    "GAMMA",
    "HankelH1",
    "HankelH2",
    "Heaviside",
    "iquo",
    "irem",
    "length",
    "ln",
    "lnGAMMA",
    "log",
    "log10",
    "lprint",
    "map",
    "max",
    "min",
    "mod",
    "modp",
    "mods",
    "mul",
    "piecewise",
    "print",
    "Product",
    "product",
    "return",
    "round",
    "sec",
    "sech",
    "signum",
    "sin",
    "sinh",
    "sqrt",
    "Sum",
    "sum",
    "surd",
    "tan",
    "tanh",
    "time",
    "trunc",
    "userinfo",
    "zip",
    "`**`",
    "`*`",
    "`+`",
    "`/`",
    "`^`",
];

/// Builds the Maple list printed for `evalhf/fcnlist`.
#[must_use]
pub fn fcnlist() -> Term {
    Term::Call(
        "list".to_owned(),
        HANDLED_FUNCTIONS
            .iter()
            .map(|name| Term::Var((*name).to_owned()))
            .collect(),
    )
}

/// Reports whether `name` is one of the directly handled functions.
#[must_use]
pub fn is_handled(name: &str) -> bool {
    HANDLED_FUNCTIONS
        .iter()
        .any(|candidate| unquote(candidate) == unquote(name))
}

/// Whether every function call in `term` is one Maple's hardware evaluator
/// handles directly. Free symbols are rejected: `evalhf` needs numeric input.
#[must_use]
pub fn supports(term: &Term) -> bool {
    match term {
        Term::Num(_) | Term::Const(_) => true,
        Term::Var(_) => false,
        Term::Op(_, args) => args.iter().all(supports),
        Term::Call(name, args) => is_handled(name) && args.iter().all(supports),
    }
}

fn unquote(name: &str) -> &str {
    name.strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
        .unwrap_or(name)
}
