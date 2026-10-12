//! `rssn-calc` — a Maple-style command-line calculator built on the
//! `rssn-advanced` symbolic engine.
//!
//! The crate itself is a library (`rlib` / `cdylib` / `staticlib`), which is why
//! `cargo build` never produced an `.exe`. This binary target wraps the library
//! into a standalone calculator:
//!
//! ```text
//! C:\> rssn-calc
//! rssn-calc 0.1.5 — rssn-advanced calculator
//! Type an expression and press Enter. Type :help for help, :quit to exit.
//!
//! >>> 2+3*4
//! 14
//! >>> sqrt(2)^2
//! 2.000000000
//! >>> sin(pi/2)
//! 1
//! ```
//!
//! Pipeline of one input line:
//!
//! 1. [`normalize`] — Unicode math symbols (`×`, `÷`, `π`, `√`, `²`, …) are
//!    folded to their ASCII equivalents.
//! 2. [`to_source`] — a token pass inserts the implicit `*` that Maple-style
//!    notation omits (`2pi`, `2(3+4)`, `(1+2)(3+4)`) and rewrites the postfix
//!    factorial `!` into a `fact(...)` call.
//! 3. [`parse_with_table`] — the library's `nom` parser lowers the text into
//!    the hash-consed DAG.
//! 4. [`lower`] — the DAG becomes a term tree (numbers, constants, symbols,
//!    operator and function applications).
//! 5. [`collapse`] / [`render`] — every part of the tree without a free symbol
//!    is evaluated numerically and printed; anything that still holds one is
//!    printed in infix form. No variable ever needs to be defined: `pi`, `e`,
//!    `tau`, … are constants, and `a/b` simply comes back as `a/b`.
//!
//! Numbers are **exact** whenever the answer is rational: `1/3` stays `1/3`,
//! `2/4` reduces to `1/2`, `sqrt(4)` is `2` and `3^40` prints in full. A literal
//! written with a decimal point is inexact, so `1./3` is `0.3333333333`, and so
//! is anything derived from it or from an irrational result like `sqrt(2)`.
//!
//! Symbols are optional, and an expression that still contains one is
//! simplified and printed back in infix form: like terms are collected, common
//! factors pulled out and repeated factors turned into powers, so `a+2*a`
//! becomes `3*a` and `(a+b)+2*(a+b)` becomes `3*(a+b)`. Everything computable
//! is computed: `sqrt(a)+1+2` comes back as `sqrt(a)+3`.
//!
//! [`normalize`]: fn.normalize.html
//! [`to_source`]: fn.to_source.html
//! [`parse_with_table`]: https://docs.rs/rssn-advanced
//! [`lower`]: fn.lower.html
//! [`collapse`]: fn.collapse.html
//! [`render`]: fn.render.html

use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

use rssn_advanced::dag::builder::DagBuilder;
use rssn_advanced::dag::node::{DagNode, DagNodeId};
use rssn_advanced::dag::symbol::{OpKind, SymbolKind};
use rssn_advanced::parser::{PrecedenceTable, parse_with_table};

/// Number of significant digits printed for non-integral results (Maple's
/// default is 10 as well).
const DEFAULT_DIGITS: usize = 10;

// ===========================================================================
// Entry point
// ===========================================================================

fn main() {
    // Collapsing and rendering walk the term tree recursively, and a long
    // expression such as `1+1+1+...` nests one level per term. The Windows main
    // thread only gets 1 MiB of stack, so run the REPL on a roomy worker.
    match std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(run)
    {
        Ok(worker) => {
            let _ = worker.join();
        }
        Err(_) => run(),
    }
}

fn run() {
    let cli: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    // `rssn-calc "2+3*4"` — batch mode, print the result and exit.
    if !cli.is_empty() {
        let line = cli.join(" ");
        let mut env = Env::new();
        match line.strip_prefix(':') {
            Some(cmd) => {
                command(cmd.trim(), &mut env);
            }
            None => env.run(&line),
        }
        return;
    }

    interactive();
}

// ===========================================================================
// REPL
// ===========================================================================

fn interactive() {
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut env = Env::new();
    let mut pending = String::new();

    println!(
        "rssn-calc {} - rssn-advanced calculator",
        env!("CARGO_PKG_VERSION")
    );
    println!("Type an expression and press Enter. Type :help for help, :quit to exit.\n");

    loop {
        let prompt = if pending.is_empty() { ">>> " } else { "... " };
        print!("{prompt}");
        let _ = io::stdout().flush();

        let mut raw = Vec::new();
        match reader.read_until(b'\n', &mut raw) {
            Ok(0) => {
                println!();
                break;
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("input error: {e}");
                break;
            }
        }

        // `from_utf8_lossy` keeps the REPL alive when piped data is not UTF-8.
        let line = String::from_utf8_lossy(&raw)
            .trim_matches(|c: char| c == '\r' || c == '\n')
            .trim()
            .to_owned();

        if pending.is_empty() {
            if line.is_empty() {
                continue;
            }
            if let Some(cmd) = line.strip_prefix(':') {
                match command(cmd.trim(), &mut env) {
                    Flow::Continue => {}
                    Flow::Quit => break,
                }
                continue;
            }
            match line.to_ascii_lowercase().as_str() {
                "quit" | "exit" | "bye" => break,
                "help" | "?" => {
                    print_help();
                    continue;
                }
                _ => {}
            }
        }

        let combined = if pending.is_empty() {
            line
        } else {
            format!("{pending}\n{line}")
        };

        // Keep reading while the expression is still syntactically incomplete
        // (unbalanced parentheses, unterminated argument list, ...).
        match env.prepare(&combined) {
            Prepared::Incomplete => pending = combined,
            Prepared::Done(Ok(text)) => {
                pending.clear();
                println!("{text}");
            }
            Prepared::Done(Err(msg)) => {
                pending.clear();
                println!("error: {msg}   [in `{combined}`]");
            }
        }
    }
}

enum Flow {
    Continue,
    Quit,
}

fn command(cmd: &str, env: &mut Env) -> Flow {
    let mut parts = cmd.split_whitespace();
    let Some(name) = parts.next() else {
        return Flow::Continue;
    };
    match name.to_ascii_lowercase().as_str() {
        "q" | "quit" | "exit" => Flow::Quit,
        "help" | "h" | "?" => {
            print_help();
            Flow::Continue
        }
        "version" => {
            println!("rssn-calc {}", env!("CARGO_PKG_VERSION"));
            Flow::Continue
        }
        "digits" => {
            match parts.next().and_then(|a| a.parse::<usize>().ok()) {
                Some(d) if (1..=17).contains(&d) => {
                    env.digits = d;
                    println!("digits = {d}");
                }
                _ => println!("usage: :digits <1..17>   (currently {})", env.digits),
            }
            Flow::Continue
        }
        "vars" => {
            if env.vars.is_empty() {
                println!("(no variables assigned)");
            } else {
                let mut names: Vec<&String> = env.vars.keys().collect();
                names.sort();
                for name in names {
                    let term = env.vars[name].clone();
                    let shown = env
                        .display(&term)
                        .unwrap_or_else(|_| "<error>".to_owned());
                    println!("{name} = {shown}");
                }
            }
            Flow::Continue
        }
        _ => {
            println!("unknown command `:{}` — try :help", name);
            Flow::Continue
        }
    }
}

