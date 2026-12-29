//! Text to terms: the evaluation pipeline.
//!
//! [`evaluate`] normalises the input line, rewrites it, hands it to the
//! library's `nom` parser and lowers the resulting DAG. [`lower`] turns the
//! DAG into a [`Term`] tree without doing any arithmetic — that separation is
//! what lets an expression keep its free symbols.
//!
//! [`collapse`] is the other half: it evaluates a term tree, but only as long
//! as no free symbol is left, and reports `None` as soon as one appears.
//!
//! ```text
//! text --source--> parser --lower--> Term --collapse--> Value --> answer
//!                              \--render--> infix text (when a symbol remains)
//! ```

use std::cell::Cell;

use crate::dag::builder::DagBuilder;
use crate::dag::node::{DagNode, DagNodeId};
use crate::dag::symbol::{OpKind, SymbolKind};
use crate::parser::{PrecedenceTable, parse_with_table};

use crate::packages;
use crate::symbolic::builtins::{call_builtin, constant_symbol};
use crate::symbolic::expand;
use crate::symbolic::source::{DECIMAL_MARKER, normalize, to_source};
use crate::symbolic::value::{Algebraic, Rat, Value, floor_mod, power_checked};

thread_local! {
    /// `convert(..., surd)` and `simplify(..., radical)` need the *written*
    /// negative rational power, not its signed-real value. They are the only
    /// commands that set this while their expression is lowered.
    static PRESERVE_RADICAL_POWERS: Cell<bool> = Cell::new(false);
}

fn preserve_radical_powers() -> bool {
    PRESERVE_RADICAL_POWERS.with(Cell::get)
}

/// Normalized text → DAG → symbolic term.
pub fn evaluate<F>(src: &str, resolve: F) -> Result<Term, EvalError>
where
    F: Fn(&str) -> Term,
{
    let normalized = normalize(src);
    let normalized = normalized.trim();
    let normalized = normalized.strip_suffix(';').unwrap_or(normalized).trim();
    if normalized.is_empty() {
        return Err(EvalError::Fatal("empty expression".to_owned()));
    }

    let prepared = to_source(normalized);
    let mut builder = DagBuilder::new();
    match parse_with_table(&prepared, &mut builder, &precedence_table()) {
        Ok(root) => Ok(lower(&builder, root, &resolve)),
        Err(e) => {
            let message = e.message.to_ascii_lowercase();
            // Only an error sitting at the very end of the input means "keep
            // typing"; `1..2` fails on a stray dot and must be reported at once.
            let at_end = e.span.offset >= prepared.len();
            let wants_more = message.contains("end of input")
                || message.contains("incomplete")
                || ((message.contains("expected ','") || message.contains("expected closing"))
                    && at_end);
            if wants_more {
                Err(EvalError::Incomplete)
            } else {
                Err(EvalError::Fatal(e.to_string()))
            }
        }
    }
}

