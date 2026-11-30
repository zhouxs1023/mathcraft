//! User-defined Maple procedures used by the `evalf` extension interface.
//!
//! Maple lets a session install `` `evalf/constant/K` `` and `` `evalf/f` ``
//! procedures that numerical evaluation calls.  The calculator already keeps
//! assigned symbols in `Env`; this module keeps the much smaller class of
//! straight-line procedures from the `evalf/details` help page: parameters,
//! local assignments, `if` statements and `return`s.  It deliberately does not
//! try to be a general Maple interpreter — loops, nested procedures and
//! mutation of global state stay outside its scope.
//!
//! Procedure bodies are evaluated as [`Term`] trees, so a hook can hand an
//! unevaluated call back to the ordinary evaluator (`evalf('f'(x))`) or build a
//! number at the session precision through the arbitrary-precision path.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::symbolic::builtins::constant_name;
use crate::symbolic::pipeline::{Term, evaluate};

thread_local! {
    /// Procedures installed in the current session, keyed by their full Maple
    /// name (including names written with backticks).
    static REGISTRY: RefCell<HashMap<String, Procedure>> = RefCell::new(HashMap::new());
}

/// Registers a procedure under `name`, replacing any previous definition.
pub fn define(name: &str, procedure: Procedure) {
    REGISTRY.with(|registry| {
        registry.borrow_mut().insert(name.to_owned(), procedure);
    });
}

/// Whether a procedure has been installed under `name`.
#[must_use]
pub fn is_defined(name: &str) -> bool {
    REGISTRY.with(|registry| registry.borrow().contains_key(name))
}

/// Removes every user procedure.  Used by tests that share a thread.
pub fn clear() {
    REGISTRY.with(|registry| registry.borrow_mut().clear());
}

/// Evaluates `` `evalf/constant/K`() `` for a user constant `K`.
pub fn constant_hook(name: &str) -> Option<Term> {
    call(&format!("evalf/constant/{name}"), &[])
}

/// Calls a procedure with already-lowered arguments.
pub fn call(name: &str, args: &[Term]) -> Option<Term> {
    let procedure = REGISTRY.with(|registry| registry.borrow().get(name).cloned())?;
    Some(procedure.invoke(args))
}

/// The formal parameters of a registered procedure. Commands such as `fsolve`
/// use these to call a user procedure with free symbols as arguments.
#[must_use]
pub fn parameters(name: &str) -> Option<Vec<String>> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .get(name)
            .map(|procedure| procedure.params.clone())
    })
}

/// Evaluates a quoted call such as `'f'(x)`.
///
/// Maple uses this spelling to bypass `f` itself and reach its `evalf`
/// subroutine.  Without a hook the call is handed back unchanged so the
/// symbolic printer can show it.
pub fn quoted_call(name: &str, args: &[Term]) -> Option<Term> {
    let hook = format!("evalf/{name}");
    if is_defined(&hook) {
        return call(&hook, args);
    }
    None
}

/// A straight-line procedure definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Procedure {
    /// Formal parameters.  Type assertions such as `n::integer` are dropped;
    /// the argument's lowered term carries whatever type information there is.
    params: Vec<String>,
    /// Statements executed in order until one returns.
    body: Vec<Statement>,
}

#[derive(Clone, Debug, PartialEq)]
enum Statement {
    /// A local declaration; no initial value, so execution ignores it.
    Local,
    /// `name := expression` within the procedure body.
    Assign(String, String),
    /// `if condition then ... end if`, with an optional `else` branch.
    If {
        condition: String,
        then_body: Vec<Statement>,
        else_body: Vec<Statement>,
    },
    /// `return expression`.
    Return(String),
    /// Any other statement, evaluated only for its side effects.
    Expr(String),
}

impl Procedure {
    /// Builds a straight-line procedure whose only statement returns `body`.
    ///
    /// Arrow definitions such as `f := x -> x-cos(x)` and the comma-separated
    /// assignments in the `fsolve` help page use this shorter form.
    #[must_use]
    pub fn new(params: Vec<String>, body: String) -> Self {
        Self {
            params,
            body: vec![Statement::Return(body)],
        }
    }

    /// Reads a procedure from the text to the right of `name :=`.
    ///
    /// An ordinary expression is accepted as a zero-argument procedure so a
    /// constant hook can be written as `` `evalf/constant/K` := 1.25 `` as well
    /// as with `proc() ... end proc`.
    #[must_use]
    pub fn parse(src: &str) -> Option<Self> {
        let trimmed = src.trim().trim_end_matches([';', ':']).trim();
        if let Some(rest) = strip_prefix_word(trimmed, "proc") {
            let (params, body) = parse_parameters(rest)?;
            let body = strip_suffix_word(body, "end proc")?;
            return Some(Self {
                params,
                body: parse_statements(body),
            });
        }
        if trimmed.is_empty() {
            return None;
        }
        Some(Self {
            params: Vec::new(),
            body: vec![Statement::Return(trimmed.to_owned())],
        })
    }

