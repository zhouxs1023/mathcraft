//! Precedence-climbing expression parser.
//!
//! Per `parser_review §2` / `§3`:
//!
//! * Recursion is depth-capped at [`MAX_PAREN_DEPTH`] so `(((...)))`
//!   inputs cannot blow the OS stack.
//! * Errors carry a `Span` with line/column information, computed
//!   against the original source buffer (not the remaining suffix).

use nom::IResult;

use super::error::{
    ParseError, Span, cold_parse_error_unexpected_eof, cold_parse_error_unexpected_token,
};
use super::lexer::{parse_char, parse_constant, parse_identifier, parse_string, ws};
use crate::dag::builder::DagBuilder;
use crate::dag::node::DagNodeId;
use crate::dag::symbol::SymbolKind;

/// Maximum allowed depth of parenthesis / operator recursion.
///
/// Each parse level requires two stack frames (`parse_expr_climbing` +
/// `parse_atom`). In debug builds these frames are large enough that
/// 1024 levels can overflow the default 8 MB thread stack. 200 keeps
/// the recursive depth ≈ 400 frames, which is safe on every target.
pub const MAX_PAREN_DEPTH: u16 = 200;

/// A runtime-extensible operator precedence table for the expression parser.
///
/// The built-in table handles `+`, `-`, `*`, `/`, `%`, and `^`. Additional
/// infix operators with custom precedence levels can be registered at runtime
/// without modifying the parser source.
///
/// Named operators (multi-character strings such as `"and"`, `"or"`, `"mod"`,
/// `"xor"`) are supported alongside single-character operators. Named operators
/// are matched as identifiers during infix parsing — after the left operand is
/// parsed, the parser checks whether the next token matches any registered
/// named operator before falling back to single-character matching.
///
/// Higher precedence numbers bind more tightly (e.g. `*` before `+`).
/// Right-associative operators (currently only `^`) are marked separately.
///
/// The `parse_with_table` function uses a `PrecedenceTable` instead of the
/// hardcoded `op_precedence` / `op_right_associative` functions.
#[derive(Debug, Clone)]
pub struct PrecedenceTable {
    /// Maps operator string → (precedence, `is_right_associative`).
    /// Single-character operators are stored as single-char strings.
    entries: std::collections::HashMap<String, (u8, bool)>,
    /// Maps prefix unary operator string → DAG `SymbolKind` for the node to build.
    unary: std::collections::HashMap<String, SymbolKind>,
}

impl PrecedenceTable {
    /// Creates the default table matching the built-in parser behaviour.
    #[must_use]
    pub fn default_table() -> Self {
        let mut t = Self {
            entries: std::collections::HashMap::new(),
            unary: std::collections::HashMap::new(),
        };
        t.entries.insert("+".into(), (1, false));
        t.entries.insert("-".into(), (1, false));
        t.entries.insert("*".into(), (2, false));
        t.entries.insert("/".into(), (2, false));
        t.entries.insert("%".into(), (2, false));
        t.entries.insert("^".into(), (3, true));
        t
    }

    /// Creates an empty table (no operators registered).
    #[must_use]
    pub fn empty() -> Self {
        Self {
            entries: std::collections::HashMap::new(),
            unary: std::collections::HashMap::new(),
        }
    }

    /// Registers a new infix operator by name (single- or multi-character).
    ///
    /// - `op`: any string key; single chars such as `'+'` are converted to a
    ///   one-character string. Multi-char keys like `"and"` or `"mod"` are
    ///   matched as identifiers during infix parsing.
    /// - `precedence`: binding strength; higher binds tighter.
    /// - `right_associative`: `true` for right-to-left evaluation (like `^`).
    pub fn register_op(&mut self, op: impl Into<String>, precedence: u8, right_associative: bool) {
        self.entries
            .insert(op.into(), (precedence, right_associative));
    }

    /// Registers a single-character infix operator.
    ///
    /// Convenience alias for [`register_op`](Self::register_op) with a `char`
    /// argument; preserves backward compatibility with the previous API.
    pub fn register(&mut self, op: char, precedence: u8, right_associative: bool) {
        self.register_op(op.to_string(), precedence, right_associative);
    }

    /// Returns the precedence of a single-char operator, or `None` if not registered.
    #[must_use]
    pub fn precedence(&self, op: char) -> Option<u8> {
        self.entries.get(&op.to_string()).map(|&(prec, _)| prec)
    }

    /// Returns the precedence of any operator (single- or multi-char).
    #[must_use]
    pub fn precedence_str(&self, op: &str) -> Option<u8> {
        self.entries.get(op).map(|&(prec, _)| prec)
    }

    /// Returns `true` if a single-char operator is right-associative.
    #[must_use]
    pub fn is_right_associative(&self, op: char) -> bool {
        self.entries.get(&op.to_string()).is_some_and(|&(_, ra)| ra)
    }

    /// Returns `true` if any operator (single- or multi-char) is right-associative.
    #[must_use]
    pub fn is_right_associative_str(&self, op: &str) -> bool {
        self.entries.get(op).is_some_and(|&(_, ra)| ra)
    }

    /// Returns all registered multi-character operator names (length > 1).
    ///
    /// Used by the infix parser to attempt named-operator matching before
    /// falling back to single-character operators.
    pub fn named_ops(&self) -> impl Iterator<Item = &str> {
        self.entries
            .keys()
            .filter(|k| k.len() > 1)
            .map(String::as_str)
    }

    /// Registers a prefix unary operator (e.g. `"!"`, `"~"`, `"not"`).
    ///
    /// When the parser encounters this prefix in atom position, it consumes
    /// it, recursively parses the operand, and wraps it in a DAG node whose
    /// `SymbolKind` is `kind`. The prefix is matched literally from the
    /// current position (after whitespace).
    pub fn register_unary_op(&mut self, prefix: impl Into<String>, kind: SymbolKind) {
        self.unary.insert(prefix.into(), kind);
    }

