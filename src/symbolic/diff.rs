//! Maple's `diff`: symbolic differentiation.
//!
//! `diff(f, x)` differentiates `f` with respect to `x`, and a further variable
//! argument differentiates the answer again (`diff(f, x, y)` is the mixed
//! partial). Every variable argument has to be a plain name, and a function
//! the rules here do not cover leaves the call as it was read.
//!
//! The rules are the usual chain, product, quotient and power rules plus a
//! table of the built-in functions. The answer follows Maple in staying
//! unfolded — `diff(sin(x)*cos(x), x)` keeps both terms rather than becoming
//! `sin(2*x)`. Quotients go through [`normal`], which is how Maple displays
//! them (`diff(a/x^2, x)` -> `(-2*a)/x^3`); everything else only has its
//! constants folded.

use crate::dag::symbol::OpKind;
use crate::symbolic::normal::normal;
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::{Value, power_checked};

/// `diff(f, x[, y, ...])` — the derivative of `f`, taken once per variable
/// argument from left to right. `None` on a shape no rule applies to, so the
/// call is handed back as it was read.
pub fn diff(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    let mut names = Vec::with_capacity(children.len() - 1);
    for argument in &children[1..] {
        let Term::Var(name) = argument else {
            return None;
        };
        names.push(name.as_str());
    }
    let mut current = children[0].clone();
    for name in names {
        current = derivative(&current, name)?;
    }
    Some(current)
}

/// The derivative of `expr` with respect to `variable`, or `None` when a part
/// of it has no rule — the caller then leaves the whole `diff(...)` unevaluated.
pub(crate) fn derivative(expr: &Term, variable: &str) -> Option<Term> {
    // Anything that does not mention the variable is a constant.
    if !mentions(expr, variable) {
        return Some(zero());
    }
    match expr {
        Term::Num(_) | Term::Const(_) => Some(zero()),
        Term::Var(name) => Some(if name.as_str() == variable {
            one()
        } else {
            zero()
        }),
        Term::Op(op, args) => match op {
            OpKind::Add => Some(add(derivatives(args, variable)?)),
            OpKind::Sub => Some(subtracted(derivatives(args, variable)?)),
            OpKind::Neg => {
                let [argument] = args.as_slice() else {
                    return None;
                };
                Some(negate(derivative(argument, variable)?))
            }
            OpKind::Mul => product_rule(args, variable),
            OpKind::Div => {
                let [numerator, denominator] = args.as_slice() else {
                    return None;
                };
                Some(quotient(
                    numerator,
                    denominator,
                    derivative(numerator, variable)?,
                    derivative(denominator, variable)?,
                ))
            }
            OpKind::Pow => power_rule(expr, args, variable),
            OpKind::Mod => None,
        },
        Term::Call(name, args) => call_rule(name, args, variable),
    }
}

/// Every operand's derivative, or `None` when one of them has no rule.
fn derivatives(args: &[Term], variable: &str) -> Option<Vec<Term>> {
    let mut result = Vec::with_capacity(args.len());
    for arg in args {
        result.push(derivative(arg, variable)?);
    }
    Some(result)
}

/// A difference of derivatives, `d(a-b-c)` = `da - db - dc`.
fn subtracted(terms: Vec<Term>) -> Term {
    let mut terms = terms.into_iter();
    let Some(first) = terms.next() else {
        return zero();
    };
    terms.fold(first, sub)
}

/// The product rule over every factor: the sum of the products in which one
/// factor stands replaced by its own derivative.
fn product_rule(args: &[Term], variable: &str) -> Option<Term> {
    let mut factors = Vec::new();
    for arg in args {
        flatten_product(arg.clone(), &mut factors);
    }
    let mut terms = Vec::with_capacity(factors.len());
    for (index, factor) in factors.iter().enumerate() {
        let changed = derivative(factor, variable)?;
        let mut replaced = factors.clone();
        replaced[index] = changed;
        terms.push(mul(replaced));
    }
    Some(add(terms))
}