/// The operator table handed to the parser: the six built-ins plus Maple's
/// word operator `mod` (`10 mod 3`), which the table lowers to a function call.
pub fn precedence_table() -> PrecedenceTable {
    let mut table = PrecedenceTable::default_table();
    // Arithmetic is moved up one level from the default table so that the
    // relational operators can sit between `+`/`-` and `=`. With the default
    // levels a relation shared the level of `+`, and `a < b+c` parsed as
    // `(a<b)+c`.
    table.register_op("+", 5, false);
    table.register_op("-", 5, false);
    table.register_op("*", 6, false);
    table.register_op("/", 6, false);
    table.register_op("%", 6, false);
    table.register_op("^", 7, true);
    table.register_op("mod", 6, false);
    // `=` is Maple's equation operator: `x=2` builds `eq(x, 2)`, the node the
    // calculus commands (`solve`, `limit`, `eval`) consume. It binds tighter
    // than `and`/`or` so `x=1 and y=2` reads as `(x=1) and (y=2)`.
    table.register_op("=", 3, false);
    // `..` is Maple's range operator: `x=0..1` builds `eq(x, ..(0, 1))`, used
    // by `fsolve(eq, x, a..b)` to bound the search interval. It binds more
    // loosely than `+`/`-` so `a..b+c` is the range `a..(b+c)`, but tighter
    // than `=` so `x=0..1` reads as `x=(0..1)`.
    table.register_op("..", 4, false);
    // `$` is Maple's repetition operator: `x$2` builds `$(x, 2)`, used by
    // `diff(f, x$2)` for higher-order derivatives.
    table.register_op("$", 8, false);
    // `.` is Maple's matrix multiplication operator: `A.B` builds
    // `eq?` no — `MatrixMultiply(A, B)`.
    table.register_op(".", 7, false);
    // `&^` is Maple's inert power operator: `x &^ 3` is `Power(x, 3)`.
    table.register_op("&^", 7, true);
    // Maple's relational operators. They bind looser than arithmetic but
    // tighter than the logical connectives, so `x^2+1 > 0` compares two sums.
    table.register_op("<", 4, false);
    table.register_op(">", 4, false);
    table.register_op("<=", 4, false);
    table.register_op(">=", 4, false);
    table.register_op("<>", 4, false);
    // `x::integer` is Maple's type assertion. It binds like a relation, so
    // `x+1::positive` asserts the sum, not just the constant.
    table.register_op("::", 4, false);
    // Maple's word connectives: `and` binds tighter than `or`, and both bind
    // looser than equations, so `x=1 and y=2` groups the two equations first.
    table.register_op("and", 2, false);
    table.register_op("or", 1, false);
    // `expr assuming cond` carries a local assumption; it binds looser than
    // everything else, including `or`.
    table.register_op("assuming", 0, false);
    table
}

/// Lowers a DAG into a structural term tree — no arithmetic happens here.
///
/// Keeping the structure is what lets `a/b` come back as `a/b` instead of an
/// error: arithmetic is applied later, and only to the parts of the tree that
/// have no free symbols left.
fn node_label<'a>(builder: &'a DagBuilder, id: DagNodeId) -> Option<&'a str> {
    let node = builder.arena().get(id)?;
    match node.kind {
        SymbolKind::Function(fid) => builder.function_name(fid),
        SymbolKind::Variable(sym) => builder.registry().name(sym),
        _ => None,
    }
}

/// Whether this whole expression is an argument of a conversion that reads the
/// literal radical rather than its signed-real value.
fn wants_symbolic_radical_powers(builder: &DagBuilder, root: DagNodeId) -> bool {
    let Some(node) = builder.arena().get(root) else {
        return false;
    };
    let SymbolKind::Function(fid) = node.kind else {
        return false;
    };
    let Some(name) = builder.function_name(fid) else {
        return false;
    };
    let form_id = node.children.as_slice().get(1).copied();
    let form = form_id.and_then(|id| {
        let form_node = builder.arena().get(id)?;
        if let SymbolKind::Function(form_fid) = form_node.kind
            && builder.function_name(form_fid) == Some("uneval")
        {
            return form_node
                .children
                .as_slice()
                .first()
                .copied()
                .and_then(|inner| node_label(builder, inner));
        }
        node_label(builder, id)
    });
    match name {
        "convert" => form == Some("surd"),
        "simplify" => form == Some("radical"),
        _ => false,
    }
}

