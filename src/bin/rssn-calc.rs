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
//! 3. [`parse_expression`] — the library's `nom` parser lowers the text into the
//!    hash-consed DAG.
//! 4. [`eval_dag`] — an iterative (heap-bounded) evaluator walks the DAG and
//!    resolves operators, built-in math functions and named constants. No
//!    variables ever need to be defined: `pi`, `e`, `tau`, … are constants, and
//!    everything else must be a closed expression.
//!
//! Numbers are **exact** whenever the answer is rational: `1/3` stays `1/3`,
//! `2/4` reduces to `1/2`, `sqrt(4)` is `2` and `3^40` prints in full. Decimal
//! literals and irrational results (transcendants, `sqrt(2)`) fall back to IEEE
//! `f64` and are shown with `:digits` significant digits.
//!
//! [`normalize`]: fn.normalize.html
//! [`to_source`]: fn.to_source.html
//! [`parse_with_table`]: https://docs.rs/rssn-advanced
//! [`eval_dag`]: fn.eval_dag.html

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
            outcome => {
                pending.clear();
                match outcome {
                    Prepared::Incomplete => unreachable!("handled above"),
                    Prepared::Done(Ok(v)) => println!("{}", format_value(&v, env.digits)),
                    Prepared::Done(Err(msg)) => println!("error: {msg}   [in `{combined}`]"),
                }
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
                for n in names {
                    let v = env.vars[n];
                    println!("{n} = {}", format_value(&v, env.digits));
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
  Decimal literals and irrational results fall back to floating point, printed
  with :digits significant digits (default 10):
    1/3+0.5        -> 0.8333333333
    0.1+0.2        -> 0.3
    sqrt(2)        -> 1.414213562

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
    vars: HashMap<String, Value>,
    digits: usize,
}

impl Env {
    fn new() -> Self {
        Self {
            vars: HashMap::new(),
            digits: DEFAULT_DIGITS,
        }
    }

    /// Resolves a bare symbol: assigned variable, then built-in constant.
    fn resolve(&self, name: &str) -> Result<Value, String> {
        if let Some(v) = self.vars.get(name) {
            return Ok(*v);
        }
        if let Some(v) = lookup_const(name) {
            return Ok(Value::Float(v));
        }
        Err(format!(
            "undefined symbol `{name}` — this calculator evaluates closed expressions \
             (use a constant such as pi/e, or store a value with `{name} := value`)"
        ))
    }

    /// Runs one complete input line and prints the outcome (batch mode).
    fn run(&mut self, src: &str) {
        match self.prepare(src) {
            Prepared::Incomplete => println!("error: incomplete expression"),
            Prepared::Done(Ok(v)) => println!("{}", format_value(&v, self.digits)),
            Prepared::Done(Err(msg)) => println!("error: {msg}"),
        }
    }

    /// Handles one input line: either a `name := value` assignment or a plain
    /// expression. `Incomplete` means the REPL should keep collecting lines.
    fn prepare(&mut self, src: &str) -> Prepared {
        let outcome = match split_assignment(src) {
            Some((name, rhs)) => match evaluate(rhs, self) {
                Ok(v) => {
                    self.vars.insert(name.to_owned(), v);
                    Ok(v)
                }
                Err(e) => Err(e),
            },
            None => evaluate(src, self),
        };
        match outcome {
            Ok(v) => Prepared::Done(Ok(v)),
            Err(EvalError::Fatal(msg)) => Prepared::Done(Err(msg)),
            Err(EvalError::Incomplete) => Prepared::Incomplete,
        }
    }
}

/// Result of [`Env::prepare`].
enum Prepared {
    /// The REPL must read another line before this input can be evaluated.
    Incomplete,
    /// Terminal outcome of the line.
    Done(Result<Value, String>),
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
// Evaluation pipeline: text -> DAG -> f64
// ===========================================================================

/// Normalized text → DAG → value.
fn evaluate(src: &str, env: &Env) -> Result<Value, EvalError> {
    let normalized = normalize(src);
    let normalized = normalized.trim();
    let normalized = normalized.strip_suffix(';').unwrap_or(normalized).trim();
    if normalized.is_empty() {
        return Err(EvalError::Fatal("empty expression".to_owned()));
    }

    let prepared = to_source(normalized);
    let mut builder = DagBuilder::new();
    match parse_with_table(&prepared, &mut builder, &precedence_table()) {
        Ok(root) => eval_dag(&builder, root, env),
        Err(e) => {
            let message = e.message.to_ascii_lowercase();
            if message.contains("end of input")
                || message.contains("incomplete")
                || message.contains("expected ','")
                || message.contains("expected closing")
            {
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

/// Walks the DAG with an explicit stack (heap-bounded, never recurses).
fn eval_dag(builder: &DagBuilder, root: DagNodeId, env: &Env) -> Result<Value, EvalError> {
    let arena = builder.arena();
    let mut stack: Vec<(DagNodeId, usize)> = Vec::new();
    let mut values: Vec<Value> = Vec::new();
    stack.push((root, 0));

    while let Some(&(id, cursor)) = stack.last() {
        let Some(node) = arena.get(id) else {
            return Err(EvalError::Fatal("corrupt DAG: dangling node".to_owned()));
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
        let split = values.len().saturating_sub(kids.len());
        let value = reduce(node, &values[split..], builder, env).map_err(EvalError::Fatal)?;
        values.truncate(split);
        values.push(value);
    }

    Ok(values.pop().unwrap_or(Value::Float(f64::NAN)))
}

fn reduce(
    node: &DagNode,
    args: &[Value],
    builder: &DagBuilder,
    env: &Env,
) -> Result<Value, String> {
    match node.kind {
        // An integral literal is exact; a decimal literal stays a float, which
        // mirrors Maple (`1/3` is `1/3`, `0.1` is `0.1`).
        SymbolKind::Constant(v) => Ok(Value::literal(v)),
        SymbolKind::Variable(sym) => {
            let name = builder.registry().name(sym).unwrap_or("?");
            env.resolve(name)
        }
        SymbolKind::Operator(op) => apply_op(op, args),
        SymbolKind::Function(fid) => {
            let name = builder.function_name(fid).unwrap_or("<anonymous>");
            call_builtin(name, args)
        }
        SymbolKind::ControlFlow(_) => {
            Err("control-flow nodes cannot be typed at the prompt".to_owned())
        }
    }
}

fn apply_op(op: OpKind, args: &[Value]) -> Result<Value, String> {
    let a = args.first().copied().unwrap_or(Value::Float(f64::NAN));
    let b = args.get(1).copied().unwrap_or(Value::Float(f64::NAN));
    Ok(match op {
        OpKind::Add => a.add(b),
        OpKind::Sub => a.sub(b),
        OpKind::Mul => a.mul(b),
        OpKind::Div => a.div(b),
        OpKind::Pow => power(a, b),
        OpKind::Mod => floor_mod(a, b),
        OpKind::Neg => a.neg(),
    })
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
#[derive(Clone, Copy, Debug)]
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

fn lookup_const(name: &str) -> Option<f64> {
    Some(match name {
        "pi" | "Pi" | "PI" | "Pi_" => std::f64::consts::PI,
        "e" | "E" => std::f64::consts::E,
        "tau" | "Tau" | "Tau_" => std::f64::consts::TAU,
        "phi" | "Phi" | "Golden" | "golden" => 1.618_033_988_749_895_f64,
        "catalan" | "Catalan" => 0.915_965_594_177_219_f64,
        "euler" | "Euler" => 0.577_215_664_901_533_f64,
        "inf" | "Inf" | "infinity" | "Infinity" | "INF" => f64::INFINITY,
        "nan" | "NaN" | "NAN" => f64::NAN,
        _ => return None,
    })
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
        if pre[i] {
            out.push_str("fact(");
        }
        if !is_keyword && !after_keyword && needs_star(previous, token.kind) {
            out.push('*');
        }
        // Word operators need a real token boundary: `10 mod 3`, not `10mod 3`.
        if (is_keyword || after_keyword)
            && out.ends_with(|c: char| c.is_alphanumeric() || c == '_')
        {
            out.push(' ');
        }
        out.push_str(&token.text);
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