    /// Runs the procedure and returns the term it produces.
    #[must_use]
    pub fn invoke(&self, args: &[Term]) -> Term {
        let mut locals = HashMap::new();
        for (name, value) in self.params.iter().zip(args.iter()) {
            locals.insert(name.clone(), value.clone());
        }
        execute_block(&self.body, &mut locals).unwrap_or_else(|| Term::Var("NULL".to_owned()))
    }
}

fn execute_block(body: &[Statement], locals: &mut HashMap<String, Term>) -> Option<Term> {
    for statement in body {
        if let Some(value) = statement.execute(locals) {
            return Some(value);
        }
    }
    None
}

impl Statement {
    fn execute(&self, locals: &mut HashMap<String, Term>) -> Option<Term> {
        match self {
            Self::Local => None,
            Self::Assign(name, expression) => {
                let value = eval_expression(expression, locals);
                locals.insert(name.clone(), value);
                None
            }
            Self::If {
                condition,
                then_body,
                else_body,
            } => {
                let body = if condition_true(condition, locals) {
                    then_body
                } else {
                    else_body
                };
                execute_block(body, locals)
            }
            Self::Return(expression) => Some(eval_expression(expression, locals)),
            Self::Expr(expression) => {
                eval_expression(expression, locals);
                None
            }
        }
    }
}

/// Lowers a procedure-body expression with local variables bound to their
/// current terms.  Unbound names fall through to constants or free symbols;
/// assignments made in the session were already applied when the call was
/// lowered.
fn eval_expression(src: &str, locals: &HashMap<String, Term>) -> Term {
    evaluate(src, |name| {
        locals
            .get(name)
            .cloned()
            .or_else(|| constant_name(name).map(Term::Const))
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    })
    .unwrap_or_else(|_| Term::Var(src.trim().to_owned()))
}

/// The Boolean conditions used by the help page's extension examples are type
/// tests (optionally negated), with the ordinary numeric comparisons as a
/// convenience for other short procedures.
fn condition_true(src: &str, locals: &HashMap<String, Term>) -> bool {
    let text = src.trim();
    if let Some(rest) = strip_prefix_word(text, "not") {
        return !condition_true(rest, locals);
    }
    if let Some(args) = call_arguments(text, "type")
        && args.len() == 2
    {
        return is_type(&eval_expression(args[0], locals), args[1]);
    }
    for operator in ["<>", "=", ">=", "<=", ">", "<"] {
        let Some((left, right)) = split_once_top_level(text, operator) else {
            continue;
        };
        let left = eval_expression(left, locals);
        let right = eval_expression(right, locals);
        let equal = left == right;
        let answer = match operator {
            "=" => equal,
            "<>" => !equal,
            _ => {
                let Some(a) = crate::symbolic::bigfloat::to_decimal(&left, 10) else {
                    return false;
                };
                let Some(b) = crate::symbolic::bigfloat::to_decimal(&right, 10) else {
                    return false;
                };
                let ordering = a.cmp(&b);
                match operator {
                    ">" => ordering.is_gt(),
                    "<" => ordering.is_lt(),
                    ">=" => ordering.is_ge(),
                    "<=" => ordering.is_le(),
                    _ => false,
                }
            }
        };
        return answer;
    }
    false
}

/// Whether a term is a Maple float (or complex float) as `type` sees it.
fn is_type(term: &Term, type_name: &str) -> bool {
    let normalized: String = type_name
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\'')
        .flat_map(|c| c.to_lowercase())
        .collect();
    let complex_float = normalized == "complex(float)";
    if !complex_float && normalized != "float" && normalized != "numeric" {
        return false;
    }
    match term {
        Term::Num(value) => match value {
            crate::symbolic::value::Value::Float(_)
            | crate::symbolic::value::Value::FloatComplex(_, _) => true,
            crate::symbolic::value::Value::Exact(_)
            | crate::symbolic::value::Value::Radical(_)
            | crate::symbolic::value::Value::Complex(_, _) => false,
        },
        // `evalf(...)` has not been folded yet but is already a request for a
        // floating-point answer, which is exactly how the help-page hook tests
        // its local `x := evalf(xx)`.
        Term::Call(name, _) if name == "evalf" || name == "__fdiff" => true,
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(|arg| is_type(arg, type_name)),
        Term::Const(_) | Term::Var(_) => false,
    }
}

