//! Mathematica-shaped expressions: the world Rubi's rules are written in.
//!
//! Rubi's rules are Mathematica definitions, so matching needs the same shape
//! Mathematica matches against — `Plus`, `Times`, `Power`, `Log` — plus
//! pattern variables. [`Expr`] is that shape, kept apart from [`Term`] so
//! pattern-only nodes never leak into the calculator's terms.
//!
//! | direction | entry point |
//! |-----------|-------------|
//! | [`Term`] → [`Expr`] | [`Expr::from_term`] |
//! | [`Expr`] → [`Term`] | [`Expr::to_term`] |
//!
//! Both conversions normalise the way Mathematica evaluates: `x + 0` is `x`,
//! `1*x` is `x`, `x^1` is `x`, and `a - b` is `a + (-1)*b`. Without that,
//! `a_. + b_.*x_` would miss `3 + 2*x` only because one side kept a shape the
//! other had folded away.

use std::fmt;

use crate::dag::symbol::OpKind;
use crate::symbolic::diff::{add, call, div, mul, pow};
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::{Rat, Value};

/// A Mathematica-shaped expression, with pattern nodes for rule matching.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A number: exact rational or float.
    Num(Value),
    /// A symbol: `x`, `a`, `Pi`, `E`.
    Sym(String),
    /// `head[args...]`: `Plus`, `Times`, `Power`, `Log`, `Int`, …
    Call(String, Vec<Self>),
    /// A pattern variable: `x_`, `x__`, `x_.`, `x_Symbol`.
    Pattern(Pattern),
}

/// A Rubi pattern variable.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// The binding name, or `None` for an anonymous `_`.
    pub name: Option<String>,
    /// How many arguments the pattern consumes.
    pub kind: BlankKind,
    /// The `_Head` or `_?test` constraint, if any.
    pub head: Option<PatternHead>,
}

/// How many arguments a pattern consumes.
#[derive(Clone, Debug, PartialEq)]
pub enum BlankKind {
    /// `x_`: exactly one argument.
    Single,
    /// `x_.`: zero or one, defaulting to the enclosing head's identity.
    Optional(Option<Box<Expr>>),
    /// `x__`: one or more arguments.
    Sequence,
    /// `x___`: zero or more arguments.
    NullSequence,
}

/// The `_Head` / `_?test` part of a pattern.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternHead {
    /// `x_Symbol`: the argument's head must be this one.
    Head(String),
    /// `x_?IntegerQ`: the named predicate must hold.
    Test(String),
}

impl Expr {
    /// The symbol `name`.
    pub fn sym(name: impl Into<String>) -> Self {
        Self::Sym(name.into())
    }

    /// `head[args...]`.
    pub fn call(head: impl Into<String>, args: Vec<Self>) -> Self {
        Self::Call(head.into(), args)
    }

    /// The exact integer `v`.
    pub fn from_int(v: i128) -> Self {
        Self::Num(Value::from_int(v))
    }

    /// The head name a rule index keys on: `"Plus"`, `"Num"`, `"Sym"`, or
    /// `"*"` for a pattern that matches any head.
    pub fn head(&self) -> &str {
        match self {
            Self::Num(_) => "Num",
            Self::Sym(_) => "Sym",
            Self::Call(name, _) => name,
            Self::Pattern(_) => "*",
        }
    }

    /// Whether `name` occurs as a symbol anywhere in the expression.
    pub fn mentions(&self, name: &str) -> bool {
        match self {
            Self::Sym(symbol) => symbol == name,
            Self::Call(_, args) => args.iter().any(|arg| arg.mentions(name)),
            Self::Num(_) | Self::Pattern(_) => false,
        }
    }

