//! Maple's `int(f, x)`: antiderivatives.
//!
//! [`integral`] reads the term's structure — sums term by term, products by
//! substitution, quotients through partial fractions — and falls back to
//! [`polynomial`] for plain expanded sums. Every rule returns `None` when it
//! does not apply, so an integral without a closed form stays `int(f, x)`
//! instead of being guessed at.

use crate::dag::symbol::OpKind;
use crate::symbolic::convert::{coefficients_term, to_parfrac};
use crate::symbolic::diff::{
    add, call, derivative, div, flatten_product, is_one, is_zero, logarithm, mentions, mul, negate,
    num, one, pow, sub, two,
};
use crate::symbolic::expand::{expand, expanded};
use crate::symbolic::pipeline::Term;
use crate::symbolic::simplify::{Product, product_key};
use crate::symbolic::value::{Algebraic, Rat, Value};

/// `int(f, x)`: the antiderivative of `f` with respect to `x`, or `None`
/// when no rule applies, in which case the caller prints the call as read.
pub fn int(children: &[Term]) -> Option<Term> {
    let [expression, Term::Var(variable)] = children else {
        return None;
    };
    integral(expression, variable).or_else(|| crate::rubi::integrate(expression, variable))
}

/// The antiderivative: a term free of the variable becomes `f*x`, and
/// anything else is read structurally before it is expanded.
fn integral(expression: &Term, variable: &str) -> Option<Term> {
    if !mentions(expression, variable) {
        return Some(mul(vec![
            expression.clone(),
            Term::Var(variable.to_owned()),
        ]));
    }
    structured(expression, variable).or_else(|| polynomial(expression, variable))
}

/// The rules that read the term's shape, so sums split, products substitute
/// and quotients take their partial fractions.
fn structured(expression: &Term, variable: &str) -> Option<Term> {
    match expression {
        Term::Op(OpKind::Add, args) => {
            let terms = args
                .iter()
                .map(|arg| integral(arg, variable))
                .collect::<Option<Vec<Term>>>()?;
            Some(add(terms))
        }
        Term::Op(OpKind::Sub, args) => {
            let (first, rest) = args.split_first()?;
            let mut terms = vec![integral(first, variable)?];
            let differences = rest
                .iter()
                .map(|arg| integral(arg, variable).map(negate))
                .collect::<Option<Vec<Term>>>()?;
            terms.extend(differences);
            Some(add(terms))
        }
        Term::Op(OpKind::Neg, args) => {
            if args.len() != 1 {
                return None;
            }
            let argument = &args[0];
            Some(negate(integral(argument, variable)?))
        }
        Term::Op(OpKind::Mul, args) => product(args, variable),
        Term::Op(OpKind::Div, args) => {
            let [numerator, denominator] = args.as_slice() else {
                return None;
            };
            quotient(numerator, denominator, variable)
        }
        Term::Op(OpKind::Pow, args) => {
            let [base, exponent] = args.as_slice() else {
                return None;
            };
            power(base, exponent, variable)
        }
        Term::Call(name, args) => table(name, args, variable),
        Term::Op(_, _) | Term::Num(_) | Term::Const(_) | Term::Var(_) => None,
    }
}

/// The term as a polynomial in `variable`, each power integrated one at a
/// time: `a*x^2` becomes `a*x^3/3`.
fn polynomial(expression: &Term, variable: &str) -> Option<Term> {
    let coefficients = coefficients_term(expression, variable).or_else(|| {
        let marker = expand(expression);
        coefficients_term(expanded(&marker).unwrap_or(&marker), variable)
    })?;
    let mut terms = Vec::new();
    for (degree, coefficient) in coefficients.iter().enumerate() {
        if is_zero(coefficient) {
            continue;
        }
        let raised = num(i128::try_from(degree).ok()? + 1);
        let coefficient_term = if let Term::Num(Value::Exact(c)) = coefficient
            && let Term::Num(Value::Exact(r)) = &raised
        {
            // Simplify exact rational division: 2/2 -> 1, 1/3 stays 1/3.
            Term::Num(Value::Exact(c.div(*r)?))
        } else {
            div(coefficient.clone(), raised.clone())
        };
        terms.push(mul(vec![
            coefficient_term,
            pow(Term::Var(variable.to_owned()), raised),
        ]));
    }
    Some(add(terms))
}

