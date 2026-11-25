//! The arithmetic operators, case by case: `+`, `-`, `*`, `/`, `^`, `**` and
//! `!`.
//!
//! Every operator is exercised over the four kinds of operand the calculator
//! distinguishes — integers, fractions, decimals and symbols — because each kind
//! takes a different path: an integer stays an `i128`, a fraction stays a
//! reduced rational, a decimal literal is deliberately inexact, and a symbol
//! never collapses to a number at all.
//!
//! The expectations are Maple's, not the implementation's: `1/3` prints as
//! `1/3`, `sqrt(2)` prints as `sqrt(2)`, and `(-8)^(1/2)` prints as
//! `2*I*sqrt(2)`.
//!
//! Run with: `cargo test --test operators`

use std::io::Write;
use std::process::{Command, Stdio};

/// Feeds `input` to a fresh `mathcraft-calc` process and returns every line printed
/// after a prompt (the banner is filtered out).
fn run(input: &str) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mathcraft-calc"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mathcraft-calc");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");
    assert!(
        output.status.success(),
        "mathcraft-calc exited with a failure"
    );

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.contains(">>> ") || line.contains("... "))
        .map(|line| {
            // Strip the REPL prompts (`>>> ` and the `... ` continuation).
            let after_primary = line.rsplit(">>> ").next().unwrap_or(line);
            after_primary
                .rsplit("... ")
                .next()
                .unwrap_or(after_primary)
                .trim()
                .to_owned()
        })
        .filter(|answer| !answer.is_empty())
        .collect()
}

/// Convenience: one expression in, one answer out.
#[track_caller]
fn eval(expr: &str) -> String {
    let lines = run(&format!("{expr}\n:quit\n"));
    assert_eq!(lines.len(), 1, "expected one output line for `{expr}`");
    lines.into_iter().next().expect("line")
}

/// Asserts `expr` evaluates to `want`, reporting both when it does not.
#[track_caller]
fn check(expr: &str, want: &str) {
    assert_eq!(eval(expr), want, "`{expr}` should evaluate to `{want}`");
}

#[test]
fn addition_over_integers_fractions_decimals_and_symbols() {
    // Integers stay integers.
    check("2+3", "5");
    check("-3+5", "2");
    check("1+2+3", "6");
    // Fractions add through their least common multiple and reduce.
    check("1/3+1/6", "1/2");
    check("1/2+1/3+1/6", "1");
    // A decimal literal makes the whole expression inexact.
    check("0.1+0.2", "0.3");
    check("1/3+0.5", "0.8333333333");
    check("0.5+0.5", "1");
    // Symbols are collected, never evaluated.
    check("a+b", "a+b");
    check("a+2a", "3*a");
    check("2a+3a+4a", "9*a");
}

#[test]
fn subtraction_over_integers_fractions_decimals_and_symbols() {
    check("5-3", "2");
    check("5-8", "-3");
    check("7-3-2", "2");
    check("1/3-1/6", "1/6");
    check("1/2-1/2", "0");
    // A leading minus is a negation, not a subtraction.
    check("-1/3", "-1/3");
    check("0.5-0.25", "0.25");
    check("0.75-0.25", "0.5");
    check("a-a", "0");
    check("2*a-a", "a");
    check("a-b", "a-b");
}

#[test]
fn multiplication_over_integers_fractions_decimals_and_symbols() {
    check("3*4", "12");
    check("2*3*4", "24");
    check("2/3*3/4", "1/2");
    check("1/3*3", "1");
    check("(1/2)*(1/2)", "1/4");
    check("0.5*2", "1");
    check("2.5*4", "10");
    // Implicit multiplication follows the same rules as `*`.
    check("2a", "2*a");
    check("a*b", "a*b");
    check("(1+2)(3+4)", "21");
}

