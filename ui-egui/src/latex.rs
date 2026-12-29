//! Maple-style output → LaTeX.
//!
//! Phase 2 of the worksheet renders evaluation results as typeset formulas.
//! We first try a structural conversion of the symbolic [`Term`] (or the
//! collapsed [`Value`]) so fractions, radicals, powers and named functions
//! become real LaTeX constructs; otherwise we translate the printed text.

use mathcraft::dag::symbol::OpKind;
use mathcraft::symbolic::collect;
use mathcraft::symbolic::expand;
use mathcraft::symbolic::render::{format_value, render};
use mathcraft::symbolic::simplify_options;
use mathcraft::symbolic::value::{Algebraic, Rat, Value};
use mathcraft::symbolic::Term;

use crate::session::bigfloat;

/// Converts a symbolic result to LaTeX using the same display pipeline as the
/// plain-text worksheet (`bigfloat` → `collapse` → `render`).
#[allow(dead_code)]
pub fn display_term_to_latex(term: &Term, digits: usize) -> String {
    if let Some(text) = bigfloat::render(term, digits) {
        return text_to_latex(&text);
    }
    match mathcraft::symbolic::pipeline::collapse(term) {
        Ok(Some(value)) => value_to_latex(value, digits),
        Ok(None) => term_to_latex(term, digits),
        Err(_) => text_to_latex(&render(term, digits)),
    }
}

/// Converts an exact/inexact numeric value to LaTeX.
pub fn value_to_latex(value: Value, digits: usize) -> String {
    match value {
        Value::Exact(rat) => rat_to_latex(rat),
        Value::Radical(alg) => algebraic_to_latex(alg),
        Value::Float(f) => float_to_latex(f, digits),
        Value::Complex(re, im) => complex_to_latex(algebraic_to_latex(re), algebraic_to_latex(im)),
        Value::FloatComplex(re, im) => {
            complex_to_latex(float_to_latex(re, digits), float_to_latex(im, digits))
        }
    }
}

fn rat_to_latex(rat: Rat) -> String {
    if rat.den == 1 {
        return rat.num.to_string();
    }
    if rat.num < 0 {
        format!("-\\frac{{{}}}{{{}}}", rat.num.unsigned_abs(), rat.den)
    } else {
        format!("\\frac{{{}}}{{{}}}", rat.num, rat.den)
    }
}

fn algebraic_to_latex(alg: Algebraic) -> String {
    let rational = alg.rational_part();
    let coeff = alg.surd_coefficient();
    let radicand = alg.radicand();
    let surd = if coeff.num == 0 || radicand <= 1 {
        String::new()
    } else if coeff == (Rat { num: 1, den: 1 }) {
        format!("\\sqrt{{{radicand}}}")
    } else if coeff == (Rat { num: -1, den: 1 }) {
        format!("-\\sqrt{{{radicand}}}")
    } else {
        format!("{}\\sqrt{{{radicand}}}", rat_to_latex(coeff))
    };

    if surd.is_empty() {
        return rat_to_latex(rational);
    }
    if rational.num == 0 {
        return surd;
    }
    if surd.starts_with('-') {
        format!("{}{}", rat_to_latex(rational), surd)
    } else {
        format!("{}+{}", rat_to_latex(rational), surd)
    }
}

fn complex_to_latex(re: String, im: String) -> String {
    let imaginary = if im == "1" {
        "i".to_owned()
    } else if im == "-1" {
        "-i".to_owned()
    } else if im.starts_with('-') {
        format!("{}i", im)
    } else {
        format!("{}i", im)
    };
    if re == "0" {
        return imaginary;
    }
    if imaginary.starts_with('-') {
        format!("{}{}", re, imaginary)
    } else {
        format!("{}+{}", re, imaginary)
    }
}

fn float_to_latex(f: f64, digits: usize) -> String {
    if f.is_nan() {
        return "\\mathrm{NaN}".to_owned();
    }
    if f.is_infinite() {
        return if f.is_sign_negative() {
            "-\\infty".to_owned()
        } else {
            "\\infty".to_owned()
        };
    }
    let text = format_value(&Value::Float(f), digits);
    scientific_to_latex(&text)
}