/// A product: factors free of the variable multiply the result, and the rest
/// must be a substitution the derivative rule recognises.
fn product(factors: &[Term], variable: &str) -> Option<Term> {
    let mut flat = Vec::new();
    for factor in factors {
        flatten_product(factor.clone(), &mut flat);
    }
    let mut free = Vec::new();
    let mut varying = Vec::new();
    for factor in flat {
        if mentions(&factor, variable) {
            varying.push(factor);
        } else {
            free.push(factor);
        }
    }
    if let Some(term) = substitution(&varying, variable) {
        free.push(term);
        let result = mul(free);
        // Simplify coefficient * division: 2 * (x^2/2) -> x^2
        return Some(simplify_coeff_mul_div(result));
    }
    if varying.len() == 1 {
        let term = integral(&varying[0], variable)?;
        // Simplify coefficient * integral: 2 * (x^2/2) -> x^2, 3 * (x^3/3) -> x^3.
        if free.len() == 1 {
            if let Term::Num(Value::Exact(c)) = &free[0] {
                if let Term::Op(OpKind::Div, div_args) = &term {
                    if div_args.len() == 2 {
                        // Compute (c * num) / den.
                        let new_num = mul(vec![Term::Num(Value::Exact(*c)), div_args[0].clone()]);
                        if let Term::Num(Value::Exact(den)) = &div_args[1] {
                            // Try to simplify: if new_num is a number, divide by den.
                            if let Term::Num(Value::Exact(new_num_val)) = &new_num {
                                let simplified = Value::Exact(new_num_val.div(*den)?);
                                if simplified == Value::from_int(1) {
                                    return Some(div_args[0].clone());
                                }
                                return Some(Term::Op(
                                    OpKind::Div,
                                    vec![Term::Num(simplified), div_args[1].clone()],
                                ));
                            }
                            // For polynomial numerators like x^2: check if coefficient c divides den.
                            if let Some(simplified_coeff) = c.div(*den) {
                                // c/den * num
                                return Some(mul(vec![
                                    Term::Num(Value::Exact(simplified_coeff)),
                                    div_args[0].clone(),
                                ]));
                            }
                            // Otherwise return (c*num)/den.
                            return Some(Term::Op(OpKind::Div, vec![new_num, div_args[1].clone()]));
                        }
                    }
                }
            }
        }
        free.push(term);
        return Some(simplify_coeff_mul_div(mul(free)));
    }
    None
}

/// Simplify a product of a constant and a division: c * (num/den) -> (c*num)/den,
/// and if c divides den, simplify to (c/den)*num.
fn simplify_coeff_mul_div(term: Term) -> Term {
    // Match c * (num/den) where c is a constant
    if let Term::Op(OpKind::Mul, args) = &term {
        if args.len() == 2 {
            // Check if one arg is a constant and the other is a division
            if let (Term::Num(Value::Exact(c)), Term::Op(OpKind::Div, div_args)) =
                (&args[0], &args[1])
            {
                if div_args.len() == 2 {
                    if let Term::Num(Value::Exact(den)) = &div_args[1] {
                        if let Some(simplified_coeff) = c.div(*den) {
                            // c/den * num
                            return mul(vec![
                                Term::Num(Value::Exact(simplified_coeff)),
                                div_args[0].clone(),
                            ]);
                        }
                    }
                }
            } else if let (Term::Op(OpKind::Div, div_args), Term::Num(Value::Exact(c))) =
                (&args[0], &args[1])
            {
                if div_args.len() == 2 {
                    if let Term::Num(Value::Exact(den)) = &div_args[1] {
                        if let Some(simplified_coeff) = c.div(*den) {
                            return mul(vec![
                                Term::Num(Value::Exact(simplified_coeff)),
                                div_args[0].clone(),
                            ]);
                        }
                    }
                }
            }
        }
    }
    term
}

