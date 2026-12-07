//! Turning values and terms back into text.
//!
//! [`format_value`] prints a [`Value`] the way Maple does: exact rationals in
//! full (`1/3`, `20!`), integers without a decimal point, and floats with the
//! requested number of significant digits.
//!
//! [`render`] is the symbolic side. [`raw_render`] walks a term structurally
//! while [`render_at`] adds the parentheses that precedence requires, so output
//! always re-parses to the same expression (`(-a)^2`, `a^(-b)`, `a^(1/2)`).
//! A factor that is itself a sum is simplified first (`sqrt(a)+3`).

use crate::dag::symbol::OpKind;

use crate::symbolic::collect;
use crate::symbolic::calculus;
use crate::symbolic::expand;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::simplify::{simplify, simplify_expanded};
use crate::symbolic::value::{Algebraic, Rat, Value};

/// Binding power of `expr assuming cond`.
pub const PREC_ASSUMING: u8 = 0;
/// Binding power of `or`.
pub const PREC_OR: u8 = 1;
/// Binding power of `and`.
pub const PREC_AND: u8 = 2;
/// Binding power of the equation operator `=`.
pub const PREC_EQ: u8 = 3;
/// Binding power of the relational operators and `::`.
pub const PREC_REL: u8 = 4;
/// Binding power of `+` and `-`.
pub const PREC_ADD: u8 = 5;
/// Binding power of `*`, `/` and `mod`.
pub const PREC_MUL: u8 = 6;
/// Binding power of unary `-`.
pub const PREC_NEG: u8 = 7;
/// Binding power of `^`.
pub const PREC_POW: u8 = 8;
/// Binding power of anything needing no parentheses as a factor.
pub const PREC_ATOM: u8 = 9;

/// How tightly `term` binds, which decides whether it needs parentheses.
pub fn precedence_of(term: &Term) -> u8 {
    // A marker stands for the sum it expanded to, so it binds like that sum.
    if let Some(content) = expand::expanded(term) {
        return precedence_of(content);
    }
    // A collected marker binds like the collected sum it stands for.
    if let Some(content) = collect::collected(term) {
        return precedence_of(content);
    }
    // A held exact answer binds like the expression it protects.
    if let Some(content) = crate::symbolic::simplify_options::held(term) {
        return precedence_of(content);
    }
    match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => PREC_ADD,
        Term::Op(OpKind::Mul | OpKind::Div | OpKind::Mod, _) => PREC_MUL,
        Term::Op(OpKind::Neg, _) => PREC_NEG,
        // A negative integer power prints as a reciprocal (`1/x`), which binds
        // like a product rather than like `^`.
        Term::Op(OpKind::Pow, _) if reciprocal_power(term).is_some() => PREC_MUL,
        Term::Op(OpKind::Pow, _) => PREC_POW,
        // `mod` reaches us as a function call but prints as an infix word
        // operator.
        Term::Call(name, args) if name == "mod" && args.len() == 2 => PREC_MUL,
        // A `modp1` object prints as its polynomial in an atom position; the
        // infix it might print as is already handled inside the marker.
        Term::Call(name, args) if name == "__modp1" && args.len() == 3 => PREC_ATOM,
        Term::Call(name, args) if name == "__rand_generator" && args.len() == 2 => PREC_ATOM,
        Term::Call(name, args) if name == "__modp2_plain" && args.len() == 4 => PREC_ADD,
        // Truncated power series render as a sum with a trailing order term.
        Term::Call(name, args) if name == "__tpsform" && args.len() == 3 => PREC_ADD,
        // Formal power-series objects render opaquely as atoms.
        Term::Call(name, args) if name == "__powseries" && args.len() == 3 => PREC_ATOM,
        // An expression sequence is a list of operands, not a factor.
        Term::Call(name, _) if name == "exprseq" => PREC_ATOM,
        // `=` is an infix function node, and it binds looser than anything.
        Term::Call(name, args) if name == "eq" && args.len() == 2 => PREC_EQ,
        // A range `a..b` also prints infix.
        Term::Call(name, args) if name == ".." && args.len() == 2 => PREC_EQ,
        // Relational operators and type assertions print infix as well.
        Term::Call(name, args)
            if args.len() == 2
                && matches!(name.as_str(), "lt" | "gt" | "le" | "ge" | "ne" | "::") =>
        {
            PREC_REL
        }
        // The word connectives print infix, loosest first.
        Term::Call(name, args) if name == "and" && args.len() == 2 => PREC_AND,
        Term::Call(name, args) if name == "or" && args.len() == 2 => PREC_OR,
        // `expr assuming cond` is a low-precedence suffix operator.
        Term::Call(name, args) if name == "assuming" && args.len() == 2 => PREC_ASSUMING,
        _ => PREC_ATOM,
    }
}