fn scientific_to_latex(text: &str) -> String {
    if let Some((mantissa, exp)) = text.split_once(['e', 'E']) {
        let exp = exp.trim_start_matches('+');
        return format!("{}\\times 10^{{{exp}}}", mantissa.trim());
    }
    // `format_value` uses `*10^` style for some extreme magnitudes.
    if let Some((mantissa, exp)) = text.split_once("*10^") {
        return format!("{}\\times 10^{{{}}}", mantissa.trim(), exp.trim());
    }
    text.to_owned()
}

/// Structural conversion of a symbolic term to LaTeX.
pub fn term_to_latex(term: &Term, digits: usize) -> String {
    let converter = LatexConverter { digits };
    converter.term(term, 0)
}

struct LatexConverter {
    digits: usize,
}

impl LatexConverter {
    fn term(&self, term: &Term, min_prec: u8) -> String {
        if let Some(content) = expand::expanded(term) {
            return self.wrap(&self.term(content, 0), precedence_of(content), min_prec);
        }
        if let Some(content) = collect::collected(term) {
            return self.wrap(&self.term(content, 0), precedence_of(content), min_prec);
        }
        if let Some(content) = simplify_options::held(term) {
            return self.wrap(&self.term(content, 0), precedence_of(content), min_prec);
        }

        let latex = match term {
            Term::Num(value) => value_to_latex(*value, self.digits),
            Term::Const(name) => constant_to_latex(name),
            Term::Var(name) => identifier_to_latex(name),
            Term::Op(op, args) => self.op(*op, args),
            Term::Call(name, args) => self.call(name, args),
        };
        self.wrap(&latex, precedence_of(term), min_prec)
    }

    fn wrap(&self, latex: &str, prec: u8, min_prec: u8) -> String {
        if prec < min_prec {
            format!("\\left({latex}\\right)")
        } else {
            latex.to_owned()
        }
    }

    fn op(&self, op: OpKind, args: &[Term]) -> String {
        match (op, args) {
            (OpKind::Add, [first, rest @ ..]) => {
                let mut out = self.term(first, PREC_ADD);
                for item in rest {
                    match item {
                        Term::Op(OpKind::Neg, inner_args) if inner_args.len() == 1 => {
                            out.push_str(&format!("-{}", self.term(&inner_args[0], PREC_ADD + 1)));
                        }
                        Term::Num(Value::Exact(rat)) if rat.num < 0 => {
                            let positive = Value::Exact(Rat {
                                num: -rat.num,
                                den: rat.den,
                            });
                            out.push_str(&format!("-{}", value_to_latex(positive, self.digits)));
                        }
                        _ => out.push_str(&format!("+{}", self.term(item, PREC_ADD + 1))),
                    }
                }
                out
            }
            (OpKind::Sub, [left, right]) => {
                let lhs = self.term(left, PREC_ADD);
                let rhs = self.term(right, PREC_ADD + 1);
                format!("{lhs}-{rhs}")
            }
            (OpKind::Mul, [first, rest @ ..]) => {
                if let Term::Num(Value::Exact(rat)) = first {
                    if *rat == (Rat { num: -1, den: 1 }) {
                        return self.mul_chain(rest, "-");
                    }
                }
                let lhs = self.term(first, PREC_MUL);
                self.mul_chain_with_first(rest, lhs)
            }
            (OpKind::Div, [num, den]) => {
                let numerator = self.term(num, 0);
                let denominator = self.term(den, 0);
                format!("\\frac{{{numerator}}}{{{denominator}}}")
            }
            (OpKind::Neg, [inner]) => format!("-{}", self.term(inner, PREC_NEG)),
            (OpKind::Pow, [base, exponent]) => {
                let base_latex = self.term(base, PREC_POW + 1);
                let exp_latex = self.term(exponent, 0);
                format!("{base_latex}^{{{exp_latex}}}")
            }
            (OpKind::Mod, [left, right]) => {
                format!(
                    "{} \\operatorname{{mod}} {}",
                    self.term(left, PREC_MUL),
                    self.term(right, PREC_MUL)
                )
            }
            _ => text_to_latex(&render(&Term::Op(op, args.to_vec()), self.digits)),
        }
    }

    fn mul_chain(&self, args: &[Term], sep: &str) -> String {
        let Some((first, rest)) = args.split_first() else {
            return sep.trim().to_owned();
        };
        let lhs = self.term(first, PREC_MUL + 1);
        self.mul_chain_with_first(rest, format!("{sep}{lhs}"))
    }