fn print_help() {
    println!(
        "\
Commands
  :help                 this help
  :digits <1..17>       significant digits shown in the result
  :vars                 list assigned variables
  :quit / :q            exit

Operators (highest precedence first)
  ^                     power (right associative)
  * / %                 multiply, divide, floored remainder
  + -                   add, subtract
  -x                    negation
  x mod y               word operator (same as mod(x, y))
  f(x, ...)             function call
  n!                    factorial (postfix)

Implicit multiplication is supported: 2pi, 3(4+5), (1+2)(3+4), 2sin(pi/4).

Numbers
  Arithmetic is exact wherever the answer is rational, Maple-style:
    1/3            -> 1/3            (never 0.3333333333)
    1/3+1/6        -> 1/2
    2/4            -> 1/2            (reduced)
    3^40           -> 12157665459056928801
    20!            -> 2432902008176640000
    sqrt(4)        -> 2               sqrt(9/16) -> 3/4
    (1/8)^(1/3)    -> 1/2
  A literal with a decimal point is inexact, and a result that has one is a
  float, printed with :digits significant digits (default 10):
    1./3           -> 0.3333333333
    1/3.           -> 0.3333333333
    1/3+0.5        -> 0.8333333333
    0.1+0.2        -> 0.3
    sqrt(2)        -> 1.414213562

Symbols
  Symbols are never required; an expression that still contains one is
  simplified and printed back in infix form:
    a/b            -> a/b
    2a             -> 2*a
    a^2+b^2        -> a^2+b^2
    a^(-b)         -> a^(-b)
    a-(b-c)        -> a-b+c
    a mod b        -> a mod b
    sin(a)         -> sin(a)
  Like terms are collected, common factors pulled out and repeated factors
  turned into powers, the way Maple does it:
    a+2a           -> 3*a            2a+3a+4a -> 9*a
    1/2+1/3        -> 5/6            sqrt(a)+1+2 -> sqrt(a)+3
    (a+b)+2*(a+b)  -> 3*(a+b)        a*b+a*c    -> a*(b+c)
    a^2+a^2        -> 2*a^2          a*a*a      -> a^3
    a*1/3          -> a/3            a-a        -> 0
    1+2*a+3        -> 2*a+4
  pi and the other constants behave like numbers once no symbol is left
  (pi/3 -> 1.047197551) and stay symbolic while one is (a*pi -> a*pi).
    a := 5 ; a/b   -> 5/b            (`:=` binds a symbol to a value)

Constants
  pi, e, tau, phi, catalan, euler, inf, nan
  (also Pi, PI, E, Tau, Phi, Infinity)

Functions
  sqrt cbrt abs sign floor ceil round trunc frac
  sin cos tan sec csc cot asin acos atan sinh cosh tanh
  asinh acosh atanh
  exp ln log log2 log10 expm1
  atan2 min max mod rem pow nroot hypot gcd lcm
  gamma fact factorial erf radians degrees
  (sin/asin/... also accept the long names sinh->asinh etc.)

Examples
  2+3*4                -> 14
  2^10                 -> 1024
  1/3                  -> 1/3
  sqrt(2)              -> 1.414213562
  sin(pi/6)^2+cos(pi/6)^2 -> 1
  3!                   -> 6
  a := 5 ; a^2         -> 25      (optional: `:=` stores a value)
"
    );
}

// ===========================================================================
// Environment + driver
// ===========================================================================

/// Session state: assigned variables and display precision.
struct Env {
    vars: HashMap<String, Term>,
    digits: usize,
}

impl Env {
    fn new() -> Self {
        Self {
            vars: HashMap::new(),
            digits: DEFAULT_DIGITS,
        }
    }

    /// Resolves a bare symbol: an assigned value, a built-in constant, or a
    /// free symbol that is printed back symbolically (`a/b` stays `a/b`).
    fn resolve(&self, name: &str) -> Term {
        if let Some(term) = self.vars.get(name) {
            return term.clone();
        }
        if let Some(canonical) = constant_name(name) {
            return Term::Const(canonical);
        }
        Term::Var(name.to_owned())
    }

    /// Runs one complete input line and prints the outcome (batch mode).
    fn run(&mut self, src: &str) {
        match self.prepare(src) {
            Prepared::Incomplete => println!("error: incomplete expression"),
            Prepared::Done(Ok(text)) => println!("{text}"),
            Prepared::Done(Err(msg)) => println!("error: {msg}"),
        }
    }

    /// Handles one input line: either a `name := value` assignment or a plain
    /// expression. `Incomplete` means the REPL should keep collecting lines.
    fn prepare(&mut self, src: &str) -> Prepared {
        let outcome = match split_assignment(src) {
            Some((name, rhs)) => match evaluate(rhs, self) {
                Ok(term) => {
                    let text = self.display(&term);
                    self.vars.insert(name.to_owned(), term);
                    text
                }
                Err(e) => Err(e),
            },
            None => evaluate(src, self).and_then(|term| self.display(&term)),
        };
        match outcome {
            Ok(text) => Prepared::Done(Ok(text)),
            Err(EvalError::Fatal(msg)) => Prepared::Done(Err(msg)),
            Err(EvalError::Incomplete) => Prepared::Incomplete,
        }
    }

    /// Collapses what it can, and falls back to infix output when free symbols
    /// are left (`a/b`, `sqrt(a)+1`).
    fn display(&self, term: &Term) -> Result<String, EvalError> {
        match collapse(term) {
            Ok(Some(value)) => Ok(format_value(&value, self.digits)),
            Ok(None) => Ok(render(term, self.digits)),
            Err(msg) => Err(EvalError::Fatal(msg)),
        }
    }
}

/// Result of [`Env::prepare`].
enum Prepared {
    /// The REPL must read another line before this input can be evaluated.
    Incomplete,
    /// Terminal outcome of the line.
    Done(Result<String, String>),
}

enum EvalError {
    /// The text stopped mid-expression — ask the REPL for another line.
    Incomplete,
    /// Anything else worth showing to the user.
    Fatal(String),
}

/// Detects assignment: Maple's `name := value` and the plainer `name = value`.
fn split_assignment(src: &str) -> Option<(&str, &str)> {
    let mut index = 0;
    while let Some(offset) = src[index..].find(['=', ':']) {
        let pos = index + offset;
        // `:=`, `=` … but never part of `<=`, `>=` or `!=`.
        let operator_len = if src[pos..].starts_with(":=") { 2 } else { 1 };
        let before = src[..pos].chars().next_back();
        if !matches!(before, None | Some('<' | '>' | '!')) {
            let (name, rest) = src.split_at(pos);
            let name = name.trim();
            let mut chars = name.chars();
            let valid = chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
            if valid && rest.len() > operator_len {
                return Some((name, rest.get(operator_len..)?.trim()));
            }
        }
        index = pos + operator_len;
        if index >= src.len() {
            break;
        }
    }
    None
}

// ===========================================================================
// Evaluation pipeline: text -> DAG -> term -> printed answer
// ===========================================================================