/// Splits the body of a `proc` into its parameters and remaining text.
fn parse_parameters(src: &str) -> Option<(Vec<String>, &str)> {
    let src = src.trim_start();
    if !src.starts_with('(') {
        return None;
    }
    let mut depth = 0usize;
    let mut end = None;
    for (offset, ch) in src.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end?;
    let params = src[1..end]
        .split(',')
        .map(str::trim)
        .filter_map(|param| {
            let name = param
                .split("::")
                .next()
                .unwrap_or(param)
                .trim()
                .trim_start_matches('`')
                .trim_end_matches('`')
                .trim();
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect();
    Some((params, src[end + 1..].trim()))
}

/// Splits statements on semicolons that are not inside parentheses, brackets
/// or an `if ... end if` block.
fn parse_statements(src: &str) -> Vec<Statement> {
    let mut statements: Vec<Statement> = split_top_level(src, ';')
        .into_iter()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(parse_statement)
        .collect();
    // Maple returns the last expression of a procedure (or of an `if` branch)
    // even when it is not written with an explicit `return`.
    if let Some(Statement::Expr(text)) = statements.last() {
        let text = text.clone();
        statements.pop();
        statements.push(Statement::Return(text));
    }
    statements
}

fn parse_statement(src: &str) -> Statement {
    if strip_prefix_word(src, "local").is_some() {
        return Statement::Local;
    }
    if let Some(after) = strip_prefix_word(src, "if") {
        if let Some(then) = find_keyword(after, "then") {
            let condition = after[..then].trim().to_owned();
            let mut rest = after[then + "then".len()..].trim();
            if let Some(stripped) = strip_suffix_word(rest, "end if") {
                rest = stripped;
            }
            let (then_text, else_text) = match find_keyword(rest, "else") {
                Some(index) => (&rest[..index], &rest[index + "else".len()..]),
                None => (rest, ""),
            };
            return Statement::If {
                condition,
                then_body: parse_statements(then_text),
                else_body: parse_statements(else_text),
            };
        }
    }
    if let Some(rest) = strip_prefix_word(src, "return") {
        return Statement::Return(rest.trim().to_owned());
    }
    if let Some((name, expression)) = split_once_top_level(src, ":=") {
        let name = name.trim();
        let valid = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if valid {
            return Statement::Assign(name.to_owned(), expression.trim().to_owned());
        }
    }
    Statement::Expr(src.to_owned())
}

/// Reads the arguments of a call such as `type(x, 'float')`.
fn call_arguments<'a>(src: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let after = strip_prefix_word(src, name)?.trim_start();
    if !after.starts_with('(') || !after.ends_with(')') {
        return None;
    }
    Some(split_top_level(&after[1..after.len() - 1], ','))
}

/// Splits on a delimiter outside parentheses, brackets, quotes and nested
/// `if ... end if` blocks.  Semicolons inside an `if` body belong to that
/// statement, not to the surrounding procedure.
fn split_top_level(src: &str, delimiter: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut scan = Scanner::new();
    let mut index = 0;
    while index < src.len() {
        let ch = src[index..].chars().next().expect("index stays in bounds");
        if let Some((word, width)) = scan.word(src, index) {
            scan.note_word(&src[index..], word);
            index += width;
            continue;
        }
        scan.note_char(ch);
        if ch == delimiter && scan.is_top_level() && scan.if_depth == 0 {
            parts.push(&src[start..index]);
            start = index + ch.len_utf8();
        }
        index += ch.len_utf8();
    }
    parts.push(&src[start..]);
    parts
}

/// Splits once on an operator outside parentheses, brackets and quotes.
fn split_once_top_level<'a>(src: &'a str, operator: &str) -> Option<(&'a str, &'a str)> {
    let mut paren = 0usize;
    let mut bracket = 0usize;
    let mut single = false;
    let mut double = false;
    let mut index = 0;
    while index + operator.len() <= src.len() {
        let ch = src[index..].chars().next()?;
        match ch {
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            '(' if !single && !double => paren += 1,
            ')' if !single && !double => paren = paren.saturating_sub(1),
            '[' if !single && !double => bracket += 1,
            ']' if !single && !double => bracket = bracket.saturating_sub(1),
            _ => {}
        }
        if !single
            && !double
            && paren == 0
            && bracket == 0
            && src[index..].starts_with(operator)
        {
            return Some((&src[..index], &src[index + operator.len()..]));
        }
        index += ch.len_utf8();
    }
    None
}