    fn mul_chain_with_first(&self, args: &[Term], mut out: String) -> String {
        for item in args {
            out.push_str(&format!(" \\cdot {}", self.term(item, PREC_MUL + 1)));
        }
        out
    }

    fn call(&self, name: &str, args: &[Term]) -> String {
        match name {
            "eq" => self.infix(args, "="),
            "lt" => self.infix(args, "<"),
            "gt" => self.infix(args, ">"),
            "le" => self.infix(args, "\\le"),
            "ge" => self.infix(args, "\\ge"),
            "ne" => self.infix(args, "\\ne"),
            "and" => self.infix(args, " \\land "),
            "or" => self.infix(args, " \\lor "),
            ".." => self.infix(args, ".."),
            "assuming" => self.infix(args, " \\mathrm{assuming} "),
            "not" if args.len() == 1 => format!("\\lnot {}", self.term(&args[0], PREC_NEG)),
            "sqrt" if args.len() == 1 => format!("\\sqrt{{{}}}", self.term(&args[0], 0)),
            "factorial" | "fact" if args.len() == 1 => format!("{}!", self.term(&args[0], PREC_ATOM)),
            "binomial" if args.len() == 2 => {
                format!(
                    "\\binom{{{}}}{{{}}}",
                    self.term(&args[0], 0),
                    self.term(&args[1], 0)
                )
            }
            "exp" if args.len() == 1 => format!("e^{{{}}}", self.term(&args[0], 0)),
            "__sub" if args.len() == 2 => {
                let base = self.term(&args[0], PREC_POW + 1);
                let sub = self.term(&args[1], 0);
                format!("{{{base}}}_{{{sub}}}")
            }
            "log" if args.len() == 2 => {
                let base = self.term(&args[0], 0);
                let value = self.term(&args[1], 0);
                format!("\\log_{{{base}}}\\left({value}\\right)")
            }
            "sum" | "product" | "mul" => self.big_operator(name, args),
            "int" | "Int" => self.integral(args),
            "limit" | "Limit" => self.limit(args),
            "diff" | "Diff" => self.diff(args),
            "list" => self.bracketed(args, "[", "]"),
            "set" => self.bracketed(args, "\\{", "\\}"),
            "exprseq" => args
                .iter()
                .map(|arg| self.term(arg, 0))
                .collect::<Vec<_>>()
                .join(", "),
            _ => {
                if let Some(latex) = named_function_to_latex(name, args) {
                    return latex;
                }
                text_to_latex(&render(&Term::Call(name.to_owned(), args.to_vec()), self.digits))
            }
        }
    }

    fn infix(&self, args: &[Term], op: &str) -> String {
        if args.is_empty() {
            return String::new();
        }
        let mut out = self.term(&args[0], 0);
        for arg in &args[1..] {
            out.push_str(op);
            out.push_str(&self.term(arg, 0));
        }
        out
    }

    fn bracketed(&self, args: &[Term], open: &str, close: &str) -> String {
        let body = args
            .iter()
            .map(|arg| self.term(arg, 0))
            .collect::<Vec<_>>()
            .join(", ");
        format!("\\left{open}{body}\\right{close}")
    }

    fn big_operator(&self, name: &str, args: &[Term]) -> String {
        let op = if name == "sum" { "\\sum" } else { "\\prod" };
            if args.len() == 2 {
            if let Some((var, lo, hi)) = range_binding(&args[1]) {
                let var_latex = match var {
                    Term::Var(name) => identifier_to_latex(name),
                    other => self.term(other, 0),
                };
                return format!(
                    "{op}_{{{var_latex}={}}}^{{{}}} {}",
                    self.term(lo, 0),
                    self.term(hi, 0),
                    self.term(&args[0], 0)
                );
            }
        }
        format!("{op} {}", self.term(args.first().unwrap_or(&Term::Num(Value::from_int(0))), 0))
    }