/// One factor is a power (or the whole product) whose derivative the other
/// factors carry, so `sin(x)^2*cos(x)` integrates as `sin(x)^3/3`.
fn substitution(factors: &[Term], variable: &str) -> Option<Term> {
    for (position, factor) in factors.iter().enumerate() {
        let mut flat = Vec::new();
        for (index, other) in factors.iter().enumerate() {
            if index != position {
                flat.push(other.clone());
            }
        }
        let rest = Product::of(&mul(flat));
        if let Term::Op(OpKind::Pow, powers) = factor
            && powers.len() == 2
            && let Term::Num(Value::Exact(exponent)) = &powers[1]
            && let Some(base) = powers.first()
            && let Some(term) = primitive_for(base, *exponent, &rest, variable)
        {
            return Some(term);
        }
        if let Some(term) = primitive_for(factor, Rat::from_int(1), &rest, variable) {
            return Some(term);
        }
    }
    None
}

/// The primitive for one candidate base: the rest of the product must be
/// that base's derivative, up to the numeric ratio both sides agree on.
fn primitive_for(base: &Term, exponent: Rat, rest: &Product, variable: &str) -> Option<Term> {
    let rate = derivative(base, variable)?;
    let expected = Product::of(&rate);
    if expected.coefficient().is_zero() {
        return None;
    }
    if product_key(rest) != product_key(&expected) {
        return None;
    }
    let ratio = rest.coefficient().div(expected.coefficient());
    if ratio.is_zero() {
        return None;
    }
    primitive(base, exponent, ratio)
}

/// The antiderivative of `ratio * base^exponent` once `base` has been
/// substituted: `base^(e+1)/((e+1)/ratio)`, or `ratio*ln(base)` at `e = -1`.
fn primitive(base: &Term, exponent: Rat, ratio: Value) -> Option<Term> {
    let raised = exponent.add(Rat::from_int(1))?;
    if raised.num == 0 {
        let result = logarithm(base);
        if ratio.to_f64() == 1.0 {
            return Some(result);
        }
        return Some(mul(vec![Term::Num(ratio), result]));
    }
    let denominator = Value::Exact(raised).div(ratio);
    Some(div(
        pow(base.clone(), Term::Num(Value::Exact(raised))),
        Term::Num(denominator),
    ))
}

/// A quotient: partial fractions over the denominator, each piece integrated
/// on its own, the way Maple leaves the sum.
fn quotient(numerator: &Term, denominator: &Term, variable: &str) -> Option<Term> {
    let combined = Term::Op(OpKind::Div, vec![numerator.clone(), denominator.clone()]);
    let decomposed = to_parfrac(&combined, Some(variable));
    let mut pieces = Vec::new();
    flatten_sum(&decomposed, true, &mut pieces);
    let mut results = Vec::new();
    for (positive, piece) in pieces {
        let term = match &piece {
            Term::Op(OpKind::Div, parts) if parts.len() == 2 => {
                fraction(&parts[0], &parts[1], variable)?
            }
            _ => integral(&piece, variable)?,
        };
        results.push(if positive { term } else { negate(term) });
    }
    Some(add(results))
}

/// The signs of a sum, split apart so each piece integrates on its own.
fn flatten_sum(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten_sum(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) => {
            if args.len() != 2 {
                out.push((positive, term.clone()));
                return;
            }
            flatten_sum(&args[0], positive, out);
            flatten_sum(&args[1], !positive, out);
        }
        Term::Op(OpKind::Neg, args) => {
            if args.len() != 1 {
                out.push((positive, term.clone()));
                return;
            }
            flatten_sum(&args[0], !positive, out);
        }
        other => out.push((positive, other.clone())),
    }
}

