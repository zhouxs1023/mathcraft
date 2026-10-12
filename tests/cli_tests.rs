//! End-to-end tests for the `rssn-calc` binary.
//!
//! Each case launches the real executable, pipes one expression into stdin and
//! compares the value printed after the prompt.
//!
//! Run with: `cargo test --test cli_tests`

use std::io::Write;
use std::process::{Command, Stdio};

/// Feeds `input` to a fresh `rssn-calc` process and returns every line printed
/// after a prompt (the banner is filtered out).
fn run(input: &str) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rssn-calc"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rssn-calc");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait");
    assert!(output.status.success(), "rssn-calc exited with a failure");

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.contains(">>> ") || line.contains("... "))
        .map(|line| {
            // Strip the REPL prompts (`>>> ` and the `... ` continuation).
            let after_primary = line.rsplit(">>> ").next().unwrap_or(line);
            after_primary.rsplit("... ").next().unwrap_or(after_primary).trim().to_owned()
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

#[test]
fn arithmetic_follows_precedence() {
    assert_eq!(eval("2+3*4"), "14");
    assert_eq!(eval("2^10"), "1024");
    assert_eq!(eval("2^3^2"), "512");
    assert_eq!(eval("-2^2"), "-4");
    assert_eq!(eval("1.5^2"), "2.25");
}

#[test]
fn rational_arithmetic_stays_exact() {
    // The headline behaviour: `1/3` is a number, not 0.3333333333.
    assert_eq!(eval("1/3"), "1/3");
    assert_eq!(eval("1/7"), "1/7");
    assert_eq!(eval("1/3+1/6"), "1/2");
    assert_eq!(eval("1/3*3"), "1");
    assert_eq!(eval("2/4"), "1/2");
    assert_eq!(eval("6/4"), "3/2");
    assert_eq!(eval("2/3^2"), "2/9");
    assert_eq!(eval("(1+1/2)^2"), "9/4");
    assert_eq!(eval("(1/3)^3"), "1/27");
    assert_eq!(eval("-1/3"), "-1/3");
    // Beyond the range of i64, still exact.
    assert_eq!(eval("3^40"), "12157665459056928801");
    assert_eq!(eval("20!"), "2432902008176640000");
}

#[test]
fn exact_roots_and_negation() {
    assert_eq!(eval("sqrt(4)"), "2");
    assert_eq!(eval("sqrt(9/16)"), "3/4");
    assert_eq!(eval("4^(1/2)"), "2");
    assert_eq!(eval("8^(1/3)"), "2");
    assert_eq!(eval("(1/8)^(1/3)"), "1/2");
    assert_eq!(eval("27^(-1/3)"), "3");
    assert_eq!(eval("nroot(27,3)"), "3");
    assert_eq!(eval("(-8)^(1/3)"), "-2");
    assert_eq!(eval("sqrt(2)"), "1.414213562");
    assert_eq!(eval("2^(1/2)"), "1.414213562");
}

#[test]
fn decimal_literals_stay_floating_point() {
    assert_eq!(eval("0.1+0.2"), "0.3");
    assert_eq!(eval("1/3+0.5"), "0.8333333333");
    assert_eq!(eval("1/0.0000001"), "10000000");
}

#[test]
fn infix_mod_operator() {
    assert_eq!(eval("10 mod 3"), "1");
    assert_eq!(eval("-10 mod 3"), "2");
    assert_eq!(eval("10 % 3"), "1");
    assert_eq!(eval("2 + 10 mod 3 * 4"), "6");
    assert_eq!(eval("mod(10,3)"), "1");
}

#[test]
fn transcendental_functions_need_no_variables() {
    assert_eq!(eval("sin(pi/2)"), "1");
    assert_eq!(eval("cos(pi/3)"), "0.5");
    assert_eq!(eval("sqrt(2)^2"), "2");
    assert_eq!(eval("ln(e)"), "1");
    assert_eq!(eval("sin(1/3)"), "0.3271946968");
}

#[test]
fn implicit_multiplication_and_factorial() {
    assert_eq!(eval("2pi"), "6.283185307");
    assert_eq!(eval("(1+2)(3+4)"), "21");
    assert_eq!(eval("3!"), "6");
    assert_eq!(eval("(1+2)!"), "6");
}

#[test]
fn digits_command_controls_precision() {
    let lines = run(":digits 15\nsqrt(2)\n1/3\n:quit\n");
    assert_eq!(lines[1], "1.4142135623731");
    // Exact results ignore :digits — they are not rounded.
    assert_eq!(lines[2], "1/3");
}

#[test]
fn variables_can_be_assigned_but_are_never_required() {
    let lines = run("a := 5\na^2 + 1\n:quit\n");
    assert_eq!(lines[0], "5");
    assert_eq!(lines[1], "26");
}

#[test]
fn undefined_symbol_is_reported() {
    let answer = eval("x^2");
    assert!(answer.starts_with("error:"), "got `{answer}`");
}

#[test]
fn multi_line_input_is_collected() {
    let lines = run("(1+\n2)*(3+\n4)\n:quit\n");
    assert_eq!(lines, vec!["21"]);
}

#[test]
fn special_values_are_named() {
    assert_eq!(eval("1/0"), "infinity");
    assert_eq!(eval("0/0"), "undefined");
}

#[test]
fn special_functions() {
    assert_eq!(eval("gamma(5)"), "24");
    assert_eq!(eval("gamma(0.5)"), "1.772453851");
    assert_eq!(eval("erf(1)"), "0.8427006897");
    assert_eq!(eval("hypot(3,4)"), "5");
    assert_eq!(eval("gcd(48,18)"), "6");
    assert_eq!(eval("nroot(-27,3)"), "-3");
    assert_eq!(eval("(-5)!"), "undefined");
}

#[test]
fn unicode_math_symbols_are_accepted() {
    assert_eq!(eval("2\u{d7}3"), "6");
    assert_eq!(eval("2\u{b2}"), "4");
    assert_eq!(eval("\u{3c0}"), "3.141592654");
    assert_eq!(eval("\u{221a}2"), "1.414213562");
    assert_eq!(eval("\u{221a}(9+16)"), "5");
}