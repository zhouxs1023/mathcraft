//! Conservative `StringTools` string operations.
//!
//! String literals arrive from the parser as `__string(text)` calls. Only
//! literal strings are decoded: symbolic or otherwise optioned arguments stay
//! unevaluated rather than being guessed.

use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;

/// Unqualified exports owned by this package.
pub const COMMANDS: &[&str] = &[
    "Length",
    "SubString",
    "Join",
    "Split",
    "LowerCase",
    "UpperCase",
    "Trim",
    "Replace",
    "Reverse",
    "Find",
    "RegExpMatch",
    "Encode",
    "Escape",
];

/// Dispatches a `StringTools` command, returning `None` for unsupported forms.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Length" => length(children),
        "SubString" => substring(children),
        "Join" => join(children),
        "Split" => split(children),
        "LowerCase" => lower_case(children),
        "UpperCase" => upper_case(children),
        "Trim" => trim(children),
        "Replace" => replace(children),
        "Reverse" => reverse(children),
        "Find" => find(children),
        "RegExpMatch" => regexp_match(children),
        "Encode" => encode(children),
        "Escape" => escape_cmd(children),
        _ => None,
    }
}

fn text(term: &Term) -> Option<&str> {
    match term {
        Term::Call(name, args) if name == "__string" => match args.as_slice() {
            [Term::Var(s)] => Some(s),
            [Term::Const(s)] => Some(*s),
            _ => None,
        },
        _ => None,
    }
}

fn number(value: i64) -> Term {
    Term::Num(Value::from_int(i128::from(value)))
}

fn integer(term: &Term) -> Option<i64> {
    match collapse(term).ok().flatten()? {
        Value::Exact(rat) if rat.den == 1 => i64::try_from(rat.num).ok(),
        _ => None,
    }
}

fn string_term(value: impl Into<String>) -> Term {
    Term::Call("__string".to_owned(), vec![Term::Var(value.into())])
}

/// Resolves Maple's one-based range endpoints, including negative positions.
fn position(index: i64, len: usize) -> Option<usize> {
    let pos = if index > 0 {
        index - 1
    } else if index < 0 {
        i64::try_from(len).ok()? + index
    } else {
        return None;
    };
    usize::try_from(pos).ok().filter(|pos| *pos < len)
}

fn substring(children: &[Term]) -> Option<Term> {
    let (input, first, last) = match children {
        [input, Term::Call(name, range)] if name == ".." => match range.as_slice() {
            [first, last] => (input, first, last),
            _ => return None,
        },
        [input, first, last] => (input, first, last),
        _ => return None,
    };
    let source = text(input)?;
    let chars = source.chars().collect::<Vec<_>>();
    let first = position(integer(first)?, chars.len())?;
    let last = position(integer(last)?, chars.len())?;
    let value = if first > last {
        String::new()
    } else {
        chars[first..=last].iter().collect()
    };
    Some(string_term(value))
}

fn join(children: &[Term]) -> Option<Term> {
    let (list, separator) = match children {
        [list] => (list, ""),
        [list, separator] => (list, text(separator)?),
        _ => return None,
    };
    let Term::Call(name, items) = list else {
        return None;
    };
    if name != "list" {
        return None;
    }
    let pieces = items.iter().map(text).collect::<Option<Vec<_>>>()?;
    Some(string_term(pieces.join(separator)))
}

fn split(children: &[Term]) -> Option<Term> {
    let (input, separators) = match children {
        [input] => (input, None),
        [input, sep] => (input, Some(text(sep)?)),
        _ => return None,
    };
    let source = text(input)?;
    if let Some(sep) = separators {
        if sep.is_empty() {
            return None;
        }
        let parts = source
            .split(|ch| sep.contains(ch))
            .map(string_term)
            .collect::<Vec<_>>();
        return Some(Term::Call("list".to_owned(), parts));
    }
    let parts = source
        .split(|ch: char| ch.is_whitespace())
        .map(string_term)
        .collect::<Vec<_>>();
    Some(Term::Call("list".to_owned(), parts))
}

fn lower_case(children: &[Term]) -> Option<Term> {
    let [input] = children else {
        return None;
    };
    Some(string_term(text(input)?.to_lowercase()))
}

fn upper_case(children: &[Term]) -> Option<Term> {
    let [input] = children else {
        return None;
    };
    Some(string_term(text(input)?.to_uppercase()))
}