/// Lowers a parsed DAG into a symbolic term, folding numeric subexpressions.
pub fn lower<F>(builder: &DagBuilder, root: DagNodeId, resolve: &F) -> Term
where
    F: Fn(&str) -> Term,
{
    let previous = PRESERVE_RADICAL_POWERS.with(|flag| {
        flag.replace(wants_symbolic_radical_powers(builder, root))
    });
    let arena = builder.arena();
    let mut stack: Vec<(DagNodeId, usize)> = Vec::new();
    let mut done: Vec<Term> = Vec::new();
    stack.push((root, 0));

    while let Some(&(id, cursor)) = stack.last() {
        let Some(node) = arena.get(id) else {
            continue;
        };
        let kids = node.children.as_slice();

        if cursor < kids.len() {
            if let Some(frame) = stack.last_mut() {
                frame.1 = cursor + 1;
            }
            let child = kids[cursor];
            stack.push((child, 0));
            continue;
        }

        stack.pop();
        let split = done.len().saturating_sub(kids.len());
        let children = done.split_off(split);
        done.push(term_of(node, children, builder, resolve));
    }

    let answer = done
        .pop()
        .unwrap_or(Term::Num(Value::Float(f64::NAN)));
    PRESERVE_RADICAL_POWERS.with(|flag| flag.set(previous));
    answer
}

/// Lowers one DAG node once its children have already been lowered.
pub fn term_of<F>(node: &DagNode, children: Vec<Term>, builder: &DagBuilder, resolve: &F) -> Term
where
    F: Fn(&str) -> Term,
{
    // A child that is already expanded keeps the whole node expanded, so
    // printing cannot undo what the user asked for: `a+expand(x*y+x)` comes
    // back as `x*y+a+x`, not as `a+(x*y+x)`.
    let expanded = children
        .iter()
        .any(|child| expand::expanded(child).is_some());
    match node.kind {
        SymbolKind::Constant(v) => Term::Num(Value::literal(v)),
        SymbolKind::Variable(sym) => {
            let name = builder.registry().name(sym).unwrap_or("?");
            crate::symbolic::calculus::pending_assignment(name).unwrap_or_else(|| resolve(name))
        }
        SymbolKind::Operator(op) => keep_expanded(Term::Op(op, children), expanded),
        SymbolKind::Function(fid) => {
            let raw_name = builder.function_name(fid).unwrap_or("<anonymous>");
            // The parser marks word-operator `mod` until `+`/`-` have folded its
            // left operand in; by lowering time it is just `mod`.
            let name = if raw_name == "__mod_infix" {
                "mod"
            } else {
                raw_name
            };
            // `expr assuming cond` installs `cond` only while `expr` is
            // lowered, so `is` and `simplify` inside it see the local
            // assumption without touching the session registry afterwards.
            if name == "assuming"
                && children.len() == 2
                && let Some(&first) = node.children.as_slice().first()
            {
                let condition = &children[1];
                let (term, variables) = crate::symbolic::assumptions::with_assumptions(
                    std::slice::from_ref(condition),
                    || {
                        (
                            lower(builder, first, resolve),
                            crate::symbolic::assumptions::session_assumptions(),
                        )
                    },
                );
                let mut options = crate::symbolic::simplify_options::Options::default();
                options.absorb_variables(&variables);
                return crate::symbolic::simplify_options::simplify(&term, &options);
            }
            // The decimal-literal marker only pins the value's exactness; it is
            // never shown, so it goes away the moment the DAG is lowered. The
            // DAG stores `f64`, so `Value::literal` alone would turn `1.` back
            // into the exact `1`.
            if name == DECIMAL_MARKER
                && children.len() == 1
                && let Some(Term::Num(value)) = children.first()
            {
                return Term::Num(Value::from_f64(value.to_f64()));
            }
            // `expand(...)` is evaluated right here, while the structure is
            // still there to distribute; the marker it returns is what keeps
            // the printer from re-factoring the result.
            if name == expand::NAME
                && children.len() == 1
                && let Some(child) = children.first()
            {
                return expand::expand(child);
            }
            // Maple's unevaluated name `'t'` must keep the symbol itself even
            // when the session has bound `t`: quoting is what suppresses that
            // lookup. Read the child from the DAG rather than its lowered form.
            if name == "uneval"
                && children.len() == 1
                && let Some(&child) = node.children.as_slice().first()
                && let Some(child_node) = builder.arena().get(child)
                && let SymbolKind::Variable(symbol) = child_node.kind
                && let Some(raw) = builder.registry().name(symbol)
            {
                return Term::Call("uneval".to_owned(), vec![Term::Var(raw.to_owned())]);
            }
            // A string literal keeps its text verbatim. Read it from the DAG
            // so a word such as `pi` is not resolved into a constant.
            if name == "__string"
                && children.len() == 1
                && let Some(&child) = node.children.as_slice().first()
                && let Some(child_node) = builder.arena().get(child)
                && let SymbolKind::Variable(symbol) = child_node.kind
                && let Some(raw) = builder.registry().name(symbol)
            {
                return Term::Call("__string".to_owned(), vec![Term::Var(raw.to_owned())]);
            }
            // `eval`, `limit`, `solve` and `simplify` read the tree itself —
            // their answers are still symbolic — so they run here too, while
            // the equations and free symbols they need are still in place.
            if let Some(term) = crate::symbolic::calculus::command(name, &children) {
                return keep_expanded(term, expanded);
            }
            keep_expanded(Term::Call(name.to_owned(), children), expanded)
        }
        SymbolKind::ControlFlow(_) => Term::Call("<control-flow>".to_owned(), children),
    }
}

