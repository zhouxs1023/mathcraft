//! The calculator engine is public API now, so exercise it directly.
//!
//! Run with: `cargo test --test symbolic_api`

use rssn_advanced::symbolic::builtins::call_builtin;
use rssn_advanced::symbolic::pipeline::{Term, collapse, evaluate, lower};
use rssn_advanced::symbolic::render::{format_value, render};
use rssn_advanced::symbolic::value::{Rat, Value};

/// Evaluates with no symbols defined at all.
fn closed(expr: &str) -> String {
    let term = evaluate(expr, |_| Term::Var("?".to_owned())).expect("parses");
    format_value(&collapse(&term).expect("no free symbols").expect("a value"), 10)
}

/// Evaluates with free symbols, so the symbolic layer takes over.
fn symbolic(expr: &str) -> String {
    let term = evaluate(expr, |name| Term::Var(name.to_owned())).expect("parses");
    render(&term, 10)
}

/// The `1/3` of the user rules: exact unless a decimal point says otherwise.
#[test]
fn exact_rationals() {
    assert_eq!(closed("1/3"), "1/3");
    assert_eq!(closed("1/3+1/6"), "1/2");
    assert_eq!(closed("2/4"), "1/2");
    assert_eq!(closed("3^40"), "12157665459056928801");
    assert_eq!(closed("20!"), "2432902008176640000");
    assert_eq!(closed("sqrt(4)"), "2");
    assert_eq!(closed("sqrt(9/16)"), "3/4");
}

#[test]
fn decimal_literals_are_inexact() {
    assert_eq!(closed("1./3"), "0.3333333333");
    assert_eq!(closed("1/3."), "0.3333333333");
    assert_eq!(closed("1./3."), "0.3333333333");
    assert_eq!(closed("0.1+0.2"), "0.3");
}

#[test]
fn free_symbols_survive() {
    assert_eq!(symbolic("a/b"), "a/b");
    assert_eq!(symbolic("x^2"), "x^2");
    assert_eq!(symbolic("sin(a)"), "sin(a)");
    assert_eq!(symbolic("pi*a"), "a*pi");
}

#[test]
fn symbolic_simplification() {
    assert_eq!(symbolic("a+2a"), "3*a");
    assert_eq!(symbolic("(a+b)+2*(a+b)"), "3*(a+b)");
    assert_eq!(symbolic("a*b+a*c"), "a*(b+c)");
    assert_eq!(symbolic("a*a*a"), "a^3");
    assert_eq!(symbolic("sqrt(a)+1+2"), "sqrt(a)+3");
    // Sums inside products are expanded, powers are not: the `(a-b)^2` factor
    // stays whole while the bracketed side is collected.
    assert_eq!(
        symbolic("(a-b)^2-(a^2-2*a*b+b^2)"),
        "(a-b)^2-a^2-b^2+2*a*b"
    );
    assert_eq!(symbolic("2*(a+b)-3*a"), "-a+2*b");
}

#[test]
fn expand_is_public_api() {
    use rssn_advanced::symbolic::expand;

    let term = evaluate("(x+1)^2", |name| Term::Var(name.to_owned())).expect("parses");
    let expanded = expand::expand(&term);
    assert_eq!(render(&expanded, 10), "x^2+2*x+1");
    // The result still carries the marker that keeps the printer from
    // collecting it back into a product.
    assert!(expand::expanded(&expanded).is_some());
    // Expanding an already-expanded term is a no-op.
    assert_eq!(render(&expand::expand(&expanded), 10), "x^2+2*x+1");
}

#[test]
fn value_layer_arithmetic() {
    let third = Value::Exact(Rat { num: 1, den: 3 });
    let sixth = Value::Exact(Rat { num: 1, den: 6 });
    assert_eq!(format_value(&third.add(sixth), 10), "1/2");
    assert_eq!(format_value(&third.mul(third), 10), "1/9");
    assert_eq!(format_value(&third.neg(), 10), "-1/3");
    // An irrational root stays a radical, the way Maple keeps `sqrt(2)`.
    assert_eq!(format_value(&third.sqrt(), 10), "sqrt(3)/3");
    assert_eq!(format_value(&Value::from_int(2).sqrt(), 10), "sqrt(2)");
    assert_eq!(
        format_value(&Value::from_int(2).sqrt().mul(Value::from_int(2).sqrt()), 10),
        "2"
    );
    assert_eq!(format_value(&Value::from_int(-8).sqrt(), 10), "2*I*sqrt(2)");
    assert_eq!(format_value(&Value::I.mul(Value::from_int(2)), 10), "2*I");
    assert_eq!(format_value(&Value::from_int(20).factorial(), 10), "2432902008176640000");
    // A float operand drags the whole expression back into binary arithmetic.
    let inexact = Value::from_f64(1.0);
    assert_eq!(format_value(&third.add(inexact), 10), "1.333333333");
    // A rational stays exact for as long as i128 holds the numerator…
    let huge = Value::from_int(i128::MAX);
    assert_eq!(
        format_value(&huge.mul(third), 10),
        "170141183460469231731687303715884105727/3"
    );
    // …and drops to floating point once the multiplication overflows.
    assert_eq!(
        format_value(&huge.mul(huge), 10),
        format_value(&Value::Float(huge.to_f64() * huge.to_f64()), 10)
    );
}

#[test]
fn builtins_are_reachable() {
    let args = [Value::from_int(48), Value::from_int(18)];
    let gcd = call_builtin("gcd", &args).expect("known function");
    assert_eq!(format_value(&gcd, 10), "6");
    assert!(call_builtin("nope", &args).is_err());
}

#[test]
fn terms_can_be_lowered_by_hand() {
    use rssn_advanced::dag::builder::DagBuilder;
    use rssn_advanced::parser::parse_expression;

    let mut builder = DagBuilder::new();
    let root = parse_expression("a+1", &mut builder).expect("parses");
    let term = lower(&builder, root, &|name| Term::Var(name.to_owned()));
    assert_eq!(render(&term, 10), "a+1");
}