    /// Iterator over all registered prefix unary operators.
    ///
    /// Yields `(prefix, kind)` pairs. Use this to inspect what custom
    /// unary operators are active without modifying the table.
    pub fn unary_ops(&self) -> impl Iterator<Item = (&str, &SymbolKind)> {
        self.unary.iter().map(|(k, v)| (k.as_str(), v))
    }
}

/// Returns the precedence of an operator. Higher number means higher precedence.
const fn op_precedence(op: char) -> Option<u8> {
    match op {
        '+' | '-' => Some(1),
        '*' | '/' | '%' => Some(2),
        '^' => Some(3),
        _ => None,
    }
}

/// Returns true if the operator is right-associative (e.g., `^`).
const fn op_right_associative(op: char) -> bool {
    op == '^'
}

/// The internal function name for a named infix operator. Relational
/// punctuation becomes the usual identifier (`<` -> `lt`), while words such
/// as `mod` and `assuming` keep their spelling.
fn canonical_operator(name: &str) -> &str {
    match name {
        "<" => "lt",
        ">" => "gt",
        "<=" => "le",
        ">=" => "ge",
        "<>" => "ne",
        other => other,
    }
}

/// The precedence at which a prefix unary operator's operand is parsed.
///
/// Unary operators bind tighter than the product operators (`-a*b` is
/// `(-a)*b`) but looser than `^` (`-a^2` is `-(a^2)`). One level above the
/// table's `*` gives both, whatever scale the caller registered.
fn unary_minus_precedence(table: &PrecedenceTable) -> u8 {
    table.precedence('*').unwrap_or(2).saturating_add(1)
}

/// Internal recursion-capped error sentinel. We return it via an
/// `ErrorKind::TooLarge` so `nom`'s Err path knows to propagate it.
#[doc(hidden)]
#[cold]
#[track_caller]
#[inline(never)]
fn too_deep(input: &str) -> nom::Err<nom::error::Error<&str>> {
    nom::Err::Failure(nom::error::Error::new(
        input,
        nom::error::ErrorKind::TooLarge,
    ))
}

/// Lowers a string literal to a `__string(...)` call holding its text.
///
/// The DAG has no string node, so the text is interned as a variable name and
/// the call marker lets the symbolic layer recover the original literal.
fn string_node(content: &str, builder: &mut DagBuilder) -> DagNodeId {
    let text = builder.variable(content);
    let marker = builder.intern_function("__string");
    builder.function_call(marker, &[text])
}

/// Parses the comma-separated indices of a subscript, e.g. the `1,1,2,2` in
/// `D[1,1,2,2](F)`. A single index keeps the historical `log[b](x)` behaviour.
fn parse_subscripts<'a>(
    input: &'a str,
    builder: &mut DagBuilder,
    depth: u16,
) -> IResult<&'a str, Vec<DagNodeId>, nom::error::Error<&'a str>> {
    let mut cursor = input;
    let mut indices = Vec::new();
    while let Ok((rest, _)) = ws(parse_char('['))(cursor) {
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let mut current = rest;
        loop {
            let (after, index) = parse_expr_climbing(current, builder, 0, depth + 1)?;
            indices.push(index);
            current = after;
            if let Ok((after_comma, _)) = ws(parse_char(','))(current) {
                current = after_comma;
            } else if let Ok((after_close, _)) = ws(parse_char(']'))(current) {
                current = after_close;
                break;
            } else {
                return Err(nom::Err::Error(nom::error::Error::new(
                    current,
                    nom::error::ErrorKind::Tag, // "expected ',' or ']'"
                )));
            }
        }
        cursor = current;
    }
    Ok((cursor, indices))
}

/// Parses chained calls such as `D[1](f)(x)`: after an operator value has been
/// built by the first call, the following parenthesized list applies it. The
/// marker is lowered by `calculus::__apply`; a non-operator value falls back to
/// ordinary multiplication, preserving `(1+2)(3+4)`.
fn parse_postfix_calls<'a>(
    mut node: DagNodeId,
    mut input: &'a str,
    builder: &mut DagBuilder,
    depth: u16,
) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>> {
    loop {
        let Ok((after_open, _)) = ws(parse_char('('))(input) else {
            break;
        };
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let mut current = after_open;
        let mut args = Vec::new();
        if let Ok((after_close, _)) = ws(parse_char(')'))(current) {
            current = after_close;
        } else {
            loop {
                let (after, argument) = parse_expr_climbing(current, builder, 0, depth + 1)?;
                args.push(argument);
                current = after;
                if let Ok((after_comma, _)) = ws(parse_char(','))(current) {
                    current = after_comma;
                } else if let Ok((after_close, _)) = ws(parse_char(')'))(current) {
                    current = after_close;
                    break;
                } else {
                    return Err(nom::Err::Error(nom::error::Error::new(
                        current,
                        nom::error::ErrorKind::Tag,
                    )));
                }
            }
        }
        let mut children = Vec::with_capacity(args.len() + 1);
        children.push(node);
        children.extend(args);
        let apply = builder.intern_function("__apply");
        node = builder.function_call(apply, &children);
        input = current;
    }
    Ok((input, node))
}