/// Re-wraps a lowered node as an expansion when one of its children already
/// is one, so the whole expression prints expanded rather than only the part
/// the user marked.
fn keep_expanded(term: Term, expanded: bool) -> Term {
    if expanded {
        expand::expand(&term)
    } else {
        term
    }
}

// ===========================================================================
// Symbolic terms
// ===========================================================================

/// A lowered expression: either a number or a fragment that still needs to be
/// shown back to the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    /// A fully reduced number (exact rational or float).
    Num(Value),
    /// A named constant: `pi`, `e`, `tau`, … Collapses to its float value once
    /// no free symbol remains in the expression.
    Const(&'static str),
    /// A free symbol: `a` in `a/b`.
    Var(String),
    /// An operator applied to already-lowered operands.
    Op(OpKind, Vec<Self>),
    /// A function applied to already-lowered arguments.
    Call(String, Vec<Self>),
}

/// Adds or subtracts two values, keeping an exact sum symbolic (`None`) when
/// the operands live in different radical fields.
///
/// Maple prints `sqrt(2)+sqrt(3)` rather than a decimal, while `sqrt(2)+sqrt(8)`
/// collapses to `3*sqrt(2)` and `sqrt(2)+0.5` evaluates because a float is
/// involved. Rationals that overflow `i128` keep the old float fallback.
fn add_exact_or_symbolic(a: Value, b: Value, subtract: bool) -> Option<Value> {
    if a.is_exact() && b.is_exact() && (a.has_surd() || b.has_surd()) {
        return if subtract {
            a.sub_exact(b)
        } else {
            a.add_exact(b)
        };
    }
    Some(if subtract { a.sub(b) } else { a.add(b) })
}

