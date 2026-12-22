//! Text preparation: from what you type to what the parser can read.
//!
//! [`normalize`] folds Unicode math notation (`×`, `÷`, `π`, `√`, `²`, …) into
//! ASCII. [`to_source`] tokenises the line and inserts the implicit `*` that
//! Maple-style notation omits (`2pi`, `3(4+5)`, `(1+2)(3+4)`, `2sin(pi/4)`),
//! expands postfix factorial (`3!`, `(1+2)!`) and radicals (`√2`), and wraps
//! decimal literals in the internal [`DECIMAL_MARKER`] so the evaluator can
//! tell `1` from `1.` — the DAG only stores `f64`, where the two are
//! indistinguishable.

/// Folds Unicode math notation into the ASCII subset the parser understands.
///
/// `**` is folded to `^` so both spellings of exponentiation reach the same
/// operator; a lone `*` stays a multiplication, which keeps `2**3` and `2*3`
/// distinguishable.
pub fn normalize(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 8);
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            out.push('^');
            i += 2;
            continue;
        }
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
        i += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
/// The lexical class of a token.
pub enum Kind {
    /// A decimal or scientific literal, such as `1`, `0.5` or `1e3`.
    Number,
    /// An identifier: a symbol or a function name.
    Ident,
    /// A double-quoted string literal, with the quotes removed from `text`.
    String,
    /// A backtick-delimited Maple name, with the backticks removed from
    /// `text`; names such as `` `evalf/constant/K` `` need this spelling.
    Quoted,
    /// A single-character operator: `+ - * / ^ % !`.
    Op,
    /// An opening parenthesis.
    LParen,
    /// A closing parenthesis.
    RParen,
    /// An argument separator.
    Comma,
    /// `√` / `∛` — a radical prefix that takes one operand.
    Root,
}

/// One token of the input line.
pub struct Token {
    /// What kind of token this is.
    kind: Kind,
    /// The exact source text of the token.
    text: String,
}

