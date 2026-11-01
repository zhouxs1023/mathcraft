//! A parser for the Mathematica subset Rubi rules are written in.
//!
//! Only rule *definitions* are in scope — `Int[...] := rhs /; condition`,
//! pattern variables, arithmetic and function calls. Nothing is evaluated
//! beyond folding constant arithmetic, so a parsed rule is a syntax tree with
//! `Plus`/`Times`/`Power` already in the shape Mathematica would use.
//!
//! This is the half of the port that is purely mechanical: once the engine
//! understands the syntax, the 7000+ rules can be fed in from Rubi's source
//! instead of being transcribed by hand.

use std::fmt;

use super::expr::{BlankKind, Expr, Pattern, PatternHead};
use crate::symbolic::value::Value;

/// A syntax error, with the offset where parsing stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// What went wrong.
    pub message: String,
    /// Zero-based character offset into the source.
    pub position: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at offset {}", self.message, self.position)
    }
}

/// One lexical token.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// An integer or decimal literal.
    Number(Value),
    /// A name: `Int`, `x`, `FreeQ`.
    Ident(String),
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `^`
    Caret,
    /// `,`
    Comma,
    /// `_`
    Underscore,
    /// `.`
    Dot,
    /// `?`
    Question,
    /// `!`
    Bang,
    /// `==`
    Equal,
    /// `!=`
    Unequal,
    /// `===`
    SameQ,
    /// `=!=`
    UnsameQ,
    /// `<`
    Less,
    /// `>`
    Greater,
    /// `<=`
    LessEqual,
    /// `>=`
    GreaterEqual,
    /// `&&`
    And,
    /// `||`
    Or,
    /// `:=`
    Define,
    /// `/;`
    Condition,
}

/// A token with the offset it started at.
#[derive(Clone, Debug)]
struct Token {
    /// The token itself.
    kind: Kind,
    /// Zero-based character offset.
    position: usize,
}

/// Parses `lhs := rhs /; condition` into its three parts.
pub fn parse_definition(source: &str) -> Result<(Expr, Expr, Option<Expr>), ParseError> {
    let mut parser = Parser::new(source)?;
    let lhs = parser.expression()?;
    parser.expect(&Kind::Define, "`:=`")?;
    let rhs = parser.expression()?;
    let condition = if parser.eat(&Kind::Condition) {
        Some(parser.expression()?)
    } else {
        None
    };
    if !parser.at_end() {
        return Err(parser.error("unexpected trailing input"));
    }
    Ok((
        lhs.normalize(),
        rhs.normalize(),
        condition.map(Expr::normalize),
    ))
}

/// Parses one expression, rejecting anything left over.
pub fn parse_expr(source: &str) -> Result<Expr, ParseError> {
    let mut parser = Parser::new(source)?;
    let expression = parser.expression()?;
    if !parser.at_end() {
        return Err(parser.error("unexpected trailing input"));
    }
    Ok(expression.normalize())
}

/// A recursive-descent parser over the token stream.
struct Parser {
    /// The tokens, in source order.
    tokens: Vec<Token>,
    /// How many tokens have been consumed.
    position: usize,
}

impl Parser {
    /// Lexes `source` and wraps the stream.
    fn new(source: &str) -> Result<Self, ParseError> {
        Ok(Self {
            tokens: lex(source)?,
            position: 0,
        })
    }

    /// The next token's kind, without consuming it.
    fn peek(&self) -> Option<&Kind> {
        self.tokens.get(self.position).map(|token| &token.kind)
    }

    /// The next token's kind, consuming it.
    fn advance(&mut self) -> Option<Kind> {
        let kind = self.tokens.get(self.position).map(|token| token.kind.clone());
        if kind.is_some() {
            self.position += 1;
        }
        kind
    }