/// Normalized text → DAG → symbolic term.
fn evaluate(src: &str, env: &Env) -> Result<Term, EvalError> {
    let normalized = normalize(src);
    let normalized = normalized.trim();
    let normalized = normalized.strip_suffix(';').unwrap_or(normalized).trim();
    if normalized.is_empty() {
        return Err(EvalError::Fatal("empty expression".to_owned()));
    }

    let prepared = to_source(normalized);
    let mut builder = DagBuilder::new();
    match parse_with_table(&prepared, &mut builder, &precedence_table()) {
        Ok(root) => Ok(lower(&builder, root, env)),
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
fn precedence_table() -> PrecedenceTable {
    let mut table = PrecedenceTable::default_table();
    table.register_op("mod", 2, false);
    table
}

/// Lowers a DAG into a structural term tree — no arithmetic happens here.
///
/// Keeping the structure is what lets `a/b` come back as `a/b` instead of an
/// error: arithmetic is applied later, and only to the parts of the tree that
/// have no free symbols left.
fn lower(builder: &DagBuilder, root: DagNodeId, env: &Env) -> Term {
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
        done.push(term_of(node, children, builder, env));
    }

    done.pop().unwrap_or(Term::Num(Value::Float(f64::NAN)))
}

fn term_of(node: &DagNode, children: Vec<Term>, builder: &DagBuilder, env: &Env) -> Term {
    match node.kind {
        SymbolKind::Constant(v) => Term::Num(Value::literal(v)),
        SymbolKind::Variable(sym) => {
            let name = builder.registry().name(sym).unwrap_or("?");
            env.resolve(name)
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
enum Term {
    /// A fully reduced number (exact rational or float).
    Num(Value),
    /// A named constant: `pi`, `e`, `tau`, … Collapses to its float value once
    /// no free symbol remains in the expression.
    Const(&'static str),
    /// A free symbol: `a` in `a/b`.
    Var(String),
    /// An operator applied to already-lowered operands.
    Op(OpKind, Vec<Term>),
    /// A function applied to already-lowered arguments.
    Call(String, Vec<Term>),
}

/// Evaluates `term` when it contains no free symbols.
///
/// `Ok(None)` means "there is a free symbol, keep it symbolic"; `Err` carries
/// a user-facing message (unknown function, wrong arity, …).
fn collapse(term: &Term) -> Result<Option<Value>, String> {
    match term {
        Term::Num(value) => Ok(Some(*value)),
        Term::Const(name) => Ok(Some(Value::Float(constant_value(name)))),
        Term::Var(_) => Ok(None),
        Term::Op(op, children) => {
            let Some(args) = collapse_all(children)? else {
                return Ok(None);
            };
            let a = args.first().copied().unwrap_or(Value::Float(f64::NAN));
            let b = args.get(1).copied().unwrap_or(Value::Float(f64::NAN));
            Ok(Some(match op {
                OpKind::Add => a.add(b),
                OpKind::Sub => a.sub(b),
                OpKind::Mul => a.mul(b),
                OpKind::Div => a.div(b),
                OpKind::Pow => power(a, b),
                OpKind::Mod => floor_mod(a, b),
                OpKind::Neg => a.neg(),
            }))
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
fn collapse_all(terms: &[Term]) -> Result<Option<Vec<Value>>, String> {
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
const PREC_ADD: u8 = 1;
const PREC_MUL: u8 = 2;
const PREC_NEG: u8 = 3;
const PREC_POW: u8 = 4;
const PREC_ATOM: u8 = 5;

fn precedence_of(term: &Term) -> u8 {
    match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => PREC_ADD,
        Term::Op(OpKind::Mul | OpKind::Div | OpKind::Mod, _) => PREC_MUL,
        Term::Op(OpKind::Neg, _) => PREC_NEG,
        Term::Op(OpKind::Pow, _) => PREC_POW,
        // `mod` reaches us as a function call but prints as an infix word
        // operator, so it binds like `*`.
        Term::Call(name, args) if name == "mod" && args.len() == 2 => PREC_MUL,
        _ => PREC_ATOM,
    }
}

/// Prints a symbolic expression, simplifying it first: like terms collected,
/// numeric factors folded, common factors extracted.
///
/// `a+2*a` becomes `3*a` and `(a+b)+2*(a+b)` becomes `3*(a+b)`.
fn render(term: &Term, digits: usize) -> String {
    render_at(term, 0, digits)
}

fn render_at(term: &Term, min_prec: u8, digits: usize) -> String {
    let text = simplify(term, digits);
    if precedence_of(term) < min_prec {
        format!("({text})")
    } else {
        text
    }
}

// ===========================================================================
// Symbolic simplification
// ===========================================================================

/// A multiplicative term: a numeric coefficient times a sorted list of factors.
///
/// `2*a*b` is `coeff 2, factors [a, b]`. `a/3` is `coeff 1/3, factors [a]`,
/// while `a/b` keeps its division whole because `b` is not a number.
#[derive(Clone)]
struct Product {
    coeff: Value,
    factors: Vec<Term>,
}

impl Product {
    /// The product `1`, the neutral start.
    fn one() -> Self {
        Self {
            coeff: Value::from_int(1),
            factors: Vec::new(),
        }
    }

    /// Decomposes a term; anything that is not plain multiplication stays whole.
    fn of(term: &Term) -> Self {
        match term {
            Term::Num(value) => Self {
                coeff: *value,
                factors: Vec::new(),
            },
            Term::Op(OpKind::Mul, args) => {
                let mut product = Self::one();
                for arg in args {
                    product.absorb(arg);
                }
                product.finish();
                product
            }
            Term::Op(OpKind::Neg, args) => {
                let mut product = args.first().map_or_else(Self::one, Self::of);
                product.coeff = product.coeff.neg();
                product
            }
            Term::Op(OpKind::Div, args) if args.len() == 2 => {
                // `x/3` moves the 3 into the coefficient; `a/b` and `a/0` do
                // not divide.
                let (Some(top), Some(bottom)) = (args.first(), args.get(1)) else {
                    unreachable!("arity checked by the guard");
                };
                let numerator = Self::of(top);
                let denominator = Self::of(bottom);
                if !numerator.factors.is_empty()
                    && denominator.factors.is_empty()
                    && denominator.coeff != Value::from_int(0)
                {
                    let mut product = numerator;
                    product.coeff = product.coeff.div(denominator.coeff);
                    product.finish();
                    product
                } else {
                    Self::atomic(term)
                }
            }
            _ => Self::atomic(term),
        }
    }

    /// Keeps a term whole, as a single factor.
    fn atomic(term: &Term) -> Self {
        Self {
            coeff: Value::from_int(1),
            factors: vec![term.clone()],
        }
    }

    /// Merges one operand of a product into this one.
    fn absorb(&mut self, term: &Term) {
        match term {
            Term::Num(value) => self.coeff = self.coeff.mul(*value),
            Term::Op(OpKind::Mul, args) => {
                for arg in args {
                    self.absorb(arg);
                }
            }
            Term::Op(OpKind::Neg, args) => {
                self.coeff = self.coeff.neg();
                if let Some(arg) = args.first() {
                    self.absorb(arg);
                }
            }
            other => self.push_factor(other),
        }
    }

    /// Adds a factor, folding anything that turns out to be a plain number into
    /// the coefficient (`sqrt(4)*a` is `2*a`).
    fn push_factor(&mut self, term: &Term) {
        // `pi` and friends stay symbolic: `pi*a` is `pi*a`, not `3.14…*a`.
        if matches!(term, Term::Const(_)) {
            self.factors.push(term.clone());
            return;
        }
        match collapse(term) {
            Ok(Some(value)) => self.coeff = self.coeff.mul(value),
            _ => self.factors.push(term.clone()),
        }
    }

    /// Canonical factor order, then repeated factors become powers
    /// (`a*a*a` is `a^3`).
    fn finish(&mut self) {
        self.factors.sort_by(|a, b| {
            (rank_of(a), term_key(a)).cmp(&(rank_of(b), term_key(b)))
        });
        let mut merged: Vec<Term> = Vec::with_capacity(self.factors.len());
        for factor in std::mem::take(&mut self.factors) {
            let existing = merged
                .iter_mut()
                .find(|last| base_key(last) == base_key(&factor));
            match existing {
                Some(slot) => {
                    let (base, exponent) = power_parts(slot);
                    let (_, added) = power_parts(&factor);
                    *slot = Term::Op(
                        OpKind::Pow,
                        vec![base, Term::Num(Value::from_int(exponent + added))],
                    );
                }
                None => merged.push(factor),
            }
        }
        self.factors = merged;
    }

    /// Removes the factor at `position` from this product.
    fn without(&self, position: usize) -> Self {
        let mut factors = self.factors.clone();
        factors.remove(position);
        let mut product = Self {
            coeff: self.coeff,
            factors,
        };
        product.finish();
        product
    }

    /// Renders the product, placing a fractional coefficient where it reads
    /// best: `a/3` rather than `1/3*a`.
    fn display(&self, digits: usize) -> String {
        let body = self
            .factors
            .iter()
            .map(|factor| factor_text(factor, digits))
            .collect::<Vec<String>>()
            .join("*");

        if let Value::Exact(r) = &self.coeff
            && r.den != 1
            && r.num.abs() == 1
        {
            let sign = if r.num < 0 { "-" } else { "" };
            return format!("{sign}{body}/{}", r.den);
        }

        let number = format_value(&self.coeff, digits);
        if self.factors.is_empty() || number == "0" {
            number
        } else if number == "1" {
            body
        } else if number == "-1" {
            format!("-{body}")
        } else {
            format!("{number}*{body}")
        }
    }
}

/// Splits a sum into signed products: `a-b+c` yields `a`, `-b`, `c`.
///
/// With `expand_sums` off, only the outermost `+` chain is split and each of
/// its operands stays whole, so `(a+b)+2*(a+b)` still exposes `(a+b)` as a
/// factor on both sides. When nothing turns out to be shared,
/// [`distribute`] expands those sums in a second pass.
fn collect_sum(term: &Term, positive: bool, expand_sums: bool, out: &mut Vec<Product>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                if expand_sums {
                    collect_sum(arg, positive, expand_sums, out);
                } else {
                    out.push(signed_product(arg, positive));
                }
            }
        }
        Term::Op(OpKind::Sub, args) => {
            if let (Some(first), Some(second)) = (args.first(), args.get(1)) {
                collect_sum(first, positive, expand_sums, out);
                collect_sum(second, !positive, expand_sums, out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            if let Some(arg) = args.first() {
                collect_sum(arg, !positive, expand_sums, out);
            }
        }
        leaf => out.push(signed_product(leaf, positive)),
    }
}

/// `term` as a product, with its coefficient negated when it is subtracted.
fn signed_product(term: &Term, positive: bool) -> Product {
    let mut product = Product::of(term);
    if !positive {
        product.coeff = product.coeff.neg();
    }
    product
}

/// Multiplies a sum factor out: `2*(a+b)` becomes the terms `2*a` and `2*b`.
fn distribute(product: &Product) -> Vec<Product> {
    let position = product.factors.iter().position(|factor| {
        matches!(
            factor,
            Term::Op(OpKind::Add | OpKind::Sub | OpKind::Neg, _)
        )
    });
    let Some(position) = position else {
        return vec![product.clone()];
    };

    let mut terms = Vec::new();
    collect_sum(&product.factors[position], true, true, &mut terms);
    terms
        .into_iter()
        .map(|term| {
            let mut merged = product.without(position);
            merged.coeff = merged.coeff.mul(term.coeff);
            merged.factors.extend(term.factors);
            merged.finish();
            merged
        })
        .collect()
}

/// Factor keys every product has in common.
///
/// Factors are normalised (one entry per base), so every key occurs at most
/// once per product.
fn common_factors(products: &[Product]) -> Vec<String> {
    if products.len() < 2 {
        return Vec::new();
    }
    let mut shared: Vec<String> = products[0]
        .factors
        .iter()
        .map(term_key)
        .collect::<Vec<String>>();
    for product in &products[1..] {
        shared.retain(|key| product.factors.iter().any(|f| term_key(f) == *key));
    }
    shared
}

/// Peels a shared factor off every product: `(a+b) + 2*(a+b)` leaves `1` and `2`.
fn split_common(products: &[Product], shared: &[String]) -> (Vec<Term>, Vec<Product>) {
    let mut common: Vec<Term> = Vec::new();
    for key in shared {
        if let Some(position) = products[0].factors.iter().position(|f| term_key(f) == *key) {
            common.push(products[0].factors[position].clone());
        }
    }

    let mut remainders = Vec::with_capacity(products.len());
    for product in products {
        let mut remainder = product.clone();
        for key in shared {
            if let Some(position) = remainder
                .factors
                .iter()
                .position(|factor| term_key(factor) == *key)
            {
                remainder = remainder.without(position);
            }
        }
        remainders.push(remainder);
    }
    (common, remainders)
}

/// Builds the term `p1 + p2 + …` for a list of products.
fn sum_term(products: &[Product]) -> Term {
    let mut iter = products.iter().map(product_term);
    let Some(first) = iter.next() else {
        return Term::Num(Value::from_int(0));
    };
    iter.fold(first, |acc, next| Term::Op(OpKind::Add, vec![acc, next]))
}

/// Rebuilds the term a product came from.
fn product_term(product: &Product) -> Term {
    let mut factors = product.factors.clone();
    if product.coeff != Value::from_int(1) {
        factors.insert(0, Term::Num(product.coeff));
    }
    match factors.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => factors.remove(0),
        _ => Term::Op(OpKind::Mul, factors),
    }
}

fn is_negative(value: &Value) -> bool {
    match value {
        Value::Exact(r) => r.num < 0,
        Value::Float(f) => *f < 0.0,
    }
}

/// Sums products: shared factors first, then like terms after expansion.
fn simplify_sum(products: Vec<Product>, digits: usize) -> String {
    if products.len() > 1 {
        let shared = common_factors(&products);
        if !shared.is_empty() {
            let (common, remainders) = split_common(&products, &shared);
            let mut factored = Product {
                coeff: Value::from_int(1),
                factors: common,
            };
            factored.finish();
            if remainders.iter().all(|r| r.factors.is_empty()) {
                // `a + 2*a` — only coefficients are left, so they add up:
                // `3*a`.
                factored.coeff = remainders
                    .iter()
                    .fold(Value::from_int(0), |acc, r| acc.add(r.coeff));
                return factored.display(digits);
            }
            // `a*(a+b) + a` — the rest is still an expression: `a*((a+b)+1)`.
            let rest = if remainders.len() == 1 {
                render_at(&product_term(&remainders[0]), PREC_ATOM, digits)
            } else {
                format!("({})", simplify(&sum_term(&remainders), digits))
            };
            if factored.factors.is_empty() {
                return rest;
            }
            let head: String = factored
                .factors
                .iter()
                .map(|factor| factor_text(factor, digits))
                .collect::<Vec<String>>()
                .join("*");
            return format!("{head}*{rest}");
        }
    }

    // No shared factor: expand sums so like terms can meet, then group.
    let mut expanded: Vec<Product> = Vec::new();
    for product in &products {
        expanded.extend(distribute(product));
    }

    let mut groups: Vec<Product> = Vec::new();
    for product in expanded {
        let key = product_key(&product);
        match groups.iter_mut().find(|group| product_key(group) == key) {
            Some(group) => group.coeff = group.coeff.add(product.coeff),
            None => groups.push(product),
        }
    }
    groups.retain(|group| group.coeff != Value::from_int(0) || group.factors.is_empty());
    if groups.is_empty() {
        return "0".to_owned();
    }
    if groups.len() == 1 {
        return groups[0].display(digits);
    }

    // Constants trail a sum, the way Maple orders them: `2*a+1`, not `1+2*a`.
    groups.sort_by(|a, b| {
        (a.factors.is_empty(), product_key(a)).cmp(&(b.factors.is_empty(), product_key(b)))
    });
    let mut out = String::new();
    for (index, group) in groups.iter().enumerate() {
        let negative = is_negative(&group.coeff) && !group.factors.is_empty();
        let group = if negative {
            Product {
                coeff: group.coeff.neg(),
                factors: group.factors.clone(),
            }
        } else {
            group.clone()
        };
        if index > 0 {
            out.push(if negative { '-' } else { '+' });
        } else if negative {
            out.push('-');
        }
        out.push_str(&group.display(digits));
    }
    out
}

/// A canonical string; two products with the same key are like terms.
fn product_key(product: &Product) -> String {
    product
        .factors
        .iter()
        .map(term_key)
        .collect::<Vec<String>>()
        .join("|")
}

/// A factor of a product: simplified when it is a sum, parenthesised when it
/// binds looser than `*`. Never re-simplifies the whole product, so printing
/// cannot recurse into itself.
fn factor_text(term: &Term, digits: usize) -> String {
    let text = match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => simplify(term, digits),
        _ => raw_render(term, digits),
    };
    if precedence_of(term) < PREC_MUL {
        format!("({text})")
    } else {
        text
    }
}

/// Structural printer for an already normalised term.
fn raw_render(term: &Term, digits: usize) -> String {
    match term {
        Term::Num(value) => format_value(value, digits),
        Term::Const(name) => (*name).to_owned(),
        Term::Var(name) => name.clone(),
        Term::Call(name, args) => {
            // `mod` is a function node but reads as a word operator.
            if name == "mod" && args.len() == 2 {
                format!(
                    "{} mod {}",
                    factor_text(&args[0], digits),
                    factor_text(&args[1], digits)
                )
            } else {
                let parts: Vec<String> = args.iter().map(|arg| factor_text(arg, digits)).collect();
                format!("{name}({})", parts.join(", "))
            }
        }
        Term::Op(op, args) => {
            let first = args.first();
            let second = args.get(1);
            let left =
                |prec: u8, d: usize| first.map_or_else(String::new, |t| raw_at(t, prec, d));
            let right =
                |prec: u8, d: usize| second.map_or_else(String::new, |t| raw_at(t, prec, d));
            match op {
                OpKind::Add => format!(
                    "{}+{}",
                    left(PREC_ADD, digits),
                    right(PREC_ADD + 1, digits)
                ),
                OpKind::Sub => format!(
                    "{}-{}",
                    left(PREC_ADD + 1, digits),
                    right(PREC_ADD + 1, digits)
                ),
                OpKind::Mul => format!(
                    "{}*{}",
                    left(PREC_MUL, digits),
                    right(PREC_MUL + 1, digits)
                ),
                OpKind::Div => format!(
                    "{}/{}",
                    left(PREC_MUL + 1, digits),
                    right(PREC_MUL + 1, digits)
                ),
                OpKind::Mod => format!(
                    "{} mod {}",
                    left(PREC_MUL + 1, digits),
                    right(PREC_MUL + 1, digits)
                ),
                OpKind::Pow => {
                    // A fractional exponent needs its own brackets: `a^1/2`
                    // would otherwise read as `(a^1)/2`.
                    let exponent = match second {
                        Some(Term::Num(Value::Exact(r))) if r.den != 1 => {
                            format!("({})", format_value(&Value::Exact(*r), digits))
                        }
                        Some(term) => raw_at(term, PREC_POW, digits),
                        None => String::new(),
                    };
                    format!("{}^{}", left(PREC_POW + 1, digits), exponent)
                }
                OpKind::Neg => format!("-{}", left(PREC_NEG, digits)),
            }
        }
    }
}

fn raw_at(term: &Term, min_prec: u8, digits: usize) -> String {
    let text = raw_render(term, digits);
    if precedence_of(term) < min_prec {
        format!("({text})")
    } else {
        text
    }
}

/// Simplifies any term into its shortest infix form.
fn simplify(term: &Term, digits: usize) -> String {
    if let Term::Op(OpKind::Add | OpKind::Sub, _) = term {
        let mut products = Vec::new();
        collect_sum(term, true, false, &mut products);
        return simplify_sum(products, digits);
    }
    // `a mod b` is a call node that reads as an infix word operator.
    if let Term::Call(name, args) = term
        && name == "mod"
        && args.len() == 2
    {
        return raw_render(term, digits);
    }
    Product::of(term).display(digits)
}

/// The identity of a factor for merging purposes: `a^3` merges with `a^4`
/// because both are powers of `a`.
fn base_key(term: &Term) -> String {
    term_key(&power_parts(term).0)
}

/// The base and exponent of a power term, or the term itself with exponent 1.
///
/// Only small positive integer exponents are unwrapped; anything else keeps
/// the `a^b` shape so `a^(1/2)` is never mistaken for a plain square.
fn power_parts(term: &Term) -> (Term, i128) {
    if let Term::Op(OpKind::Pow, args) = term
        && let (Some(base), Some(exponent)) = (args.first(), args.get(1))
        && let Term::Num(Value::Exact(r)) = exponent
        && (1_i128..=64).contains(&r.num)
    {
        return (base.clone(), r.num);
    }
    (term.clone(), 1)
}

/// A canonical string for a term; two terms with the same key are identical.
fn term_key(term: &Term) -> String {
    match term {
        Term::Num(value) => format!("n{}", format_value(value, 17)),
        Term::Const(name) => format!("c{name}"),
        Term::Var(name) => format!("v{name}"),
        Term::Op(op, args) => {
            let mut key = format!("o{}(", symbol_of(*op));
            for arg in args {
                key.push_str(&term_key(arg));
                key.push(',');
            }
            key.push(')');
            key
        }
        Term::Call(name, args) => {
            let mut key = format!("f{name}(");
            for arg in args {
                key.push_str(&term_key(arg));
                key.push(',');
            }
            key.push(')');
            key
        }
    }
}

fn symbol_of(op: OpKind) -> char {
    match op {
        OpKind::Add => '+',
        OpKind::Sub => '-',
        OpKind::Mul => '*',
        OpKind::Div => '/',
        OpKind::Pow => '^',
        OpKind::Mod => '%',
        OpKind::Neg => '~',
    }
}

/// Print order: symbols first, then constants, powers, calls, and the rest.
fn rank_of(term: &Term) -> u8 {
    match term {
        Term::Var(_) => 0,
        Term::Const(_) => 1,
        Term::Op(OpKind::Pow, _) => 2,
        Term::Call(_, _) => 3,
        _ => 4,
    }
}

fn constant_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "pi" | "Pi" | "PI" | "Pi_" => "pi",
        "e" | "E" => "e",
        "tau" | "Tau" | "Tau_" => "tau",
        "phi" | "Phi" | "Golden" | "golden" => "phi",
        "catalan" | "Catalan" => "catalan",
        "euler" | "Euler" => "euler",
        "inf" | "Inf" | "infinity" | "Infinity" | "INF" => "infinity",
        "nan" | "NaN" | "NAN" => "nan",
        _ => return None,
    })
}

fn constant_value(canonical: &str) -> f64 {
    match canonical {
        "pi" => std::f64::consts::PI,
        "e" => std::f64::consts::E,
        "tau" => std::f64::consts::TAU,
        "phi" => 1.618_033_988_749_895_f64,
        "catalan" => 0.915_965_594_177_219_f64,
        "euler" => 0.577_215_664_901_533_f64,
        "infinity" => f64::INFINITY,
        _ => f64::NAN,
    }
}

// ===========================================================================
// Exact values: rational arithmetic with float fallback
// ===========================================================================

/// A value produced by evaluating the DAG.
///
/// [`Value::Exact`] carries a fully reduced rational, so `1/3` stays `1/3`
/// instead of decaying into `0.3333333333`. Anything irrational (or too large
/// for `i128`) degrades to [`Value::Float`], which carries the IEEE value the
/// transcendants produce — the same exact/inexact split Maple uses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    Exact(Rat),
    Float(f64),
}

impl Value {
    /// A literal straight from the source: integers are exact, decimals are not.
    ///
    /// Division never reaches this path as a fraction — `1/3` parses into a
    /// `Div` node with two exact children — so an integral constant can only
    /// have come from an integer literal (`3.0` is the only harmless casualty).
    fn literal(v: f64) -> Self {
        if v.fract() == 0.0 && v.abs() < 1.701411834604692e38 {
            #[allow(clippy::cast_possible_truncation)]
            return Self::Exact(Rat::from_int(v as i128));
        }
        Self::Float(v)
    }

    fn from_f64(v: f64) -> Self {
        Self::Float(v)
    }

    fn from_int(v: i128) -> Self {
        Self::Exact(Rat::from_int(v))
    }

    fn abs(self) -> Self {
        match self {
            Self::Exact(r) => r
                .num
                .checked_abs()
                .map_or_else(|| Self::Float(r.to_f64().abs()), |n| Self::Exact(Rat { num: n, den: r.den })),
            Self::Float(f) => Self::Float(f.abs()),
        }
    }

    fn to_f64(self) -> f64 {
        match self {
            Self::Exact(r) => r.to_f64(),
            Self::Float(f) => f,
        }
    }

    fn add(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .add(b)
                .map_or_else(|| Self::Float(a.to_f64() + b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() + other.to_f64()),
        }
    }

    fn sub(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .sub(b)
                .map_or_else(|| Self::Float(a.to_f64() - b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() - other.to_f64()),
        }
    }

    fn mul(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .mul(b)
                .map_or_else(|| Self::Float(a.to_f64() * b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() * other.to_f64()),
        }
    }

    /// Exact division, including the `1/0 → infinity` and `0/0 → undefined`
    /// fallbacks that keep the float semantics intact.
    fn div(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .div(b)
                .map_or_else(|| Self::Float(a.to_f64() / b.to_f64()), Self::Exact),
            _ => Self::Float(self.to_f64() / other.to_f64()),
        }
    }

    fn neg(self) -> Self {
        match self {
            Self::Exact(r) => r.neg().map_or_else(|| Self::Float(-r.to_f64()), Self::Exact),
            Self::Float(f) => Self::Float(-f),
        }
    }

    /// Floored remainder — `mod(10, 3) = 1`, `mod(-10, 3) = 2`.
    fn floor_mod(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a
                .floor_mod(b)
                .map_or_else(|| Self::Float(a.to_f64() % b.to_f64()), Self::Exact),
            _ => {
                let (x, y) = (self.to_f64(), other.to_f64());
                Self::Float(x - y * (x / y).floor())
            }
        }
    }

    /// `sqrt` that stays exact for perfect squares (`sqrt(4) → 2`,
    /// `sqrt(9/16) → 3/4`) and falls back to `f64` otherwise.
    fn sqrt(self) -> Self {
        if let Self::Exact(r) = self
            && let Some(root) = r.nth_root(2)
        {
            return Self::Exact(root);
        }
        Self::Float(self.to_f64().sqrt())
    }

    /// Factorial that stays exact while it fits in `i128` (`20!` is printed in
    /// full, like Maple), then degrades to `f64`.
    fn factorial(self) -> Self {
        if let Self::Exact(r) = self
            && r.den == 1
            && (0..=170).contains(&r.num)
        {
            #[allow(clippy::cast_possible_truncation)]
            let limit = r.num as f64;
            let mut acc = Rat::from_int(1);
            let mut k = 2_i128;
            while k <= r.num {
                let Some(step) = acc.mul(Rat::from_int(k)) else {
                    // `34!` overflows `i128` — fall back to binary floating point.
                    return Self::Float(factorial_float(limit));
                };
                acc = step;
                k += 1;
            }
            return Self::Exact(acc);
        }
        let x = self.to_f64();
        if x < 0.0 && x.fract() == 0.0 {
            // `(-5)!` sits on a pole of the Gamma function.
            return Self::Float(f64::NAN);
        }
        Self::Float(gamma(x + 1.0))
    }
}

