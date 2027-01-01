use std::collections::HashMap;

use crate::latex::{term_to_latex, text_to_latex, value_to_latex};
pub use mathcraft::symbolic::bigfloat;
use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::calculus;
use mathcraft::symbolic::pipeline::collapse;
use mathcraft::symbolic::random;
use mathcraft::symbolic::render::{format_value, render};
use mathcraft::symbolic::value::Value;
use mathcraft::symbolic::{EvalError, Term, evaluate};

const DEFAULT_DIGITS: usize = bigfloat::DEFAULT_DIGITS;

/// One displayed result line: Maple-style text plus its LaTeX counterpart.
#[derive(Clone, Debug)]
pub struct OutputLine {
    pub text: String,
    pub latex: String,
    /// Interactive plot payload when the line is a `plot`/`plot2d`/`plot3d` call.
    pub plot: Option<crate::plot::PlotData>,
}

/// Session state for linear Maple-style evaluation.
#[derive(Clone)]
pub struct Session {
    vars: HashMap<String, Term>,
    digits: usize,
}

impl Session {
    pub fn new() -> Self {
        bigfloat::set_default_digits(DEFAULT_DIGITS);
        Self {
            vars: HashMap::new(),
            digits: DEFAULT_DIGITS,
        }
    }

    /// Used only while moving the session to a worker thread.
    pub fn empty() -> Self {
        Self {
            vars: HashMap::new(),
            digits: DEFAULT_DIGITS,
        }
    }

    pub fn clear(&mut self) {
        self.vars.clear();
        self.digits = DEFAULT_DIGITS;
        bigfloat::set_default_digits(DEFAULT_DIGITS);
    }

    pub fn digits(&self) -> usize {
        self.digits
    }

    pub fn var_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.vars.keys().cloned().collect();
        names.sort();
        names
    }

    fn resolve(&self, name: &str) -> Term {
        if name == "Digits" {
            return Term::Num(Value::from_int(i128::try_from(self.digits).unwrap_or(i128::MAX)));
        }
        if let Some(term) = self.vars.get(name) {
            return term.clone();
        }
        if let Some(canonical) = constant_name(name) {
            return Term::Const(canonical);
        }
        Term::Var(name.to_owned())
    }

    fn eval_expr(&self, src: &str) -> Result<Term, String> {
        evaluate(src, |name| self.resolve(name)).map_err(|e| match e {
            EvalError::Fatal(msg) => msg,
            EvalError::Incomplete => "incomplete expression".to_owned(),
        })
    }

    fn display(&self, term: &Term) -> Result<OutputLine, String> {
        // Plot descriptors carry their original call; sample them numerically
        // and hand interactive geometry to the UI instead of typesetting text.
        if let Some(plot) = crate::plot::plot_from_term(term, &self.vars) {
            let text = match plot {
                crate::plot::PlotData::TwoD(_) => "PLOT(...)".to_owned(),
                crate::plot::PlotData::ThreeD(_) => "PLOT3D(...)".to_owned(),
            };
            return Ok(OutputLine {
                text,
                latex: String::new(),
                plot: Some(plot),
            });
        }
        if let Some(text) = bigfloat::render(term, self.digits) {
            return Ok(OutputLine {
                latex: text_to_latex(&text),
                text,
                plot: None,
            });
        }
        match collapse(term) {
            Ok(Some(value)) => {
                let digits = bigfloat::digits_for(term, self.digits);
                Ok(OutputLine {
                    latex: value_to_latex(value, digits),
                    text: format_value(&value, digits),
                    plot: None,
                })
            }
            Ok(None) => Ok(OutputLine {
                latex: term_to_latex(term, self.digits),
                text: render(term, self.digits),
                plot: None,
            }),
            Err(msg) => Err(msg),
        }
    }

    fn set_digits(&mut self, rhs: &str) -> Result<String, String> {
        let term = self.eval_expr(rhs)?;
        let value = collapse(&term)
            .map_err(|msg| msg)?
            .ok_or_else(|| "Digits expects a positive integer".to_owned())?;
        let Value::Exact(rational) = value else {
            return Err("Digits expects a positive integer".to_owned());
        };
        let digits = usize::try_from(rational.num).ok().filter(|_| rational.den == 1);
        let Some(digits) = digits.filter(|d| (1..=bigfloat::MAX_DIGITS).contains(d)) else {
            return Err(format!(
                "Digits expects an integer in 1..{}",
                bigfloat::MAX_DIGITS
            ));
        };
        self.digits = digits;
        bigfloat::set_default_digits(digits);
        Ok(format!("Digits := {digits}"))
    }

    /// Evaluates one worksheet input. Multiple statements may be separated by `;`.
    /// A trailing `:` suppresses that statement's output, Maple-style.
    #[allow(dead_code)]
    pub fn eval(&mut self, src: &str) -> Result<String, String> {
        Ok(self
            .eval_lines(src)?
            .into_iter()
            .map(|line| line.text)
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Same as [`Session::eval`], preserving LaTeX for every output line.
    pub fn eval_lines(&mut self, src: &str) -> Result<Vec<OutputLine>, String> {
        let mut outputs = Vec::new();

        // Lines entered with Shift+Enter in Linear mode are separate statements,
        // just like semicolon-separated statements on one line.
        for line in split_top_level(src, '\n') {
            for statement in split_top_level(line, ';') {
                let statement = statement.trim();
                if statement.is_empty() {
                    continue;
                }

                let suppressed = statement.ends_with(':') && !statement.ends_with(":=");
                let clean = statement.trim_end_matches([';', ':']).trim();
                if clean.is_empty() {
                    continue;
                }

                if let Some((name, rhs)) = split_assignment(clean) {
                    if name == "Digits" {
                        let text = self.set_digits(rhs)?;
                        if !suppressed {
                            let value_text = text.trim_start_matches("Digits := ");
                            outputs.push(OutputLine {
                                latex: format!("\\mathrm{{Digits}}:={value_text}"),
                                text,
                                plot: None,
                            });
                        }
                        continue;
                    }
                    if calculus::is_protected(name) {
                        return Err(format!("attempting to assign to protected name `{name}`"));
                    }
                    let term = self.eval_expr(rhs)?;
                    let shown = if suppressed {
                        None
                    } else {
                        Some(self.display(&term)?)
                    };
                    if name == "mod" {
                        let function = match &term {
                            Term::Var(function) => Some(function.as_str()),
                            _ => None,
                        };
                        calculus::set_mod_function(function);
                    }
                    random::bind_assignment(name, &term);
                    self.vars.insert(name.to_owned(), term);
                    if let Some(shown) = shown {
                        outputs.push(shown);
                    }
                } else {
                    let term = self.eval_expr(clean)?;
                    if !suppressed {
                        outputs.push(self.display(&term)?);
                    }
                }

                for (name, term) in calculus::take_pending_assignments() {
                    self.vars.insert(name, term);
                }
            }
        }

        Ok(outputs)
    }
}

/// Runs evaluation on a roomy worker stack and returns per-line LaTeX.
pub fn eval_rich_on_big_stack(
    session: Session,
    src: String,
) -> (Session, Result<Vec<OutputLine>, String>) {
    let worker_session = session.clone();
    let worker_src = src.clone();
    let worker = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let mut session = worker_session;
            let result = session.eval_lines(&worker_src);
            (session, result)
        });

    match worker {
        Ok(handle) => match handle.join() {
            Ok(pair) => pair,
            Err(_) => (session, Err("evaluation thread panicked".to_owned())),
        },
        Err(_) => {
            let mut session = session;
            let result = session.eval_lines(&src);
            (session, result)
        }
    }
}