    /// Consumes `kind` when it is next.
    fn eat(&mut self, kind: &Kind) -> bool {
        if self.peek() == Some(kind) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    /// Consumes `kind`, or fails with `expected` naming it.
    fn expect(&mut self, kind: &Kind, expected: &str) -> Result<(), ParseError> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.error(&format!("expected {expected}")))
        }
    }

    /// Whether the whole stream has been consumed.
    fn at_end(&self) -> bool {
        self.position >= self.tokens.len()
    }

    /// An error located at the next unconsumed token.
    fn error(&self, message: &str) -> ParseError {
        ParseError {
            message: message.to_owned(),
            position: self
                .tokens
                .get(self.position)
                .map_or(0, |token| token.position),
        }
    }

    /// `a || b || c`
    fn expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.conjunction()?;
        while self.eat(&Kind::Or) {
            let right = self.conjunction()?;
            left = combine("Or", left, right);
        }
        Ok(left)
    }

    /// `a && b && c`
    fn conjunction(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.negation()?;
        while self.eat(&Kind::And) {
            let right = self.negation()?;
            left = combine("And", left, right);
        }
        Ok(left)
    }

    /// `!a`
    fn negation(&mut self) -> Result<Expr, ParseError> {
        if self.eat(&Kind::Bang) {
            return Ok(Expr::Call("Not".to_owned(), vec![self.negation()?]));
        }
        self.comparison()
    }

    /// `a == b`, `a != b`, `a === b`, `a =!= b`, `a < b`, …
    fn comparison(&mut self) -> Result<Expr, ParseError> {
        let left = self.additive()?;
        let head = match self.peek() {
            Some(Kind::Equal) => "Equal",
            Some(Kind::Unequal) => "Unequal",
            Some(Kind::SameQ) => "SameQ",
            Some(Kind::UnsameQ) => "UnsameQ",
            Some(Kind::Less) => "Less",
            Some(Kind::Greater) => "Greater",
            Some(Kind::LessEqual) => "LessEqual",
            Some(Kind::GreaterEqual) => "GreaterEqual",
            _ => return Ok(left),
        };
        self.position += 1;
        let right = self.additive()?;
        Ok(Expr::Call(head.to_owned(), vec![left, right]))
    }

    /// `a + b - c`
    fn additive(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.multiplicative()?;
        loop {
            if self.eat(&Kind::Plus) {
                left = add(left, self.multiplicative()?);
            } else if self.eat(&Kind::Minus) {
                left = add(left, negate(self.multiplicative()?));
            } else {
                return Ok(left);
            }
        }
    }

    /// `a*b/c`
    fn multiplicative(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.unary()?;
        loop {
            if self.eat(&Kind::Star) {
                left = multiply(left, self.unary()?);
            } else if self.eat(&Kind::Slash) {
                left = divide(left, self.unary()?);
            } else {
                return Ok(left);
            }
        }
    }

    /// `-a`
    fn unary(&mut self) -> Result<Expr, ParseError> {
        if self.eat(&Kind::Minus) {
            return Ok(negate(self.unary()?));
        }
        if self.eat(&Kind::Plus) {
            return self.unary();
        }
        self.power()
    }

    /// `a^b`, right-associative.
    fn power(&mut self) -> Result<Expr, ParseError> {
        let base = self.postfix()?;
        if self.eat(&Kind::Caret) {
            let exponent = self.power()?;
            return Ok(raised(base, exponent));
        }
        Ok(base)
    }

    /// A primary with an optional pattern tail: `x_`, `x__`, `x_Integer`.
    fn postfix(&mut self) -> Result<Expr, ParseError> {
        if self.peek() == Some(&Kind::Underscore) {
            return self.pattern(None);
        }
        let base = self.primary()?;
        if self.peek() != Some(&Kind::Underscore) {
            return Ok(base);
        }
        let Expr::Sym(name) = base else {
            return Err(self.error("a pattern name must be a symbol"));
        };
        self.pattern(Some(name))
    }

    /// The `_` / `__` / `___` tail, plus its `_Head` or `_?test`.
    fn pattern(&mut self, name: Option<String>) -> Result<Expr, ParseError> {
        self.expect(&Kind::Underscore, "`_`")?;
        let mut underscores = 1;
        while self.eat(&Kind::Underscore) {
            underscores += 1;
        }
        let kind = match underscores {
            1 if self.eat(&Kind::Dot) => BlankKind::Optional(None),
            1 => BlankKind::Single,
            2 => BlankKind::Sequence,
            _ => BlankKind::NullSequence,
        };
        let head = if self.eat(&Kind::Question) {
            match self.advance() {
                Some(Kind::Ident(test)) => Some(PatternHead::Test(test)),
                _ => return Err(self.error("expected a predicate name after `?`")),
            }
        } else if let Some(Kind::Ident(head)) = self.peek() {
            let head = head.clone();
            self.position += 1;
            Some(PatternHead::Head(head))
        } else {
            None
        };
        Ok(Expr::Pattern(Pattern { name, kind, head }))
    }

    /// A number, symbol, call, parenthesised expression or list.
    fn primary(&mut self) -> Result<Expr, ParseError> {
        match self.advance() {
            Some(Kind::Number(value)) => Ok(Expr::Num(value)),
            Some(Kind::Ident(name)) => {
                if !self.eat(&Kind::LBracket) {
                    return Ok(Expr::Sym(name));
                }
                let mut arguments = Vec::new();
                if self.eat(&Kind::RBracket) {
                    return Ok(Expr::Call(name, arguments));
                }
                loop {
                    arguments.push(self.expression()?);
                    if !self.eat(&Kind::Comma) {
                        break;
                    }
                }
                self.expect(&Kind::RBracket, "`]`")?;
                Ok(Expr::Call(name, arguments))
            }
            Some(Kind::LParen) => {
                let inner = self.expression()?;
                self.expect(&Kind::RParen, "`)`")?;
                Ok(inner)
            }
            Some(Kind::LBrace) => {
                let mut items = Vec::new();
                if self.eat(&Kind::RBrace) {
                    return Ok(Expr::Call("List".to_owned(), items));
                }
                loop {
                    items.push(self.expression()?);
                    if !self.eat(&Kind::Comma) {
                        break;
                    }
                }
                self.expect(&Kind::RBrace, "`}`")?;
                Ok(Expr::Call("List".to_owned(), items))
            }
            Some(other) => Err(ParseError {
                message: format!("unexpected token {other:?}"),
                position: self.tokens.get(self.position.saturating_sub(1)).map_or(0, |token| token.position),
            }),
            None => Err(self.error("unexpected end of input")),
        }
    }
}