/// A power with an exact negative integer exponent, as its base and the
/// positive exponent Maple puts in the denominator: `x^(-2)` gives `(x, 2)`.
///
/// Symbolic exponents such as `a^(-b)` and fractional ones such as `x^(-1/2)`
/// keep their original shape.
pub fn reciprocal_power(term: &Term) -> Option<(&Term, i128)> {
    let Term::Op(OpKind::Pow, args) = term else {
        return None;
    };
    let (Some(base), Some(exponent)) = (args.first(), args.get(1)) else {
        return None;
    };
    // The parser keeps `-1` as `Neg(1)`, so collapse the exponent before
    // reading it.
    let Ok(Some(Value::Exact(r))) = collapse(exponent) else {
        return None;
    };
    if r.den != 1 || r.num >= 0 {
        return None;
    }
    Some((base, -r.num))
}

/// `base^exponent` as the denominator of a reciprocal, with `exponent`
/// positive.
///
/// Anything looser than an atom is bracketed, so `1/(a+b)` and `1/(x*y)` keep
/// their whole denominator together.
pub fn positive_power_text(base: &Term, exponent: i128, digits: usize) -> String {
    if exponent == 1 {
        return raw_at(base, PREC_POW, digits);
    }
    format!("{}^{}", raw_at(base, PREC_POW + 1, digits), exponent)
}

/// Prints a symbolic expression, simplifying it first: like terms collected,
/// numeric factors folded, common factors extracted.
///
/// `a+2*a` becomes `3*a` and `(a+b)+2*(a+b)` becomes `3*(a+b)`.
pub fn render(term: &Term, digits: usize) -> String {
    render_at(term, 0, digits)
}

/// Renders `term` and parenthesises it when it binds looser than
/// `min_prec`, so the output always re-parses to the same expression.
pub fn render_at(term: &Term, min_prec: u8, digits: usize) -> String {
    if let Some((variable, order, coeffs)) = crate::packages::powseries::decode_tpsform(term) {
        let text = crate::packages::powseries::render_tpsform(variable, order, coeffs, digits);
        return if precedence_of(term) < min_prec {
            format!("({text})")
        } else {
            text
        };
    }
    let text = simplify(term, digits);
    if precedence_of(term) < min_prec {
        format!("({text})")
    } else {
        text
    }
}