fn parse_atom<'a>(
    input: &'a str,
    builder: &mut DagBuilder,
    depth: u16,
) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>> {
    // 1. Parenthesized expression — bounded recursion.
    if let Ok((rem, _)) = ws(parse_char('('))(input) {
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let (rem, expr) = parse_expr_climbing(rem, builder, 0, depth + 1)?;
        let (rem, _) = ws(parse_char(')'))(rem)?;
        return parse_postfix_calls(expr, rem, builder, depth);
    }

    // 2. Unary minus.
    if let Ok((rem, _)) = ws(parse_char('-'))(input) {
        let (rem, atom) = parse_expr_climbing(rem, builder, 3, depth)?;
        let neg = builder.neg(atom);
        return Ok((rem, neg));
    }

    // 2c. A double-quoted string literal: `"1A.C"`.
    if let Ok((rem, content)) = ws(parse_string)(input) {
        return Ok((rem, string_node(content, builder)));
    }

    // 2b. Maple's unevaluated name: `'t'`. Only a bare name is quoted; the
    // result stays a call so commands such as `coeffs` can read the name
    // without the session resolving it first. A following `(...)` is still a
    // call, as in `'NewFunction'(x)`, so the quotes can suppress the normal
    // definition and reach the `evalf` subroutine instead.
    if let Ok((rem, _)) = ws(parse_char('\''))(input) {
        let (rem, name) = ws(parse_identifier)(rem)?;
        let (rem, _) = ws(parse_char('\''))(rem)?;
        let variable = builder.variable(name);
        let uneval = builder.intern_function("uneval");
        let node = builder.function_call(uneval, &[variable]);
        return parse_postfix_calls(node, rem, builder, depth);
    }

    // 3. Numeric constant.
    //
    // Don't greedily consume a trailing dot that belongs to a `..` range
    // operator (e.g. `0..1` should parse as `0` followed by `..1`, not
    // `0.` followed by `.1`).
    if let Ok((rem, val)) = ws(parse_constant)(input) {
        let consumed = &input[..input.len() - rem.len()];
        let starts_alpha = consumed
            .trim_start()
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic());
        let next_is_ident = rem
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if !(starts_alpha && next_is_ident) {
            if rem.starts_with('.') && val.fract() == 0.0 {
                let dot_offset = input.find('.').unwrap_or(input.len());
                if input[dot_offset..].starts_with("..") {
                    let int_val = input[..dot_offset].parse::<f64>().unwrap_or(val);
                    let node_id = builder.constant(int_val);
                    return Ok((&input[dot_offset..], node_id));
                }
            }
            let node_id = builder.constant(val);
            return Ok((rem, node_id));
        }
    }

    // 4. Function call `identifier '(' args ')'`, indexed `log[b](x)`, or
    // plain variable.
    if let Ok((rem, name)) = ws(parse_identifier)(input) {
        // Optional subscript(s): `log[10](100)` binds the base first, so the
        // callee receives `log(10, 100)` and keeps Maple's argument order.
        // `D[1,1,2,2](F)` needs every index, not just the first one.
        let (cursor, subscript) = parse_subscripts(rem, builder, depth)?;

        let subscript_count = subscript.len();
        // Peek for '(' to distinguish function call from variable.
        if let Ok((mut cur, _)) = ws(parse_char('('))(cursor) {
            if depth >= MAX_PAREN_DEPTH {
                return Err(too_deep(input));
            }
            let mut args = subscript;
            // Handle zero-arg call: `f()`.
            if let Ok((after_close, _)) = ws(parse_char(')'))(cur) {
                cur = after_close;
            } else {
                loop {
                    let (r, arg) = parse_expr_climbing(cur, builder, 0, depth + 1)?;
                    args.push(arg);
                    cur = r;
                    if let Ok((r2, _)) = ws(parse_char(','))(cur) {
                        cur = r2;
                    } else if let Ok((r2, _)) = ws(parse_char(')'))(cur) {
                        cur = r2;
                        break;
                    } else {
                        return Err(nom::Err::Error(nom::error::Error::new(
                            cur,
                            nom::error::ErrorKind::Tag, // "expected ',' or ')'"
                        )));
                    }
                }
            }
            // Maple's `evalf[n](expr)` puts the digit count in the subscript.
            // The generic rule above prepends subscripts, which is right for
            // `log[b](x)` but would read `evalf[15](Pi)` as `evalf(15, Pi)`.
            // Move the single subscript behind the expression instead.
            if name == "evalf" && subscript_count == 1 && args.len() == 2 {
                args.rotate_left(1);
            }
            let fn_id = builder.intern_function(name);
            let node_id = builder.function_call(fn_id, &args);
            return parse_postfix_calls(node_id, cur, builder, depth);
        }
        // Plain variable — a subscript without a call is left in place, so the
        // caller reports it as a trailing token.
        let node_id = builder.variable(name);
        return Ok((rem, node_id));
    }

    Err(nom::Err::Error(nom::error::Error::new(
        input,
        nom::error::ErrorKind::Char, // "unexpected character"
    )))
}

fn parse_expr_climbing<'a>(
    input: &'a str,
    builder: &mut DagBuilder,
    min_prec: u8,
    depth: u16,
) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>> {
    // Guard against deep right-associative chains (e.g. `x^y^z^...`)
    // which recurse here for each `^` — independent of paren depth.
    if depth >= MAX_PAREN_DEPTH {
        return Err(too_deep(input));
    }

    let (mut rem, mut lhs) = parse_atom(input, builder, depth)?;

    loop {
        let next_input = rem;
        let mut chars = next_input.trim_start().chars();
        let Some(op_char) = chars.next() else {
            break;
        };

        let Some(op_prec) = op_precedence(op_char) else {
            break;
        };

        if op_prec < min_prec {
            break;
        }

        // Consume the operator.
        let (rem_after_op, _) = ws(parse_char(op_char))(rem)?;
        rem = rem_after_op;

        // For right-associative operators increment depth to cap chains
        // like `x^y^z^...` which otherwise bypass the paren depth check.
        let next_min_prec = if op_right_associative(op_char) {
            op_prec
        } else {
            op_prec + 1
        };
        let next_depth = if op_right_associative(op_char) {
            depth.saturating_add(1)
        } else {
            depth
        };

        let (rem_after_rhs, rhs) = parse_expr_climbing(rem, builder, next_min_prec, next_depth)?;
        rem = rem_after_rhs;

        // Combine lhs and rhs using the builder (every constructor
        // hash-conses through DedupMap, so the precedence climber
        // can't accidentally produce duplicates).
        lhs = match op_char {
            '+' => builder.add(lhs, rhs),
            '-' => builder.sub(lhs, rhs),
            '*' => builder.mul(lhs, rhs),
            '/' => builder.div(lhs, rhs),
            '%' => builder.modulo(lhs, rhs),
            '^' => builder.pow(lhs, rhs),
            _ => return Err(too_deep(input)),
        };
    }

    Ok((rem, lhs))
}

// ---------------------------------------------------------------------------
// Table-driven parsing (public API)
// ---------------------------------------------------------------------------