/// One piece: a constant denominator divides the antiderivative, and a
/// linear or quadratic one takes its own rule.
fn fraction(numerator: &Term, denominator: &Term, variable: &str) -> Option<Term> {
    if !mentions(denominator, variable) {
        return Some(div(integral(numerator, variable)?, denominator.clone()));
    }
    let (constant, inner, power) = split_denominator(denominator, variable)?;
    let coefficients = coefficients_term(&inner, variable)?;
    match coefficients.len() {
        2 => linear_fraction(numerator, &coefficients, &constant, &inner, power, variable),
        3 => quadratic_fraction(numerator, &coefficients, &constant, &inner, power, variable),
        _ => None,
    }
}

/// The denominator as `(free factor, inner, power)`: `2*(x-1)^3` reads
/// `(2, x-1, 3)` and a bare `x` reads `(1, x, 1)`.
fn split_denominator(denominator: &Term, variable: &str) -> Option<(Term, Term, i128)> {
    match denominator {
        Term::Op(OpKind::Mul, args) => {
            let mut free = Vec::new();
            let mut varying = Vec::new();
            for arg in args {
                if mentions(arg, variable) {
                    varying.push(arg.clone());
                } else {
                    free.push(arg.clone());
                }
            }
            let constant = mul(free);
            if is_zero(&constant) {
                return None;
            }
            if varying.len() != 1 {
                return None;
            }
            let factor = &varying[0];
            if let Term::Op(OpKind::Pow, powers) = factor {
                if powers.len() == 2 {
                    return Some((constant, powers[0].clone(), integer_power(&powers[1])?));
                }
            }
            Some((constant, factor.clone(), 1))
        }
        Term::Op(OpKind::Pow, args) => {
            if args.len() != 2 {
                return None;
            }
            Some((one(), args[0].clone(), integer_power(&args[1])?))
        }
        other => {
            if is_zero(other) {
                return None;
            }
            Some((one(), other.clone(), 1))
        }
    }
}

/// A whole positive power, the only shape a split takes seriously.
const fn integer_power(exponent: &Term) -> Option<i128> {
    let Term::Num(Value::Exact(value)) = exponent else {
        return None;
    };
    if value.den != 1 || value.num < 1 {
        return None;
    }
    Some(value.num)
}

/// `∫ numerator/(constant*inner^power)` with `inner` linear: the numerator is
/// rewritten in `u = inner` by Horner's rule and each power of `u`
/// integrates on its own, so repeated factors stay within reach.
fn linear_fraction(
    numerator: &Term,
    coefficients: &[Term],
    constant: &Term,
    inner: &Term,
    power: i128,
    variable: &str,
) -> Option<Term> {
    let [offset, scale] = coefficients else {
        return None;
    };
    if is_zero(scale) {
        return None;
    }
    let top = coefficients_term(numerator, variable)?;
    let highest = top.last()?;
    let mut composed = vec![highest.clone()];
    for index in (0..top.len() - 1).rev() {
        let mut shifted: Vec<Term> = vec![num(0); composed.len() + 1];
        for (position, factor) in composed.iter().enumerate() {
            shifted[position + 1] = factor.clone();
            let times_offset = mul(vec![offset.clone(), factor.clone()]);
            shifted[position] = sub(shifted[position].clone(), times_offset);
        }
        composed = shifted
            .into_iter()
            .map(|value| div(value, scale.clone()))
            .collect();
        if let Some(lowest) = composed.first_mut() {
            *lowest = add(vec![lowest.clone(), top[index].clone()]);
        }
    }
    let mut pieces = Vec::new();
    for (degree, factor) in composed.iter().enumerate() {
        if is_zero(factor) {
            continue;
        }
        let position = i128::try_from(degree).ok()?;
        if position == power - 1 {
            pieces.push(mul(vec![factor.clone(), logarithm(inner)]));
            continue;
        }
        let raised = position - power + 1;
        if raised < 0 {
            pieces.push(negate(div(
                factor.clone(),
                pow(inner.clone(), num(-raised)),
            )));
        } else {
            pieces.push(div(
                mul(vec![factor.clone(), pow(inner.clone(), num(raised))]),
                num(raised),
            ));
        }
    }
    Some(div(add(pieces), mul(vec![constant.clone(), scale.clone()])))
}

