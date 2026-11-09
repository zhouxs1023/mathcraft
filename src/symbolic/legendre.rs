//! Maple's Legendre functions, `LegendreP` and `LegendreQ`.
//!
//! The calculator answers the two- and three-argument forms
//! `LegendreP(n, x)`, `LegendreP(n, m, x)`, `LegendreQ(n, x)`, and
//! `LegendreQ(n, m, x)` when the degree and order are nonnegative integers.
//! `x` may be any lowered expression: the polynomial is built in a temporary
//! variable and then substituted, so `LegendreP(2, a+b)` expands in `a+b`
//! exactly as it would in `x`.
//!
//! Maple leaves non-integer degrees and orders unevaluated in the symbolic
//! case; this module does the same. The exact polynomial coefficients are
//! rational, so no floating-point step is involved.

use crate::dag::symbol::OpKind;
use crate::symbolic::diff;
use crate::symbolic::identity;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Rat, Value};

/// Largest degree this module expands. Larger degrees stay unevaluated rather
/// than tying up the calculator in a very large exact expansion.
const MAX_DEGREE: u32 = 512;

/// Routes `LegendreP` and `LegendreQ`.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "LegendreP" => legendre_p_command(children),
        "LegendreQ" => legendre_q_command(children),
        _ => None,
    }
}

/// `LegendreP(v, x)` and `LegendreP(v, u, x)`.
fn legendre_p_command(children: &[Term]) -> Option<Term> {
    let (degree, order, argument) = legendre_arguments(children)?;
    let variable = argument_variable(argument);
    let x = Term::Var(variable.clone());

    let coefficients = legendre_coefficients(degree)?;
    let coefficients = derivative_coefficients(&coefficients, order)?;
    let polynomial = polynomial_term(&coefficients, &x);

    let term = if order == 0 {
        polynomial
    } else {
        let factor = one_minus_square_factor(&x, order)?;
        let sign = if order % 2 == 0 { 1 } else { -1 };
        Term::Op(OpKind::Mul, vec![integer_term(sign), polynomial, factor])
    };

    Some(finish(term, argument, &variable))
}

/// `LegendreQ(v, x)` and `LegendreQ(v, u, x)`.
fn legendre_q_command(children: &[Term]) -> Option<Term> {
    let (degree, order, argument) = legendre_arguments(children)?;
    let variable = argument_variable(argument);
    let x = Term::Var(variable.clone());

    let base = legendre_q_expression(degree, &x)?;
    let term = if order == 0 {
        base
    } else {
        // Q_n^m(x) = (-1)^m (1-x^2)^(m/2) d^m/dx^m Q_n(x).
        let mut derivative = base;
        for _ in 0..order {
            derivative = diff::derivative(&derivative, &variable)?;
        }
        let factor = one_minus_square_factor(&x, order)?;
        let sign = if order % 2 == 0 { 1 } else { -1 };
        Term::Op(OpKind::Mul, vec![integer_term(sign), factor, derivative])
    };

    Some(finish(term, argument, &variable))
}

/// Reads `(degree, order, argument)` from the two- or three-argument form.
fn legendre_arguments(children: &[Term]) -> Option<(u32, u32, &Term)> {
    match children {
        [degree, argument] => Some((nonnegative_integer(degree)?, 0, argument)),
        [degree, order, argument] => Some((
            nonnegative_integer(degree)?,
            nonnegative_integer(order)?,
            argument,
        )),
        _ => None,
    }
}

/// Reads a nonnegative integer smaller than the expansion cap.
fn nonnegative_integer(term: &Term) -> Option<u32> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) if value.den == 1 && value.num >= 0 => {
            let value = u32::try_from(value.num).ok()?;
            (value <= MAX_DEGREE).then_some(value)
        }
        _ => None,
    }
}

/// The temporary variable used to build the expression.
fn argument_variable(argument: &Term) -> String {
    match argument {
        Term::Var(name) => name.clone(),
        _ => "__legendre_argument".to_owned(),
    }
}

/// Substitutes the real argument for the temporary variable and simplifies.
fn finish(term: Term, argument: &Term, variable: &str) -> Term {
    let term = match argument {
        Term::Var(name) if name == variable => term,
        _ => substitute(&term, variable, argument),
    };
    identity::simplify(&term)
}

/// The coefficient vector of `P_n`, ascending by power of `x`.
fn legendre_coefficients(degree: u32) -> Option<Vec<Rat>> {
    if degree == 0 {
        return Some(vec![Rat::from_int(1)]);
    }
    if degree == 1 {
        return Some(vec![Rat::from_int(0), Rat::from_int(1)]);
    }

    let mut previous = vec![Rat::from_int(1)];
    let mut current = vec![Rat::from_int(0), Rat::from_int(1)];
    for n in 2..=degree {
        let scale = Rat::new(2 * i128::from(n) - 1, i128::from(n))?;
        let lower = Rat::new(i128::from(n) - 1, i128::from(n))?;

        // P_n = ((2n-1)/n) x P_{n-1} - ((n-1)/n) P_{n-2}.
        let mut next = vec![Rat::from_int(0); current.len() + 1];
        for (power, coefficient) in current.iter().enumerate() {
            next[power + 1] = coefficient.mul(scale)?;
        }
        for (power, coefficient) in previous.iter().enumerate() {
            next[power] = next[power].sub(coefficient.mul(lower)?)?;
        }
        previous = current;
        current = next;
    }
    Some(current)
}