/// Table-driven counterpart of [`parse_subscripts`].
fn parse_subscripts_with_table<'a>(
    input: &'a str,
    builder: &mut DagBuilder,
    depth: u16,
    table: &PrecedenceTable,
    stop_at_gt: bool,
) -> IResult<&'a str, Vec<DagNodeId>, nom::error::Error<&'a str>> {
    let mut cursor = input;
    let mut indices = Vec::new();
    while let Ok((rest, _)) = ws(parse_char('['))(cursor) {
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let mut current = rest;
        loop {
            let (after, index) =
                parse_expr_climbing_with_table(current, builder, 0, depth + 1, table, false)?;
            indices.push(index);
            current = after;
            if let Ok((after_comma, _)) = ws(parse_char(','))(current) {
                current = after_comma;
            } else if let Ok((after_close, _)) = ws(parse_char(']'))(current) {
                current = after_close;
                break;
            } else {
                return Err(nom::Err::Error(nom::error::Error::new(
                    current,
                    nom::error::ErrorKind::Tag,
                )));
            }
        }
        cursor = current;
    }
    let _ = stop_at_gt;
    Ok((cursor, indices))
}

/// Table-driven counterpart of [`parse_postfix_calls`].
fn parse_postfix_calls_with_table<'a>(
    mut node: DagNodeId,
    mut input: &'a str,
    builder: &mut DagBuilder,
    depth: u16,
    table: &PrecedenceTable,
    stop_at_gt: bool,
) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>> {
    loop {
        let Ok((after_open, _)) = ws(parse_char('('))(input) else {
            break;
        };
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let mut current = after_open;
        let mut args = Vec::new();
        if let Ok((after_close, _)) = ws(parse_char(')'))(current) {
            current = after_close;
        } else {
            loop {
                let (after, argument) = parse_expr_climbing_with_table(
                    current,
                    builder,
                    0,
                    depth + 1,
                    table,
                    stop_at_gt,
                )?;
                args.push(argument);
                current = after;
                if let Ok((after_comma, _)) = ws(parse_char(','))(current) {
                    current = after_comma;
                } else if let Ok((after_close, _)) = ws(parse_char(')'))(current) {
                    current = after_close;
                    break;
                } else {
                    return Err(nom::Err::Error(nom::error::Error::new(
                        current,
                        nom::error::ErrorKind::Tag,
                    )));
                }
            }
        }
        let mut children = Vec::with_capacity(args.len() + 1);
        children.push(node);
        children.extend(args);
        let apply = builder.intern_function("__apply");
        node = builder.function_call(apply, &children);
        input = current;
    }
    Ok((input, node))
}