/// `∫ numerator/(constant*(a*x^2+b*x+c))`: the odd part takes Maple's
/// logarithm, the rest its arctangent. A zero arctangent coefficient skips
/// the square root, so `x/(x^2+a)` stays elementary.
fn quadratic_fraction(
    numerator: &Term,
    coefficients: &[Term],
    constant: &Term,
    inner: &Term,
    power: i128,
    variable: &str,
) -> Option<Term> {
    if power != 1 {
        return None;
    }
    let [trailing, middle, leading] = coefficients else {
        return None;
    };
    let top = coefficients_term(numerator, variable)?;
    let (floor, slope) = if top.len() >= 2 {
        (
            top[0].clone(),
            if top.len() > 1 {
                top[1].clone()
            } else {
                num(0)
            },
        )
    } else if top.len() == 1 {
        (top[0].clone(), num(0))
    } else {
        return None;
    };
    let twice_leading = mul(vec![leading.clone(), two()]);
    let combined = sub(
        mul(vec![twice_leading.clone(), floor]),
        mul(vec![slope.clone(), middle.clone()]),
    );
    let logarithm_part = mul(vec![
        div(slope, mul(vec![constant.clone(), twice_leading.clone()])),
        logarithm(inner),
    ]);
    if is_zero(&combined) {
        return Some(logarithm_part);
    }
    let a = exact_rational(leading)?;
    let b = exact_rational(middle)?;
    let c = exact_rational(trailing)?;
    let four_ac = a.mul(c)?.mul(Rat::from_int(4))?;
    let root = Value::algebraic(Algebraic::sqrt_rational(four_ac.sub(b.mul(b)?)?)?);
    if root.is_zero() {
        return None;
    }
    let argument = mul(vec![
        Term::Num(Value::from_int(1).div(root)),
        add(vec![
            mul(vec![twice_leading, Term::Var(variable.to_owned())]),
            middle.clone(),
        ]),
    ]);
    let tangent_part = mul(vec![
        div(
            combined,
            mul(vec![constant.clone(), leading.clone(), Term::Num(root)]),
        ),
        call("arctan", argument),
    ]);
    Some(add(vec![logarithm_part, tangent_part]))
}

/// The rational number a term carries: a plain number, or a negated one.
fn exact_rational(term: &Term) -> Option<Rat> {
    match term {
        Term::Num(Value::Exact(value)) => Some(*value),
        Term::Op(OpKind::Neg, args) => exact_rational(args.first()?)?.neg(),
        _ => None,
    }
}

/// `base^exponent` by the rule that applies: a fixed exponent takes the
/// power rule, a fixed base `a^u` divides by `u'*ln(a)`, and a base that is
/// neither integrates by no rule here.
fn power(base: &Term, exponent: &Term, variable: &str) -> Option<Term> {
    if !mentions(exponent, variable) {
        return constant_exponent(base, exponent, variable);
    }
    if mentions(base, variable) {
        return None;
    }
    let rate = derivative(exponent, variable)?;
    Some(div(
        pow(base.clone(), exponent.clone()),
        mul(vec![logarithm(base), rate]),
    ))
}

/// `base^n` with the exponent free of the variable: the power rule with its
/// chain factor, the logarithm at `n = -1`, and the table for squared
/// trigonometric factors when the base is not a polynomial in the variable.
fn constant_exponent(base: &Term, exponent: &Term, variable: &str) -> Option<Term> {
    let raised = match exponent {
        Term::Num(value) => Term::Num(value.add(Value::from_int(1))),
        other => add(vec![other.clone(), one()]),
    };
    let core = if is_zero(&raised) {
        logarithm(base)
    } else {
        div(pow(base.clone(), raised.clone()), raised)
    };
    if let Some(scale) = linear_scale(base, variable) {
        return Some(div(core, scale));
    }
    power_table(base, exponent, variable)
}