/// A factor of a product: simplified when it is a sum, parenthesised when it
/// binds looser than `*`. Never re-simplifies the whole product, so printing
/// cannot recurse into itself.
pub fn factor_text(term: &Term, digits: usize) -> String {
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

/// A `rand` bound keeps its decimal point, the way Maple prints a float range.
fn generator_bound(term: &Term, digits: usize) -> String {
    if let Term::Num(Value::Float(value)) = term
        && value.is_finite()
        && value.fract() == 0.0
    {
        return format!("{value:.1}");
    }
    raw_render(term, digits)
}

/// Prints an `fsolve` float with the requested significant digits. Ordinary
/// `fsolve` answers keep ten digits (and a trailing zero such as
/// `-6.017327250`); the all-complex polynomial form and procedure systems ask
/// for more through the marker's optional second argument.
fn fsolve_float_text(value: f64, significant: usize) -> String {
    if !value.is_finite() {
        return format_float(value, significant);
    }
    if value == 0.0 {
        return "0.".to_owned();
    }
    let significant = significant.clamp(1, 30);
    let exponent = value.abs().log10().floor() as i32;
    let decimals = (significant as i32 - 1 - exponent).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if decimals == 0 || !text.contains('.') {
        return text;
    }
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    let digits = trimmed
        .chars()
        .filter(|c| c.is_ascii_digit())
        .skip_while(|c| *c == '0')
        .count();
    // Maple keeps one trailing zero when it is the only padding needed to
    // reach the requested precision (`-6.017327250`), but prints `0.1`
    // rather than `0.1000000000`.
    if digits + 1 == significant {
        format!("{trimmed}0")
    } else {
        trimmed.to_owned()
    }
}

/// Reads either a raw float or the `fsolve` float marker.
fn fsolve_float_value(term: &Term) -> Option<f64> {
    match term {
        Term::Num(Value::Float(value)) => Some(*value),
        Term::Call(name, args) if name == "__fsolve_float" => match args.first()? {
            Term::Num(Value::Float(value)) => Some(*value),
            _ => None,
        },
        _ => None,
    }
}

/// The digit count carried by an `fsolve` float marker.
fn fsolve_float_digits(term: &Term) -> usize {
    if let Term::Call(name, args) = term
        && name == "__fsolve_float"
        && let Some(Term::Num(Value::Exact(rational))) = args.get(1)
        && rational.den == 1
        && rational.num > 0
    {
        return usize::try_from(rational.num).unwrap_or(10);
    }
    10
}

fn fsolve_component_text(term: &Term, _digits: usize) -> Option<String> {
    let value = fsolve_float_value(term)?;
    Some(fsolve_float_text(value, fsolve_float_digits(term)))
}

/// Structural printer for an already normalised term.
pub fn raw_render(term: &Term, digits: usize) -> String {
    // A `alias(name = value)` binding keeps its short name on the way out.
    if let Some(name) = calculus::alias_display(term) {
        return name;
    }
    // A marker prints as the sum it stands for, with nothing factored out.
    if let Some(content) = expand::expanded(term) {
        return simplify_expanded(content, digits);
    }
    // A collected marker prints structurally, so `(a+1)*x` stays factored.
    if let Some(content) = collect::collected(term) {
        return raw_render(content, digits);
    }
    // An absolute factorization keeps the factor order `evala` chose.
    if let Some(content) = crate::symbolic::absolute_factor::inert(term) {
        return crate::symbolic::absolute_factor::render_marked(content, digits);
    }
    // A held exact answer prints as the expression it protects.
    if let Some(content) = crate::symbolic::simplify_options::held(term) {
        return raw_render(content, digits);
    }
    match term {
        Term::Num(value) => format_value(value, digits),
        Term::Const(name) => (*name).to_owned(),
        Term::Var(name) => name.clone(),
        Term::Call(name, args) => {
            // A `Statistics` distribution object prints as the constructor the
            // user wrote (`Normal(0, 1)`), not as its internal marker.
            if name == "__distribution" && !args.is_empty() {
                let head = raw_at(&args[0], 0, digits);
                let parameters = args[1..]
                    .iter()
                    .map(|argument| raw_at(argument, 0, digits))
                    .collect::<Vec<_>>()
                    .join(", ");
                return format!("{head}({parameters})");
            }
            // A `modp1` object prints as its reduced polynomial.
            if name == "__modp1" && args.len() == 3 {
                return render(&args[0], digits);
            }
            // A generator returned by `rand(a..b)` prints as its definition.
            if name == "__rand_generator" && args.len() == 2 {
                return format!(
                    "rand({}..{})",
                    generator_bound(&args[0], digits),
                    generator_bound(&args[1], digits)
                );
            }
            // A `modp2` object keeps Maple's visible `mod n` suffix.
            if name == "__modp2" && args.len() == 4 {
                return format!(
                    "{} mod {}",
                    raw_render(&args[0], digits),
                    raw_render(&args[1], digits)
                );
            }
            // `ConvertOut` and friends return a plain polynomial whose bivariate
            // term order must survive the printer.
            if name == "__modp2_plain" && args.len() == 4 {
                return raw_render(&args[0], digits);
            }
            if let Some((variable, order, coeffs)) = crate::packages::powseries::decode_tpsform(term) {
                return crate::packages::powseries::render_tpsform(variable, order, coeffs, digits);
            }
            if name == "__powseries" && args.len() == 3 {
                if let [Term::Var(kind), poly, var] = args.as_slice() {
                    let inner = [poly, var]
                        .iter()
                        .map(|arg| raw_at(arg, 0, digits))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return format!("{kind}({inner})");
                }
            }
            // Maple's expression sequence prints comma-separated.
            if name == "exprseq" {
                return args
                    .iter()
                    .map(|argument| raw_at(argument, 0, digits))
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            // `fsolve` keeps Maple's `0.` spelling for a zero float root.
            if name == "__fsolve_zero" {
                return "0.".to_owned();
            }
            // Other `fsolve` floats keep ten significant digits even when the
            // shortest `f64` spelling would drop a trailing zero. The optional
            // second argument asks for the longer spelling used by Maple's
            // all-complex polynomial answers and procedure systems.
            if name == "__fsolve_float" && (args.len() == 1 || args.len() == 2) {
                return fsolve_component_text(term, digits)
                    .unwrap_or_else(|| raw_at(&args[0], 0, digits));
            }
            // An arbitrarily precise `fsolve` root is already formatted by the
            // decimal evaluator; print it verbatim.
            if name == "__fsolve_decimal" && let [Term::Var(text)] = args.as_slice() {
                return text.clone();
            }
            // A complex root from `fsolve(..., complex)` uses Maple's spacing
            // and omits the multiplication star before `I`.
            if name == "__fsolve_complex" && args.len() == 2 {
                let (Some(im), Some(re_text)) = (
                    fsolve_float_value(&args[1]),
                    fsolve_component_text(&args[0], digits),
                ) else {
                    return raw_at(term, 0, digits);
                };
                let im_text = fsolve_float_text(im.abs(), fsolve_float_digits(&args[1]));
                return if im < 0.0 {
                    format!("{re_text} - {im_text} I")
                } else {
                    format!("{re_text} + {im_text} I")
                };
            }
            // An unevaluated name keeps its quotes so it reads back as itself.
            if name == "uneval" && args.len() == 1 && matches!(args.first(), Some(Term::Var(_))) {
                return format!("'{}'", raw_at(&args[0], PREC_ATOM, digits));
            }
            // A quoted call whose `evalf` hook was not installed still reads
            // back the way the user wrote it: `'f'(x)`.
            if name == "__quoted_call"
                && let Some((Term::Var(function), arguments)) = args.split_first()
            {
                let inner = arguments
                    .iter()
                    .map(|argument| raw_at(argument, 0, digits))
                    .collect::<Vec<_>>()
                    .join(", ");
                return format!("'{function}'({inner})");
            }
            // A string literal prints the way it was typed.
            if name == "__string" && let [Term::Var(text)] = args.as_slice() {
                return format!("\"{text}\"");
            }
            // A numerical derivative keeps the user's spelling when it cannot
            // be evaluated (for example when a point is still symbolic).
            if name == "__fdiff"
                && let Some(Term::Call(list_name, written)) = args.last()
                && list_name == "list"
            {
                let inner = written
                    .iter()
                    .map(|arg| raw_at(arg, 0, digits))
                    .collect::<Vec<_>>()
                    .join(", ");
                return format!("fdiff({inner})");
            }
            // An `fsolve` assignment keeps Maple's spaces around `=`.
            if name == "__fsolve_eq" && args.len() == 2 {
                return format!(
                    "{} = {}",
                    raw_at(&args[0], PREC_EQ + 1, digits),
                    raw_at(&args[1], PREC_EQ + 1, digits)
                );
            }
            // A range reads as an infix `..` operator.
            if name == ".." && args.len() == 2 {
                format!(
                    "{}..{}",
                    raw_at(&args[0], PREC_EQ + 1, digits),
                    raw_at(&args[1], PREC_EQ + 1, digits)
                )
            } else if name == "eq" && args.len() == 2 {
                format!(
                    "{}={}",
                    raw_at(&args[0], PREC_EQ + 1, digits),
                    raw_at(&args[1], PREC_EQ + 1, digits)
                )
            } else if matches!(name.as_str(), "lt" | "gt" | "le" | "ge" | "ne") && args.len() == 2 {
                let symbol = match name.as_str() {
                    "lt" => "<",
                    "gt" => ">",
                    "le" => "<=",
                    "ge" => ">=",
                    _ => "<>",
                };
                format!(
                    "{}{}{}",
                    raw_at(&args[0], PREC_ADD, digits),
                    symbol,
                    raw_at(&args[1], PREC_ADD, digits)
                )
            } else if name == "::" && args.len() == 2 {
                format!(
                    "{}::{}",
                    raw_at(&args[0], PREC_ADD, digits),
                    raw_at(&args[1], PREC_ADD, digits)
                )
            } else if name == "assuming" && args.len() == 2 {
                format!(
                    "{} assuming {}",
                    raw_at(&args[0], PREC_ASSUMING + 1, digits),
                    raw_at(&args[1], PREC_ASSUMING + 1, digits)
                )
            } else if matches!(name.as_str(), "and" | "or") && args.len() == 2 {
                // Both are left-associative, so a nested right operand needs
                // parentheses to keep the same grouping.
                let (prec, word) = if name == "and" {
                    (PREC_AND, "and")
                } else {
                    (PREC_OR, "or")
                };
                format!(
                    "{} {word} {}",
                    raw_at(&args[0], prec, digits),
                    raw_at(&args[1], prec + 1, digits)
                )
            } else if (name == "assume" || name == "forget") && !args.is_empty() {
                // The conditions are whole relations, so they need the loosest
                // binding rather than the usual argument precedence.
                let parts: Vec<String> = args.iter().map(|arg| raw_at(arg, 0, digits)).collect();
                format!("{name}({})", parts.join(", "))
            } else if name == "mod" && args.len() == 2 {
                format!(
                    "{} mod {}",
                    factor_text(&args[0], digits),
                    factor_text(&args[1], digits)
                )
            } else if (name == "fact" || name == "factorial") && args.len() == 1 {
                // `a!` reads better than `fact(a)`, and `a!` re-parses as itself.
                // The argument must be a single unit: `5*x!` is `5*(x!)`, so a
                // product such as `(5*x)!` needs brackets.
                format!("{}!", raw_at(&args[0], PREC_MUL + 1, digits))
            } else if name == "log" && args.len() == 1 {
                format!("ln({})", raw_at(&args[0], PREC_ADD, digits))
            } else if (name == "log" || name == "Log") && args.len() == 2 {
                // The two-argument form is Maple's subscripted logarithm. The
                // symbolic layer spells it `log`, while Rubi spells it `Log`.
                format!(
                    "log[{}]({})",
                    raw_at(&args[0], PREC_ADD, digits),
                    raw_at(&args[1], PREC_ADD, digits)
                )
            } else if name == "ArcTan" && args.len() == 2 {
                format!(
                    "arctan({},{})",
                    raw_at(&args[0], PREC_ADD, digits),
                    raw_at(&args[1], PREC_ADD, digits)
                )
            } else if name == "AppellF1" && args.len() == 5 {
                format!(
                    "AppellF1({})",
                    args.iter()
                        .map(|a| raw_at(a, PREC_ADD, digits))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            } else if name == "Hypergeometric2F1" && args.len() == 4 {
                format!(
                    "Hypergeometric2F1({})",
                    args.iter()
                        .map(|a| raw_at(a, PREC_ADD, digits))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            } else if name == "surd" && args.len() == 2 {
                // Maple prints an unevaluated `surd` with root notation, and
                // uses the shorter `sqrt` when the degree is two.
                if args[1] == Term::Num(Value::from_int(2)) {
                    format!("sqrt({})", raw_at(&args[0], PREC_ADD, digits))
                } else {
                    format!(
                        "root({}, {})",
                        raw_at(&args[0], PREC_ADD, digits),
                        raw_at(&args[1], PREC_ADD, digits)
                    )
                }
            } else if name == "set" {
                // `solve` reports two roots as a set, the way Maple does.
                let parts: Vec<String> = args.iter().map(|arg| raw_at(arg, 0, digits)).collect();
                format!("{{{}}}", parts.join(", "))
            } else if name == "list" {
                // `NullSpace` and `Eigenvectors` answer with a list.
                let parts: Vec<String> = args.iter().map(|arg| raw_at(arg, 0, digits)).collect();
                format!("[{}]", parts.join(", "))
            } else if name == "RootOf" && args.len() == 2 {
                // `RootOf(expr, x)` — an implicit root representation.
                format!(
                    "RootOf({}, {})",
                    raw_at(&args[0], 0, digits),
                    raw_at(&args[1], PREC_ADD, digits)
                )
            } else if name == "$" && args.len() == 2 {
                // `$` is Maple's repetition operator: `x$2`.
                format!(
                    "{}${}",
                    raw_at(&args[0], 0, digits),
                    raw_at(&args[1], 0, digits)
                )
            } else if name == "fsolve" {
                // An unevaluated `fsolve` reads back exactly as written; an
                // equation argument must not gain parentheses.
                let parts: Vec<String> = args
                    .iter()
                    .map(|arg| raw_at(arg, 0, digits))
                    .collect();
                format!("fsolve({})", parts.join(", "))
            } else {
                // Function arguments need no parentheses around a sum: `f(a+b)`
                // is unambiguous, and Maple prints it that way.
                let parts: Vec<String> = args
                    .iter()
                    .map(|arg| raw_at(arg, PREC_ADD, digits))
                    .collect();
                format!("{name}({})", parts.join(", "))
            }
        }
        Term::Op(op, args) => {
            let first = args.first();
            let second = args.get(1);
            let left = |prec: u8, d: usize| first.map_or_else(String::new, |t| raw_at(t, prec, d));
            let right =
                |prec: u8, d: usize| second.map_or_else(String::new, |t| raw_at(t, prec, d));
            match op {
                OpKind::Add => {
                    format!("{}+{}", left(PREC_ADD, digits), right(PREC_ADD + 1, digits))
                }
                OpKind::Sub => format!(
                    "{}-{}",
                    left(PREC_ADD + 1, digits),
                    right(PREC_ADD + 1, digits)
                ),
                OpKind::Mul => {
                    let mut out = String::new();
                    for (i, arg) in args.iter().enumerate() {
                        if i > 0 {
                            out.push('*');
                        }
                        let prec = if i == 0 { PREC_MUL } else { PREC_MUL + 1 };
                        out.push_str(&raw_at(arg, prec, digits));
                    }
                    out
                }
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
                    // Maple writes a negative integer power as a reciprocal:
                    // `x^(-2)` is `1/x^2`.
                    if let Some((base, exponent)) = reciprocal_power(term) {
                        return format!("1/{}", positive_power_text(base, exponent, digits));
                    }
                    // A fractional exponent needs its own brackets: `a^1/2`
                    // would otherwise read as `(a^1)/2`.
                    let exponent = match second {
                        Some(Term::Num(Value::Exact(r))) if r.den != 1 => {
                            format!("({})", format_value(&Value::Exact(*r), digits))
                        }
                        Some(term) => raw_at(term, PREC_POW, digits),
                        None => String::new(),
                    };
                    // A negative literal base needs brackets too: `-1^k`
                    // would read as `-(1^k)`, while Maple means `(-1)^k`.
                    let base = match first {
                        Some(term) if is_negative_number(term) => {
                            format!("({})", raw_render(term, digits))
                        }
                        // Maple brackets a functional base in a power:
                        // `(sqrt(2))^5`, not `sqrt(2)^5`.
                        Some(term @ Term::Call(name, _)) if name == "sqrt" => {
                            format!("({})", raw_render(term, digits))
                        }
                        _ => left(PREC_POW + 1, digits),
                    };
                    format!("{base}^{exponent}")
                }
                OpKind::Neg => format!("-{}", left(PREC_NEG, digits)),
            }
        }
    }
}

/// Whether `term` is a negative real literal, which must be bracketed when it
/// is the base of a power (`(-1)^k`, not `-1^k`).
fn is_negative_number(term: &Term) -> bool {
    match term {
        Term::Num(value) => !value.is_complex() && value.to_f64() < 0.0,
        _ => false,
    }
}

/// Structural printer plus the parentheses `min_prec` asks for.
pub fn raw_at(term: &Term, min_prec: u8, digits: usize) -> String {
    let text = raw_render(term, digits);
    if precedence_of(term) < min_prec {
        format!("({text})")
    } else {
        text
    }
}

/// Simplifies any term into its shortest infix form.

/// Formats a result the way Maple prints it.
///
/// Exact rationals keep their exact form (`1/3`, `1024`, `20!` in full);
/// floating-point results print with `digits` significant digits, exact
/// integers without a decimal point, and switch to scientific notation outside
/// `1e-9 ..= 1e15`.
pub fn format_value(value: &Value, digits: usize) -> String {
    match value {
        Value::Exact(r) => return rat_text(*r),
        Value::Radical(a) => return algebraic_text(*a),
        Value::Complex(re, im) => return complex_text(*re, *im),
        Value::FloatComplex(re, im) => {
            return float_complex_text(*re, *im, digits)
                .unwrap_or_else(|| format_float(*re, digits));
        }
        Value::Float(_) => {}
    }

    format_float(value.to_f64(), digits)
}

/// A rational exactly as Maple writes it: `1024`, `-1/3`.
fn rat_text(r: Rat) -> String {
    if r.den == 1 {
        r.num.to_string()
    } else {
        format!("{}/{}", r.num, r.den)
    }
}

/// `rational + coeff*√radicand` in Maple's order: `sqrt(2)`, `1+2*sqrt(3)`,
/// `2-sqrt(2)`, `sqrt(2)/2`.
fn algebraic_text(a: Algebraic) -> String {
    let rational = a.rational_part();
    let surd = a.surd_coefficient();
    let radicand = a.radicand();
    if surd.num == 0 || radicand <= 1 {
        return rat_text(rational);
    }

    let magnitude = surd.num.unsigned_abs() as i128;
    let coefficient = if magnitude == 1 && surd.den == 1 {
        String::new()
    } else if surd.den == 1 {
        format!("{magnitude}*")
    } else {
        format!("{magnitude}/{}*", surd.den)
    };
    // `sqrt(2)/2` reads better than `(1/2)*sqrt(2)`.
    let radical = if surd.den == 1 {
        format!("{coefficient}sqrt({radicand})")
    } else if magnitude == 1 {
        format!("sqrt({radicand})/{}", surd.den)
    } else {
        format!("{magnitude}*sqrt({radicand})/{}", surd.den)
    };

    // The sign of the surd is independent of the rational part: `-1+sqrt(2)`
    // and `1-sqrt(2)` are different numbers and must render differently.
    if rational.num == 0 {
        if surd.num < 0 {
            format!("-{radical}")
        } else {
            radical
        }
    } else if surd.num < 0 {
        format!("{}-{radical}", rat_text(rational))
    } else {
        format!("{}+{radical}", rat_text(rational))
    }
}

/// The imaginary unit in Maple's spelling: `2*I`, `2*I*sqrt(2)`, `-I`.
fn imaginary_unit_text(im: Algebraic) -> String {
    let surd = im.surd_coefficient();
    let sign = |negative: bool| if negative { "-" } else { "" };
    if surd.num != 0 && im.radicand() > 1 {
        let magnitude = surd.num.unsigned_abs() as i128;
        let lead = sign(surd.num < 0);
        return match (magnitude == 1 && surd.den == 1, surd.den == 1) {
            (true, _) => format!("{lead}I*sqrt({})", im.radicand()),
            (_, true) => format!("{lead}{magnitude}*I*sqrt({})", im.radicand()),
            _ => format!(
                "{lead}({}/{})*I*sqrt({})",
                magnitude,
                surd.den,
                im.radicand()
            ),
        };
    }
    if im.is_rational() && im.radicand() <= 1 {
        let rational = im.rational_part();
        let lead = sign(rational.num < 0);
        let magnitude = rational.num.unsigned_abs() as i128;
        return match (magnitude == 1 && rational.den == 1, rational.den == 1) {
            (true, _) => format!("{lead}I"),
            (_, true) => format!("{lead}{magnitude}*I"),
            _ => format!("({})*I", rat_text(rational)),
        };
    }
    format!("({})*I", algebraic_text(im))
}

/// `re + im*I`, dropping whichever part is zero the way Maple does.
fn complex_text(re: Algebraic, im: Algebraic) -> String {
    if im.is_zero() {
        return algebraic_text(re);
    }
    if re.is_zero() {
        return imaginary_unit_text(im);
    }
    format!("{}{}", algebraic_text(re), signed_imaginary(im))
}

/// The same imaginary part with its sign already attached.
fn signed_imaginary(im: Algebraic) -> String {
    let text = imaginary_unit_text(im);
    if text.starts_with('-') {
        text
    } else {
        format!("+{text}")
    }
}

/// An inexact complex value, or `None` when the imaginary part rounds away.
fn float_complex_text(re: f64, im: f64, digits: usize) -> Option<String> {
    if im == 0.0 {
        return None;
    }
    // Match the exact spelling: `1*I` reads as `I`, and a float coefficient
    // never needs the parentheses that an exact rational one does.
    let im_text = format_float(im, digits);
    let imaginary = match im_text.as_str() {
        "1" => "I".to_owned(),
        "-1" => "-I".to_owned(),
        _ => format!("{im_text}*I"),
    };
    if re == 0.0 {
        return Some(imaginary);
    }
    let re_text = format_float(re, digits);
    Some(if imaginary.starts_with('-') {
        format!("{re_text}{imaginary}")
    } else {
        format!("{re_text}+{imaginary}")
    })
}

/// Floats with the requested number of significant digits, exact integers
/// without a decimal point, and scientific notation outside `1e-9 ..= 1e15`.
fn format_float(v: f64, digits: usize) -> String {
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