fn parse_atom_with_table<'a>(
    input: &'a str,
    builder: &mut DagBuilder,
    depth: u16,
    table: &PrecedenceTable,
    stop_at_gt: bool,
) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>> {
    // 1. Parenthesized expression — bounded recursion.
    if let Ok((rem, _)) = ws(parse_char('('))(input) {
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let (rem, expr) = parse_expr_climbing_with_table(rem, builder, 0, depth + 1, table, false)?;
        let (rem, _) = ws(parse_char(')'))(rem)?;
        return parse_postfix_calls_with_table(expr, rem, builder, depth, table, stop_at_gt);
    }

    // 1b. Set literal `{a, b, c}` — lowered to a `set(...)` function call,
    //     which Maple uses for equation sets and solution sets.
    if let Ok((mut rem, _)) = ws(parse_char('{'))(input) {
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let mut args = Vec::new();
        if let Ok((after, _)) = ws(parse_char('}'))(rem) {
            rem = after;
        } else {
            loop {
                let (r, arg) = parse_expr_climbing_with_table(rem, builder, 0, depth + 1, table, false)?;
                args.push(arg);
                rem = r;
                if let Ok((r2, _)) = ws(parse_char(','))(rem) {
                    rem = r2;
                } else if let Ok((r2, _)) = ws(parse_char('}'))(rem) {
                    rem = r2;
                    break;
                } else {
                    return Err(nom::Err::Error(nom::error::Error::new(
                        rem,
                        nom::error::ErrorKind::Tag, // "expected ',' or '}'"
                    )));
                }
            }
        }
        let fn_id = builder.intern_function("set");
        let node_id = builder.function_call(fn_id, &args);
        return Ok((rem, node_id));
    }

    // 1c. List literal `[a, b, c]` — Maple's ordered container. The same
    //     bracket syntax after an identifier is a subscript (`log[10](x)`);
    //     only the atom position builds a list.
    if let Ok((mut rem, _)) = ws(parse_char('['))(input) {
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let mut args = Vec::new();
        if let Ok((after, _)) = ws(parse_char(']'))(rem) {
            rem = after;
        } else {
            loop {
                let (r, arg) = parse_expr_climbing_with_table(rem, builder, 0, depth + 1, table, false)?;
                args.push(arg);
                rem = r;
                if let Ok((r2, _)) = ws(parse_char(','))(rem) {
                    rem = r2;
                } else if let Ok((r2, _)) = ws(parse_char(']'))(rem) {
                    rem = r2;
                    break;
                } else {
                    return Err(nom::Err::Error(nom::error::Error::new(
                        rem,
                        nom::error::ErrorKind::Tag, // "expected ',' or ']'"
                    )));
                }
            }
        }
        let fn_id = builder.intern_function("list");
        let node_id = builder.function_call(fn_id, &args);
        return Ok((rem, node_id));
    }

    // 1d. Matrix/vector literal `<a,b;c,d>`. A semicolon separates rows;
    //     without one the literal is a column vector. The `stop_at_gt` flag
    //     keeps an entry's closing `>` from being read as a relation.
    if let Ok((mut rem, _)) = ws(parse_char('<'))(input) {
        if depth >= MAX_PAREN_DEPTH {
            return Err(too_deep(input));
        }
        let mut rows: Vec<Vec<DagNodeId>> = vec![Vec::new()];
        let mut has_row_separator = false;
        if let Ok((after, _)) = ws(parse_char('>'))(rem) {
            rem = after;
        } else {
            loop {
                let (r, elem) =
                    parse_expr_climbing_with_table(rem, builder, 0, depth + 1, table, true)?;
                rows.last_mut()
                    .expect("a matrix literal always has a row")
                    .push(elem);
                rem = r;
                if let Ok((r2, _)) = ws(parse_char(','))(rem) {
                    rem = r2;
                } else if let Ok((r2, _)) = ws(parse_char(';'))(rem) {
                    has_row_separator = true;
                    rem = r2;
                    // A trailing `;` right before `>` closes the last row.
                    if let Ok((r3, _)) = ws(parse_char('>'))(rem) {
                        rem = r3;
                        break;
                    }
                    rows.push(Vec::new());
                } else if let Ok((r2, _)) = ws(parse_char('>'))(rem) {
                    rem = r2;
                    break;
                } else {
                    return Err(nom::Err::Error(nom::error::Error::new(
                        rem,
                        nom::error::ErrorKind::Tag, // "expected ',', ';' or '>'"
                    )));
                }
            }
        }
        if has_row_separator {
            let row_terms: Vec<DagNodeId> = rows
                .iter()
                .map(|row| {
                    let vector = builder.intern_function("Vector");
                    builder.function_call(vector, row)
                })
                .collect();
            let matrix = builder.intern_function("Matrix");
            return Ok((rem, builder.function_call(matrix, &row_terms)));
        }
        let vector = builder.intern_function("Vector");
        return Ok((rem, builder.function_call(vector, &rows[0])));
    }

    // 2. Unary minus. It binds tighter than `*` but looser than `^`, so its
    // operand starts one level above the product operators.
    if let Ok((rem, _)) = ws(parse_char('-'))(input) {
        let (rem, atom) = parse_expr_climbing_with_table(
            rem,
            builder,
            unary_minus_precedence(table),
            depth,
            table,
            stop_at_gt,
        )?;
        let neg = builder.neg(atom);
        return Ok((rem, neg));
    }

    // 2c. A double-quoted string literal: `"1A.C"`.
    if let Ok((rem, content)) = ws(parse_string)(input) {
        return Ok((rem, string_node(content, builder)));
    }

    // 2a. Maple's unevaluated name: `'t'`. Only a bare name is quoted; the
    // result stays a call so commands such as `coeffs` can read the name
    // without the session resolving it first. A following `(...)` is still a
    // call, as in `'NewFunction'(x)`, so the quotes can suppress the normal
    // definition and reach the `evalf` subroutine instead.
    if let Ok((rem, _)) = ws(parse_char('\''))(input) {
        let (rem, name) = ws(parse_identifier)(rem)?;
        let (rem, _) = ws(parse_char('\''))(rem)?;
        let variable = builder.variable(name);
        let uneval = builder.intern_function("uneval");
        let node = builder.function_call(uneval, &[variable]);
        return parse_postfix_calls(node, rem, builder, depth);
    }

    // 2b. User-registered prefix unary operators (e.g. "!", "~", "not").
    // Sort by prefix length descending so longer prefixes take priority.
    {
        let trimmed = input.trim_start();
        let mut candidates: Vec<(&str, &SymbolKind)> = table.unary_ops().collect();
        candidates.sort_by_key(|b| std::cmp::Reverse(b.0.len()));
        for (prefix, kind) in candidates {
            if let Some(after) = trimmed.strip_prefix(prefix) {
                // For single-char prefixes accept any position; for
                // multi-char word prefixes ensure a word boundary.
                let ok = prefix
                    .chars()
                    .next()
                    .is_some_and(|c| !c.is_alphanumeric() && c != '_')
                    || after.is_empty()
                    || !after
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphanumeric() || c == '_');
                if ok {
                    let (rem, atom) = parse_expr_climbing_with_table(
                        after,
                        builder,
                        unary_minus_precedence(table),
                        depth,
                        table,
                        stop_at_gt,
                    )?;
                    use crate::dag::metadata::NodeFlags;
                    let node_id = builder.operator(*kind, &[atom], NodeFlags::EMPTY);
                    return Ok((rem, node_id));
                }
            }
        }
    }

    // 3. Numeric constant.
    //
    // Don't greedily consume a trailing dot that belongs to a `..` range
    // operator (e.g. `0..1` should parse as `0` followed by `..1`, not
    // `0.` followed by `.1`).
    if let Ok((rem, val)) = ws(parse_constant)(input) {
        let consumed = &input[..input.len() - rem.len()];
        let starts_alpha = consumed
            .trim_start()
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic());
        let next_is_ident = rem
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if !(starts_alpha && next_is_ident) {
            if rem.starts_with('.') && val.fract() == 0.0 {
                let dot_offset = input.find('.').unwrap_or(input.len());
                if input[dot_offset..].starts_with("..") {
                    let int_val = input[..dot_offset].parse::<f64>().unwrap_or(val);
                    let node_id = builder.constant(int_val);
                    return Ok((&input[dot_offset..], node_id));
                }
            }
            let node_id = builder.constant(val);
            return Ok((rem, node_id));
        }
    }

    // 4. Function call `identifier '(' args ')'`, indexed `log[b](x)`, or
    // plain variable.
    if let Ok((rem, name)) = ws(parse_identifier)(input) {
        let (cursor, subscript) =
            parse_subscripts_with_table(rem, builder, depth, table, stop_at_gt)?;
        let subscript_count = subscript.len();

        if let Ok((mut cur, _)) = ws(parse_char('('))(cursor) {
            if depth >= MAX_PAREN_DEPTH {
                return Err(too_deep(input));
            }
            let mut args = subscript;
            if let Ok((after_close, _)) = ws(parse_char(')'))(cur) {
                cur = after_close;
            } else {
                loop {
                    let (r, arg) =
                        parse_expr_climbing_with_table(cur, builder, 0, depth + 1, table, false)?;
                    args.push(arg);
                    cur = r;
                    if let Ok((r2, _)) = ws(parse_char(','))(cur) {
                        cur = r2;
                    } else if let Ok((r2, _)) = ws(parse_char(')'))(cur) {
                        cur = r2;
                        break;
                    } else {
                        return Err(nom::Err::Error(nom::error::Error::new(
                            cur,
                            nom::error::ErrorKind::Tag,
                        )));
                    }
                }
            }
            // `evalf[n](expr)` keeps Maple's argument order: the digits go
            // second, exactly as in `evalf(expr, n)`.
            if name == "evalf" && subscript_count == 1 && args.len() == 2 {
                args.rotate_left(1);
            }
            let fn_id = builder.intern_function(name);
            let node_id = builder.function_call(fn_id, &args);
            return parse_postfix_calls_with_table(node_id, cur, builder, depth, table, stop_at_gt);
        }
        let node_id = builder.variable(name);
        return Ok((rem, node_id));
    }

    Err(nom::Err::Error(nom::error::Error::new(
        input,
        nom::error::ErrorKind::Char,
    )))
}