/// Evaluates `term` when it contains no free symbols.
///
/// `Ok(None)` means "there is a free symbol, keep it symbolic"; `Err` carries
/// a user-facing message (unknown function, wrong arity, …).
pub fn collapse(term: &Term) -> Result<Option<Value>, String> {
    match term {
        Term::Num(value) => Ok(Some(*value)),
        Term::Const(name) => Ok(Some(constant_symbol(name))),
        Term::Var(_) => Ok(None),
        Term::Op(op, children) => {
            let Some(args) = collapse_all(children)? else {
                return Ok(None);
            };
            let a = args.first().copied().unwrap_or(Value::Float(f64::NAN));
            let b = args.get(1).copied().unwrap_or(Value::Float(f64::NAN));
            let value = match op {
                OpKind::Add | OpKind::Sub | OpKind::Mul | OpKind::Div => {
                    let mut iter = args.iter().copied();
                    let Some(mut accumulated) = iter.next() else {
                        return Ok(None);
                    };
                    for argument in iter {
                        let folded = match op {
                            OpKind::Add => add_exact_or_symbolic(accumulated, argument, false),
                            OpKind::Sub => add_exact_or_symbolic(accumulated, argument, true),
                            OpKind::Mul => Some(accumulated.mul(argument)),
                            _ => Some(accumulated.div(argument)),
                        };
                        let Some(next) = folded else {
                            return Ok(None);
                        };
                        accumulated = next;
                    }
                    accumulated
                }
                // `convert(..., surd)` and `simplify(..., radical)` read the
                // written power, so a negative base with an odd denominator
                // stays structural there instead of collapsing to its real
                // root. Ordinary evaluation keeps the signed-real convention.
                OpKind::Pow => {
                    if preserve_radical_powers()
                        && matches!(a, Value::Exact(rational) if rational.num < 0)
                        && matches!(b, Value::Exact(exponent) if exponent.den > 1 && exponent.den % 2 == 1)
                    {
                        return Ok(None);
                    }
                    power_checked(a, b)?
                }
                OpKind::Mod => floor_mod(a, b),
                OpKind::Neg => a.neg(),
            };
            Ok(Some(value))
        }
        Term::Call(name, children) => {
            // `gcd`/`lcm` report a domain error by handing back this marker;
            // turning it into `Err` here lets the CLI print the message once,
            // instead of leaving a placeholder in the answer.
            if name == "__error"
                && let [Term::Var(message)] = children.as_slice()
            {
                return Err(message.clone());
            }
            // An equation stays symbolic: `x=2` is a statement, not a value,
            // even when both sides are plain numbers (`5=2`).
            if name == "eq" && children.len() == 2 {
                return Ok(None);
            }
            // Some function nodes are statements or containers rather than
            // values, and a calculus command whose arguments do not match its
            // shape is handed back as it was read instead of an error.
            if name == "eq" && children.len() == 2
                || name == ".."
                || name == "$"
                || name == "RootOf"
                || matches!(
                    name.as_str(),
                    "set"
                        | "list"
                        | "Lcm"
                        | "gcdex"
                        | "eval"
                        | "limit"
                        | "solve"
                        | "isolate"
                        | "fsolve"
                        | "isolve"
                        | "simplify"
                        | "__hold"
                        | "numer"
                        | "denom"
                        | "coeff"
                        | "coeffs"
                        | "content"
                        | "resultant"
                        | "discrim"
                        | "lcoeff"
                        | "tcoeff"
                        | "degree"
                        | "ldegree"
                        | "uneval"
                         | "__quoted_call"
                        | "evalb"
                         | "interface"
                         | "help"
                         | "example"
                         | "gc"
                         | "evalhf"
                        | "__string"
                        | "__sub"
                        | "subs"
                        | "algsubs"
                        | "sort"
                        | "indets"
                        | "has"
                        | "subsop"
                        | "evalindets"
                        | "collect"
                        | "combine"
                        | "factor"
                        | "normal"
                        | "convert"
                         | "polar"
                         | "charfcn"
                        | "diff"
                        | "int"
                        | "series"
                        | "taylor"
                        | "sum"
                        | "eliminate"
                        | "product"
                        | "mul"
                        | "D"
                        | "Limit"
                        | "Diff"
                        | "Int"
                        | "Sum"
                        | "Eval"
                        | "AFactor"
                        | "evala"
                        | "__absolute_factor"
                        | "value"
                        | "Matrix"
                        | "Vector"
                        | "IdentityMatrix"
                        | "ZeroMatrix"
                        | "Transpose"
                        | "Trace"
                        | "Determinant"
                        | "MatrixInverse"
                        | "MatrixRank"
                        | "CharacteristicPolynomial"
                        | "Eigenvalues"
                        | "Eigenvectors"
                        | "LinearSolve"
                        | "NullSpace"
                        | "GramSchmidt"
                        | "DotProduct"
                        | "Norm"
                        | "MatrixMultiply"
                        | "__modp1"
                        | "__rand_generator"
                        | "__modp2"
                        | "__modp2_plain"
                        | "__powseries"
                        | "__tpsform"
                        | "exprseq"
                        | "__fsolve_zero"
                        | "__fsolve_float"
                        | "__fsolve_decimal"
                        | "__fsolve_complex"
                        | "__fsolve_eq"
                        | "O"
                        | "lt"
                        | "gt"
                        | "le"
                        | "ge"
                        | "ne"
                        | "::"
                        | "and"
                        | "or"
                        | "assume"
                        | "assuming"
                        | "forget"
                        | "is"
                        | "coulditbe"
                        | "about"
                        | "identify"
                        | "LegendreP"
                        | "LegendreQ"
                        | "rem"
                        | "quo"
                        | "divide"
                        | "prem"
                        | "sprem"
                        | "with"
                        | "hastype"
                        | "couldbe"
                        | "additionally"
                        | "attributes"
                        | "setattribute"
                        | "map"
                        | "map2"
                        | "zip"
                        | "uses"
                        | "libname"
                        | "info"
                        | "showstat"
                        | "print"
                        | "printf"
                        | "sprintf"
                        | "proc"
                        | "local"
                        | "global"
                        | "option"
                        | "return"
                        | "error"
                        | "try"
                        | "catch"
                        | "trace"
                        | "untrace"
                        | "memo"
                        | "evalproc"
                        | "subsbody"
                )
                || packages::handles(name)
            {
                return Ok(None);
            }
            // `sin(pi)` is exactly `0` in Maple, not the `1.2e-16` the double
            // approximation of pi would give.
            if let Some(value) = exact_trig(name, children) {
                return Ok(Some(value));
            }
            let Some(args) = collapse_all(children)? else {
                return Ok(None);
            };
            call_builtin(name, &args).map(Some)
        }
    }
}