/// `d(u/v)` as one reduced fraction — `u'v - uv'` over `v^2`, shown the way
/// Maple leaves a quotient.
fn quotient(numerator: &Term, denominator: &Term, dnum: Term, dden: Term) -> Term {
    let top = sub(
        mul(vec![dnum, denominator.clone()]),
        mul(vec![numerator.clone(), dden]),
    );
    let bottom = pow(denominator.clone(), num(2));
    reduced(div(top, bottom))
}

/// The three power rules: `u^n` with a constant exponent, `a^v` with a
/// constant base, and the general `u^v`.
fn power_rule(expr: &Term, args: &[Term], variable: &str) -> Option<Term> {
    let [base, exponent] = args else {
        return None;
    };
    if !mentions(exponent, variable) {
        // u^n -> n*u^(n-1)*u'
        let dbase = derivative(base, variable)?;
        let lowered = match exponent {
            Term::Num(value) => Term::Num(value.sub(Value::from_int(1))),
            other => sub(other.clone(), one()),
        };
        return Some(mul(vec![
            exponent.clone(),
            pow(base.clone(), lowered),
            dbase,
        ]));
    }
    if !mentions(base, variable) {
        // a^v -> a^v * ln(a) * v'
        let dexp = derivative(exponent, variable)?;
        let logarithm = logarithm(base);
        let powered = Term::Op(OpKind::Pow, vec![base.clone(), exponent.clone()]);
        return Some(mul(vec![powered, logarithm, dexp]));
    }
    // u^v -> u^v * (v' * ln(u) + v * u' / u)
    let dbase = derivative(base, variable)?;
    let dexp = derivative(exponent, variable)?;
    let logarithm = logarithm(base);
    let first = mul(vec![dexp, logarithm]);
    let second = reduced(div(mul(vec![exponent.clone(), dbase]), base.clone()));
    let bracket = add(vec![first, second]);
    Some(mul(vec![expr.clone(), bracket]))
}

/// The chain rule for a function call: the outer derivative times the
/// argument's. `None` when the function has no rule.
fn call_rule(name: &str, args: &[Term], variable: &str) -> Option<Term> {
    match (name, args) {
        (_, [argument]) => {
            let dargument = derivative(argument, variable)?;
            let outer = outer_derivative(name, argument)?;
            Some(mul(vec![outer, dargument]))
        }
        // log[b](u), from a base that does not itself vary.
        ("log", [base, argument]) => {
            if mentions(base, variable) {
                return None;
            }
            let dargument = derivative(argument, variable)?;
            let logarithm = logarithm(base);
            Some(div(dargument, mul(vec![argument.clone(), logarithm])))
        }
        // atan2(y, x) -> (x*y' - y*x') / (x^2 + y^2)
        ("atan2" | "arctan2", [y, x]) => {
            let dy = derivative(y, variable)?;
            let dx = derivative(x, variable)?;
            let top = sub(mul(vec![x.clone(), dy]), mul(vec![y.clone(), dx]));
            let bottom = add(vec![pow(x.clone(), num(2)), pow(y.clone(), num(2))]);
            Some(div(top, bottom))
        }
        // Maple's f(n, x) derivatives: n is a constant order, x the argument.
        (
            "abs" | "sign" | "sgn" | "signum" | "trunc" | "round" | "frac" | "floor" | "ceil",
            [order, u],
        ) => {
            if mentions(order, variable) {
                return None;
            }
            let outer = match name {
                "abs" | "sign" | "sgn" | "signum" => call2("signum", one(), u.clone()),
                _ => zero(),
            };
            Some(mul(vec![outer, derivative(u, variable)?]))
        }
        _ => None,
    }
}