    /// Mathematica's eager folding of the shapes Rubi matches on.
    #[must_use]
    pub fn normalize(self) -> Self {
        match self {
            Self::Call(head, args) => {
                let args: Vec<Self> = args.into_iter().map(Self::normalize).collect();
                match head.as_str() {
                    "Plus" => Self::flat_plus(args),
                    "Times" => Self::flat_times(args),
                    "Power" => Self::flat_power(args),
                    // Mathematica has no `Sqrt` or `Exp` node: both are
                    // `Power` with a particular exponent or base.
                    "Sqrt" => match <[Self; 1]>::try_from(args) {
                        Ok([base]) => Self::flat_power(vec![base, half()]),
                        Err(args) => Self::Call("Sqrt".into(), args),
                    },
                    "Exp" => match <[Self; 1]>::try_from(args) {
                        Ok([argument]) => Self::flat_power(vec![Self::sym("E"), argument]),
                        Err(args) => Self::Call("Exp".into(), args),
                    },
                    _ => Self::Call(head, args),
                }
            }
            other => other,
        }
    }

    /// Lowers a calculator term into Rubi's world.
    pub fn from_term(term: &Term) -> Self {
        match term {
            Term::Num(value) => Self::Num(*value),
            Term::Const("pi") => Self::sym("Pi"),
            Term::Const("e") => Self::sym("E"),
            Term::Const(name) => Self::sym(*name),
            Term::Var(name) => Self::Sym(name.clone()),
            Term::Op(op, args) => Self::from_operator(*op, args),
            Term::Call(name, args) => Self::Call(
                mathematica_name(name),
                args.iter().map(Self::from_term).collect(),
            ),
        }
        .normalize()
    }

    /// Lifts a Rubi expression back into a calculator term.
    ///
    /// `None` means the expression still holds a pattern node, which no term
    /// can represent; callers treat that as "this rule does not apply".
    pub fn to_term(&self) -> Option<Term> {
        match self {
            Self::Num(value) => Some(Term::Num(*value)),
            Self::Sym(name) => Some(match name.as_str() {
                "Pi" => Term::Const("pi"),
                "E" => Term::Const("e"),
                "I" => Term::Num(Value::I),
                _ => Term::Var(name.clone()),
            }),
            Self::Pattern(_) => None,
            Self::Call(head, args) => match head.as_str() {
                "Plus" => Some(add(args.iter().map(Self::to_term).collect::<Option<Vec<_>>>()?)),
                "Times" => times_to_term(args),
                "Power" => power_to_term(args),
                "Mod" => {
                    let [left, right] = args.as_slice() else {
                        return None;
                    };
                    Some(Term::Op(
                        OpKind::Mod,
                        vec![left.to_term()?, right.to_term()?],
                    ))
                }
                name => Some(Term::Call(
                    maple_name(name),
                    args.iter().map(Self::to_term).collect::<Option<Vec<_>>>()?,
                )),
            },
        }
    }

    /// `op[args...]` with subtraction and negation folded into `Plus`/`Times`.
    fn from_operator(op: OpKind, args: &[Term]) -> Self {
        match op {
            OpKind::Add => Self::Call("Plus".into(), args.iter().map(Self::from_term).collect()),
            OpKind::Sub => {
                let mut terms: Vec<Self> = Vec::with_capacity(args.len());
                for (index, arg) in args.iter().enumerate() {
                    if index == 0 {
                        terms.push(Self::from_term(arg));
                    } else {
                        terms.push(Self::Call(
                            "Times".into(),
                            vec![Self::from_int(-1), Self::from_term(arg)],
                        ));
                    }
                }
                Self::Call("Plus".into(), terms)
            }
            OpKind::Mul => Self::Call("Times".into(), args.iter().map(Self::from_term).collect()),
            OpKind::Div => {
                let [numerator, denominator] = args else {
                    return Self::Call("Div".into(), args.iter().map(Self::from_term).collect());
                };
                Self::Call(
                    "Times".into(),
                    vec![
                        Self::from_term(numerator),
                        Self::Call(
                            "Power".into(),
                            vec![Self::from_term(denominator), Self::from_int(-1)],
                        ),
                    ],
                )
            }
            OpKind::Pow => {
                let [base, exponent] = args else {
                    return Self::Call("Power".into(), args.iter().map(Self::from_term).collect());
                };
                Self::Call(
                    "Power".into(),
                    vec![Self::from_term(base), Self::from_term(exponent)],
                )
            }
            OpKind::Neg => Self::Call(
                "Times".into(),
                vec![
                    Self::from_int(-1),
                    args.first().map_or(Self::from_int(1), Self::from_term),
                ],
            ),
            OpKind::Mod => Self::Call("Mod".into(), args.iter().map(Self::from_term).collect()),
        }
    }