#[test]
fn division_over_integers_fractions_decimals_and_symbols() {
    check("4/2", "2");
    check("6/4", "3/2");
    check("10/4", "5/2");
    check("-6/3", "-2");
    check("(1/2)/(1/4)", "2");
    // `/` binds looser than `^`, so this is 2/(3^2).
    check("2/3^2", "2/9");
    check("1.0/4", "0.25");
    check("1.5/0.5", "3");
    // Division by zero keeps the IEEE answers rather than an error.
    check("1/0", "infinity");
    check("0/0", "undefined");
    check("a/b", "a/b");
}

#[test]
fn exponentiation_over_integers_fractions_decimals_and_symbols() {
    check("2^10", "1024");
    check("3^0", "1");
    // `^` is right-associative, exactly as in Maple.
    check("2^3^2", "512");
    check("2^-1", "1/2");
    check("2^-2", "1/4");
    check("(1/2)^2", "1/4");
    check("27^(-1/3)", "1/3");
    check("(1/8)^(1/3)", "1/2");
    check("sqrt(8)^2", "8");
    // Irrational results stay exact instead of decaying into decimals.
    check("sqrt(2)^2", "2");
    check("(-8)^(1/2)", "2*I*sqrt(2)");
    check("1.5^2", "2.25");
    check("1.5^0.5", "1.224744871");
    check("a^2", "a^2");
    check("a^b", "a^b");
    // Negative integer powers print as reciprocals, the way Maple does.
    check("a^-1", "1/a");
    check("a^-2", "1/a^2");
    check("2*a^-1", "2/a");
    check("a^-1*b^-2", "1/(a*b^2)");
    check("(a+b)^-2", "1/(a+b)^2");
    check("x^-1/2", "1/(2*x)");
    // A symbolic exponent is not a reciprocal, so it keeps its shape.
    check("a^-b", "a^(-b)");
    check("a^2+2*a^2", "3*a^2");
}

#[test]
fn double_star_is_exponentiation() {
    // `**` and `^` are the same operator, including precedence and associativity.
    check("2**3", "8");
    check("2**3**2", "512");
    check("2**-1", "1/2");
    check("3**0", "1");
    check("(1/2)**2", "1/4");
    check("sqrt(2)**2", "2");
    check("(-8)**(1/2)", "2*I*sqrt(2)");
    check("1.5**2", "2.25");
    check("a**2", "a^2");
    check("a**b", "a^b");
    check("a**2+2*a**2", "3*a^2");
    // The output always uses the single `^`, so it re-parses the same way.
    check("2**3", eval("2^3").as_str());
    check("2**3**2", eval("2^3^2").as_str());
}

#[test]
fn factorial_over_integers_fractions_decimals_and_symbols() {
    check("0!", "1");
    check("1!", "1");
    check("3!", "6");
    check("5!", "120");
    // Factorials stay exact as long as they fit in a 128-bit integer.
    check("20!", "2432902008176640000");
    // Past that the calculator drops to floating point instead of lying.
    check("34!", "2.952327990e38");
    // A non-integer argument goes through the Gamma function, as in Maple.
    check("0.5!", "0.8862269255");
    check("(1/2)!", "0.8862269255");
    check("1.5!", "1.329340388");
    // Maple reports an error for a negative-integer factorial instead of a value.
    assert!(
        run("(-5)!\n:quit\n")[0].starts_with("error: factorial of negative integer -5")
    );
    // A symbolic factorial survives and prints the way it was typed.
    check("a!", "a!");
    check("(a+b)!", "(a+b)!");
    check("(1+2)!", "6");
    check("fact(a)", "a!");
    check("3!+2!", "8");
    check("3!*2", "12");
}

#[test]
fn operators_follow_the_same_precedence_as_maple() {
    // `!` binds tightest, then `^`, then `*` and `/`, then `+` and `-`.
    check("-2^2", "-4");
    check("(-2)^2", "4");
    check("2+3*4", "14");
    check("2^3*2", "16");
    check("3!+2", "8");
    check("2+3!", "8");
    check("6/2*3", "9");
    check("a+b*c", "a+b*c");
    check("a*b+c", "a*b+c");
    // Factors are collected, so a leading sum moves behind the common factor.
    check("(a+b)*c", "c*(a+b)");
}