    fn integral(&self, args: &[Term]) -> String {
        match args {
            [body, Term::Var(var)] => format!("\\int {} \\, d{}", self.term(body, 0), identifier_to_latex(var)),
            [body, Term::Call(name, bind)] if (name == "eq" || name == "=") && bind.len() == 2 => {
                if let Term::Call(inner, inner_args) = &bind[1] {
                    if inner == ".." && inner_args.len() == 2 {
                        let var = match &bind[0] {
                            Term::Var(name) => identifier_to_latex(name),
                            other => self.term(other, 0),
                        };
                        return format!(
                            "\\int_{{{}}}^{{{}}} {} \\, d{}",
                            self.term(&inner_args[0], 0),
                            self.term(&inner_args[1], 0),
                            self.term(body, 0),
                            var
                        );
                    }
                }
                format!("\\int {}", self.term(body, 0))
            }
            [body, range, Term::Var(var)] => {
                if let Some((_, lo, hi)) = range_binding(range) {
                    format!(
                        "\\int_{{{}}}^{{{}}} {} \\, d{}",
                        self.term(lo, 0),
                        self.term(hi, 0),
                        self.term(body, 0),
                        identifier_to_latex(var)
                    )
                } else {
                    format!("\\int {} \\, d{}", self.term(body, 0), identifier_to_latex(var))
                }
            }
            _ => format!("\\int {}", self.term(args.first().unwrap_or(&Term::Num(Value::from_int(0))), 0)),
        }
    }

    fn limit(&self, args: &[Term]) -> String {
        match args {
            [body, Term::Call(name, bind)]
                if (name == "eq" || name == "=") && bind.len() == 2 =>
            {
                format!(
                    "\\lim_{{{} \\to {}}} {}",
                    self.term(&bind[0], 0),
                    self.term(&bind[1], 0),
                    self.term(body, 0)
                )
            }
            _ => format!("\\lim {}", self.term(args.first().unwrap_or(&Term::Num(Value::from_int(0))), 0)),
        }
    }

    fn diff(&self, args: &[Term]) -> String {
        match args {
            [body, Term::Var(var)] => {
                let var = identifier_to_latex(var);
                format!("\\frac{{d}}{{d{var}}} \\left({}\\right)", self.term(body, 0))
            }
            [body, range, Term::Var(var)] => {
                if let Some((_, lo, hi)) = range_binding(range) {
                    let var = identifier_to_latex(var);
                    return format!(
                        "\\frac{{d^{{{}}}}}{{d{var}^{{{}}}}} \\left({}\\right)",
                        self.term(hi, 0),
                        self.term(lo, 0),
                        self.term(body, 0)
                    );
                }
                self.diff(&[body.clone(), Term::Var(var.clone())])
            }
            _ => text_to_latex(&render(
                &Term::Call("diff".to_owned(), args.to_vec()),
                self.digits,
            )),
        }
    }
}

fn range_binding(term: &Term) -> Option<(&Term, &Term, &Term)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    // `k=1..n` is lowered as `eq(k, ..(1, n))`.
    if (name == "eq" || name == "..") && args.len() == 2 {
        if let Term::Call(inner, inner_args) = &args[1] {
            if inner == ".." && inner_args.len() == 2 {
                return Some((&args[0], &inner_args[0], &inner_args[1]));
            }
        }
    }
    if name == ".." && args.len() == 2 {
        return Some((&args[0], &args[0], &args[1]));
    }
    None
}

const FUNCTIONS: &[(&str, &str)] = &[
    ("sin", "\\sin"),
    ("cos", "\\cos"),
    ("tan", "\\tan"),
    ("cot", "\\cot"),
    ("sec", "\\sec"),
    ("csc", "\\csc"),
    ("arcsin", "\\arcsin"),
    ("arccos", "\\arccos"),
    ("arctan", "\\arctan"),
    ("sinh", "\\sinh"),
    ("cosh", "\\cosh"),
    ("tanh", "\\tanh"),
    ("ln", "\\ln"),
    ("log", "\\log"),
    ("log10", "\\log_{10}"),
    ("abs", ""),
    ("floor", ""),
    ("ceil", ""),
    ("Gamma", "\\Gamma"),
    ("erf", "\\operatorname{erf}"),
    ("erfc", "\\operatorname{erfc}"),
    ("sign", "\\operatorname{sign}"),
    ("exp", "\\exp"),
];

fn wrap_function_latex(name: &str, body: &str) -> Option<String> {
    let prefix = FUNCTIONS
        .iter()
        .find(|(maple, _)| *maple == name)
        .map(|(_, latex)| *latex)?;
    Some(match name {
        "abs" => format!("\\left|{body}\\right|"),
        "floor" => format!("\\left\\lfloor {body}\\right\\rfloor"),
        "ceil" => format!("\\left\\lceil {body}\\right\\rceil"),
        _ => format!("{prefix}\\left({body}\\right)"),
    })
}