    /// `Plus` with nested sums flattened, zero dropped, constants added up.
    fn flat_plus(args: Vec<Self>) -> Self {
        let mut terms: Vec<Self> = Vec::new();
        let mut constant: Option<Value> = None;
        for arg in args {
            match arg {
                Self::Call(head, inner) if head == "Plus" => terms.extend(inner),
                Self::Num(value) => {
                    constant = Some(constant.map_or(value, |sum| sum.add(value)));
                }
                other => terms.push(other),
            }
        }
        if let Some(value) = constant
            && !is_zero_value(value)
        {
            terms.insert(0, Self::Num(value));
        }
        single_or(terms, "Plus", 0)
    }

    /// `Times` with nested products flattened, one dropped, numeric factors
    /// multiplied together, and an exact zero absorbing the product.
    fn flat_times(args: Vec<Self>) -> Self {
        let mut factors: Vec<Self> = Vec::new();
        let mut constant: Option<Value> = None;
        for arg in args {
            match arg {
                Self::Call(head, inner) if head == "Times" => factors.extend(inner),
                Self::Num(value) => {
                    if is_zero_value(value) {
                        return Self::Num(Value::from_int(0));
                    }
                    constant = Some(constant.map_or(value, |product| product.mul(value)));
                }
                other => factors.push(other),
            }
        }
        if let Some(value) = constant
            && !is_one_value(value)
        {
            factors.insert(0, Self::Num(value));
        }
        single_or(factors, "Times", 1)
    }

    /// `x^1` is `x` and `x^0` is `1`.
    fn flat_power(mut args: Vec<Self>) -> Self {
        if args.len() != 2 {
            return Self::Call("Power".into(), args);
        }
        let exponent = args.pop().unwrap_or_else(|| Self::from_int(0));
        let base = args.pop().unwrap_or_else(|| Self::from_int(0));
        if is_one(&exponent) {
            return base;
        }
        if is_zero(&exponent) {
            return Self::from_int(1);
        }
        Self::Call("Power".into(), vec![base, exponent])
    }
}

/// Collapses a one-element (or empty) argument list onto its head's identity.
fn single_or(mut args: Vec<Expr>, head: &str, identity: i128) -> Expr {
    match args.len() {
        0 => Expr::from_int(identity),
        1 => args.remove(0),
        _ => Expr::Call(head.to_owned(), args),
    }
}

/// The exact exponent `1/2`, which is how Mathematica stores `Sqrt`.
fn half_ratio() -> Rat {
    Rat::new(1, 2).unwrap_or(Rat::from_int(0))
}

/// The expression `1/2`.
fn half() -> Expr {
    Expr::Num(Value::Exact(half_ratio()))
}

/// `a*b^-n*...` as a quotient, so `1/x` renders as `1/x` and not `x^(-1)`.
fn times_to_term(args: &[Expr]) -> Option<Term> {
    let mut numerators: Vec<Term> = Vec::new();
    let mut denominators: Vec<Term> = Vec::new();
    for arg in args {
        if let Expr::Call(head, parts) = arg
            && head == "Power"
            && let [base, Expr::Num(Value::Exact(exponent))] = parts.as_slice()
            && exponent.num < 0
            && let Some(positive) = exponent.neg()
        {
            denominators.push(pow(base.to_term()?, Term::Num(Value::Exact(positive))));
            continue;
        }
        numerators.push(arg.to_term()?);
    }
    let numerator = mul(numerators);
    if denominators.is_empty() {
        Some(numerator)
    } else {
        Some(div(numerator, mul(denominators)))
    }
}