/// `x^y`. Exact whenever the answer is rational: integer exponents, and
/// rational exponents whose root is exact (`4^(1/2) = 2`, `8^(1/3) = 2`).
fn power(base: Value, exponent: Value) -> Value {
    if let (Value::Exact(a), Value::Exact(b)) = (base, exponent) {
        if b.den == 1 && b.num.abs() <= 1_073_741_824 {
            #[allow(clippy::cast_possible_truncation)]
            let n = b.num as i64;
            if let Some(r) = a.pow_int(n) {
                return Value::Exact(r);
            }
        } else if b.den > 0 && b.den <= 1024 {
            #[allow(clippy::cast_possible_truncation)]
            let q = b.den as u32;
            if let Some(root) = a.nth_root(q) {
                #[allow(clippy::cast_possible_truncation)]
                let p = b.num as i64;
                if let Some(r) = root.pow_int(p) {
                    return Value::Exact(r);
                }
            }
        }
    }
    Value::Float(powf(base.to_f64(), exponent.to_f64()))
}

/// `x^y` on raw floats: integral exponents stay exact and `(-8)^(1/3)` yields
/// the real cube root instead of `NaN`.
fn powf(x: f64, y: f64) -> f64 {
    if y.fract() == 0.0 && y.abs() <= 1024.0 {
        #[allow(clippy::cast_possible_truncation)]
        let n = y as i64;
        let mut acc = 1.0_f64;
        let mut i = 0_i64;
        while i < n.abs() {
            acc *= x;
            i += 1;
        }
        return if n >= 0 { acc } else { 1.0 / acc };
    }
    if x < 0.0 && y.fract() != 0.0 {
        // 1/3, 1/5, ... have real roots; 1/2, 1/4, ... do not.
        let reciprocal = 1.0 / y;
        if reciprocal.fract() == 0.0 {
            return -((-x).powf(y));
        }
    }
    x.powf(y)
}