fn trim(children: &[Term]) -> Option<Term> {
    let (input, chars) = match children {
        [input] => (input, None),
        [input, chars] => (input, Some(text(chars)?)),
        _ => return None,
    };
    let source = text(input)?;
    let value = match chars {
        None => source.trim().to_owned(),
        Some(chars) => source.trim_matches(|c| chars.contains(c)).to_owned(),
    };
    Some(string_term(value))
}

fn replace(children: &[Term]) -> Option<Term> {
    let [input, search, replacement] = children else {
        return None;
    };
    let source = text(input)?;
    let search = text(search)?;
    if search.is_empty() {
        return None;
    }
    let replacement = text(replacement)?;
    Some(string_term(source.replace(search, replacement)))
}

fn reverse(children: &[Term]) -> Option<Term> {
    let [input] = children else {
        return None;
    };
    let value = text(input)?.chars().rev().collect::<String>();
    Some(string_term(value))
}

fn find(children: &[Term]) -> Option<Term> {
    let [haystack, needle] = children else {
        return None;
    };
    let haystack = text(haystack)?;
    let needle = text(needle)?;
    if needle.is_empty() {
        return None;
    }
    let hay: Vec<char> = haystack.chars().collect();
    let nee: Vec<char> = needle.chars().collect();
    if nee.len() > hay.len() {
        return Some(number(0));
    }
    for i in 0..=(hay.len() - nee.len()) {
        if hay[i..i + nee.len()] == nee[..] {
            let pos = i64::try_from(i + 1).ok()?;
            return Some(number(pos));
        }
    }
    Some(number(0))
}

fn regexp_match(_children: &[Term]) -> Option<Term> {
    // Conservative: no regex engine dependency; avoid guessing match semantics.
    None
}

fn named_option<'a>(term: &'a Term, key: &str) -> Option<&'a Term> {
    match term {
        Term::Call(name, args) if name == "=" || name == "eq" => match args.as_slice() {
            [Term::Var(k), value] if k == key => Some(value),
            _ => None,
        },
        _ => None,
    }
}

fn encoding_name(term: &Term) -> Option<String> {
    if let Some(s) = text(term) {
        return Some(s.to_owned());
    }
    match term {
        Term::Var(name) => Some(name.clone()),
        _ => None,
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const ALPH: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i];
        let b1 = *bytes.get(i + 1).unwrap_or(&0);
        let b2 = *bytes.get(i + 2).unwrap_or(&0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(char::from(ALPH[((n >> 18) & 63) as usize]));
        out.push(char::from(ALPH[((n >> 12) & 63) as usize]));
        out.push(if i + 1 < bytes.len() {
            char::from(ALPH[((n >> 6) & 63) as usize])
        } else {
            '='
        });
        out.push(if i + 2 < bytes.len() {
            char::from(ALPH[(n & 63) as usize])
        } else {
            '='
        });
        i += 3;
    }
    out
}

fn percent_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &b in bytes {
        let safe = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if safe {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' => char::from((((c as u8 - b'a') + 13) % 26) + b'a'),
            'A'..='Z' => char::from((((c as u8 - b'A') + 13) % 26) + b'A'),
            _ => c,
        })
        .collect()
}

fn encode(children: &[Term]) -> Option<Term> {
    let [input, rest @ ..] = children else {
        return None;
    };
    let source = text(input)?;
    let enc = match rest {
        [] => "null".to_owned(),
        [arg] => {
            if let Some(v) = named_option(arg, "encoding") {
                encoding_name(v)?
            } else {
                encoding_name(arg)?
            }
        }
        _ => return None,
    };
    let out = match enc.as_str() {
        "null" => source.to_owned(),
        "base64" => encode_base64(source.as_bytes()),
        "percent" => percent_encode(source.as_bytes()),
        "rot13" => rot13(source),
        _ => return None,
    };
    Some(string_term(out))
}

fn escape_xml(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn escape_html(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn escape_regexp(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' | '.' | '^' | '$' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn escape_cmd(children: &[Term]) -> Option<Term> {
    let [input, rest @ ..] = children else {
        return None;
    };
    let source = text(input)?;
    let form = match rest {
        [] => "xml".to_owned(),
        [arg] => encoding_name(arg)?,
        _ => return None,
    };
    let out = match form.as_str() {
        "xml" => escape_xml(source),
        "html" => escape_html(source),
        "regexp" => escape_regexp(source),
        _ => return None,
    };
    Some(string_term(out))
}

fn length(children: &[Term]) -> Option<Term> {
    let [input] = children else {
        return None;
    };
    let chars = text(input)?.chars().count();
    i64::try_from(chars).ok().map(number)
}