/// `head[a, b]`, flattening a repeated head.
fn combine(head: &str, left: Expr, right: Expr) -> Expr {
    match left {
        Expr::Call(name, mut arguments) if name == head => {
            arguments.push(right);
            Expr::Call(name, arguments)
        }
        other => Expr::Call(head.to_owned(), vec![other, right]),
    }
}

/// `a + b`, folded when both sides are numbers.
fn add(left: Expr, right: Expr) -> Expr {
    if let (Expr::Num(a), Expr::Num(b)) = (&left, &right) {
        return Expr::Num(a.add(*b));
    }
    Expr::Call("Plus".to_owned(), vec![left, right])
}

/// `-a`, folded when `a` is a number.
fn negate(expression: Expr) -> Expr {
    if let Expr::Num(value) = &expression {
        return Expr::Num(value.neg());
    }
    Expr::Call("Times".to_owned(), vec![Expr::from_int(-1), expression])
}

/// `a*b`, folded when both sides are numbers.
fn multiply(left: Expr, right: Expr) -> Expr {
    if let (Expr::Num(a), Expr::Num(b)) = (&left, &right) {
        return Expr::Num(a.mul(*b));
    }
    Expr::Call("Times".to_owned(), vec![left, right])
}

/// `a/b`, folded when both sides are numbers.
fn divide(left: Expr, right: Expr) -> Expr {
    if let (Expr::Num(a), Expr::Num(b)) = (&left, &right) {
        return Expr::Num(a.div(*b));
    }
    Expr::Call(
        "Times".to_owned(),
        vec![
            left,
            Expr::Call(
                "Power".to_owned(),
                vec![right, Expr::Num(Value::from_int(-1))],
            ),
        ],
    )
}

/// `a^b`, folded for a small non-negative integer exponent.
fn raised(base: Expr, exponent: Expr) -> Expr {
    if let (Expr::Num(value), Expr::Num(Value::Exact(power))) = (&base, &exponent)
        && power.den == 1
        && let Ok(count) = u32::try_from(power.num)
        && count <= 8
    {
        let mut result = Value::from_int(1);
        for _ in 0..count {
            result = result.mul(*value);
        }
        return Expr::Num(result);
    }
    Expr::Call("Power".to_owned(), vec![base, exponent])
}