/// The slope of a term linear in `variable`, the chain factor every table
/// entry is divided by.
fn linear_scale(term: &Term, variable: &str) -> Option<Term> {
    let coefficients = coefficients_term(term, variable)?;
    if coefficients.len() > 2 {
        return None;
    }
    let scale = coefficients.get(1)?.clone();
    if is_zero(&scale) {
        return None;
    }
    Some(scale)
}

/// The two squared powers the table carries: `sec(x)^2` and `cos(x)^-2`
/// (the same function) and their cosecant twins, each with its chain factor.
fn power_table(base: &Term, exponent: &Term, variable: &str) -> Option<Term> {
    let Term::Call(name, args) = base else {
        return None;
    };
    let Term::Num(Value::Exact(exact)) = exponent else {
        return None;
    };
    if exact.den != 1 {
        return None;
    }
    if args.len() != 1 {
        return None;
    }
    let argument = &args[0];
    let scale = linear_scale(argument, variable)?;
    let value = match (name.as_str(), exact.num) {
        ("sec", 2) | ("cos", -2) => call("tan", argument.clone()),
        ("csc", 2) | ("sin", -2) => negate(call("cot", argument.clone())),
        _ => return None,
    };
    Some(div(value, scale))
}

/// The antiderivative from Maple's standard table, in terms of the linear
/// argument, with the chain factor divided out.
fn table(name: &str, args: &[Term], variable: &str) -> Option<Term> {
    let [argument] = args else {
        return None;
    };
    let scale = linear_scale(argument, variable)?;
    let value = match name {
        "sin" | "sine" => negate(call("cos", argument.clone())),
        "cos" | "cosine" => call("sin", argument.clone()),
        "tan" | "tangent" => negate(logarithm(&call("cos", argument.clone()))),
        "cot" => logarithm(&call("sin", argument.clone())),
        "sec" => logarithm(&add(vec![
            call("sec", argument.clone()),
            call("tan", argument.clone()),
        ])),
        "csc" => negate(logarithm(&add(vec![
            call("csc", argument.clone()),
            call("cot", argument.clone()),
        ]))),
        "exp" => call("exp", argument.clone()),
        "ln" | "log" => sub(
            mul(vec![argument.clone(), call("ln", argument.clone())]),
            argument.clone(),
        ),
        "arctan" | "atan" => sub(
            mul(vec![argument.clone(), call("arctan", argument.clone())]),
            div(
                logarithm(&add(vec![
                    one(),
                    mul(vec![argument.clone(), argument.clone()]),
                ])),
                two(),
            ),
        ),
        "arcsin" | "asin" => add(vec![
            mul(vec![argument.clone(), call("arcsin", argument.clone())]),
            call(
                "sqrt",
                sub(one(), mul(vec![argument.clone(), argument.clone()])),
            ),
        ]),
        "arccos" | "acos" => sub(
            mul(vec![argument.clone(), call("arccos", argument.clone())]),
            call(
                "sqrt",
                sub(one(), mul(vec![argument.clone(), argument.clone()])),
            ),
        ),
        "sinh" => call("cosh", argument.clone()),
        "cosh" => call("sinh", argument.clone()),
        "tanh" => logarithm(&call("cosh", argument.clone())),
        "sqrt" => div(
            mul(vec![
                two(),
                pow(argument.clone(), Term::Num(Value::Exact(Rat::new(3, 2)?))),
            ]),
            num(3),
        ),
        _ => return None,
    };
    Some(scale_by(value, scale))
}

/// The table value divided by the chain factor, splitting a sum so each term
/// carries its own share.
fn scale_by(value: Term, scale: Term) -> Term {
    if is_one(&scale) {
        return value;
    }
    match value {
        Term::Op(OpKind::Add, args) => add(args
            .into_iter()
            .map(|arg| scale_by(arg, scale.clone()))
            .collect()),
        Term::Op(OpKind::Sub, args) if args.len() == 2 => sub(
            scale_by(args[0].clone(), scale.clone()),
            scale_by(args[1].clone(), scale),
        ),
        Term::Op(OpKind::Sub, args) => div(Term::Op(OpKind::Sub, args), scale),
        other => div(other, scale),
    }
}