/// Evaluates every child, or bails out with `None` as soon as one of them
/// still holds a free symbol.
pub fn collapse_all(terms: &[Term]) -> Result<Option<Vec<Value>>, String> {
    let mut args = Vec::with_capacity(terms.len());
    for term in terms {
        match collapse(term)? {
            Some(value) => args.push(value),
            None => return Ok(None),
        }
    }
    Ok(Some(args))
}

/// The exact `sin`/`cos`/`tan`/`cot`/`sec`/`csc` of an argument that is a
/// rational multiple of `pi`, or `None` when it is not (or the angle is outside
/// the special table).
///
/// Maple answers `sin(pi)` with `0` and `sin(pi/6)` with `1/2`; the double
/// approximation of pi would give `1.2e-16` and `0.49999999999999994`. The
/// reciprocal functions share their originals' poles, so `tan(pi/2)` is
/// `undefined` rather than the `1.6e16` the double would print.
fn exact_trig(name: &str, children: &[Term]) -> Option<Value> {
    let name = match name {
        "sin" => "sin",
        "cos" => "cos",
        "tan" | "tangent" => "tan",
        "cot" | "cotangent" => "cot",
        "sec" | "secant" => "sec",
        "csc" | "cosecant" => "csc",
        _ => return None,
    };
    let [angle] = children else {
        return None;
    };
    let (sin, cos) = exact_sin_cos(pi_multiple(angle)?)?;
    Some(match name {
        "sin" => sin,
        "cos" => cos,
        "tan" => divide_or_undefined(sin, cos),
        "cot" => divide_or_undefined(cos, sin),
        "sec" => divide_or_undefined(Value::from_int(1), cos),
        "csc" => divide_or_undefined(Value::from_int(1), sin),
        _ => return None,
    })
}