/// Differentiates a coefficient vector `order` times.
fn derivative_coefficients(coefficients: &[Rat], order: u32) -> Option<Vec<Rat>> {
    let mut current = coefficients.to_vec();
    for _ in 0..order {
        if current.len() <= 1 {
            return Some(vec![Rat::from_int(0)]);
        }
        let mut next = Vec::with_capacity(current.len() - 1);
        for (power, coefficient) in current.iter().enumerate().skip(1) {
            next.push(coefficient.mul(Rat::from_int(power as i128))?);
        }
        current = next;
    }
    Some(current)
}

/// `Q_n(x) = P_n(x) ln((x+1)/(x-1))/2 - sum_{k=1}^n P_{k-1}(x) P_{n-k}(x)/k`.
fn legendre_q_expression(degree: u32, x: &Term) -> Option<Term> {
    let polynomial = polynomial_term(&legendre_coefficients(degree)?, x);

    let numerator = Term::Op(OpKind::Add, vec![x.clone(), integer_term(1)]);
    let denominator = Term::Op(OpKind::Sub, vec![x.clone(), integer_term(1)]);
    let logarithm = Term::Call(
        "ln".to_owned(),
        vec![Term::Op(OpKind::Div, vec![numerator, denominator])],
    );
    let logarithmic_part = Term::Op(
        OpKind::Mul,
        vec![
            Term::Num(Value::Exact(Rat::new(1, 2)?)),
            polynomial,
            logarithm,
        ],
    );

    let mut correction = vec![Rat::from_int(0)];
    for k in 1..=degree {
        let left = legendre_coefficients(k - 1)?;
        let right = legendre_coefficients(degree - k)?;
        let product = polynomial_product(&left, &right)?;
        let scale = Rat::new(1, i128::from(k))?;
        add_scaled(&mut correction, &product, scale)?;
    }
    let correction = polynomial_term(&correction, x);

    Some(Term::Op(OpKind::Sub, vec![logarithmic_part, correction]))
}

/// Multiplies two ascending coefficient vectors.
fn polynomial_product(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>> {
    let mut product = vec![Rat::from_int(0); left.len() + right.len() - 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            let term = a.mul(*b)?;
            product[i + j] = product[i + j].add(term)?;
        }
    }
    Some(product)
}

fn add_scaled(total: &mut Vec<Rat>, addend: &[Rat], scale: Rat) -> Option<()> {
    if total.len() < addend.len() {
        total.resize(addend.len(), Rat::from_int(0));
    }
    for (slot, value) in total.iter_mut().zip(addend) {
        *slot = slot.add(value.mul(scale)?)?;
    }
    Some(())
}

/// Builds a polynomial term from ascending coefficients by Horner's rule.
fn polynomial_term(coefficients: &[Rat], x: &Term) -> Term {
    let mut result = Term::Num(Value::Exact(Rat::from_int(0)));
    for &coefficient in coefficients.iter().rev() {
        result = Term::Op(
            OpKind::Add,
            vec![
                Term::Op(OpKind::Mul, vec![result, x.clone()]),
                Term::Num(Value::Exact(coefficient)),
            ],
        );
    }
    identity::simplify(&crate::symbolic::expand::expand(&result))
}

/// `(1 - x^2)^(order/2)`.
fn one_minus_square_factor(x: &Term, order: u32) -> Option<Term> {
    if order == 0 {
        return Some(integer_term(1));
    }
    let square = Term::Op(OpKind::Pow, vec![x.clone(), Term::Num(Value::from_int(2))]);
    let base = Term::Op(OpKind::Sub, vec![integer_term(1), square]);
    let exponent = Rat::new(i128::from(order), 2)?;
    Some(Term::Op(
        OpKind::Pow,
        vec![base, Term::Num(Value::Exact(exponent))],
    ))
}

fn integer_term(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

/// Replaces `name` with `value` throughout `term`.
fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, arguments) => Term::Op(
            *op,
            arguments
                .iter()
                .map(|argument| substitute(argument, name, value))
                .collect(),
        ),
        Term::Call(function, arguments) => Term::Call(
            function.clone(),
            arguments
                .iter()
                .map(|argument| substitute(argument, name, value))
                .collect(),
        ),
        _ => term.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legendre_polynomials_match_the_recurrence() {
        let x = Term::Var("x".to_owned());
        let p = |n| identity::simplify(&polynomial_term(&legendre_coefficients(n).unwrap(), &x));

        assert_eq!(crate::symbolic::render::render(&p(0), 80), "1");
        assert_eq!(crate::symbolic::render::render(&p(1), 80), "x");
        assert_eq!(crate::symbolic::render::render(&p(2), 80), "3/2*x^2-1/2");
        assert_eq!(crate::symbolic::render::render(&p(3), 80), "5/2*x^3-3/2*x");
    }

    #[test]
    fn legendre_q_starts_with_the_logarithm() {
        let x = Term::Var("x".to_owned());
        let q0 = identity::simplify(&legendre_q_expression(0, &x).unwrap());
        let text = crate::symbolic::render::render(&q0, 80);
        assert!(text.contains("ln"), "got {text}");
    }
}