/// Lexes `source` into tokens.
fn lex(source: &str) -> Result<Vec<Token>, ParseError> {
    let characters: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        let current = characters[index];
        let start = index;
        if current.is_whitespace() {
            index += 1;
            continue;
        }
        if current.is_ascii_digit() {
            let (kind, next) = lex_number(&characters, index)?;
            tokens.push(Token {
                kind,
                position: start,
            });
            index = next;
            continue;
        }
        if is_ident_start(current) {
            let mut end = index + 1;
            while end < characters.len() && is_ident_continue(characters[end]) {
                end += 1;
            }
            let name: String = characters[index..end].iter().collect();
            tokens.push(Token {
                kind: Kind::Ident(name),
                position: start,
            });
            index = end;
            continue;
        }
        let (kind, width) = match current {
            '(' => (Kind::LParen, 1),
            ')' => (Kind::RParen, 1),
            '[' => (Kind::LBracket, 1),
            ']' => (Kind::RBracket, 1),
            '{' => (Kind::LBrace, 1),
            '}' => (Kind::RBrace, 1),
            '+' => (Kind::Plus, 1),
            '-' => (Kind::Minus, 1),
            '*' => (Kind::Star, 1),
            '/' if characters.get(index + 1) == Some(&';') => (Kind::Condition, 2),
            '/' => (Kind::Slash, 1),
            '^' => (Kind::Caret, 1),
            ',' => (Kind::Comma, 1),
            '_' => (Kind::Underscore, 1),
            '.' => (Kind::Dot, 1),
            '?' => (Kind::Question, 1),
            '!' if characters.get(index + 1) == Some(&'=') => (Kind::Unequal, 2),
            '!' => (Kind::Bang, 1),
            '&' if characters.get(index + 1) == Some(&'&') => (Kind::And, 2),
            '|' if characters.get(index + 1) == Some(&'|') => (Kind::Or, 2),
            ':' if characters.get(index + 1) == Some(&'=') => (Kind::Define, 2),
            '=' => match (characters.get(index + 1), characters.get(index + 2)) {
                (Some('='), Some('=')) => (Kind::SameQ, 3),
                (Some('!'), Some('=')) => (Kind::UnsameQ, 3),
                (Some('='), _) => (Kind::Equal, 2),
                _ => return Err(bad(start, "expected `==` or `===`")),
            },
            '<' if characters.get(index + 1) == Some(&'=') => (Kind::LessEqual, 2),
            '<' => (Kind::Less, 1),
            '>' if characters.get(index + 1) == Some(&'=') => (Kind::GreaterEqual, 2),
            '>' => (Kind::Greater, 1),
            other => return Err(bad(start, &format!("unexpected character `{other}`"))),
        };
        tokens.push(Token {
            kind,
            position: start,
        });
        index += width;
    }
    Ok(tokens)
}

/// Lexes one integer or decimal literal.
fn lex_number(characters: &[char], start: usize) -> Result<(Kind, usize), ParseError> {
    let mut end = start;
    while end < characters.len() && characters[end].is_ascii_digit() {
        end += 1;
    }
    if characters.get(end) == Some(&'.')
        && characters
            .get(end + 1)
            .is_some_and(char::is_ascii_digit)
    {
        end += 1;
        while end < characters.len() && characters[end].is_ascii_digit() {
            end += 1;
        }
        let text: String = characters[start..end].iter().collect();
        let Ok(value) = text.parse::<f64>() else {
            return Err(bad(start, "malformed decimal literal"));
        };
        return Ok((Kind::Number(Value::literal(value)), end));
    }
    let text: String = characters[start..end].iter().collect();
    let Ok(value) = text.parse::<i128>() else {
        return Err(bad(start, "integer literal out of range"));
    };
    Ok((Kind::Number(Value::from_int(value)), end))
}

/// Whether `character` may start a name.
fn is_ident_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '$'
}

/// Whether `character` may continue a name.
fn is_ident_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '$'
}

/// A parse error at `position`.
fn bad(position: usize, message: &str) -> ParseError {
    ParseError {
        message: message.to_owned(),
        position,
    }
}