/// `a / b`, or `undefined` when `b` is zero — the pole of `tan`, `sec`, `csc`
/// or `cot` at a multiple of `pi`.
fn divide_or_undefined(a: Value, b: Value) -> Value {
    if b.is_zero() {
        Value::Float(f64::NAN)
    } else {
        a.div(b)
    }
}

/// The exact `(sin, cos)` of `multiple*pi`, for the special angles.
pub(crate) fn exact_sin_cos(multiple: Rat) -> Option<(Value, Value)> {
    // Fold the angle into `[0, 2*pi)`.
    let period = multiple.den.checked_mul(2)?;
    let rem = multiple.num.rem_euclid(period);
    // Reduce to a reference angle in `[0, pi/2]`, remembering the quadrant.
    let (reference, sin_negative, cos_negative) = if rem.checked_mul(2)? <= multiple.den {
        (rem, false, false)
    } else if rem <= multiple.den {
        (multiple.den - rem, false, true)
    } else if rem.checked_mul(2)? <= multiple.den.checked_mul(3)? {
        (rem - multiple.den, true, true)
    } else {
        (period - rem, true, false)
    };
    let (mut sin, mut cos) = reference_sincos(Rat::new(reference, multiple.den)?)?;
    if sin_negative {
        sin = sin.neg();
    }
    if cos_negative {
        cos = cos.neg();
    }
    Some((sin, cos))
}

/// `(sin, cos)` of `a*pi` for `a` in `[0, 1/2]` (angles from `0` to `pi/2`).
fn reference_sincos(a: Rat) -> Option<(Value, Value)> {
    let half = Rat::new(1, 2)?;
    let surd = |d: u64| Value::algebraic(Algebraic::surd(half, d));
    Some(match (a.num, a.den) {
        (0, 1) => (Value::from_int(0), Value::from_int(1)),
        (1, 6) => (Value::Exact(half), surd(3)),
        (1, 4) => {
            let root = surd(2);
            (root, root)
        }
        (1, 3) => (surd(3), Value::Exact(half)),
        (1, 2) => (Value::from_int(1), Value::from_int(0)),
        _ => return None,
    })
}

/// A value that is `r*pi` for some rational `r`, or `None`.
pub(crate) fn pi_multiple(term: &Term) -> Option<Rat> {
    match term {
        // A literal zero is `0*pi`, which puts `csc(0)` and `cot(0)` on the
        // same special-angle path as their `pi`-multiple siblings.
        Term::Num(Value::Exact(value)) if value.num == 0 => Some(*value),
        Term::Const("pi") => Some(Rat::from_int(1)),
        Term::Op(OpKind::Neg, args) => pi_multiple(args.first()?)?.neg(),
        Term::Op(OpKind::Mul, args) => {
            let mut rational: Option<Rat> = None;
            let mut multiple = None;
            for arg in args {
                if let Term::Num(Value::Exact(value)) = arg {
                    rational = Some(match rational {
                        Some(existing) => existing.mul(*value)?,
                        None => *value,
                    });
                } else {
                    if multiple.is_some() {
                        // `pi*pi` is not a rational multiple of pi.
                        return None;
                    }
                    multiple = Some(pi_multiple(arg)?);
                }
            }
            let multiple = multiple?;
            rational.map_or(Some(multiple), |r| multiple.mul(r))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let top = pi_multiple(args.first()?)?;
            let Term::Num(Value::Exact(bottom)) = args.get(1)? else {
                return None;
            };
            top.div(*bottom)
        }
        _ => None,
    }
}

/// Binding power used when printing; children weaker than their parent get
/// parentheses so the output parses back to the same expression.

/// Why an input line could not be turned into a term.
#[derive(Debug)]
pub enum EvalError {
    /// The text stopped mid-expression — the REPL should read another line.
    Incomplete,
    /// Anything else worth showing to the user.
    Fatal(String),
}