/// `x mod y` with Maple semantics (the result carries the divisor's sign).
fn floor_mod(x: Value, y: Value) -> Value {
    x.floor_mod(y)
}

/// A fully reduced rational number: `den > 0` and `gcd(|num|, den) == 1`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Rat {
    num: i128,
    den: i128,
}

impl Rat {
    const fn from_int(v: i128) -> Self {
        Self { num: v, den: 1 }
    }

    fn gcd(mut a: u128, mut b: u128) -> u128 {
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        a
    }

    /// Builds a reduced rational, or `None` for a zero denominator / overflow.
    fn new(num: i128, den: i128) -> Option<Self> {
        if den == 0 {
            return None;
        }
        let (mut n, mut d) = if den < 0 {
            (num.checked_neg()?, den.checked_neg()?)
        } else {
            (num, den)
        };
        let g = Self::gcd(n.unsigned_abs(), d.unsigned_abs());
        if g > 1 {
            n /= g as i128;
            d /= g as i128;
        }
        Some(Self { num: n, den: d })
    }

    fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    fn neg(self) -> Option<Self> {
        Some(Self {
            num: self.num.checked_neg()?,
            den: self.den,
        })
    }

    fn add(self, other: Self) -> Option<Self> {
        // Cross-multiply through the LCM so 1/3 + 1/6 never forms 1/18.
        let g = Self::gcd(self.den.unsigned_abs(), other.den.unsigned_abs()) as i128;
        let left = self.den.checked_div(g)?;
        let right = other.den.checked_div(g)?;
        let num = self
            .num
            .checked_mul(right)?
            .checked_add(other.num.checked_mul(left)?)?;
        Self::new(num, self.den.checked_mul(other.den.checked_div(g)?)?)
    }