/// Recognises a `mod` written as the word operator, before the surrounding
/// `+`/`-` is rebuilt. Explicit `mod(a, b)` calls use the ordinary function
/// name and are deliberately left alone.
fn infix_mod_operands(builder: &DagBuilder, id: DagNodeId) -> Option<(DagNodeId, DagNodeId)> {
    let node = builder.arena().get(id)?;
    if let SymbolKind::Function(function) = node.kind
        && builder.function_name(function).as_deref() == Some("__mod_infix")
        && let [left, right] = node.children.as_slice()
    {
        Some((*left, *right))
    } else {
        None
    }
}

/// Maple gives `mod` a lower left precedence than `+`/`-`, so `a+b mod m`
/// means `(a+b) mod m`. Its right precedence stays above `+`/`-`, keeping
/// `2 + 10 mod 3 * 4` as `2 + (10 mod 3)*4`.
fn add_sub_with_infix_mod(
    builder: &mut DagBuilder,
    lhs: DagNodeId,
    rhs: DagNodeId,
    add: bool,
) -> DagNodeId {
    if let Some((mod_lhs, modulus)) = infix_mod_operands(builder, rhs) {
        let collected = if add {
            builder.add(lhs, mod_lhs)
        } else {
            builder.sub(lhs, mod_lhs)
        };
        let function = builder.intern_function("mod");
        builder.function_call(function, &[collected, modulus])
    } else if add {
        builder.add(lhs, rhs)
    } else {
        builder.sub(lhs, rhs)
    }
}

fn parse_expr_climbing_with_table<'a>(
    input: &'a str,
    builder: &mut DagBuilder,
    min_prec: u8,
    depth: u16,
    table: &PrecedenceTable,
    stop_at_gt: bool,
) -> IResult<&'a str, DagNodeId, nom::error::Error<&'a str>> {
    if depth >= MAX_PAREN_DEPTH {
        return Err(too_deep(input));
    }

    let (mut rem, mut lhs) = parse_atom_with_table(input, builder, depth, table, stop_at_gt)?;

    loop {
        let trimmed = rem.trim_start();

        // Inside a matrix/vector literal a bare `>` closes the literal; `>=`
        // is still a relation, and parentheses reset the flag.
        if stop_at_gt && trimmed.starts_with('>') && !trimmed.starts_with(">=") {
            break;
        }

        // Try named operators (multi-char, matched as identifiers) first.
        // We sort by length descending to prefer longer matches ("and" over "a").
        let mut named_match: Option<(&str, u8, bool, &str)> = None; // (op_name, prec, ra, rem_after)
        {
            let mut candidates: Vec<&str> = table.named_ops().collect();
            candidates.sort_by_key(|b| std::cmp::Reverse(b.len()));
            for named_op in candidates {
                if let Some(after) = trimmed.strip_prefix(named_op) {
                    // Symbol operators like `..` and `=` are never part of a
                    // longer identifier, so skip the word-boundary check for them.
                    let is_symbol = named_op.chars().all(|c| !c.is_alphanumeric() && c != '_');
                    let is_word_boundary = is_symbol
                        || after.is_empty()
                        || !after
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_');
                    if is_word_boundary && let Some(prec) = table.precedence_str(named_op) {
                        let ra = table.is_right_associative_str(named_op);
                        named_match = Some((named_op, prec, ra, after.trim_start()));
                        break;
                    }
                }
            }
        }

        if let Some((op_name, op_prec, ra, rem_after_op)) = named_match {
            if op_prec < min_prec {
                break;
            }
            rem = rem_after_op;
            let next_min_prec = if ra { op_prec } else { op_prec + 1 };
            let next_depth = if ra { depth.saturating_add(1) } else { depth };
            let (rem_after_rhs, rhs) = parse_expr_climbing_with_table(
                rem,
                builder,
                next_min_prec,
                next_depth,
                table,
                stop_at_gt,
            )?;
            rem = rem_after_rhs;
            // Named operators beyond the built-ins become FunctionCall nodes
            // with two children. Relational punctuation is spelled with the
            // conventional function name so the rest of the engine sees one
            // shape (`<` and `lt` are the same node).
            // The word form of `mod` carries a private name until the
            // surrounding `+`/`-` has had a chance to pull its left operand in.
            let name = if op_name == "mod" {
                "__mod_infix"
            } else {
                canonical_operator(op_name)
            };
            let fn_id = builder.intern_function(name);
            lhs = builder.function_call(fn_id, &[lhs, rhs]);
            continue;
        }

        // Single-character operator path.
        let mut chars = trimmed.chars();
        let Some(op_char) = chars.next() else {
            break;
        };

        let Some(op_prec) = table.precedence(op_char) else {
            break;
        };

        if op_prec < min_prec {
            break;
        }

        let (rem_after_op, _) = ws(parse_char(op_char))(rem)?;
        rem = rem_after_op;

        let ra = table.is_right_associative(op_char);
        let next_min_prec = if ra { op_prec } else { op_prec + 1 };
        let next_depth = if ra { depth.saturating_add(1) } else { depth };

        let (rem_after_rhs, rhs) = parse_expr_climbing_with_table(
            rem,
            builder,
            next_min_prec,
            next_depth,
            table,
            stop_at_gt,
        )?;
        rem = rem_after_rhs;

        lhs = match op_char {
            '+' => add_sub_with_infix_mod(builder, lhs, rhs, true),
            '-' => add_sub_with_infix_mod(builder, lhs, rhs, false),
            '*' => builder.mul(lhs, rhs),
            '/' => builder.div(lhs, rhs),
            '%' => builder.modulo(lhs, rhs),
            '^' => builder.pow(lhs, rhs),
            '=' => {
                let eq = builder.intern_function("eq");
                builder.function_call(eq, &[lhs, rhs])
            }
            '<' => {
                let lt = builder.intern_function("lt");
                builder.function_call(lt, &[lhs, rhs])
            }
            '>' => {
                let gt = builder.intern_function("gt");
                builder.function_call(gt, &[lhs, rhs])
            }
            '$' => {
                let dollar = builder.intern_function("$");
                builder.function_call(dollar, &[lhs, rhs])
            }
            '.' => {
                let dot = builder.intern_function("MatrixMultiply");
                builder.function_call(dot, &[lhs, rhs])
            }
            _ => return Err(too_deep(input)),
        };
    }

    Ok((rem, lhs))
}