fn named_function_to_latex(name: &str, args: &[Term]) -> Option<String> {
    let body = args
        .iter()
        .map(|arg| term_to_latex(arg, 0))
        .collect::<Vec<_>>()
        .join(", ");
    wrap_function_latex(name, &body)
}

fn constant_to_latex(name: &str) -> String {
    match name {
        "pi" => "\\pi".to_owned(),
        "e" => "e".to_owned(),
        "tau" => "\\tau".to_owned(),
        "I" | "i" => "i".to_owned(),
        "infinity" => "\\infty".to_owned(),
        "gamma" => "\\gamma".to_owned(),
        "phi" => "\\phi".to_owned(),
        _ => identifier_to_latex(name),
    }
}

fn identifier_to_latex(name: &str) -> String {
    if let Some((base, sub)) = name.split_once("__") {
        if !base.is_empty() && !base.starts_with('_') && !sub.is_empty() && sub.chars().all(|c| c.is_ascii_alphanumeric()) {
            return format!("{}_{{{}}}", identifier_to_latex(base), escape_plain(sub));
        }
    }
    if let Some(cmd) = crate::mathdoc::greek_name_to_latex_cmd(name) {
        if name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
            return format!("\\{cmd}");
        }
    }
    let mut chars = name.chars();
    if let (Some(ch), None) = (chars.next(), chars.next()) {
        if ch.is_ascii_alphabetic() || crate::mathdoc::is_greek_char(ch) {
            return ch.to_string();
        }
    }
    let safe = name.replace('_', "\\_");
    format!("\\mathrm{{{safe}}}")
}

fn escape_plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\backslash "),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '%' => out.push_str("\\%"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '~' => out.push_str("\\sim "),
            _ => out.push(ch),
        }
    }
    out
}

/// Best-effort translation of a Maple-formatted text result into LaTeX.
/// Used for bigfloat output, non-Term results and session messages.
pub fn text_to_latex(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if !trimmed.is_ascii() {
        return format!("\\text{{{}}}", escape_plain(trimmed));
    }

    // Top-level rational such as `1/3` or `-5/7`.
    if let Some((num, den)) = trimmed.split_once('/') {
        let numerator_ok = !num.is_empty()
            && !num.contains(['+', '*', '(', ')', '^', '/'])
            && num.chars().skip(1).all(|c| c.is_ascii_digit())
            && num.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '-');
        if numerator_ok && !den.is_empty() && den.chars().all(|c| c.is_ascii_digit()) {
            if let Some(abs_num) = num.strip_prefix('-') {
                return format!("-\\frac{{{abs_num}}}{{{den}}}");
            }
            return format!("\\frac{{{num}}}{{{den}}}");
        }
    }

    let mut out = String::new();
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let rest = &trimmed[i..];
        if rest.starts_with(":=") {
            out.push_str(" := ");
            i += 2;
            continue;
        }
        if rest.starts_with("<=") || rest.starts_with("<>") {
            out.push_str(if rest.starts_with("<=") { " \\le " } else { " \\ne " });
            i += 2;
            continue;
        }
        if rest.starts_with(">=") {
            out.push_str(" \\ge ");
            i += 2;
            continue;
        }
        if rest.starts_with("sqrt(") {
            let (inner, len) = balanced_parentheses(&trimmed[i + 5..]);
            out.push_str(&format!("\\sqrt{{{}}}", text_to_latex(inner)));
            i += 5 + len;
            continue;
        }
        if let Some((func, _)) = FUNCTIONS
            .iter()
            .find(|(name, _)| rest.starts_with(*name) && rest.as_bytes().get(name.len()) == Some(&b'('))
        {
            let start = i + func.len() + 1;
            let (inner, len) = balanced_parentheses(&trimmed[start..]);
            if let Some(rendered) = wrap_function_latex(func, &text_to_latex(inner)) {
                out.push_str(&rendered);
            }
            i = start + len;
            continue;
        }
        if rest.starts_with('^') {
            let (inner, len) = balanced_group(&trimmed[i + 1..]);
            out.push_str(&format!("^{{{}}}", text_to_latex(inner)));
            i += 1 + len;
            continue;
        }
        let ch = rest.chars().next().unwrap_or_default();
        match ch {
            '*' => out.push_str(" \\cdot "),
            'p' if rest.starts_with("pi")
                && !rest[2..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') =>
            {
                out.push_str("\\pi");
                i += 2;
                continue;
            }
            'I' if !rest[1..].starts_with(|c: char| c.is_ascii_alphanumeric()) => out.push('i'),
            _ => out.push_str(&escape_plain(&ch.to_string())),
        }
        i += ch.len_utf8();
    }

    let result = scientific_to_latex(&out);
    // If translation produced nothing usable, keep the original text as \mathrm.
    if result.contains('\\') || result.chars().any(|c| c.is_ascii_digit()) {
        result
    } else {
        format!("\\mathrm{{{}}}", escape_plain(trimmed))
    }
}