    fn sub(self, other: Self) -> Option<Self> {
        self.add(other.neg()?)
    }

    fn mul(self, other: Self) -> Option<Self> {
        Self::new(
            self.num.checked_mul(other.num)?,
            self.den.checked_mul(other.den)?,
        )
    }

    fn div(self, other: Self) -> Option<Self> {
        Self::new(
            self.num.checked_mul(other.den)?,
            self.den.checked_mul(other.num)?,
        )
    }

    /// `x mod y` with Maple semantics (result carries the divisor's sign).
    fn floor_mod(self, other: Self) -> Option<Self> {
        if other.num == 0 {
            return None;
        }
        // floor(self/other) via euclidean division, so -10 mod 3 = 2.
        let numerator = self.num.checked_mul(other.den)?;
        let denominator = self.den.checked_mul(other.num)?;
        let floored = Rat::from_int(numerator.div_euclid(denominator));
        self.sub(other.mul(floored)?)
    }

    fn pow_int(self, n: i64) -> Option<Self> {
        if n == 0 {
            return Some(Self::from_int(1));
        }
        let mut acc = Self::from_int(1);
        let mut base = self;
        let mut k = n.unsigned_abs();
        // Square-and-multiply keeps intermediates as small as possible.
        while k > 0 {
            if k & 1 == 1 {
                acc = acc.mul(base)?;
            }
            k >>= 1;
            if k > 0 {
                base = base.mul(base)?;
            }
        }
        if n < 0 {
            return acc.div(Self::from_int(1));
        }
        Some(acc)
    }

    /// The exact `n`-th root when one exists (`9^(1/2) = 3`, `(1/8)^(1/3) = 1/2`).
    fn nth_root(self, n: u32) -> Option<Self> {
        if n == 0 || n > 64 {
            return None;
        }
        if self.num < 0 {
            // Only odd roots of a negative rational stay real.
            if n.is_multiple_of(2) {
                return None;
            }
            let positive = Self {
                num: self.num.checked_neg()?,
                den: self.den,
            };
            return positive.nth_root(n)?.neg();
        }
        let num_root = integer_nth_root(self.num.unsigned_abs(), n)?;
        let den_root = integer_nth_root(self.den.unsigned_abs(), n)?;
        // Guard against a "root" that does not multiply back exactly.
        if num_root.checked_pow(n)? != self.num.unsigned_abs()
            || den_root.checked_pow(n)? != self.den.unsigned_abs()
        {
            return None;
        }
        Self::new(num_root as i128, den_root as i128)
    }
}