/// Splits a line into tokens, folding `√` / `∛` into radical prefixes.
pub fn tokenize(src: &str) -> Vec<Token> {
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

        // A backtick-delimited name is one token: punctuation inside it is part
        // of the identifier, so `` `evalf/constant/K` `` must not be split into
        // an identifier, a `/` and another identifier.
        if c == '`' {
            let start = i + 1;
            i += 1;
            while i < chars.len() && chars[i] != '`' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            if i < chars.len() {
                i += 1;
            }
            tokens.push(Token {
                kind: Kind::Quoted,
                text,
            });
            continue;
        }

        // A double-quoted string is one token: its contents must not be split
        // into numbers, identifiers or implicit products.
        if c == '"' {
            let start = i + 1;
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            if i < chars.len() {
                i += 1;
            }
            tokens.push(Token {
                kind: Kind::String,
                text,
            });
            continue;
        }

        // Number, including an optional exponent (`1.5e-3`).  Stop before a
        // second consecutive dot so that `..` (the range operator) is not
        // swallowed as part of a numeric literal (`0..1` must stay `0` `..` `1`).
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            let mut saw_dot = false;
            while i < chars.len() {
                let cc = chars[i];
                if cc.is_ascii_digit() {
                    i += 1;
                } else if cc == '.' && !saw_dot && chars.get(i + 1).map_or(true, |&c2| c2 != '.') {
                    // Only consume a dot if it's not the start of `..`.
                    saw_dot = true;
                    i += 1;
                } else {
                    break;
                }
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

        // `..` is the range operator; keep it as a single token so it isn't
        // split into two dots that the printer would render as `...`.
        if c == '.' && chars.get(i + 1).is_some_and(|&c2| c2 == '.') {
            tokens.push(Token {
                kind: Kind::Op,
                text: "..".to_owned(),
            });
            i += 2;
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
pub fn to_source(src: &str) -> String {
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

        // A backtick name is already a complete parser atom; keep the delimiters
        // so the parser reads punctuation inside it as part of the name.
        if token.kind == Kind::Quoted {
            if needs_star(previous, Kind::Quoted) {
                out.push('*');
            }
            out.push('`');
            out.push_str(&token.text);
            out.push('`');
            previous = Some(Kind::Quoted);
            after_keyword = false;
            i += 1;
            continue;
        }

        // A string is already a complete parser atom: keep its text verbatim
        // and do not wrap decimal-looking pieces in the inexact-number marker.
        if token.kind == Kind::String {
            if needs_star(previous, Kind::String) {
                out.push('*');
            }
            out.push('"');
            out.push_str(&token.text);
            out.push('"');
            previous = Some(Kind::String);
            after_keyword = false;
            i += 1;
            continue;
        }

        // Maple's module particle `:-` (`RootFinding:-Contour`) qualifies a
        // package command just like `RootFinding[Contour]`. Fold the four
        // tokens `Package`, `:`, `-`, `Command` into `Package[Command]`.
        if token.kind == Kind::Ident
            && tokens
                .get(i + 1)
                .is_some_and(|t| t.kind == Kind::Op && t.text == ":")
            && tokens
                .get(i + 2)
                .is_some_and(|t| t.kind == Kind::Op && t.text == "-")
            && let Some(command) = tokens.get(i + 3).filter(|t| t.kind == Kind::Ident)
        {
            if needs_star(previous, Kind::Ident) {
                out.push('*');
            }
            out.push_str(&token.text);
            out.push('[');
            out.push_str(&command.text);
            out.push(']');
            previous = Some(Kind::RParen);
            after_keyword = false;
            i += 4;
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
                Some(Kind::Number | Kind::Ident) => {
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
        for _ in 0..pre[i] {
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
        previous = Some(if post[i] > 0 {
            for _ in 0..post[i] {
                out.push(')');
            }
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
pub const DECIMAL_MARKER: &str = "__dec";

/// True for literals written with a decimal point or an exponent.
pub fn is_inexact_literal(text: &str) -> bool {
    text.contains('.') || text.contains('e') || text.contains('E')
}

/// Identifiers that act as infix operators and therefore never take an
/// implicit `*` on either side.
pub const fn is_word_operator(text: &str) -> bool {
    text.eq_ignore_ascii_case("mod")
        || text.eq_ignore_ascii_case("assuming")
        || text.eq_ignore_ascii_case("and")
        || text.eq_ignore_ascii_case("or")
}

/// Locates postfix factorials and plans how to wrap them in `fact(...)`.
///
/// `pre[i]` emits that many `fact(` before token `i`, `post[i]` emits that
/// many `)` after it, and `skip[i]` drops a consumed `!`. Counts rather than
/// flags let `5!!` become the repeated factorial `fact(fact(5))`, which Maple
/// explicitly distinguishes from `doublefactorial(5)`. `(1+2)!` wraps the
/// matching `(` token, not the `)` token, so the whole group survives.
pub fn mark_factorials(tokens: &[Token]) -> (Vec<usize>, Vec<usize>, Vec<bool>) {
    let mut pre = vec![0; tokens.len()];
    let mut post = vec![0; tokens.len()];
    let mut skip = vec![false; tokens.len()];

    // Match every `(` with its `)` so a factorial can wrap the opening one.
    let mut opens: Vec<usize> = Vec::new();
    let mut open_of = vec![usize::MAX; tokens.len()];
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::LParen => opens.push(i),
            Kind::RParen => {
                if let Some(open) = opens.pop() {
                    open_of[i] = open;
                }
            }
            _ => {}
        }
    }

    for i in 0..tokens.len() {
        // A run of bangs is a run of factorials: `5!!` is `(5!)!`, not `5!!`
        // in the double-factorial sense.
        let mut count = 0;
        let mut next = i + 1;
        while tokens
            .get(next)
            .is_some_and(|t| t.kind == Kind::Op && t.text == "!")
        {
            count += 1;
            skip[next] = true;
            next += 1;
        }
        if count == 0 {
            continue;
        }
        let end = match tokens[i].kind {
            Kind::Number | Kind::Ident => i,
            Kind::RParen => {
                let open = open_of[i];
                if open == usize::MAX {
                    continue;
                }
                open
            }
            _ => continue,
        };

        // Maple binds `!` tighter than a leading unary minus: `-2!` is
        // `(-2)!`, an error, and `-3.*I!` is `(-3.*I)!`. Walk back over a
        // multiplication chain only when it actually starts with such a minus,
        // leaving ordinary `5*x!` as `5*(x!)`.
        let mut candidate = end;
        while candidate >= 2
            && tokens[candidate - 1].kind == Kind::Op
            && tokens[candidate - 1].text == "*"
            && matches!(tokens[candidate - 2].kind, Kind::Number | Kind::Ident | Kind::RParen)
        {
            candidate -= 2;
            if tokens[candidate].kind == Kind::RParen {
                let open = open_of[candidate];
                if open == usize::MAX {
                    break;
                }
                candidate = open;
            }
        }
        let start = if candidate > 0 && is_unary_minus(&tokens, candidate - 1) {
            candidate - 1
        } else {
            end
        };
        pre[start] += count;
        post[i] += count;
    }

    (pre, post, skip)
}

/// Whether token `i` is a minus sign applied to the expression that follows
/// it rather than a binary subtraction.
fn is_unary_minus(tokens: &[Token], i: usize) -> bool {
    if tokens[i].kind != Kind::Op || tokens[i].text != "-" {
        return false;
    }
    match i.checked_sub(1).map(|j| &tokens[j]) {
        None => true,
        Some(prev) => match prev.kind {
            Kind::LParen | Kind::Comma => true,
            Kind::Op => !matches!(prev.text.as_str(), ")" | "]"),
            _ => false,
        },
    }
}

/// True when two adjacent tokens must be joined by `*` (`2pi`, `3(4)`, `(a)(b)`).
/// An identifier followed by `(` is a function call, never a product.
pub const fn needs_star(previous: Option<Kind>, current: Kind) -> bool {
    let Some(previous) = previous else {
        return false;
    };
    let ends_value = matches!(
        previous,
        Kind::Number | Kind::Ident | Kind::String | Kind::Quoted | Kind::RParen
    );
    if !ends_value {
        return false;
    }
    match current {
        Kind::Number | Kind::Ident | Kind::String | Kind::Quoted => true,
        // An identifier before `(` is an ordinary call, and a closing `)` is
        // a chained call such as `D[1](f)(x)`; both are parsed as applications
        // instead of implicit products. A number still needs `3(4+5)`.
        Kind::LParen => !matches!(previous, Kind::Ident | Kind::Quoted | Kind::RParen),
        _ => false,
    }
}