/// The derivative of a one-argument function, expressed in its argument —
/// `d sin(u)/du` is `cos(u)`. `None` for functions without a rule.
fn outer_derivative(name: &str, argument: &Term) -> Option<Term> {
    let u = argument;
    Some(match name {
        "exp" => call("exp", u.clone()),
        "ln" | "log" => div(one(), u.clone()),
        "log10" | "lg" => div(one(), mul(vec![u.clone(), call("ln", num(10))])),
        "log2" => div(one(), mul(vec![u.clone(), call("ln", num(2))])),
        "sqrt" => div(one(), mul(vec![two(), call("sqrt", u.clone())])),
        "sin" | "sine" => call("cos", u.clone()),
        "cos" | "cosine" => negate(call("sin", u.clone())),
        "tan" | "tangent" => pow(call("sec", u.clone()), two()),
        "cot" | "cotangent" => negate(pow(call("csc", u.clone()), two())),
        "sec" | "secant" => mul(vec![call("sec", u.clone()), call("tan", u.clone())]),
        "csc" | "cosecant" => negate(mul(vec![call("csc", u.clone()), call("cot", u.clone())])),
        "sinh" => call("cosh", u.clone()),
        "cosh" => call("sinh", u.clone()),
        "tanh" => pow(call("sech", u.clone()), two()),
        "coth" => negate(pow(call("csch", u.clone()), two())),
        "sech" => negate(mul(vec![call("sech", u.clone()), call("tanh", u.clone())])),
        "csch" => negate(mul(vec![call("csch", u.clone()), call("coth", u.clone())])),
        "asin" | "arcsin" => div(one(), call("sqrt", sub(one(), pow(u.clone(), two())))),
        "acos" | "arccos" => negate(div(one(), call("sqrt", sub(one(), pow(u.clone(), two()))))),
        "atan" | "arctan" | "arccoth" => div(one(), add(vec![one(), pow(u.clone(), two())])),
        "arccot" => negate(div(one(), add(vec![one(), pow(u.clone(), two())]))),
        "arcsec" => div(
            one(),
            mul(vec![
                call("abs", u.clone()),
                call("sqrt", sub(pow(u.clone(), two()), one())),
            ]),
        ),
        "arccsc" => negate(div(
            one(),
            mul(vec![
                call("abs", u.clone()),
                call("sqrt", sub(pow(u.clone(), two()), one())),
            ]),
        )),
        "asinh" | "arcsinh" => div(one(), call("sqrt", add(vec![pow(u.clone(), two()), one()]))),
        "acosh" | "arccosh" => div(one(), call("sqrt", sub(pow(u.clone(), two()), one()))),
        "atanh" | "arctanh" => div(one(), sub(one(), pow(u.clone(), two()))),
        "arcsech" => negate(div(
            one(),
            mul(vec![
                u.clone(),
                call("sqrt", sub(one(), pow(u.clone(), two()))),
            ]),
        )),
        "arccsch" => negate(div(
            one(),
            mul(vec![
                call("abs", u.clone()),
                call("sqrt", add(vec![pow(u.clone(), two()), one()])),
            ]),
        )),
        "abs" => call2("abs", one(), u.clone()),
        "sign" | "sgn" | "signum" => call2("signum", one(), u.clone()),
        "trunc" => call2("trunc", one(), u.clone()),
        "round" => call2("round", one(), u.clone()),
        "frac" => sub(one(), call2("trunc", one(), u.clone())),
        "floor" => call2("floor", one(), u.clone()),
        "ceil" => call2("ceil", one(), u.clone()),
        "erf" => div(
            mul(vec![two(), call("exp", negate(pow(u.clone(), two())))]),
            call("sqrt", Term::Const("pi")),
        ),
        _ => return None,
    })
}

/// `ln` of a base for the power rules: `e` is `1` and `exp(u)` folds back
/// to `u`.
pub(crate) fn logarithm(base: &Term) -> Term {
    match base {
        Term::Const("e") => one(),
        Term::Call(name, args) if name == "exp" && args.len() == 1 => args[0].clone(),
        _ => Term::Call("ln".to_owned(), vec![base.clone()]),
    }
}