/// Parses `input` using a caller-supplied [`PrecedenceTable`].
///
/// This is the runtime-extensible counterpart to [`parse_expression`].  Where
/// [`parse_expression`] always uses the six built-in operators (`+`, `-`, `*`,
/// `/`, `%`, `^`), this function consults `table` for every infix token it
/// encounters.  Custom operators registered via [`PrecedenceTable::register`]
/// are fully supported.
///
/// # Errors
///
/// Returns a [`ParseError`] on syntax errors, unexpected trailing tokens, or
/// paren-depth overflow — identical semantics to [`parse_expression`].
pub fn parse_with_table(
    input: &str,
    builder: &mut DagBuilder,
    table: &PrecedenceTable,
) -> Result<DagNodeId, super::error::ParseError> {
    // A comma at the top level builds Maple's expression sequence, not a
    // function argument: `1, 2, 3` is one `exprseq` node. Commas inside a
    // call or a container are consumed by that construct's own parser.
    let mut items = Vec::new();
    let mut cursor = input;
    loop {
        let (remaining, id) =
            match parse_expr_climbing_with_table(cursor, builder, 0, 0, table, false) {
                Ok(parsed) => parsed,
                Err(err) => return Err(table_parse_error(input, err)),
            };
        items.push(id);
        cursor = remaining;

        let trimmed = cursor.trim_start();
        let Some(after_comma) = trimmed.strip_prefix(',') else {
            if !trimmed.is_empty() {
                let offset = offset_in(input, trimmed).unwrap_or(input.len());
                return Err(super::error::ParseError {
                    message: "Unexpected trailing tokens".to_owned(),
                    span: super::error::Span::from_offset(input, offset, trimmed.len()),
                });
            }
            break;
        };
        cursor = after_comma;
    }

    if items.len() == 1 {
        Ok(items[0])
    } else {
        let fn_id = builder.intern_function("exprseq");
        Ok(builder.function_call(fn_id, &items))
    }
}

/// Maps a `nom` failure from the table-driven parser to a user-facing error.
fn table_parse_error(
    input: &str,
    err: nom::Err<nom::error::Error<&str>>,
) -> super::error::ParseError {
    match err {
        nom::Err::Error(e) | nom::Err::Failure(e) => {
            let offset = offset_in(input, e.input).unwrap_or(input.len());
            let len = e.input.len().min(input.len().saturating_sub(offset));
            let span = super::error::Span::from_offset(input, offset, len);
            match e.code {
                nom::error::ErrorKind::TooLarge => super::error::ParseError {
                    message: format!("Parenthesis depth exceeded {MAX_PAREN_DEPTH}"),
                    span,
                },
                nom::error::ErrorKind::Char => {
                    if e.input.trim_start().is_empty() {
                        cold_parse_error_unexpected_eof(span)
                    } else {
                        let bad = e.input.trim_start().chars().next().unwrap_or('?');
                        cold_parse_error_unexpected_token(span, bad)
                    }
                }
                nom::error::ErrorKind::Tag => super::error::ParseError {
                    message: "Expected ',' or ')' to close function argument list".to_owned(),
                    span,
                },
                nom::error::ErrorKind::Eof => super::error::ParseError {
                    message: "Unexpected end of input; expression is incomplete".to_owned(),
                    span,
                },
                _ => super::error::ParseError {
                    message: format!("Syntax error near {:?}", &e.input[..e.input.len().min(8)]),
                    span,
                },
            }
        }
        nom::Err::Incomplete(_) => super::error::ParseError {
            message: "Incomplete input".to_owned(),
            span: super::error::Span::from_offset(input, input.len(), 0),
        },
    }
}

/// Byte offset of `slice` within `whole`, or `None` if `slice` isn't
/// a substring view of `whole` (different allocation).
fn offset_in(whole: &str, slice: &str) -> Option<usize> {
    let whole_ptr = whole.as_ptr() as usize;
    let slice_ptr = slice.as_ptr() as usize;
    let whole_end = whole_ptr.checked_add(whole.len())?;
    if slice_ptr < whole_ptr || slice_ptr > whole_end {
        return None;
    }
    Some(slice_ptr - whole_ptr)
}