/// Integer `n`-th root by binary search; `None` when `v` is negative.
fn integer_nth_root(v: u128, n: u32) -> Option<u128> {
    if n == 0 {
        return None;
    }
    if v == 0 || n == 1 || v == 1 {
        return Some(v);
    }
    let mut low: u128 = 1;
    let mut high: u128 = 1 << (127 / n + 1);
    while low < high {
        let mid = low + (high - low) / 2 + 1;
        if mid.checked_pow(n)? <= v {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    Some(low)
}

#[allow(clippy::too_many_lines)]
fn call_builtin(name: &str, args: &[Value]) -> Result<Value, String> {
    let n = args.len();
    let a = args.first().copied().unwrap_or(Value::Float(f64::NAN));
    let b = args.get(1).copied().unwrap_or(Value::Float(f64::NAN));
    let arity = |k: usize| -> Result<(), String> {
        if n == k {
            Ok(())
        } else {
            Err(format!("`{name}` expects {k} argument(s), got {n}"))
        }
    };
    // Transcendants always work on the floating-point view.
    let x = a.to_f64();
    let y = b.to_f64();

    Ok(match name {
        // Internal marker for decimal literals: always inexact.
        "__dec" => {
            arity(1)?;
            Value::from_f64(x)
        }
        // --- trigonometry -------------------------------------------------
        "sin" | "sine" => {
            arity(1)?;
            Value::from_f64(x.sin())
        }
        "cos" | "cosine" => {
            arity(1)?;
            Value::from_f64(x.cos())
        }
        "tan" | "tangent" => {
            arity(1)?;
            Value::from_f64(x.tan())
        }
        "cot" | "cotangent" => {
            arity(1)?;
            Value::from_f64(1.0 / x.tan())
        }
        "sec" | "secant" => {
            arity(1)?;
            Value::from_f64(1.0 / x.cos())
        }
        "csc" | "cosecant" => {
            arity(1)?;
            Value::from_f64(1.0 / x.sin())
        }
        "asin" | "arcsin" => {
            arity(1)?;
            Value::from_f64(x.asin())
        }
        "acos" | "arccos" => {
            arity(1)?;
            Value::from_f64(x.acos())
        }
        "atan" | "arctan" => {
            arity(1)?;
            Value::from_f64(x.atan())
        }
        "atan2" => {
            arity(2)?;
            Value::from_f64(x.atan2(y))
        }
        // --- hyperbolic ---------------------------------------------------
        "sinh" => {
            arity(1)?;
            Value::from_f64(x.sinh())
        }
        "cosh" => {
            arity(1)?;
            Value::from_f64(x.cosh())
        }
        "tanh" => {
            arity(1)?;
            Value::from_f64(x.tanh())
        }
        "asinh" | "arcsinh" => {
            arity(1)?;
            Value::from_f64(x.asinh())
        }
        "acosh" | "arccosh" => {
            arity(1)?;
            Value::from_f64(x.acosh())
        }
        "atanh" | "arctanh" => {
            arity(1)?;
            Value::from_f64(x.atanh())
        }
        // --- exponentials / logarithms ------------------------------------
        "exp" => {
            arity(1)?;
            Value::from_f64(x.exp())
        }
        "expm1" => {
            arity(1)?;
            Value::from_f64(x.exp_m1())
        }
        "ln" | "log" => {
            arity(1)?;
            Value::from_f64(x.ln())
        }
        "log10" | "lg" => {
            arity(1)?;
            Value::from_f64(x.log10())
        }
        "log2" => {
            arity(1)?;
            Value::from_f64(x.log2())
        }
        // --- roots / powers -----------------------------------------------
        "sqrt" => {
            arity(1)?;
            a.sqrt()
        }
        "cbrt" => {
            arity(1)?;
            Value::from_f64(x.cbrt())
        }
        "pow" => {
            arity(2)?;
            power(a, b)
        }
        "nroot" => {
            arity(2)?;
            power(a, Value::from_int(1).div(b))
        }
        // --- rounding / misc ----------------------------------------------
        "abs" => {
            arity(1)?;
            a.abs()
        }
        "sign" | "sgn" => {
            arity(1)?;
            sign_value(a)
        }
        "floor" => {
            arity(1)?;
            Value::literal(x.floor())
        }
        "ceil" => {
            arity(1)?;
            Value::literal(x.ceil())
        }
        "round" => {
            arity(1)?;
            Value::literal(x.round())
        }
        "trunc" => {
            arity(1)?;
            Value::literal(x.trunc())
        }
        "frac" => {
            arity(1)?;
            Value::from_f64(x.fract())
        }
        "radians" => {
            arity(1)?;
            Value::from_f64(x.to_radians())
        }
        "degrees" => {
            arity(1)?;
            Value::from_f64(x.to_degrees())
        }
        "erf" => {
            arity(1)?;
            Value::from_f64(erf(x))
        }
        "gamma" => {
            arity(1)?;
            Value::from_f64(gamma(x))
        }
        "fact" | "factorial" => {
            arity(1)?;
            a.factorial()
        }
        // --- multi-argument ------------------------------------------------
        "min" => fold(args, cmp_values, Ordering::Less)?,
        "max" => fold(args, cmp_values, Ordering::Greater)?,
        "hypot" => {
            arity(2)?;
            Value::from_f64(x.hypot(y))
        }
        "mod" => {
            arity(2)?;
            floor_mod(a, b)
        }
        "rem" => {
            arity(2)?;
            Value::from_f64(x % y)
        }
        "gcd" => {
            arity(2)?;
            gcd_value(a, b)
        }
        "lcm" => {
            arity(2)?;
            lcm_value(a, b)
        }
        "re" => {
            arity(1)?;
            a
        }
        "im" => {
            arity(1)?;
            Value::from_int(0)
        }
        _ => return Err(format!("unknown function `{name}` — try :help")),
    })
}

/// Lanczos approximation (g = 7, n = 9); accurate to ~1e-15 for `x > 0`.
///
/// `f64::tgamma` is still unstable in `std`, so the calculator ships its own.
fn gamma(x: f64) -> f64 {
    const COEFFS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];

    if x.is_nan() {
        return f64::NAN;
    }
    if x <= 0.0 && x.fract() == 0.0 {
        // Pole of the Gamma function.
        return f64::NAN;
    }
    if x < 0.5 {
        // Reflection: Gamma(x) = pi / (sin(pi x) * Gamma(1 - x))
        let s = (std::f64::consts::PI * x).sin();
        if s == 0.0 {
            return f64::INFINITY;
        }
        return std::f64::consts::PI / (s * gamma(1.0 - x));
    }
    let z = x - 1.0;
    let mut series = COEFFS[0];
    for (i, c) in COEFFS.iter().enumerate().skip(1) {
        series += c / (z + i as f64);
    }
    let t = z + 7.5;
    // Gamma(x) = sqrt(2*pi) * t^(x-1/2) * e^-t * A(x-1)
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(z + 0.5) * series * (-t).exp()
}

/// Error function, Abramowitz & Stegun 7.1.26 (|error| < 1.5e-7).
fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736)
            * t
            + 0.254_829_592)
            * t
            * (-z * z).exp();
    sign * y
}

/// Folds `args` keeping the extreme element under `cmp`.
fn fold(
    args: &[Value],
    cmp: fn(Value, Value) -> Ordering,
    keep: Ordering,
) -> Result<Value, String> {
    let Some((first, rest)) = args.split_first() else {
        return Err("expected at least 1 argument".to_owned());
    };
    let mut acc = *first;
    for next in rest {
        let ordering = cmp(acc, *next);
        if (keep == Ordering::Less && ordering == Ordering::Greater)
            || (keep == Ordering::Greater && ordering == Ordering::Less)
        {
            acc = *next;
        }
    }
    Ok(acc)
}

/// Orders two values, exact-first: rational cross-multiplication keeps big
/// fractions from colliding on the same `f64`.
fn cmp_values(a: Value, b: Value) -> Ordering {
    if let (Value::Exact(x), Value::Exact(y)) = (a, b)
        && let Some(left) = x.num.checked_mul(y.den)
        && let Some(right) = y.num.checked_mul(x.den)
    {
        return left.cmp(&right);
    }
    a.to_f64()
        .partial_cmp(&b.to_f64())
        .unwrap_or(Ordering::Equal)
}

fn sign_value(v: Value) -> Value {
    let sign = v.to_f64().signum();
    if sign.is_finite() {
        #[allow(clippy::cast_possible_truncation)]
        return Value::from_int(sign as i128);
    }
    Value::Float(sign)
}

/// `gcd` on integers; anything non-integral falls back to the float version.
fn gcd_value(a: Value, b: Value) -> Value {
    if let (Value::Exact(x), Value::Exact(y)) = (a, b)
        && x.den == 1
        && y.den == 1
    {
        return Value::from_int(integer_gcd(x.num.unsigned_abs(), y.num.unsigned_abs()) as i128);
    }
    Value::from_f64(gcd(a.to_f64(), b.to_f64()))
}

fn lcm_value(a: Value, b: Value) -> Value {
    let g = gcd_value(a, b);
    if g.to_f64() == 0.0 {
        return Value::from_int(0);
    }
    a.mul(b).abs().div(g)
}

fn integer_gcd(mut x: u128, mut y: u128) -> u128 {
    while y != 0 {
        let t = x % y;
        x = y;
        y = t;
    }
    x
}

/// `n!` on floats, used once the exact `i128` path overflows.
fn factorial_float(n: f64) -> f64 {
    let mut acc = 1.0_f64;
    let mut k = 2.0_f64;
    while k <= n {
        acc *= k;
        k += 1.0;
    }
    acc
}

fn gcd(mut x: f64, mut y: f64) -> f64 {
    if !x.is_finite() || !y.is_finite() {
        return f64::NAN;
    }
    x = x.abs();
    y = y.abs();
    while y > 0.0 {
        let t = x % y;
        x = y;
        y = t;
    }
    x
}

// ===========================================================================
// Result formatting (Maple-like)
// ===========================================================================

/// Formats a result the way Maple prints it.
///
/// Exact rationals keep their exact form (`1/3`, `1024`, `20!` in full);
/// floating-point results print with `digits` significant digits, exact
/// integers without a decimal point, and switch to scientific notation outside
/// `1e-9 ..= 1e15`.
fn format_value(value: &Value, digits: usize) -> String {
    if let Value::Exact(r) = value {
        return if r.den == 1 {
            r.num.to_string()
        } else {
            format!("{}/{}", r.num, r.den)
        };
    }

    let v = value.to_f64();
    if v.is_nan() {
        return "undefined".to_owned();
    }
    if v.is_infinite() {
        return if v.is_sign_positive() {
            "infinity".to_owned()
        } else {
            "-infinity".to_owned()
        };
    }
    let magnitude = v.abs();
    if v == v.trunc() && (i64::MIN as f64..=i64::MAX as f64).contains(&v) {
        // Exact integer: no exponent, no trailing `.0`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        return format!("{}", v as i64);
    }
    let precision = digits.clamp(1, 17) - 1;
    if magnitude >= 1e15 || (magnitude > 0.0 && magnitude < 1e-9) {
        return format!("{v:.precision$e}");
    }

    let scientific = format!("{v:.precision$e}");
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let mut significant: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    while significant.len() > 1 && significant.ends_with('0') {
        significant.pop();
    }

    let point = exponent + 1;
    let mut out = String::new();
    if v.is_sign_negative() {
        out.push('-');
    }
    if point <= 0 {
        out.push_str("0.");
        for _ in 0..(-point) {
            out.push('0');
        }
        out.push_str(&significant);
    } else if point as usize >= significant.len() {
        out.push_str(&significant);
        for _ in 0..(point as usize - significant.len()) {
            out.push('0');
        }
    } else {
        let split = point as usize;
        out.push_str(&significant[..split]);
        out.push('.');
        out.push_str(&significant[split..]);
    }
    out
}