/// A quotient the way Maple leaves it: one reduced fraction, unless a call on
/// a composite argument sits inside it, where [`normal`]'s factoring could
/// rewrite that argument.
fn reduced(fraction: Term) -> Term {
    if matches!(fraction, Term::Op(OpKind::Div, _)) && !has_composite_call(&fraction) {
        normal(&fraction)
    } else {
        fraction
    }
}

/// Whether a term holds a function call on a composite argument — the one
/// shape [`normal`] does not leave alone.
fn has_composite_call(term: &Term) -> bool {
    match term {
        Term::Call(_, args) => args
            .iter()
            .any(|arg| !matches!(arg, Term::Var(_) | Term::Num(_) | Term::Const(_))),
        Term::Op(_, args) => args.iter().any(has_composite_call),
        _ => false,
    }
}

/// Whether `term` mentions `variable`.
pub(crate) fn mentions(term: &Term, variable: &str) -> bool {
    match term {
        Term::Var(name) => name.as_str() == variable,
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(|arg| mentions(arg, variable)),
        _ => false,
    }
}

/// Flattens nested products into their factors.
pub(crate) fn flatten_product(term: Term, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Mul, inner) => {
            for factor in inner {
                flatten_product(factor, out);
            }
        }
        other => out.push(other),
    }
}

// ---------------------------------------------------------------------------
// Term construction
// ---------------------------------------------------------------------------

pub(crate) const fn is_zero(term: &Term) -> bool {
    matches!(term, Term::Num(value) if value.is_zero())
}

pub(crate) fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(value) if value.to_f64() == 1.0)
}

const fn zero() -> Term {
    Term::Num(Value::from_int(0))
}

pub(crate) const fn one() -> Term {
    Term::Num(Value::from_int(1))
}

pub(crate) const fn two() -> Term {
    Term::Num(Value::from_int(2))
}