/// Parses a mathematical string expression into the global DAG.
///
/// # Errors
///
/// Returns a [`ParseError`] (with line/column [`Span`]) on syntax
/// errors, unexpected trailing tokens, or paren-depth overflow.
pub fn parse_expression(input: &str, builder: &mut DagBuilder) -> Result<DagNodeId, ParseError> {
    match parse_expr_climbing(input, builder, 0, 0) {
        Ok((remaining, id)) => {
            let trimmed = remaining.trim_start();
            if !trimmed.is_empty() {
                let offset = offset_in(input, trimmed).unwrap_or(input.len());
                return Err(ParseError {
                    message: "Unexpected trailing tokens".to_owned(),
                    span: Span::from_offset(input, offset, trimmed.len()),
                });
            }
            Ok(id)
        }
        Err(nom::Err::Error(e) | nom::Err::Failure(e)) => {
            let offset = offset_in(input, e.input).unwrap_or(input.len());
            let len = e.input.len().min(input.len().saturating_sub(offset));
            let span = Span::from_offset(input, offset, len);
            match e.code {
                nom::error::ErrorKind::TooLarge => Err(ParseError {
                    message: format!("Parenthesis depth exceeded {MAX_PAREN_DEPTH}"),
                    span,
                }),
                nom::error::ErrorKind::Char => {
                    // `nom_char(c)` emits Char on mismatch. When input is
                    // exhausted it means a required character (e.g. `)`) was
                    // never found; when input has a character it is unexpected.
                    if e.input.trim_start().is_empty() {
                        Err(cold_parse_error_unexpected_eof(span))
                    } else {
                        let bad = e.input.trim_start().chars().next().unwrap_or('?');
                        Err(cold_parse_error_unexpected_token(span, bad))
                    }
                }
                nom::error::ErrorKind::Tag => Err(ParseError {
                    message: "Expected ',' or ')' to close function argument list".to_owned(),
                    span,
                }),
                nom::error::ErrorKind::Eof => Err(ParseError {
                    message: "Unexpected end of input; expression is incomplete".to_owned(),
                    span,
                }),
                _ => Err(ParseError {
                    message: format!("Syntax error near {:?}", &e.input[..e.input.len().min(8)]),
                    span,
                }),
            }
        }
        Err(nom::Err::Incomplete(_)) => Err(ParseError {
            message: "Incomplete input".to_owned(),
            span: Span::from_offset(input, input.len(), 0),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag::symbol::SymbolKind;

    #[test]
    fn test_parse_expression_precedence() {
        let mut builder = DagBuilder::new();

        let id = parse_expression("x + y * z", &mut builder).expect("ok");
        let node = builder.arena().get(id).expect("root");
        assert_eq!(node.children.len(), 2);
        assert_eq!(
            node.kind,
            SymbolKind::Operator(crate::dag::symbol::OpKind::Add)
        );

        let id2 = parse_expression("(x + y) * z", &mut builder).expect("ok");
        let node2 = builder.arena().get(id2).expect("root");
        assert_eq!(
            node2.kind,
            SymbolKind::Operator(crate::dag::symbol::OpKind::Mul)
        );
    }

    #[test]
    fn test_parse_exponentiation_right_associative() {
        let mut builder = DagBuilder::new();
        let id = parse_expression("x ^ y ^ z", &mut builder).expect("ok");
        let node = builder.arena().get(id).expect("root");
        assert_eq!(
            node.kind,
            SymbolKind::Operator(crate::dag::symbol::OpKind::Pow)
        );
    }

    #[test]
    fn paren_depth_overflow_is_a_clean_error() {
        // Use a depth well above MAX_PAREN_DEPTH (200) but small enough
        // that even in debug builds we never actually recurse that deep
        // (the error fires at depth 200, long before 400).
        let n: usize = 400;
        let mut input = String::with_capacity(n * 2 + 1);
        for _ in 0..n {
            input.push('(');
        }
        input.push('1');
        for _ in 0..n {
            input.push(')');
        }
        let mut b = DagBuilder::new();
        let err = parse_expression(&input, &mut b).expect_err("must error");
        assert!(err.message.contains("depth"));
    }

    #[test]
    fn function_call_parses_correctly() {
        let mut b = DagBuilder::new();
        let id = parse_expression("sin(x)", &mut b).expect("ok");
        let node = b.arena().get(id).expect("root");
        assert!(matches!(
            node.kind,
            crate::dag::symbol::SymbolKind::Function(_)
        ));
        assert_eq!(node.children.len(), 1);
    }

    #[test]
    fn function_call_with_multiple_args() {
        let mut b = DagBuilder::new();
        let id = parse_expression("pow(x, y)", &mut b).expect("ok");
        let node = b.arena().get(id).expect("root");
        assert!(matches!(
            node.kind,
            crate::dag::symbol::SymbolKind::Function(_)
        ));
        assert_eq!(node.children.len(), 2);
    }

    #[test]
    fn function_call_nested_in_expression() {
        let mut b = DagBuilder::new();
        let id = parse_expression("sin(x) + cos(y)", &mut b).expect("ok");
        let node = b.arena().get(id).expect("root");
        assert!(matches!(
            node.kind,
            crate::dag::symbol::SymbolKind::Operator(crate::dag::symbol::OpKind::Add)
        ));
    }

    #[test]
    fn unary_minus_has_lower_precedence_than_power() {
        // Standard math: `-x^y` = `-(x^y)`, not `(-x)^y`.
        // With x=2, y=3: -(2^3) = -8, not (-2)^3 = -8 (same here but different for even exponents).
        // Use y=2 to distinguish: -(2^2) = -4, but (-2)^2 = +4.
        let mut b = DagBuilder::new();
        let id = parse_expression("-x^y", &mut b).expect("ok");
        // Root should be Neg, not Pow.
        let node = b.arena().get(id).expect("root");
        assert_eq!(
            node.kind,
            crate::dag::symbol::SymbolKind::Operator(crate::dag::symbol::OpKind::Neg),
            "-x^y must parse as -(x^y), root should be Neg"
        );
        // The child of Neg must be Pow.
        let child_id = node.children.as_slice()[0];
        let child = b.arena().get(child_id).expect("child");
        assert_eq!(
            child.kind,
            crate::dag::symbol::SymbolKind::Operator(crate::dag::symbol::OpKind::Pow)
        );
    }

    #[test]
    fn span_carries_line_col_on_error() {
        let src = "x +\n+ ";
        let mut b = DagBuilder::new();
        let err = parse_expression(src, &mut b).expect_err("trailing junk");
        // The error region begins past the first newline.
        assert!(err.span.line >= 1);
        assert!(err.span.col >= 1);
    }
}