// ===========================================================================
// Text normalization: Unicode, implicit multiplication, factorial
// ===========================================================================

/// Folds Unicode math notation into the ASCII subset the parser understands.
fn normalize(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 8);
    for c in src.chars() {
        match c {
            '\u{d7}' | '\u{b7}' | '\u{22c5}' | '\u{2217}' | '\u{2a}' => out.push('*'),
            '\u{f7}' => out.push('/'),
            '\u{2212}' | '\u{2013}' | '\u{2014}' => out.push('-'),
            '\u{3c0}' => out.push_str("pi"),
            '\u{3a0}' => out.push_str("Pi"),
            '\u{b2}' => out.push_str("^2"),
            '\u{b3}' => out.push_str("^3"),
            '\u{b9}' => out.push_str("^1"),
            '\u{ff0c}' => out.push(','),
            '\u{ff08}' => out.push('('),
            '\u{ff09}' => out.push(')'),
            '\u{ff1a}' => out.push(':'),
            other => out.push(other),
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Number,
    Ident,
    Op,
    LParen,
    RParen,
    Comma,
    /// `√` / `∛` — a radical prefix that takes one operand.
    Root,
}

struct Token {
    kind: Kind,
    text: String,
}

fn tokenize(src: &str) -> Vec<Token> {
    let chars: Vec<char> = src.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }

        // Radical prefix.
        let root = match c {
            '\u{221a}' => Some("sqrt"),
            '\u{221b}' => Some("cbrt"),
            _ => None,
        };
        if let Some(name) = root {
            tokens.push(Token {
                kind: Kind::Root,
                text: name.to_owned(),
            });
            i += 1;
            continue;
        }

        // Number, including an optional exponent (`1.5e-3`).
        if c.is_ascii_digit()
            || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            tokens.push(Token {
                kind: Kind::Number,
                text: chars[start..i].iter().collect(),
            });
            continue;
        }

        // Identifier.
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push(Token {
                kind: Kind::Ident,
                text: chars[start..i].iter().collect(),
            });
            continue;
        }

        let kind = match c {
            '(' => Kind::LParen,
            ')' => Kind::RParen,
            ',' => Kind::Comma,
            _ => Kind::Op,
        };
        tokens.push(Token {
            kind,
            text: c.to_string(),
        });
        i += 1;
    }
    tokens
}

/// Inserts the implicit `*` of Maple-style notation, expands `√x` / `n!`, and
/// returns a string the library parser accepts.
fn to_source(src: &str) -> String {
    let tokens = tokenize(src);
    let (pre, post, skip) = mark_factorials(&tokens);

    let mut out = String::with_capacity(src.len() + 16);
    let mut previous: Option<Kind> = None;
    let mut after_keyword = false;
    let mut i = 0;

    while i < tokens.len() {
        let token = &tokens[i];
        if skip[i] {
            i += 1;
            continue;
        }

        // `√x` / `∛x`: a radical binds the single token that follows it.
        if token.kind == Kind::Root {
            match tokens.get(i + 1).map(|t| t.kind) {
                Some(Kind::LParen) => {
                    out.push_str(&token.text);
                    out.push('(');
                    previous = None;
                    i += 2;
                }
                Some(Kind::Number) | Some(Kind::Ident) => {
                    out.push_str(&token.text);
                    out.push('(');
                    out.push_str(&tokens[i + 1].text);
                    out.push(')');
                    previous = Some(Kind::RParen);
                    i += 2;
                }
                _ => {
                    out.push_str(&token.text);
                    out.push('(');
                    previous = None;
                    i += 1;
                }
            }
            after_keyword = false;
            continue;
        }

        // `mod` is a word operator, not a factor: `10 mod 3`, never `10*mod*3`.
        let is_keyword = token.kind == Kind::Ident && is_word_operator(&token.text);
        if !is_keyword && !after_keyword && needs_star(previous, token.kind) {
            out.push('*');
        }
        // Word operators need a real token boundary: `10 mod 3`, not `10mod 3`.
        if (is_keyword || after_keyword) && out.ends_with(|c: char| c.is_alphanumeric() || c == '_')
        {
            out.push(' ');
        }
        if pre[i] {
            out.push_str("fact(");
        }
        // `1.` and `1e3` are inexact by construction; the DAG only stores f64,
        // so the marker carries that information across the parser.
        let decimal = token.kind == Kind::Number && is_inexact_literal(&token.text);
        if decimal {
            out.push_str(DECIMAL_MARKER);
            out.push('(');
        }
        out.push_str(&token.text);
        if decimal {
            out.push(')');
        }
        previous = Some(if post[i] {
            out.push(')');
            Kind::RParen
        } else {
            token.kind
        });
        after_keyword = is_keyword;
        i += 1;
    }

    out
}

/// Wraps decimal literals so the evaluator keeps them inexact (`1./3` is a
/// float, `1/3` is a fraction). It is a parser-level construct only and is
/// always collapsed away before the result is shown.
const DECIMAL_MARKER: &str = "__dec";

/// True for literals written with a decimal point or an exponent.
fn is_inexact_literal(text: &str) -> bool {
    text.contains('.') || text.contains('e') || text.contains('E')
}

/// Identifiers that act as infix operators and therefore never take an
/// implicit `*` on either side.
fn is_word_operator(text: &str) -> bool {
    text.eq_ignore_ascii_case("mod")
}

/// Locates postfix factorials and plans how to wrap them in `fact(...)`.
///
/// `pre[i]` emits `fact(` before token `i`, `post[i]` emits `)` after it, and
/// `skip[i]` drops a consumed `!`. `(1+2)!` wraps the matching `(` token, not
/// the `)` token, so the whole group survives.
fn mark_factorials(tokens: &[Token]) -> (Vec<bool>, Vec<bool>, Vec<bool>) {
    let mut pre = vec![false; tokens.len()];
    let mut post = vec![false; tokens.len()];
    let mut skip = vec![false; tokens.len()];

    // Match every `(` with its `)` so a factorial can wrap the opening one.
    let mut opens: Vec<usize> = Vec::new();
    let mut close_of = vec![usize::MAX; tokens.len()];
    let mut open_of = vec![usize::MAX; tokens.len()];
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::LParen => opens.push(i),
            Kind::RParen => {
                if let Some(open) = opens.pop() {
                    close_of[open] = i;
                    open_of[i] = open;
                }
            }
            _ => {}
        }
    }

    for i in 0..tokens.len() {
        let bang = tokens
            .get(i + 1)
            .is_some_and(|t| t.kind == Kind::Op && t.text == "!");
        if !bang {
            continue;
        }
        match tokens[i].kind {
            Kind::Number => {
                pre[i] = true;
                post[i] = true;
                skip[i + 1] = true;
            }
            Kind::RParen => {
                let open = open_of[i];
                if open != usize::MAX {
                    pre[open] = true;
                    post[i] = true;
                    skip[i + 1] = true;
                }
            }
            _ => {}
        }
    }

    (pre, post, skip)
}

/// True when two adjacent tokens must be joined by `*` (`2pi`, `3(4)`, `(a)(b)`).
/// An identifier followed by `(` is a function call, never a product.
fn needs_star(previous: Option<Kind>, current: Kind) -> bool {
    let Some(previous) = previous else {
        return false;
    };
    let ends_value = matches!(previous, Kind::Number | Kind::Ident | Kind::RParen);
    if !ends_value {
        return false;
    }
    match current {
        Kind::Number | Kind::Ident => true,
        Kind::LParen => !matches!(previous, Kind::Ident),
        _ => false,
    }
}