fn balanced_parentheses(s: &str) -> (&str, usize) {
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return (&s[..idx], idx);
                }
                depth -= 1;
                if depth == 0 {
                    return (&s[..idx + 1], idx + 1);
                }
            }
            _ => {}
        }
    }
    (s, s.len())
}

fn balanced_group(s: &str) -> (&str, usize) {
    let mut chars = s.chars();
    match chars.next() {
        Some('(') => {
            let (inner, len) = balanced_parentheses(s);
            (&inner[1..inner.len().saturating_sub(1)], 1 + len)
        }
        Some('{') => {
            let mut depth = 1usize;
            for (idx, ch) in s.char_indices().skip(1) {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            return (&s[1..idx], idx + 1);
                        }
                    }
                    _ => {}
                }
            }
            (&s[1..], s.len())
        }
        _ => {
            let end = s
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
                .unwrap_or(s.len());
            (&s[..end], end)
        }
    }
}

fn precedence_of(term: &Term) -> u8 {
    if let Some(content) = expand::expanded(term) {
        return precedence_of(content);
    }
    if let Some(content) = collect::collected(term) {
        return precedence_of(content);
    }
    if let Some(content) = simplify_options::held(term) {
        return precedence_of(content);
    }
    match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => PREC_ADD,
        Term::Op(OpKind::Mul | OpKind::Div | OpKind::Mod, _) => PREC_MUL,
        Term::Op(OpKind::Neg, _) => PREC_NEG,
        Term::Op(OpKind::Pow, _) => PREC_POW,
        Term::Call(name, args)
            if args.len() == 2
                && matches!(
                    name.as_str(),
                    "eq" | "lt" | "gt" | "le" | "ge" | "ne" | ".." | "and" | "or" | "assuming"
                ) =>
        {
            PREC_EQ
        }
        _ => PREC_ATOM,
    }
}

const PREC_EQ: u8 = 3;
const PREC_ADD: u8 = 5;
const PREC_MUL: u8 = 6;
const PREC_NEG: u8 = 7;
const PREC_POW: u8 = 8;
const PREC_ATOM: u8 = 9;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Session, eval_rich_on_big_stack};

    fn eval(src: &str) -> String {
        let (session, result) = eval_rich_on_big_stack(Session::new(), src.to_owned());
        let _ = session;
        result.expect("evaluates").remove(0).latex
    }

    #[test]
    fn exact_rational_and_power() {
        assert_eq!(eval("1/3 + 1/6"), "\\frac{1}{2}");
        assert_eq!(eval("x^2 + 2*x + 1"), "x^{2}+2 \\cdot x+1");
        assert_eq!(eval("(x+y)^2"), "\\left(x+y\\right)^{2}");
    }

    #[test]
    fn functions_and_radicals() {
        assert_eq!(eval("sqrt(2)"), "\\sqrt{2}");
        // Pure numeric constants collapse to floats like Maple `evalf`.
        assert_eq!(eval("pi/6"), "0.5235987756");
        assert_eq!(term_to_latex(&Term::Const("pi"), 10), "\\pi");
        assert_eq!(eval("sin(x)"), "\\sin\\left(x\\right)");
        assert_eq!(eval("1/2 + sqrt(3)"), "\\frac{1}{2}+\\sqrt{3}");
    }

    #[test]
    fn text_fallback() {
        assert_eq!(text_to_latex("3.14159"), "3.14159");
        assert_eq!(text_to_latex("1.23e-4"), "1.23\\times 10^{-4}");
        assert_eq!(text_to_latex("-1/3"), "-\\frac{1}{3}");
    }
}