pub(crate) const fn num(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

/// A sum that drops zero terms, merges the constants and flattens nested
/// sums — the printer collects the rest.
pub(crate) fn add(terms: Vec<Term>) -> Term {
    let mut constant = Value::from_int(0);
    let mut parts = Vec::new();
    for term in terms {
        match term {
            Term::Num(value) => constant = constant.add(value),
            Term::Op(OpKind::Add, inner) => parts.extend(inner),
            other => parts.push(other),
        }
    }
    if !constant.is_zero() {
        parts.insert(0, Term::Num(constant));
    }
    match parts.pop() {
        Some(single) if parts.is_empty() => single,
        Some(first) => {
            parts.insert(0, first);
            Term::Op(OpKind::Add, parts)
        }
        None => Term::Num(constant),
    }
}

/// A difference with the trivial cases folded: `0-b` is `-b`, `b-b` is `0`.
pub(crate) fn sub(left: Term, right: Term) -> Term {
    if is_zero(&left) {
        return negate(right);
    }
    if is_zero(&right) {
        return left;
    }
    if left == right {
        return zero();
    }
    Term::Op(OpKind::Sub, vec![left, right])
}

/// A product that flattens nested products, folds the numbers into one
/// coefficient and drops the unit factor.
pub(crate) fn mul(factors: Vec<Term>) -> Term {
    let mut coefficient = Value::from_int(1);
    let mut parts = Vec::new();
    for factor in factors {
        absorb_product(factor, &mut coefficient, &mut parts);
    }
    if coefficient.is_zero() {
        return zero();
    }
    if parts.is_empty() {
        return Term::Num(coefficient);
    }
    if !(coefficient == Value::from_int(1)) {
        parts.insert(0, Term::Num(coefficient));
    }
    match parts.pop() {
        Some(single) if parts.is_empty() => single,
        Some(last) => {
            parts.push(last);
            Term::Op(OpKind::Mul, parts)
        }
        None => zero(),
    }
}

/// One factor of [`mul`]: a nested product is absorbed factor by factor and
/// a number joins the coefficient.
fn absorb_product(factor: Term, coefficient: &mut Value, parts: &mut Vec<Term>) {
    match factor {
        Term::Num(value) => *coefficient = coefficient.mul(value),
        Term::Op(OpKind::Mul, inner) => {
            for part in inner {
                absorb_product(part, coefficient, parts);
            }
        }
        other => parts.push(other),
    }
}

/// A quotient with the trivial cases folded: `0/v` is `0`, `u/1` is `u`,
/// `u/u` is `1` and two numbers divide outright.
pub(crate) fn div(numerator: Term, denominator: Term) -> Term {
    if is_zero(&numerator) {
        if is_zero(&denominator) {
            return Term::Op(OpKind::Div, vec![numerator, denominator]);
        }
        return zero();
    }
    if is_one(&denominator) {
        return numerator;
    }
    if numerator == denominator {
        return one();
    }
    if let (Term::Num(top), Term::Num(bottom)) = (&numerator, &denominator)
        && !bottom.is_zero()
    {
        return Term::Num(top.div(*bottom));
    }
    Term::Op(OpKind::Div, vec![numerator, denominator])
}

/// A negation folded through the sign it lands on.
pub(crate) fn negate(term: Term) -> Term {
    match term {
        Term::Num(value) => Term::Num(value.neg()),
        Term::Op(OpKind::Neg, args) => match args.as_slice() {
            [inner] => inner.clone(),
            _ => Term::Op(OpKind::Neg, args),
        },
        Term::Op(OpKind::Sub, args) => match args.as_slice() {
            [left, right] => Term::Op(OpKind::Sub, vec![right.clone(), left.clone()]),
            _ => Term::Op(OpKind::Neg, vec![Term::Op(OpKind::Sub, args)]),
        },
        Term::Op(OpKind::Mul, args) => {
            let mut factors = vec![num(-1)];
            factors.extend(args);
            mul(factors)
        }
        other => Term::Op(OpKind::Neg, vec![other]),
    }
}

/// A power with the folds the rules rely on: `u^1` is `u`, `sqrt(u)^(2n)`
/// is `u^n`, numbers evaluate and nested powers multiply their exponents.
pub(crate) fn pow(base: Term, exponent: Term) -> Term {
    if is_one(&exponent) {
        return base;
    }
    if let Term::Call(name, args) = &base
        && name == "sqrt"
        && let [root] = args.as_slice()
        && let Term::Num(Value::Exact(exponent)) = &exponent
        && exponent.den == 1
        && exponent.num % 2 == 0
    {
        return pow(root.clone(), num(exponent.num.div_euclid(2)));
    }
    match (&base, &exponent) {
        (Term::Num(base_value), Term::Num(exponent_value)) => {
            power_checked(*base_value, *exponent_value)
                .map_or_else(|_| Term::Op(OpKind::Pow, vec![base, exponent]), Term::Num)
        }
        (Term::Op(OpKind::Pow, inner), Term::Num(value)) => match inner.as_slice() {
            [inner_base, inner_exponent] => {
                let combined = mul(vec![inner_exponent.clone(), Term::Num(*value)]);
                pow(inner_base.clone(), combined)
            }
            _ => Term::Op(OpKind::Pow, vec![base, exponent]),
        },
        _ => Term::Op(OpKind::Pow, vec![base, exponent]),
    }
}

/// A function call on one argument.
pub(crate) fn call(name: &str, argument: Term) -> Term {
    Term::Call(name.to_owned(), vec![argument])
}

/// A function call on two arguments, for Maple's `f(n, x)` notation.
fn call2(name: &str, first: Term, second: Term) -> Term {
    Term::Call(name.to_owned(), vec![first, second])
}