/// Finds a word outside parentheses, brackets, quotes and nested `if`
/// statements.  This keeps an inner `else` from being mistaken for the `else`
/// of the statement being parsed.
fn find_keyword(src: &str, word: &str) -> Option<usize> {
    let mut scan = Scanner::new();
    let mut index = 0;
    while index < src.len() {
        let ch = src[index..].chars().next()?;
        if let Some((found, width)) = scan.word(src, index) {
            if scan.is_top_level()
                && scan.if_depth == 0
                && found.eq_ignore_ascii_case(word)
                && !src[index + width..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                return Some(index);
            }
            scan.note_word(src, found);
            index += width;
            continue;
        }
        scan.note_char(ch);
        index += ch.len_utf8();
    }
    None
}

/// Tracks the punctuation that surrounds statement boundaries while a Maple
/// procedure body is scanned.
#[derive(Default)]
struct Scanner {
    paren: usize,
    bracket: usize,
    single: bool,
    double: bool,
    if_depth: usize,
    previous_word: String,
}

impl Scanner {
    fn new() -> Self {
        Self::default()
    }

    fn is_top_level(&self) -> bool {
        !self.single && !self.double && self.paren == 0 && self.bracket == 0
    }

    /// Returns the word starting at `index`, if it is not inside a quote.
    fn word<'a>(&self, src: &'a str, index: usize) -> Option<(&'a str, usize)> {
        if self.single || self.double {
            return None;
        }
        let rest = &src[index..];
        let first = rest.chars().next()?;
        if !first.is_ascii_alphabetic() && first != '_' {
            return None;
        }
        let width = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .map(char::len_utf8)
            .sum();
        Some((&rest[..width], width))
    }

    fn note_word(&mut self, src: &str, word: &str) {
        let lowered = word.to_ascii_lowercase();
        if self.is_top_level() {
            if lowered == "if" && self.previous_word != "end" {
                self.if_depth += 1;
            } else if lowered == "end" {
                let after = src.trim_start();
                let next = after
                    .chars()
                    .skip(word.len())
                    .skip_while(|c: &char| c.is_whitespace())
                    .take_while(|c| c.is_ascii_alphabetic())
                    .collect::<String>()
                    .to_ascii_lowercase();
                if next == "if" {
                    self.if_depth = self.if_depth.saturating_sub(1);
                }
            }
        }
        self.previous_word = lowered;
    }

    fn note_char(&mut self, ch: char) {
        match ch {
            '\'' if !self.double => self.single = !self.single,
            '"' if !self.single => self.double = !self.double,
            '(' if !self.single && !self.double => self.paren += 1,
            ')' if !self.single && !self.double => self.paren = self.paren.saturating_sub(1),
            '[' if !self.single && !self.double => self.bracket += 1,
            ']' if !self.single && !self.double => self.bracket = self.bracket.saturating_sub(1),
            c if c.is_whitespace() => {}
            _ => self.previous_word.clear(),
        }
    }
}

/// Removes a leading word with a token boundary.
fn strip_prefix_word<'a>(src: &'a str, word: &str) -> Option<&'a str> {
    let trimmed = src.trim_start();
    let head = trimmed.get(..word.len())?;
    if !head.eq_ignore_ascii_case(word) {
        return None;
    }
    let after_word = &trimmed[word.len()..];
    // `local x` is a keyword statement, but `localx` is an identifier. Check
    // the character immediately after the word, before whitespace is trimmed.
    if after_word
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(after_word.trim_start())
}

/// Removes a trailing word with a token boundary.
fn strip_suffix_word<'a>(src: &'a str, word: &str) -> Option<&'a str> {
    let trimmed = src.trim_end();
    let start = trimmed.len().checked_sub(word.len())?;
    if !trimmed[start..].eq_ignore_ascii_case(word) {
        return None;
    }
    if trimmed[..start]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(trimmed[..start].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_evalf_details_example() {
        let source = "proc(x) local s; if type(x,'complex'('float')) then s := evalf('NewFunction'(x)); if type(s,'complex'('float')) then return s; end if; end if; return 2*x; end proc";
        let procedure = Procedure::parse(source).expect("parses");
        assert_eq!(procedure.params, vec!["x"]);
        let term = procedure.invoke(&[Term::Var("a".to_owned())]);
        assert!(matches!(term, Term::Op(_, _)));

        let hook = "proc(xx) local x; x := evalf(xx); if not type(x, 'complex'('float')) then return 'NewFunction'(x); end if; return 2.01*x; end proc";
        let procedure = Procedure::parse(hook).expect("parses hook");
        let term = procedure.invoke(&[Term::Const("pi")]);
        assert!(matches!(term, Term::Op(_, _)));
    }

    #[test]
    fn numbers_are_floats_but_constants_are_not() {
        let float = Term::Num(crate::symbolic::value::Value::Float(3.0));
        assert!(is_type(&float, "'complex'('float')"));
        assert!(!is_type(&Term::Const("pi"), "'complex'('float')"));
    }
}