/// `Power` as a term: `x^-1` becomes a quotient and `x^(1/2)` a `sqrt` call,
/// both of which are the shapes the rest of the engine already normalises.
fn power_to_term(args: &[Expr]) -> Option<Term> {
    let [base, exponent] = args else {
        return None;
    };
    let base = base.to_term()?;
    if let Expr::Num(Value::Exact(exponent)) = exponent {
        if *exponent == half_ratio() {
            return Some(call("sqrt", base));
        }
        if exponent.num < 0
            && let Some(positive) = exponent.neg()
        {
            return Some(div(
                Term::Num(Value::from_int(1)),
                pow(base, Term::Num(Value::Exact(positive))),
            ));
        }
    }
    Some(pow(base, exponent.to_term()?))
}

/// The Mathematica spelling of a calculator function name.
fn mathematica_name(name: &str) -> String {
    let mapped = match name {
        "ln" | "log" => "Log",
        "exp" => "Exp",
        "abs" => "Abs",
        "sqrt" => "Sqrt",
        "arctan" => "ArcTan",
        "arcsin" => "ArcSin",
        "arccos" => "ArcCos",
        "arcsec" => "ArcSec",
        "arccsc" => "ArcCsc",
        "arccot" => "ArcCot",
        "arcsinh" => "ArcSinh",
        "arccosh" => "ArcCosh",
        "arctanh" => "ArcTanh",
        "arcsech" => "ArcSech",
        "arccsch" => "ArcCsch",
        "arccoth" => "ArcCoth",
        "sinh" => "Sinh",
        "cosh" => "Cosh",
        "tanh" => "Tanh",
        "sech" => "Sech",
        "csch" => "Csch",
        "coth" => "Coth",
        "sec" => "Sec",
        "csc" => "Csc",
        "cot" => "Cot",
        other => other,
    };
    mapped.to_owned()
}

/// The calculator spelling of a Mathematica function name.
fn maple_name(name: &str) -> String {
    let mapped = match name {
        "Log" => "ln",
        "Exp" => "exp",
        "Abs" => "abs",
        "Sqrt" => "sqrt",
        "ArcTan" => "arctan",
        "ArcSin" => "arcsin",
        "ArcCos" => "arccos",
        "ArcSec" => "arcsec",
        "ArcCsc" => "arccsc",
        "ArcCot" => "arccot",
        "ArcSinh" => "arcsinh",
        "ArcCosh" => "arccosh",
        "ArcTanh" => "arctanh",
        "ArcSech" => "arcsech",
        "ArcCsch" => "arccsch",
        "ArcCoth" => "arccoth",
        "Sin" => "sin",
        "Cos" => "cos",
        "Tan" => "tan",
        "Sinh" => "sinh",
        "Cosh" => "cosh",
        "Tanh" => "tanh",
        "Sech" => "sech",
        "Csch" => "csch",
        "Coth" => "coth",
        "Sec" => "sec",
        "Csc" => "csc",
        "Cot" => "cot",
        other => other,
    };
    mapped.to_owned()
}

/// Whether an expression is exactly zero.
fn is_zero(expr: &Expr) -> bool {
    matches!(expr, Expr::Num(value) if is_zero_value(*value))
}

/// Whether an expression is exactly one.
fn is_one(expr: &Expr) -> bool {
    matches!(expr, Expr::Num(value) if is_one_value(*value))
}

/// Whether a value is exactly zero, in its exact or float form.
fn is_zero_value(value: Value) -> bool {
    match value {
        Value::Exact(rational) => rational.num == 0,
        Value::Float(float) => float == 0.0,
        _ => false,
    }
}

/// Whether a value is exactly one, in its exact or float form.
fn is_one_value(value: Value) -> bool {
    match value {
        Value::Exact(rational) => rational.num == rational.den,
        Value::Float(float) => float == 1.0,
        _ => false,
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.to_term() {
            Some(term) => write!(
                formatter,
                "{}",
                crate::symbolic::render::render(&term, 10)
            ),
            None => write!(formatter, "{self:?}"),
        }
    }
}