/// Runs evaluation on a roomy worker stack.
///
/// The Windows main thread only has 1 MiB of stack, while collapsing/rendering
/// long symbolic expressions recurses once per term.
#[allow(dead_code)]
pub fn eval_on_big_stack(session: Session, src: String) -> (Session, Result<String, String>) {
    let (session, result) = eval_rich_on_big_stack(session, src);
    (
        session,
        result.map(|lines| {
            lines
                .into_iter()
                .map(|line| line.text)
                .collect::<Vec<_>>()
                .join("\n")
        }),
    )
}

fn split_top_level(src: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut quote = None;

    for (index, ch) in src.char_indices() {
        if let Some(mark) = quote {
            if ch == mark {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '`' | '"' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ if ch == separator && depth == 0 => {
                parts.push(src[start..index].trim());
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(src[start..].trim());
    parts
}

fn split_assignment(src: &str) -> Option<(&str, &str)> {
    let mut index = 0;
    while let Some(offset) = src[index..].find(['=', ':']) {
        let pos = index + offset;
        if src[pos..].starts_with("::") {
            index = pos + 2;
            if index >= src.len() {
                break;
            }
            continue;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_exact_rational() {
        let mut s = Session::new();
        assert_eq!(s.eval("2+3*4").unwrap(), "14");
        assert_eq!(s.eval("1/3 + 1/6").unwrap(), "1/2");
        assert_eq!(s.eval("expand((x+1)^2)").unwrap(), "x^2+2*x+1");
    }

    #[test]
    fn assignment_and_session_variables() {
        let mut s = Session::new();
        assert_eq!(s.eval("a := 5").unwrap(), "5");
        assert_eq!(s.eval("a^2 + 2*a + 1").unwrap(), "36");
    }

    #[test]
    fn multi_statements_and_suppressed_output() {
        let mut s = Session::new();
        assert_eq!(s.eval("a := 3; b := 4; a^2+b^2").unwrap(), "3\n4\n25");
        assert_eq!(s.eval("a := 9:").unwrap(), "");
        assert_eq!(s.eval("a+1").unwrap(), "10");
    }

    #[test]
    fn plot_commands_return_interactive_payloads() {
        let mut s = Session::new();
        let lines = s.eval_lines("plot2d(sin(x), x=0..2*Pi)").unwrap();
        assert_eq!(lines.len(), 1);
        assert!(
            matches!(lines[0].plot, Some(crate::plot::PlotData::TwoD(_))),
            "plot2d should carry 2D geometry"
        );

        let lines = s.eval_lines("plot3d(x*y, x=0..1, y=0..1)").unwrap();
        assert_eq!(lines.len(), 1);
        assert!(
            matches!(lines[0].plot, Some(crate::plot::PlotData::ThreeD(_))),
            "plot3d should carry 3D geometry"
        );

        // Session variables are substituted into the plotted expression.
        let lines = s.eval_lines("a := 2; plot2d(a*x, x=0..1)").unwrap();
        let plot = lines.last().and_then(|l| l.plot.as_ref());
        match plot {
            Some(crate::plot::PlotData::TwoD(p)) => {
                let y_max = p
                    .series
                    .iter()
                    .flat_map(|c| c.segments.iter().flatten())
                    .map(|pt| pt[1])
                    .fold(f64::NEG_INFINITY, f64::max);
                assert!(y_max > 1.9, "expected a*x with a=2, got max {y_max}");
            }
            other => panic!("expected 2D plot after assignment, got {other:?}"),
        }
    }
}
