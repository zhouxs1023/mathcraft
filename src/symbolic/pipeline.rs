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

use crate::dag::builder::DagBuilder;
use crate::dag::node::{DagNode, DagNodeId};
use crate::dag::symbol::{OpKind, SymbolKind};
use crate::parser::{PrecedenceTable, parse_with_table};

use crate::symbolic::builtins::{call_builtin, constant_symbol};
use crate::symbolic::source::{normalize, to_source};
use crate::symbolic::value::{Value, floor_mod, power_checked};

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
    table.register_op("mod", 2, false);
    table
}

/// Lowers a DAG into a structural term tree — no arithmetic happens here.
///
/// Keeping the structure is what lets `a/b` come back as `a/b` instead of an
/// error: arithmetic is applied later, and only to the parts of the tree that
/// have no free symbols left.
pub fn lower<F>(builder: &DagBuilder, root: DagNodeId, resolve: &F) -> Term
where
    F: Fn(&str) -> Term,
{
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

    done.pop().unwrap_or(Term::Num(Value::Float(f64::NAN)))
}

/// Lowers one DAG node once its children have already been lowered.
pub fn term_of<F>(
    node: &DagNode,
    children: Vec<Term>,
    builder: &DagBuilder,
    resolve: &F,
) -> Term
where
    F: Fn(&str) -> Term,
{
    match node.kind {
        SymbolKind::Constant(v) => Term::Num(Value::literal(v)),
        SymbolKind::Variable(sym) => {
            let name = builder.registry().name(sym).unwrap_or("?");
            resolve(name)
        }
        SymbolKind::Operator(op) => Term::Op(op, children),
        SymbolKind::Function(fid) => {
            let name = builder.function_name(fid).unwrap_or("<anonymous>");
            Term::Call(name.to_owned(), children)
        }
        SymbolKind::ControlFlow(_) => Term::Call("<control-flow>".to_owned(), children),
    }
}

// ===========================================================================
// Symbolic terms
// ===========================================================================

/// A lowered expression: either a number or a fragment that still needs to be
/// shown back to the user.
#[derive(Clone, Debug)]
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
                OpKind::Add => a.add(b),
                OpKind::Sub => a.sub(b),
                OpKind::Mul => a.mul(b),
                OpKind::Div => a.div(b),
                // `0^-1` is a division by zero, the error Maple reports.
                OpKind::Pow => power_checked(a, b)?,
                OpKind::Mod => floor_mod(a, b),
                OpKind::Neg => a.neg(),
            };
            Ok(Some(value))
        }
        Term::Call(name, children) => {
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
