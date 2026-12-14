//! End-to-end tests for the `mathcraft-calc` binary.
//!
//! Each case launches the real executable, pipes one expression into stdin and
//! compares the value printed after the prompt.
//!
//! Run with: `cargo test --test cli_tests`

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

    let mut answers = Vec::new();
    let mut in_answer = false;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        // Strip every REPL prompt on the line (`>>> ` or a `... ` continuation
        // printed before the answer was ready). Lines without a prompt continue
        // the previous answer, which is how Maple prints a multi-line report
        // such as `about(x)`.
        let mut rest = line;
        let mut found_prompt = false;
        loop {
            if let Some(at) = rest.rfind(">>> ") {
                rest = &rest[at + 4..];
                found_prompt = true;
            } else if let Some(at) = rest.rfind("... ") {
                rest = &rest[at + 4..];
                found_prompt = true;
            } else {
                break;
            }
        }
        if found_prompt {
            let answer = rest.trim().to_owned();
            in_answer = !answer.is_empty();
            if in_answer {
                answers.push(answer);
            }
        } else if in_answer && !line.trim().is_empty() {
            if let Some(last) = answers.last_mut() {
                last.push('\n');
                last.push_str(line.trim_end());
            }
        }
    }
    answers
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
    assert_eq!(eval("27^(-1/3)"), "1/3");
    assert_eq!(eval("nroot(27,3)"), "3");
    assert_eq!(eval("(-8)^(1/3)"), "-2");
    // Irrational roots stay exact, the way Maple prints them.
    assert_eq!(eval("sqrt(2)"), "sqrt(2)");
    assert_eq!(eval("2^(1/2)"), "sqrt(2)");
    assert_eq!(eval("sqrt(8)"), "2*sqrt(2)");
    assert_eq!(eval("sqrt(2)^2"), "2");
    assert_eq!(eval("sqrt(8)/sqrt(2)"), "2");
    assert_eq!(eval("1+sqrt(2)"), "1+sqrt(2)");
    assert_eq!(eval("sqrt(2)/2"), "sqrt(2)/2");
    // The rational and surd parts carry independent signs.
    assert_eq!(eval("1-sqrt(2)"), "1-sqrt(2)");
    assert_eq!(eval("sqrt(2)-1"), "-1+sqrt(2)");
    assert_eq!(eval("-1-sqrt(2)"), "-1-sqrt(2)");
    assert_eq!(eval("(1+sqrt(2))*(1-sqrt(2))"), "-1");
    // A radical raised to an integer power stays in Q(√d).
    assert_eq!(eval("sqrt(2)^3"), "2*sqrt(2)");
    assert_eq!(eval("(1+sqrt(2))^2"), "3+2*sqrt(2)");
    // Surds in different fields merge instead of collapsing to a decimal.
    assert_eq!(eval("sqrt(2)*sqrt(3)"), "sqrt(6)");
    assert_eq!(eval("sqrt(2)*sqrt(6)"), "2*sqrt(3)");
    assert_eq!(eval("2*sqrt(2)*sqrt(3)"), "2*sqrt(6)");
}

#[test]
fn sums_of_unlike_radicals_stay_symbolic() {
    // Maple keeps sums of unlike surds exact: `Q(√2)` and `Q(√3)` have no
    // common field, so the sum stays symbolic instead of printing a decimal.
    assert_eq!(eval("sqrt(2)+sqrt(3)"), "sqrt(2)+sqrt(3)");
    assert_eq!(eval("sqrt(3)+sqrt(2)"), "sqrt(2)+sqrt(3)");
    assert_eq!(eval("sqrt(2)-sqrt(3)"), "sqrt(2)-sqrt(3)");
    // Like surds still fold, and a float on either side still evaluates.
    assert_eq!(eval("sqrt(2)+sqrt(8)"), "3*sqrt(2)");
    assert_eq!(eval("sqrt(2)+sqrt(2)"), "2*sqrt(2)");
    assert_eq!(eval("sqrt(2)+0.5"), "1.914213562");
    // The same holds once the sum is carried by the imaginary unit.
    assert_eq!(eval("sqrt(3)*I+sqrt(2)*I"), "sqrt(3)*I+sqrt(2)*I");
    assert_eq!(eval("I*sqrt(2)+I*sqrt(3)"), "sqrt(2)*I+sqrt(3)*I");
}

#[test]
fn results_that_leave_the_reals_use_i() {
    // Maple answers `2*I*sqrt(2)`, not a wrong real number.
    assert_eq!(eval("(-8)^(1/2)"), "2*I*sqrt(2)");
    assert_eq!(eval("sqrt(-4)"), "2*I");
    assert_eq!(eval("sqrt(-8)"), "2*I*sqrt(2)");
    assert_eq!(eval("(2*I)^2"), "-4");
    assert_eq!(eval("1/I"), "-I");
    // A negative *decimal* root is imaginary too, not `NaN`.
    assert_eq!(eval("sqrt(-0.5)"), "0.7071067812*I");
    assert_eq!(eval("sqrt(-0.25)"), "0.5*I");
    assert_eq!(eval("(-0.5)^0.5"), "0.7071067812*I");
}

#[test]
fn zero_to_a_negative_power_is_an_error() {
    let lines = run("0^-1\n:quit\n");
    assert!(
        lines[0].contains("division by zero"),
        "expected a division by zero, got `{}`",
        lines[0]
    );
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
    assert_eq!(eval("cos(pi/3)"), "1/2");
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
    // A non-integer argument goes through Gamma, exactly as in Maple.
    assert_eq!(eval("0.5!"), "0.8862269255");
    // A symbolic factorial survives and prints the way it was typed.
    assert_eq!(eval("a!"), "a!");
    assert_eq!(eval("(a+b)!"), "(a+b)!");
    assert_eq!(eval("fact(a)"), "a!");
    // doublefactorial is a separate Maple function, not the `!!` operator.
    assert_eq!(eval("doublefactorial(5)"), "15");
    assert_eq!(eval("doublefactorial(10)"), "3840");
    assert_eq!(eval("doublefactorial(-7)"), "-1/15");
    assert_eq!(eval("doublefactorial(a)"), "doublefactorial(a)");
}

#[test]
fn factorial_and_doublefactorial_match_maple() {
    assert_eq!(eval("factorial(5)"), "120");
    assert_eq!(eval("factorial(3.5)"), "11.6317284");
    assert_eq!(eval("factorial(m)"), "m!");
    // Maple binds `!` inside the leading minus, so an integer lands on a pole.
    assert!(
        run("-2!\n:quit\n")[0].starts_with("error: factorial of negative integer -2")
    );
    assert_eq!(eval("-2.1!"), "9.714806383");
    assert_eq!(eval("-3.*I!"), "0.01929275896-0.03389601054*I");

    assert_eq!(eval("doublefactorial(5)"), "15");
    assert_eq!(eval("doublefactorial(10)"), "3840");
    assert_eq!(eval("doublefactorial(-7)"), "-1/15");
    // `!!` is a repeated factorial, not `doublefactorial`.
    assert_eq!(eval("5!!"), "6.689502913e198");
    assert_eq!(
        eval("doublefactorial(1.+2.*I)"),
        "3.636406167e-14+4.100313151e-14*I"
    );
}

#[test]
fn digits_command_controls_precision() {
    let lines = run(":digits 15\n1./3\n1/3\n:quit\n");
    assert_eq!(lines[1], "0.333333333333333");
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
fn free_symbols_are_printed_symbolically() {
    // Rule 5: `a/b` needs no variable definitions, it just comes back as `a/b`.
    assert_eq!(eval("a/b"), "a/b");
    assert_eq!(eval("a"), "a");
    assert_eq!(eval("x^2"), "x^2");
    assert_eq!(eval("2a"), "2*a");
    assert_eq!(eval("a^2+b^2"), "a^2+b^2");
    assert_eq!(eval("a*(b+c)"), "a*(b+c)");
    assert_eq!(eval("(-a)^2"), "(-a)^2");
    assert_eq!(eval("-a^2"), "-a^2");
    assert_eq!(eval("1/(a-a)"), "1/(a-a)");
    assert_eq!(eval("a mod b"), "a mod b");
    // `pi` stays symbolic next to a free symbol, and is a number without one.
    assert_eq!(eval("pi*a"), "a*pi");
    assert_eq!(eval("pi/3"), "1.047197551");
    assert_eq!(eval("sin(a)"), "sin(a)");
    // A symbol bound with `:=` is substituted; an unknown function with a free
    // symbol is echoed rather than rejected.
    let lines = run("foo(a)\na := 5\na/b\n:quit\n");
    assert_eq!(lines, vec!["foo(a)", "5", "5/b"]);
    // …but an unknown function on plain numbers is still an error.
    assert!(eval("foo(2)").starts_with("error:"));
    assert!(run("a := 5\nfoo(a)\n:quit\n")[1].starts_with("error:"));
}

#[test]
fn like_terms_are_collected() {
    assert_eq!(eval("a+2a"), "3*a");
    assert_eq!(eval("a+a"), "2*a");
    assert_eq!(eval("2a+3a+4a"), "9*a");
    assert_eq!(eval("x+2*x"), "3*x");
    assert_eq!(eval("a+a+a"), "3*a");
    assert_eq!(eval("a-a"), "0");
    assert_eq!(eval("a+b-a"), "b");
    assert_eq!(eval("a+(-b)"), "a-b");
    assert_eq!(eval("a-b-c"), "a-b-c");
    assert_eq!(eval("a-(b-c)"), "a-b+c");
    assert_eq!(eval("sqrt(a)+1+2"), "sqrt(a)+3");
    assert_eq!(eval("1/2+1/3"), "5/6");
    assert_eq!(eval("2*a*3"), "6*a");
    assert_eq!(eval("sin(a)+sin(a)"), "2*sin(a)");
    assert_eq!(eval("a^2+3*2"), "a^2+6");
    // Constants trail a sum, like Maple.
    assert_eq!(eval("2/3*a+1"), "2/3*a+1");
    assert_eq!(eval("1+2*a+3"), "2*a+4");
}

#[test]
fn common_factors_are_extracted() {
    assert_eq!(eval("(a+b)+2*(a+b)"), "3*(a+b)");
    assert_eq!(eval("a*b+a*c"), "a*(b+c)");
    assert_eq!(eval("a^2+a^2"), "2*a^2");
    assert_eq!(eval("a*(a+b)+a*c"), "a*(a+b+c)");
    assert_eq!(eval("x*(a+b)+x*(c+d)"), "x*(a+b+c+d)");
    assert_eq!(eval("a+2*(a+3)"), "3*a+6");
    // The rest stays an expression instead of being flattened into a number.
    assert_eq!(eval("a*(a+b)+a"), "a*(a+b+1)");
}

#[test]
fn repeated_factors_become_powers() {
    assert_eq!(eval("a*a"), "a^2");
    assert_eq!(eval("a*a*a"), "a^3");
    assert_eq!(eval("a^2*a"), "a^3");
    assert_eq!(eval("(a+b)*(a+b)"), "(a+b)^2");
    assert_eq!(eval("(a+b)^2"), "(a+b)^2");
    assert_eq!(eval("a^(-b)"), "a^(-b)");
    assert_eq!(eval("a/0"), "a/0");
    assert_eq!(eval("a*1"), "a");
    assert_eq!(eval("0*a"), "0");
    assert_eq!(eval("a*1/3"), "a/3");
    assert_eq!(eval("1/3*3*a"), "a");
}

#[test]
fn decimal_literals_make_a_result_inexact() {
    // Rules 1-4: one decimal point anywhere turns the division into a float.
    assert_eq!(eval("1/3"), "1/3");
    assert_eq!(eval("1./3"), "0.3333333333");
    assert_eq!(eval("1/3."), "0.3333333333");
    assert_eq!(eval("1./3."), "0.3333333333");
    assert_eq!(eval("1.0/3"), "0.3333333333");
    assert_eq!(eval("1e3/3"), "333.3333333");
    assert_eq!(eval("(1+2)/3"), "1");
    assert_eq!(eval("2."), "2");
}

#[test]
fn decimal_marker_never_reaches_rendered_output() {
    // The internal `__dec` marker pins exactness but is never shown, so a
    // decimal literal next to a free symbol still reads as a plain number.
    assert_eq!(eval("x+1.5"), "x+1.5");
    assert_eq!(eval("1.5+x"), "x+1.5");
    assert_eq!(eval("x-1.5"), "x-1.5");
    assert_eq!(eval("x*2.5"), "2.5*x");
    assert_eq!(eval("x+1e3"), "x+1000");
    assert_eq!(eval("x+1.5+2.5"), "x+4");
    // Inexactness survives the marker's removal: a float still makes the
    // division inexact, while the exact form stays a rational.
    assert_eq!(eval("1./3"), "0.3333333333");
    assert_eq!(eval("1/3"), "1/3");
    assert_eq!(eval("2."), "2");
}

#[test]
fn arg_and_conjugate_cover_the_complex_plane() {
    // `arg` is the principal argument in (-pi, pi]; `conjugate` flips `im`.
    assert_eq!(eval("arg(1)"), "0");
    assert_eq!(eval("arg(0)"), "0");
    assert_eq!(eval("arg(-1)"), "3.141592654");
    assert_eq!(eval("arg(I)"), "1.570796327");
    assert_eq!(eval("arg(-I)"), "-1.570796327");
    // atan2(im, re): the quadrant matters, so `3+4*I` is not `4+3*I`.
    assert_eq!(eval("arg(1+I)"), "0.7853981634");
    assert_eq!(eval("arg(3+4*I)"), "0.927295218");
    assert_eq!(eval("arg(4+3*I)"), "0.6435011088");
    assert_eq!(eval("arg(-1-I)"), "-2.35619449");
    assert_eq!(eval("arg(-3-4*I)"), "-2.214297436");
    assert_eq!(eval("conjugate(1+I)"), "1-I");
    assert_eq!(eval("conjugate(3-4*I)"), "3+4*I");
    assert_eq!(eval("conjugate(5)"), "5");
    assert_eq!(eval("conjugate(sqrt(-1))"), "-I");
    assert_eq!(eval("re(conjugate(3+4*I))"), "3");
    assert_eq!(eval("im(conjugate(3+4*I))"), "-4");
    // Arbitrary precision agrees with the double, and the exact angles win.
    assert_eq!(eval("evalf(arg(3+4*I), 20)"), "0.92729521800161223243");
    assert_eq!(eval("evalf(arg(I), 20)"), "1.5707963267948966192");
    assert_eq!(eval("evalf(arg(-1), 20)"), "3.1415926535897932385");
    assert_eq!(eval("evalf(arg(exp(I*pi/3)), 20)"), "1.0471975511965977462");
    assert_eq!(
        eval("evalf(arg(sqrt(2)+sqrt(2)*I), 20)"),
        "0.78539816339744830962"
    );
    assert_eq!(eval("evalf(abs(3+4*I), 20)"), "5");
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
    assert_eq!(eval("GAMMA(5)"), "24");
    // `erf` now runs as an incomplete gamma, not the 1e-7 polynomial fit.
    assert_eq!(eval("erf(1)"), "0.8427007929");
    assert_eq!(eval("erf(2)"), "0.995322265");
    assert_eq!(eval("erf(0)"), "0");
    assert_eq!(eval("hypot(3,4)"), "5");
    assert_eq!(eval("gcd(48,18)"), "6");
    assert_eq!(eval("nroot(-27,3)"), "-3");
    // Maple reports an error for a negative-integer factorial.
    assert!(
        run("(-5)!\n:quit\n")[0].starts_with("error: factorial of negative integer -5")
    );
    // Complex factorial and Gamma follow Maple onto the complex plane.
    assert_eq!(eval("GAMMA(1+2*I)"), "0.1519040027+0.01980488016*I");
    assert_eq!(eval("factorial(-3.*I)"), "0.01929275896-0.03389601054*I");
    // Bare `gamma` is Maple's Euler–Mascheroni constant, not the function.
    assert_eq!(eval("gamma"), "0.5772156649");
}

#[test]
fn sign_uses_the_leading_coefficient_sign() {
    // Maple's `sign` is a polynomial command: zero has sign `1`, while
    // `signum` keeps its `-1/0/1` convention.
    assert_eq!(eval("sign(0)"), "1");
    assert_eq!(eval("sign(-0)"), "1");
    assert_eq!(eval("sign(0.0)"), "1");
    assert_eq!(eval("sign(-3.5)"), "-1");
    assert_eq!(eval("sign(2)"), "1");
}

#[test]
fn surd_follows_the_maple_help_examples() {
    let lines = run(
        r#"surd(-1,3)
surd(8,3)
surd(-8,3)
surd(-1,2)
surd(x,n)
root(8,3)
convert(surd(x,n),power)
convert((9*x)^(1/3),surd)
convert(3^(1/3)*x^(1/2)*a^b+f((-2)^(1/5)*x^(1/n)),surd)
simplify((-8)^(1/3),radical)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "-1",
            "2",
            "-2",
            "I",
            "root(x, n)",
            "2",
            "x^(1/n)",
            "3^(2/3)*root(x, 3)",
            "3^(1/3)*sqrt(x)*a^b+f((-2)^(1/5)*root(x, n))",
            "1+I*sqrt(3)",
        ]
    );
}

#[test]
fn sq2factor_follows_the_maple_help_examples() {
    let lines = run(
        r#"sq2factor((1-sqrt(2))^(-4))
sq2factor(83424959)
expand((9503+1855*sqrt(2))*(9503-1855*sqrt(2)))
sq2factor(9232-932*sqrt(2))
expand((sqrt(2))^5*(sqrt(2)-1)*(1+3*sqrt(2))*(5+sqrt(2))*(17+59*sqrt(2)))
Sq2factor(7)
numtheory[sq2factor](7)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "(1+sqrt(2))^4",
            "(9503+1855*sqrt(2))*(9503-1855*sqrt(2))",
            "83424959",
            "(sqrt(2))^5*(sqrt(2)-1)*(1+3*sqrt(2))*(5+sqrt(2))*(17+59*sqrt(2))",
            "9232-932*sqrt(2)",
            "(3+sqrt(2))*(3-sqrt(2))",
            "(3+sqrt(2))*(3-sqrt(2))",
        ]
    );
}

#[test]
fn sign_follows_the_maple_help_examples() {
    let lines = run(
        r#"expr := 3*x^2*y^4-2*x*y^5+x
sign(0)
sign(-2/3)
sign(expr)
sign(expr,x,y)
sign(expr,y,x)
sign(expr,y,x,'a')
a
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "3*x^2*y^4+x-2*x*y^5",
            "1",
            "-1",
            "1",
            "1",
            "-1",
            "-1",
            "x*y^5",
        ]
    );
}

#[test]
fn signum_and_surd_take_maple_names() {
    // `signum` is Maple's name for `sign`, and on the complex plane both
    // follow Maple's `z/|z|` rule.
    assert_eq!(eval("signum(-3.5)"), "-1");
    assert_eq!(eval("signum(0)"), "0");
    assert_eq!(eval("signum(a)"), "signum(a)");
    assert_eq!(eval("signum(3+4*I)"), "3/5+(4/5)*I");
    assert_eq!(eval("signum(I)"), "I");
    assert_eq!(eval("signum(1+2*I)"), "sqrt(5)/5+(2/5)*I*sqrt(5)");
    assert_eq!(eval("sign(3+4*I)"), "3/5+(4/5)*I");
    assert_eq!(eval("signum(0.0+0.0*I)"), "0");
    assert_eq!(eval("evalf(signum(-3.5),5)"), "-1");
    assert_eq!(eval("evalf(signum(I),10)"), "I");
    assert_eq!(
        eval("evalf(signum(1+2*I),12)"),
        "0.4472135955+0.894427191*I"
    );
    // `surd` is Maple's root function: an odd degree keeps the sign of a
    // negative base, an even degree stays on the principal branch.
    assert_eq!(eval("surd(27,3)"), "3");
    assert_eq!(eval("surd(-27,3)"), "-3");
    assert_eq!(eval("surd(-8,2)"), "2*I*sqrt(2)");
    assert_eq!(eval("evalf(surd(-8,3),30)"), "-2");
    assert_eq!(eval("evalf(surd(-8,2),15)"), "2.82842712474619*I");
}

#[test]
fn float_complex_zero_stays_a_real() {
    // `0.0+0.0*I` used to fall through `to_f64` as a NaN and print
    // `undefined`; a vanished imaginary part is just the real number.
    assert_eq!(eval("0.0+0.0*I"), "0");
    assert_eq!(eval("0.0*I+0.0"), "0");
    assert_eq!(eval("1.0+0.0*I"), "1");
    assert_eq!(eval("sign(0.0+0.0*I)"), "0");
}

#[test]
fn eval_substitutes_and_evaluates_what_it_can() {
    assert_eq!(eval("eval(x^2+1, x=3)"), "10");
    assert_eq!(eval("eval(a*x+b, x=3)"), "3*a+b");
    assert_eq!(eval("eval(x+y, x=2, y=3)"), "5");
    assert_eq!(eval("eval(x^2, x=y+1)"), "(y+1)^2");
    // A binding that is not an equation is echoed rather than rejected.
    assert_eq!(eval("eval(5)"), "5");
    // Symbols already assigned are read before the substitution.
    let lines = run("a := 5\neval(a*x, x=2)\n:quit\n");
    assert_eq!(lines, vec!["5", "10"]);
}

#[test]
fn limit_approaches_from_both_sides() {
    // A continuous point is answered by substitution, keeping it exact.
    assert_eq!(eval("limit(x^2, x=3)"), "9");
    assert_eq!(eval("limit(sin(x), x=pi)"), "0");
    // A 0/0 form is answered by probing both sides.
    assert_eq!(eval("limit(sin(x)/x, x=0)"), "1");
    assert_eq!(eval("limit((1-cos(x))/x, x=0)"), "0");
    // A pole blows up, and both sides have to agree on the sign.
    assert_eq!(eval("limit(1/x, x=0)"), "undefined");
    assert_eq!(eval("limit(1/x^2, x=0)"), "infinity");
    assert_eq!(eval("limit(-1/x^2, x=0)"), "-infinity");
    // Limits at infinity walk outwards instead of inwards.
    assert_eq!(eval("limit(1/x, x=infinity)"), "0");
    assert_eq!(eval("limit(x^2, x=infinity)"), "infinity");
    assert_eq!(eval("limit(-x^2, x=infinity)"), "-infinity");
    assert_eq!(eval("limit(sin(x), x=infinity)"), "undefined");
}

#[test]
fn diff_takes_derivatives_like_maple() {
    // Powers, products and the chain rule, one rule at a time.
    assert_eq!(eval("diff(x^2, x)"), "2*x");
    assert_eq!(eval("diff(3*x^2+2*x+1, x)"), "6*x+2");
    assert_eq!(eval("diff(x*sin(x), x)"), "sin(x)+x*cos(x)");
    assert_eq!(eval("diff(x^x, x)"), "x^x*(ln(x)+1)");
    assert_eq!(eval("diff(2^x, x)"), "2^x*ln(2)");
    // The quotient rule puts the terms over one denominator.
    assert_eq!(eval("diff(sin(x)/x, x)"), "(x*cos(x)-sin(x))/x^2");
    assert_eq!(eval("diff(a/x^2, x)"), "(-2*a)/x^3");
    assert_eq!(eval("diff(x/(1-x), x)"), "1/(x^2-2*x+1)");
    // Every Maple name differentiates through its outer rule.
    assert_eq!(eval("diff(ln(x), x)"), "1/x");
    assert_eq!(eval("diff(log10(x), x)"), "1/(x*ln(10))");
    assert_eq!(eval("diff(exp(x), x)"), "exp(x)");
    assert_eq!(eval("diff(abs(x), x)"), "abs(1, x)");
    assert_eq!(eval("abs(2, x)"), "signum(1, x)");
    assert_eq!(eval("diff(signum(x), x)"), "signum(1, x)");
    assert_eq!(eval("diff(atan(x), x)"), "1/(x^2+1)");
    assert_eq!(eval("diff(arcsin(x), x)"), "1/sqrt(1-x^2)");
    assert_eq!(eval("diff(tan(x), x)"), "sec(x)^2");
    assert_eq!(eval("diff(sqrt(x), x)"), "1/(2*sqrt(x))");
    assert_eq!(eval("diff(erf(x), x)"), "(2*exp(-x^2))/sqrt(pi)");
    // A repeated variable takes the higher derivative.
    assert_eq!(eval("diff(x^2, x, x)"), "2");
    assert_eq!(eval("diff(sin(x), x, x)"), "-sin(x)");
    // Differentiating with respect to another symbol leaves y alone, and a
    // constant does not move.
    assert_eq!(eval("diff(x*y, x)"), "y");
    assert_eq!(eval("diff(x^2, y)"), "0");
    assert_eq!(eval("diff(5, x)"), "0");
    assert_eq!(eval("diff(a, x)"), "0");
    // A non-differentiable or unknown function is echoed back instead.
    assert_eq!(eval("diff(BesselJ(1, x), x)"), "diff(BesselJ(1, x), x)");
    // Maple's rounding functions differentiate into their f(n, x) form; the
    // derivative is zero away from the discontinuities.
    assert_eq!(eval("diff(trunc(x), x)"), "trunc(1, x)");
    assert_eq!(eval("diff(round(x), x)"), "round(1, x)");
    assert_eq!(eval("diff(frac(x), x)"), "-trunc(1, x)+1");
    assert_eq!(eval("diff(floor(x), x)"), "floor(1, x)");
    assert_eq!(eval("diff(ceil(x), x)"), "ceil(1, x)");
    assert_eq!(eval("floor(1, 3.5)"), "0");
    assert_eq!(eval("trunc(1, 243.422)"), "0");
    assert_eq!(eval("frac(1, 3.5)"), "1");
    assert_eq!(eval("diff(x^2, 2)"), "diff(x^2, 2)");
    // The result is an ordinary expression, so eval() still reads it.
    assert_eq!(eval("eval(diff(x^2, x), x=3)"), "6");
}

#[test]
fn fdiff_computes_numerical_derivatives_like_maple() {
    // The basic calling sequences, with and without the redundant variable.
    assert_eq!(eval("fdiff(cos(x), x=1)"), "-0.8414709848");
    assert_eq!(eval("fdiff(cos(x), x, x=1)"), "-0.8414709848");
    assert_eq!(eval("fdiff(x^2*y, [x,y], [x=2,y=3])"), "4.000000000");
    // Special functions: the order can be the differentiated variable, and a
    // bare procedure name takes its argument positions from the point list.
    assert_eq!(eval("fdiff(BesselJ(a,1/2), a=1/3)"), "-0.8196217810");
    assert_eq!(eval("fdiff(BesselJ, [1], [1/3,1/2])"), "-0.8196217810");
    // Maple's cut-branch LegendreP and a repeated mixed derivative.
    assert_eq!(
        eval("fdiff(LegendreP(a,b,x), [a,a,b,b], [a=1/2,b=3/2,x=7/5])"),
        "-3.553866479"
    );
    // The help page's three translations to evalf all reach the same path.
    assert_eq!(
        eval("evalf(eval(diff(BesselJ(a,1/2), a), a=1/3))"),
        "-0.8196217810"
    );
    assert_eq!(
        eval("evalf(Eval(Diff(BesselJ(a,1/2), a), a=1/3))"),
        "-0.8196217810"
    );
    assert_eq!(
        eval("evalf(Eval(Diff(BesselJ(a,1/2), a), a=1/3), 20)"),
        "-0.81962178099971884385"
    );
    assert_eq!(eval("evalf(D[1](BesselJ)(1/3,1/2))"), "-0.8196217810");
    assert_eq!(
        eval("D[1,1,2,2](LegendreP)(1/2,3/2,7/5)"),
        "-3.553866479"
    );
}

#[test]
fn fdiff_workprec_controls_the_working_precision() {
    // A rapidly changing polynomial near a large evaluation point: the
    // default loses digits to cancellation, and workprec buys them back.
    assert_eq!(
        eval("fdiff(9000*x^5+1, x=500000000/3)"),
        "3.47200000 * 10^37"
    );
    assert_eq!(
        eval("fdiff(9000*x^5+1, x=500000000/3, workprec=1.1)"),
        "3.472220000 * 10^37"
    );
    assert_eq!(
        eval("fdiff(9000*x^5+1, x=500000000/3, workprec=1.3)"),
        "3.472222200 * 10^37"
    );
    assert_eq!(
        eval("fdiff(9000*x^5+1, x=500000000/3, workprec=1.5)"),
        "3.472222222 * 10^37"
    );
    // Assigned functions and points are resolved before fdiff sees them.
    let output = run("f := 9000*x^5+1\na := 500000000/3\nfdiff(f, x=a)\n:quit\n");
    assert_eq!(output.last().map(String::as_str), Some("3.47200000 * 10^37"));
}

#[test]
fn evalf_calls_user_defined_function_hooks() {
    let output = run(
        "NewFunction := proc(x) local s; if type(x,'complex'('float')) then s := evalf('NewFunction'(x)); if type(s,'complex'('float')) then return s; end if; end if; return 2*x; end proc:\n`evalf/NewFunction` := proc(xx) local x; x := evalf(xx); if not type(x, 'complex'('float')) then return 'NewFunction'(x); end if; return 2.01*x; end proc:\nevalf(NewFunction(Pi))\n`evalf/NewFunction`(Pi)\nevalf('NewFunction'(Pi))\nNewFunction(3)\nNewFunction(3.0)\n:quit\n",
    );
    let answers = &output[output.len() - 5..];
    assert_eq!(answers[0], "6.283185308");
    assert_eq!(answers[1], "6.314601235");
    assert_eq!(answers[2], "6.314601235");
    assert_eq!(answers[3], "6");
    assert_eq!(answers[4], "6.030");
}

#[test]
fn evalf_calls_user_defined_constant_hooks() {
    let output = run(
        "`evalf/constant/K` := proc() Pi/7 end proc\nevalf(K)\nevalf(K+1)\nevalf(K, 20)\n:quit\n",
    );
    let answers = &output[output.len() - 3..];
    assert_eq!(answers[0], "0.4487989506");
    assert_eq!(answers[1], "1.448798951");
    assert_eq!(answers[2], "0.4487989505128276055");
}

#[test]
fn solve_reads_polynomial_equations() {
    assert_eq!(eval("solve(x=5, x)"), "5");
    assert_eq!(eval("solve(2*x-10=0, x)"), "5");
    assert_eq!(eval("solve(3*x+6, x)"), "-2");
    // Two roots come back as a set, the way Maple reports them.
    assert_eq!(eval("solve(x^2=1, x)"), "{1, -1}");
    assert_eq!(eval("solve(x^2-4, x)"), "{2, -2}");
    // A double root is one answer; an irrational root stays exact.
    assert_eq!(eval("solve(x^2-4*x+4, x)"), "2");
    assert_eq!(eval("solve(x^2-2, x)"), "{sqrt(2), -sqrt(2)}");
    assert_eq!(eval("evalf(sqrt(2), 10)"), "1.414213562");
    // Degrees three and above are solved when they split into rational-linear
    // and quadratic factors; the quadratic part keeps its exact radicals.
    assert_eq!(
        eval("solve(x^3-1, x)"),
        "{1, -1/2+(1/2)*I*sqrt(3), -1/2-(1/2)*I*sqrt(3)}"
    );
    assert_eq!(eval("solve(x^4-1, x)"), "{1, -1, I, -I}");
    assert_eq!(eval("solve(x^3-3*x^2+3*x-1, x)"), "1");
    // An irreducible higher-degree factor still comes back unchanged rather
    // than reporting an incomplete solution set.
    assert_eq!(eval("solve(x^3-2, x)"), "solve(x^3-2, x)");
}

#[test]
fn isolate_solves_linear_and_quadratic_equations() {
    assert_eq!(eval("isolate(x=5, x)"), "x=5");
    assert_eq!(eval("isolate(2*x+3, x)"), "x=-3/2");
    assert_eq!(eval("isolate(a*x+b, x)"), "x=-b/a");
    assert_eq!(eval("isolate(x^2-4, x)"), "x=-2");
    assert_eq!(eval("isolate(x^2-5*x+6, x)"), "x=2");
    assert_eq!(eval("isolate(x^3-1, x)"), "isolate(x^3-1, x)");
}

#[test]
fn isolve_handles_families_systems_and_inequalities() {
    assert_eq!(
        eval("isolve(3*x-4*y = 7)"),
        "{x=5+4*_Z1, y=2+3*_Z1}"
    );
    assert_eq!(
        eval("isolve(3*x-4*y = 7, a)"),
        "{x=5+4*a, y=2+3*a}"
    );
    assert_eq!(
        eval("isolve({x+y = 14, 3*x-4*y = 7})"),
        "{x=9, y=5}"
    );
    assert_eq!(eval("isolve(2*x = 4)"), "{x=2}");
    assert_eq!(run("isolve(2*x = 5)\n:quit\n"), Vec::<String>::new());
    assert_eq!(run("isolve(x^2 = 3)\n:quit\n"), Vec::<String>::new());
    assert_eq!(
        run("isolve({x+2*y = 8, 4*x-y = 7})\n:quit\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        eval("isolve({c = d, d = 1, b <= 1, -a <= 0, -b <= 0, a < 1})"),
        "{{a=0, b=0, c=1, d=1}, {a=0, b=1, c=1, d=1}}"
    );
}

#[test]
fn eliminate_removes_variables_from_linear_systems() {
    assert_eq!(
        eval("eliminate({x+y=3, x-y=1}, x)"),
        "[{x=-y+3}, {-2*y+2}]"
    );
    assert_eq!(
        eval("eliminate({x+y=3, x-y=1}, {x})"),
        "[{x=-y+3}, {-2*y+2}]"
    );
    assert_eq!(
        eval("eliminate({x+y=1, y+z=2}, [x,y])"),
        "[{x=-y+1, y=-z+2}, {}]"
    );
    assert_eq!(
        eval("eliminate({x^2+y=1}, x)"),
        "eliminate({x^2+y=1}, x)"
    );
}

#[test]
fn simplify_folds_what_became_constant() {
    assert_eq!(eval("simplify(1+2*3)"), "7");
    assert_eq!(eval("simplify(2)"), "2");
    // The printer already collects like terms for the symbolic half.
    assert_eq!(eval("simplify(x+2*x)"), "3*x");
}

#[test]
fn simplify_applies_the_standard_identities() {
    // Pythagorean relation and its variants.
    assert_eq!(eval("simplify(sin(x)^2+cos(x)^2)"), "1");
    assert_eq!(eval("simplify(-sin(x)^2-cos(x)^2)"), "-1");
    assert_eq!(eval("simplify(1-sin(x)^2)"), "cos(x)^2");
    assert_eq!(eval("simplify(1-cos(x)^2)"), "sin(x)^2");
    assert_eq!(eval("simplify(a+sin(x)^2+cos(x)^2)"), "a+1");
    // Double-angle forms.
    assert_eq!(eval("simplify(2*sin(x)*cos(x))"), "sin(2*x)");
    assert_eq!(eval("simplify(sin(x)*cos(x))"), "sin(2*x)/2");
    assert_eq!(eval("simplify(3*sin(x)*cos(x))"), "3/2*sin(2*x)");
    assert_eq!(eval("simplify(cos(x)^2-sin(x)^2)"), "cos(2*x)");
    assert_eq!(eval("simplify(sin(x)^2-cos(x)^2)"), "-cos(2*x)");
    // Inverses and parity.
    assert_eq!(eval("simplify(exp(ln(x)))"), "x");
    assert_eq!(eval("simplify(exp(x)*exp(-x))"), "1");
    assert_eq!(eval("simplify(exp(a)*exp(b))"), "exp(a+b)");
    assert_eq!(eval("simplify(abs(-x))"), "abs(x)");
    assert_eq!(eval("simplify(abs(x)^2)"), "x^2");
    assert_eq!(eval("simplify(sin(-x))"), "-sin(x)");
    assert_eq!(eval("simplify(cos(-x))"), "cos(x)");
    // Ratios.
    assert_eq!(eval("simplify(sin(x)/cos(x))"), "tan(x)");
    assert_eq!(eval("simplify(cos(x)/sin(x))"), "cot(x)");
    // Secant/cosecant forms of the Pythagorean relation.
    assert_eq!(eval("simplify(1+tan(x)^2)"), "sec(x)^2");
    assert_eq!(eval("simplify(1+cot(x)^2)"), "csc(x)^2");
    assert_eq!(eval("simplify(-1-tan(x)^2)"), "-sec(x)^2");
    // Hyperbolic identities.
    assert_eq!(eval("simplify(cosh(x)^2-sinh(x)^2)"), "1");
    assert_eq!(eval("simplify(cosh(x)^2+sinh(x)^2)"), "cosh(2*x)");
    assert_eq!(eval("simplify(2*sinh(x)*cosh(x))"), "sinh(2*x)");
    assert_eq!(eval("simplify(-cosh(x)^2+sinh(x)^2)"), "-1");
    // A sum of logarithms folds into one.
    assert_eq!(eval("simplify(ln(x)+ln(y))"), "ln(x*y)");
    assert_eq!(eval("simplify(ln(x)-ln(y))"), "ln(x/y)");
    assert_eq!(eval("simplify(2*ln(x)+ln(y))"), "ln(x^2*y)");
    // Assumption-dependent rewrites are left alone.
    assert_eq!(eval("simplify(sqrt(x^2))"), "sqrt(x^2)");
}

#[test]
fn simplify_folds_square_roots_and_reciprocal_powers() {
    // Two equal square roots multiply back to their radicand.
    assert_eq!(eval("simplify(sqrt(x)*sqrt(x))"), "x");
    assert_eq!(eval("simplify(x^(1/2)*x^(1/2))"), "x");
    assert_eq!(eval("simplify(sqrt(x)*x^(1/2))"), "x");
    // A root raised to its own index is the radicand.
    assert_eq!(eval("simplify((x^(1/2))^2)"), "x");
    assert_eq!(eval("simplify((x^(1/3))^3)"), "x");
    // A square root of an unknown sign still needs an assumption.
    assert_eq!(eval("simplify(sqrt(x^2))"), "sqrt(x^2)");
}

#[test]
fn simplify_folds_fractional_powers() {
    // Repeated equal roots add their exponents instead of staying `(x^(1/3))^2`.
    assert_eq!(eval("simplify(x^(1/3)*x^(1/3))"), "x^(2/3)");
    assert_eq!(eval("simplify(x^(1/3)*x^(1/3)*x^(1/3))"), "x");
    assert_eq!(eval("simplify(x^(2/3)*x^(1/3))"), "x");
    assert_eq!(eval("simplify(x^(1/2)*x^(1/3))"), "x^(5/6)");
    assert_eq!(eval("simplify(x^(1/3)*x)"), "x^(4/3)");
    assert_eq!(eval("simplify(x^(1/4)*x^(1/4))"), "x^(1/2)");
    // Different bases are left alone.
    assert_eq!(eval("simplify(x^(1/3)*y^(1/3))"), "x^(1/3)*y^(1/3)");
}

#[test]
fn simplify_combines_negative_integer_powers() {
    assert_eq!(eval("simplify(x^(-2)*x^3)"), "x");
    assert_eq!(eval("simplify(x^(-1)*x)"), "1");
    assert_eq!(eval("simplify(x^(-1)*x^(-1))"), "1/x^2");
    assert_eq!(eval("simplify(x^2*x^(-2))"), "1");
    assert_eq!(eval("simplify(2*x^(-2)*x^3)"), "2*x");
    assert_eq!(eval("simplify(x^(-1)*y^(-2))"), "1/(x*y^2)");
}

#[test]
fn simplify_cancels_and_combines_rational_expressions() {
    // Common polynomial factors cancel.
    assert_eq!(eval("simplify((x^2-1)/(x-1))"), "x+1");
    assert_eq!(eval("simplify((x^3-1)/(x-1))"), "x^2+x+1");
    assert_eq!(eval("simplify((x+1)/(x^2-1))"), "1/(x-1)");
    assert_eq!(eval("simplify((x^2+2*x+1)/(x^2-1))"), "(x+1)/(x-1)");
    assert_eq!(eval("simplify((x*y)/(x*z))"), "y/z");
    // Numeric content is reduced to lowest terms.
    assert_eq!(eval("simplify((2*x)/(4*y))"), "x/(2*y)");
    assert_eq!(eval("simplify((6*x)/(9*y))"), "(2*x)/(3*y)");
    assert_eq!(eval("simplify((2*x+2)/(4*y))"), "(x+1)/(2*y)");
    // A sum of fractions is gathered over one denominator.
    assert_eq!(eval("simplify(1/x+1/y)"), "(x+y)/(x*y)");
    assert_eq!(eval("simplify(a/b+b/a)"), "(a^2+b^2)/(a*b)");
    assert_eq!(eval("simplify(1/(x+1)+1/(x+2))"), "(2*x+3)/(x^2+3*x+2)");
    assert_eq!(eval("simplify(x/(x+1)+1/(x+1))"), "1");
    // Rational expressions with no quotient keep their given shape.
    assert_eq!(eval("simplify((x+1)*(x+2))"), "(x+1)*(x+2)");
    assert_eq!(eval("simplify((x+1)^2)"), "(x+1)^2");
}

#[test]
fn simplify_with_trig_uses_the_trigonometric_rules() {
    // Pythagorean relation, both families.
    assert_eq!(eval("simplify(sin(x)^2+cos(x)^2, trig)"), "1");
    assert_eq!(eval("simplify(cosh(x)^2-sinh(x)^2, trig)"), "1");
    assert_eq!(eval("simplify(1-cos(x)^2, trig)"), "sin(x)^2");
    assert_eq!(eval("simplify(1+sinh(x)^2, trig)"), "cosh(x)^2");
    assert_eq!(eval("simplify(cosh(x)^2-1, trig)"), "sinh(x)^2");
    // Multiple angles are pulled back to a common angle first.
    assert_eq!(eval("simplify(cos(2*x)+sin(x)^2, trig)"), "cos(x)^2");
    assert_eq!(eval("simplify(cos(4*x)+sin(2*x)^2, trig)"), "cos(2*x)^2");
    // Factoring and cancellation.
    assert_eq!(
        eval("simplify(sin(x)*cos(x)^2-cos(x)^3+cos(x), trig)"),
        "cos(x)*sin(x)*(cos(x)+sin(x))"
    );
    assert_eq!(
        eval("simplify((1-cos(x)^2+sin(x)*cos(x))/(sin(x)*cos(x)+cos(x)^2), trig)"),
        "tan(x)"
    );
    assert_eq!(eval("simplify(sin(x)/cos(x), trig)"), "tan(x)");
    assert_eq!(eval("simplify(cos(x)/sin(x), trig)"), "cot(x)");
    // A bare `sin(x)^n` stays put, matching Maple's help page.
    assert_eq!(eval("simplify(sin(x)^3, trig)"), "sin(x)^3");
    assert_eq!(eval("simplify(sin(x)^4, trig)"), "sin(x)^4");
    // Unlike the one-argument form, this path does not introduce double angles.
    assert_eq!(eval("simplify(2*sin(x)*cos(x), trig)"), "2*cos(x)*sin(x)");
}

#[test]
fn simplify_with_sqrt_option_matches_maple_help_page() {
    // Square factors come out of a numeric radicand.
    assert_eq!(eval("simplify(sqrt(90/121), sqrt)"), "3*sqrt(10)/11");
    assert_eq!(eval("simplify(sqrt(50), sqrt)"), "5*sqrt(2)");
    // `sqrt(x^2)` keeps the sign in `csgn` unless an assumption settles it.
    assert_eq!(eval("simplify(sqrt(x^2), sqrt)"), "csgn(x)*x");
    assert_eq!(eval("simplify(sqrt(x^4), sqrt)"), "x^2");
    assert_eq!(eval("simplify((x^2)^(1/2), sqrt)"), "csgn(x)*x");
    // A polynomial is factored first, exposing its square.
    assert_eq!(
        eval("simplify(sqrt(10*x^2+60*x+90), sqrt)"),
        "sqrt(10)*csgn(x+3)*(x+3)"
    );
    // Square factors are taken from a product.
    assert_eq!(eval("simplify(sqrt(18*x^2), sqrt)"), "3*sqrt(2)*csgn(x)*x");
    // Two radicals that meet still cancel.
    assert_eq!(eval("simplify(sqrt(6)-sqrt(2)*sqrt(3), sqrt)"), "0");
    // The identity pass keeps working alongside the option.
    assert_eq!(
        eval("simplify(sqrt(x^2)+sin(x)^2+cos(x)^2, sqrt)"),
        "csgn(x)*x+1"
    );
}

#[test]
fn simplify_with_radical_option_extracts_perfect_powers() {
    // A cube root keeps the part that is not a perfect cube.
    assert_eq!(eval("simplify(24^(1/3), radical)"), "2*3^(1/3)");
    // A negative exponent is rationalised rather than left in the denominator.
    assert_eq!(eval("simplify(24^(-1/3), radical)"), "1/6*3^(2/3)");
    // Each radicand is reduced on its own.
    assert_eq!(
        eval("simplify(6^(1/3)+25^(1/3), radical)"),
        "6^(1/3)+5^(2/3)"
    );
    assert_eq!(eval("simplify(50^(1/2), radical)"), "5*sqrt(2)");
    // Perfect powers move completely outside the root.
    assert_eq!(eval("simplify(16^(1/4), radical)"), "2");
    assert_eq!(eval("simplify(81^(1/4), radical)"), "3");
    assert_eq!(eval("simplify(32^(2/5), radical)"), "4");
    // A product's perfect parts come out factor by factor.
    assert_eq!(eval("simplify((8*x^3)^(1/3), radical)"), "2*x");
    assert_eq!(eval("simplify((24*x^3)^(1/3), radical)"), "2*x*3^(1/3)");
    // `radical` uses the principal branch, unlike ordinary signed-real powers.
    assert_eq!(eval("simplify((-8)^(1/3), radical)"), "1+I*sqrt(3)");
}

#[test]
fn simplify_with_power_option_combines_and_flattens_powers() {
    // Same base, symbolic exponents.
    assert_eq!(eval("simplify(x^a*x^b, power)"), "x^(a+b)");
    assert_eq!(eval("simplify(x^a*x^b*x^c, power)"), "x^(a+b+c)");
    assert_eq!(eval("simplify(x^a*x, power)"), "x^(a+1)");
    assert_eq!(eval("simplify(x^2*x^3, power)"), "x^5");
    // A power of a power is flattened when the outer exponent is an integer,
    // and for any exponent only under `symbolic`.
    assert_eq!(eval("simplify((x^2)^3, power)"), "x^6");
    assert_eq!(eval("simplify((a^b)^c, power)"), "(a^b)^c");
    assert_eq!(eval("simplify((a^b)^c, power, symbolic)"), "a^(b*c)");
    assert_eq!(eval("simplify((x^a)^2, power)"), "x^(2*a)");
    // `exp(c*ln(u))` comes down to a power.
    assert_eq!(eval("simplify(exp(5*ln(x)), power)"), "x^5");
    assert_eq!(eval("simplify(exp(5*ln(x)+1), power)"), "e*x^5");
    assert_eq!(eval("simplify(exp(a+ln(b)), power)"), "b*exp(a)");
    // Logarithms are only split when `symbolic` says branches do not matter.
    assert_eq!(eval("simplify(ln(x*y), power)"), "ln(x*y)");
    assert_eq!(eval("simplify(ln(x*y), power, symbolic)"), "ln(x)+ln(y)");
    assert_eq!(eval("simplify(ln(x^3), power, symbolic)"), "3*ln(x)");
    assert_eq!(eval("simplify(ln(x^3), power)"), "ln(x^3)");
}

#[test]
fn simplify_with_ln_option_factors_and_uses_assumptions() {
    // An integer argument factors into a sum of logarithms.
    assert_eq!(
        eval("simplify(ln(345366), ln)"),
        "ln(2)+2*ln(3)+ln(7)+ln(2741)"
    );
    assert_eq!(eval("simplify(ln(12), ln)"), "2*ln(2)+ln(3)");
    // The integer content of a sum moves outside the logarithm.
    assert_eq!(eval("simplify(ln(-40*a+15*b), ln)"), "ln(5)+ln(-8*a+3*b)");
    // Without an assumption a product or power stays whole.
    assert_eq!(eval("simplify(ln(x*y), ln)"), "ln(x*y)");
    assert_eq!(eval("simplify(ln(x^3), ln)"), "ln(x^3)");
    assert_eq!(eval("simplify(ln(exp(x)), ln)"), "ln(exp(x))");
    // A positive assumption lets products, quotients and powers split.
    assert_eq!(
        eval("simplify(ln(x*y), ln, assume=positive)"),
        "ln(x)+ln(y)"
    );
    assert_eq!(
        eval("simplify(ln(x/y), ln, assume=positive)"),
        "ln(x)-ln(y)"
    );
    assert_eq!(eval("simplify(ln(x^3), ln, assume=positive)"), "3*ln(x)");
    // A negative factor contributes `I*pi`.
    assert_eq!(eval("simplify(ln(-x), ln, assume=positive)"), "I*pi+ln(x)");
    // A real assumption unwraps `ln(exp(x))`.
    assert_eq!(eval("simplify(ln(exp(x)), ln, assume=real)"), "x");
    assert_eq!(eval("simplify(ln(exp(x)), assume=real)"), "x");
    // `symbolic` also allows the formal split.
    assert_eq!(eval("simplify(ln(x*y), ln, symbolic)"), "ln(x)+ln(y)");
    // Plain `simplify` still leaves the logarithm alone.
    assert_eq!(eval("simplify(ln(x*y))"), "ln(x*y)");
}

#[test]
fn mod_reduces_polynomial_coefficients() {
    // `mod` reduces every coefficient of an exact polynomial, like Maple.
    assert_eq!(eval("(3*x^2+1) mod 2"), "x^2+1");
    assert_eq!(eval("(x+1)^2 mod 3"), "x^2+2*x+1");
    assert_eq!(eval("(x-5) mod 3"), "x+1");
    assert_eq!(eval("(x*y+3) mod 2"), "x*y+1");
    // A denominator is inverted mod the modulus.
    assert_eq!(eval("(1/2*x+5) mod 3"), "2*x+2");
    // `modp1` is the dense modular-polynomial spelling.
    assert_eq!(eval("modp1(x^2+3, 2)"), "x^2+1");
    // The inert `Mod` form stays put; only the operator computes.
    assert_eq!(eval("Mod(x^2+1, 2)"), "Mod(x^2+1, 2)");
    // Non-polynomial arguments keep the symbolic remainder.
    assert_eq!(eval("sin(x) mod 2"), "sin(x) mod 2");
}

#[test]
fn inert_power_computes_under_mod_and_modp1() {
    // Maple's inert `Power(a, n)` placeholder: display-only on its own.
    assert_eq!(eval("Power(x+1, 3)"), "Power(x+1, 3)");
    // `mod` and `modp1` consume the inert form and reduce the exact answer.
    assert_eq!(eval("Power(x+1, 3) mod 2"), "x^2+x^3+x+1");
    assert_eq!(eval("Power(x+1, 4) mod 2"), "x^4+1");
    assert_eq!(eval("modp1(Power(x+1, 3), 2)"), "x^2+x^3+x+1");
    assert_eq!(eval("modp1(Power(x+1, 4), 2)"), "x^4+1");
    // The infix `&^` is the same operation as `Power`.
    assert_eq!(eval("x &^ 3"), "Power(x, 3)");
    // Multivariate bases reduce too.
    assert_eq!(eval("Power(x*y+1, 2) mod 2"), "x^2*y^2+1");
    // A numeric inert Power still folds to a number.
    assert_eq!(eval("Power(2, 10)"), "1024");
    assert_eq!(eval("Power(2, 10) mod 3"), "1");
    assert_eq!(eval("modp1(Power(3, 3), 5)"), "2");
    // `RootOf(f, t)` is a finite-field element in GF(p^d).
    assert_eq!(
        eval("modp1(Power(x + RootOf(z^2+1, z), 2), 3)"),
        "x^2+2*x*RootOf(z^2+1, z)+2"
    );
    // A reducible modulus rejects the RootOf instead of inventing a root.
    assert_eq!(
        eval("modp1(Power(x + RootOf(z^2+1, z), 2), 5)"),
        "modp1(Power(x+RootOf(z^2+1, z), 2), 5)"
    );
    // A composite modulus cannot host an adjunct either.
    assert_eq!(
        eval("Power(x + RootOf(z^2+1, z), 2) mod 9"),
        "Power(x+RootOf(z^2+1, z), 2) mod 9"
    );
}

#[test]
fn mod_follows_the_maple_help_examples() {
    let lines = run(
        "modp(12,7)\n\
         12 mod 7\n\
         mods(12,7)\n\
         1/3 mod 7\n\
         5*3 mod 7\n\
         5 &^ 1000 mod 100\n\
         a := 15*x^2+4*x-3 mod 11\n\
         mod := mods\n\
         b := 3*x^2+8*x+9 mod 11\n\
         gcd(a,b)\n\
         g := Gcd(a,b) mod 11\n\
         Divide(a,g,q) mod 11\n\
         q\n\
         factor(x^3+2)\n\
         Factor(x^3+2) mod 5\n\
         alias(alpha=RootOf(y^2+2*y-1,y))\n\
         Normal(1/alpha) mod 5\n\
         Factor(x^3+2,alpha) mod 5\n\
         Expand(x^3+2) mod 5\n\
         :quit\n",
    );
    assert_eq!(
        lines,
        [
            "5",
            "5",
            "-2",
            "5",
            "1",
            "25",
            "4*x^2+4*x+8",
            "mods",
            "3*x^2-3*x-2",
            "1",
            "x+5",
            "true",
            "4*x-5",
            "x^3+2",
            "(x-2)*(x^2+2*x-1)",
            "alpha",
            "alpha+2",
            "(x-2)*(x+alpha+2)*(x-alpha)",
            "x^3+2",
        ]
    );
    // Maple keeps mod's right precedence above +/-: this is 2+((10 mod 3)*4).
    assert_eq!(eval("2 + 10 mod 3 * 4"), "6");
}

#[test]
fn factors_is_inert_and_mod_factors_over_finite_fields() {
    // `Factors` alone stays unevaluated, with or without an extension.
    assert_eq!(eval("Factors(2*x^2+6*x+6)"), "Factors(2*x^2+6*x+6)");
    assert_eq!(
        eval("Factors(2*x^2+6*x+6, RootOf(t^2+t+1,t))"),
        "Factors(2*x^2+6*x+6, RootOf(t^2+t+1, t))"
    );
    // `mod` supplies GF(p): a unit first, then [factor, exponent] pairs.
    assert_eq!(
        eval("mod(Factors(2*x^2+6*x+6),7)"),
        "[2, [[x+4, 1], [x+6, 1]]]"
    );
    assert_eq!(
        eval("mod(Factors(x^5+1),2)"),
        "[1, [[x+1, 1], [x^4+x^3+x^2+x+1, 1]]]"
    );
    // An extension `K = RootOf(...)` keeps the factors over GF(p^d).
    assert_eq!(
        eval("mod(Factors(x^5+1, RootOf(x^2+x+1)),2)"),
        "[1, [[x+1, 1], [x^2+RootOf(_Z^2+_Z+1)*x+1, 1], [x^2+(RootOf(_Z^2+_Z+1)+1)*x+1, 1]]]"
    );
    // Bivariate inputs use Kronecker substitution and recover the factors.
    assert_eq!(
        eval("mod(Factors(x*y^7+x^4*y^2+3*y^5+3*x^3+2*x*y^2+6),7)"),
        "[1, [[x*y^2+3, 1], [y^5+x^3+2, 1]]]"
    );
    assert_eq!(
        eval("mod(Factors(x^2+2*x*y+y^2+x+y+1, RootOf(t^2+t+1,t)),5)"),
        "[1, [[y+x+4*RootOf(t^2+t+1, t), 1], [y+x+(RootOf(t^2+t+1, t)+1), 1]]]"
    );
    // Repeated factors keep their multiplicities, including p-th powers.
    assert_eq!(
        eval("mod(Factors((x+1)^2*(x+2)),2)"),
        "[1, [[x, 1], [x+1, 2]]]"
    );
    assert_eq!(eval("mod(Factors((x+1)^4),2)"), "[1, [[x+1, 4]]]");
}

#[test]
fn evala_factors_over_algebraic_and_function_fields() {
    assert_eq!(
        eval("evala(Factors(2*x^2-1, RootOf(x^2-2)))"),
        "[2, [[x-RootOf(x^2-2)/2, 1], [x+(RootOf(x^2-2))/2, 1]]]"
    );
    assert_eq!(
        eval("evala(Factors(x*y^2-1, RootOf(y^2-x,y)))"),
        "[x, [[y-RootOf(y^2-x, y)/x, 1], [y+(RootOf(y^2-x, y))/x, 1]]]"
    );
    // Unsupported shapes stay inert instead of guessing.
    assert_eq!(
        eval("evala(Factors(x^3-2, RootOf(x^2-2)))"),
        "evala(Factors(x^3-2, RootOf(x^2-2)))"
    );
}

#[test]
fn gcd_is_inert_and_mod_computes_over_finite_fields() {
    // `Gcd` alone stays unevaluated, with or without cofactor names.
    assert_eq!(eval("Gcd(x+2, x+3)"), "Gcd(x+2, x+3)");
    assert_eq!(
        eval("Gcd(x^2+3*x+2, x^2+4*x+3, 's', 't')"),
        "Gcd(x^2+3*x+2, x^2+4*x+3, 's', 't')"
    );
    // `mod` supplies GF(p); the cofactors are the quotients a/g and b/g.
    let lines = run(
        r#"mod(Gcd(x+2, x+3), 7)
mod(Gcd(x^2+3*x+2, x^2+4*x+3, 's', 't'), 11)
s
t
mod(Gcd((x+1)^2*(x+2), (x+1)*(x+3), 's', 't'), 7)
s
t
mod(Gcd((x+y)*(x+1), (x+y)*(x+2), 's', 't'), 7)
s
t
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "1", "x+1", "x+2", "x+3", "x+1", "x^2+3*x+2", "x+3", "x+y", "x+1", "x+2",
        ]
    );
    // A composite modulus leaves the inert call untouched.
    assert_eq!(
        eval("mod(Gcd(x^2+3*x+2, x^2+4*x+3), 9)"),
        "Gcd(x^2+3*x+2, x^2+4*x+3) mod 9"
    );
}

#[test]
fn lcm_is_inert_and_mod_computes_over_finite_fields() {
    assert_eq!(eval("Lcm(x^2+1,x^2+x)"), "Lcm(x^2+1, x^2+x)");
    assert_eq!(eval("Lcm(6,8)"), "Lcm(6, 8)");
    let lines = run(
        r#"mod(Lcm(x^2+1,x^2+x),2)
mod(Lcm(x^2+3*x+2,x^2+4*x+3),11)
mod(Lcm(x^2-1,x^2-2*x+1),3)
mod(Lcm(6,8),7)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "x^3+x",
            "6*x^2+x^3+6",
            "2*x^2+x^3+2*x+1",
            "1",
        ]
    );
    assert_eq!(
        eval("mod(Lcm(x^2+1,x^2+x),4)"),
        "Lcm(x^2+1, x^2+x) mod 4"
    );
}

#[test]
fn modp1_gcd_assigns_the_cofactors() {
    let lines = run(
        r#"modp1(Gcd(x^2+3*x+2, x^2+4*x+3, 's', 't'), 11)
s
t
:quit
"#,
    );
    assert_eq!(lines, vec!["x+1", "x+2", "x+3"]);
}

#[test]
fn evala_gcd_works_over_quadratic_extensions() {
    let lines = run(
        r#"evala(Gcd(x^2-x-2^(1/2)*x+2^(1/2), x^2-2, 's1', 't1'))
s1
t1
evala(Gcd((x^2-z)^2, (x-RootOf(_Z^2-z))^3))
:quit
"#,
    );
    assert_eq!(
        lines,
        vec!["x-sqrt(2)", "x-1", "x+sqrt(2)", "(x-RootOf(_Z^2-z))^2"]
    );
    // The rational GCD is still computed, and a non-quadratic extension stays
    // unevaluated instead of guessing.
    assert_eq!(eval("evala(Gcd(x^2-2, x^2-3))"), "1");
    assert_eq!(
        eval("evala(Gcd(x^3-2, x-RootOf(_Z^3-2)))"),
        "evala(Gcd(x^3-2, x-RootOf(_Z^3-2)))"
    );
}

#[test]
fn rem_quo_divide_and_realroot() {
    let lines = run(
        r#"quo(x^3+x+1, x^2+x+1, x)
rem(x^3+x+1, x^2+x+1, x)
divide(x^3+x+1, x^2+x+1)
r1 := rem(x^3+x+1, x^2+x+1, x, 'q1')
r1
q1
q2 := quo(x^4-3*x+2, x^2-x-1, x, 'r2')
q2
r2
d1 := divide(x^3+x+1, x^2+x+1, 'dq')
d1
dq
d2 := divide(x^3-1, x-1, 'dq2')
d2
dq2
d3 := divide(x^2+1, x+2, 'dq3')
d3
dq3
d4 := divide((x+a)*(x+b), x+a, x, 'dq4')
d4
dq4
rem(a*x^2+b*x+c, x-1, x)
quo(a*x^2+b*x+c, x-1, x)
realroot(x^8+5*x^7-4*x^6-20*x^5+4*x^4+20*x^3, 1/1000)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "x-1",
            "x+2",
            "false",
            "x+2",
            "x+2",
            "x-1",
            "x^2+x+2",
            "x^2+x+2",
            "4",
            "false",
            "false",
            // `divide` binds its quoted name only when the division is exact,
            // so this non-exact 3-argument call leaves `dq` unbound.
            "dq",
            "true",
            "true",
            "x^2+x+1",
            "false",
            "false",
            "dq3",
            "true",
            "true",
            "b+x",
            "a+b+c",
            "a*x+a+b",
            "[[-5, -5], [-5793/4096, -11585/8192], [0, 0], [11585/8192, 5793/4096]]",
        ]
    );
}

#[test]
fn roots_with_extensions() {
    let lines = run(
        r#"roots(2*x^3+11*x^2+12*x-9)
roots(x^4-4)
roots(x^4-4, x)
roots(x^4-4, sqrt(2))
roots(x^4-4, {I, sqrt(2)})
roots(x^3+(-6-b-a)*x^2+(a*b+6*a+5*b+5)*x-5*a-5*a*b, x)
roots((x^4-4)*(x-a), x, RootOf(x^2-2))
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "[[-3, 2], [1/2, 1]]",
            "[[-sqrt(2), 1], [-I*sqrt(2), 1], [I*sqrt(2), 1], [sqrt(2), 1]]",
            "[[-sqrt(2), 1], [-I*sqrt(2), 1], [I*sqrt(2), 1], [sqrt(2), 1]]",
            "[[-sqrt(2), 1], [sqrt(2), 1]]",
            "[[-sqrt(2), 1], [-I*sqrt(2), 1], [I*sqrt(2), 1], [sqrt(2), 1]]",
            "[[5, 1]]",
            "[[-RootOf(x^2-2), 1], [RootOf(x^2-2), 1]]",
        ]
    );
}

#[test]
fn lowercase_gcd_lcm_and_polynomial_roots() {
    let lines = run(
        r#"gcd(6, -8, a, b)
a
b
gcd(x^2-y^2, x^3-y^3, c, d)
c
d
lcm(6, -8, 3, 4, 12)
lcm(x^2-y^2, x^3-y^3)
gcd(x^2-x*3^(1/2)-2^(1/2)*x+2^(1/2)*3^(1/2), x^2-2)
gcd(sin(x)^2-2, RootOf(x^2-2)-sin(x))
gcd(y^2-1/x, y-1/sqrt(x))
psqrt(x^2+2*x*y+y^2)
proot(81*x^4+108*x^3+54*x^2+12*x+1, 4)
psqrt(x^2-y^2)
proot(x+y, 3)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "2",
            "3",
            "-4",
            "x-y",
            "x+y",
            "x^2+x*y+y^2",
            "24",
            "(x+y)*(x^3-y^3)",
            "x-sqrt(2)",
            "sin(x)-RootOf(_Z^2-2)",
            "y-1/sqrt(x)",
            "x+y",
            "3*x+1",
            "_NOSQRT",
            "_NOROOT",
        ]
    );
    // Rational constants stay exact, and lcm keeps a positive leading term.
    assert_eq!(eval("gcd(1/2, 1/3)"), "1/6");
    assert_eq!(eval("lcm(1/2, 1/3)"), "1");
    assert_eq!(eval("lcm(-2*x, 3*x)"), "6*x");
    assert_eq!(eval("lcm(2*x, -3*x)"), "6*x");
    // A denominator that depends on the polynomial variable is not a
    // polynomial coefficient, so the command reports an error.
    let error = eval("gcd(y^2-1/x^2, y-1/x)");
    assert!(
        error.contains("arguments should be polynomials"),
        "{error}"
    );
}

#[test]
fn gcdex_returns_the_bezout_identity() {
    assert_eq!(eval("gcdex(x^2-1, x-1, x)"), "[x-1, 0, 1]");
    assert_eq!(eval("gcdex(x^2-1, x+1, x)"), "[x+1, 0, 1]");
    assert_eq!(eval("gcdex(12, 8)"), "[4, 1, -1]");
    assert_eq!(eval("gcdex(x^2-1, x-1, x, 's', 't')"), "x-1");
}

#[test]
fn resultant_computes_sylvester_resultants() {
    assert_eq!(eval("resultant(x+1, x+2, x)"), "1");
    assert_eq!(eval("resultant(x+1, x-1, x)"), "-2");
    assert_eq!(eval("resultant(x^2-1, x-2, x)"), "3");
    assert_eq!(eval("resultant(x^2-1, x^2-4, x)"), "9");
    assert_eq!(eval("resultant(2, x^2-1, x)"), "4");
    assert_eq!(eval("resultant(x^2-1, x+1, x)"), "0");
}

#[test]
fn discrim_returns_polynomial_discriminants() {
    assert_eq!(eval("discrim(x^2-1, x)"), "4");
    assert_eq!(eval("discrim(x^2-3*x+2, x)"), "1");
    assert_eq!(eval("discrim(x^3-3*x+2, x)"), "0");
    assert_eq!(eval("discrim(x^3-1, x)"), "-27");
    assert_eq!(eval("discrim(x+1, x)"), "1");
    assert_eq!(eval("discrim(a*x^2+b*x+c, x)"), "-4*a*c+b^2");
}

#[test]
fn modp1_converts_and_queries() {
    let lines = run(
        r#"a := modp1(x^4-x^2+2, 11)
a
modp1(ConvertOut(a), 11)
modp1(ConvertOut(a, x), 11)
modp1(Coeff(a,2),11)
modp1(Degree(a),11)
modp1(Ldegree(a),11)
modp1(Lcoeff(a),11)
modp1(Tcoeff(a),11)
modp1(Indeterminate(a),11)
modp1(Modulus(a),11)
modp1(IsZero(a),11)
modp1(IsOne(a),11)
modp1(IsConstant(a),11)
modp1(Zero(x),11)
modp1(One(x),11)
modp1(Constant(5,x),11)
modp1(Monomial(3,2,x),11)
modp1(Diff(a),11)
modp1(Eval(a,2),11)
modp1(Shift(a,2),11)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            // The assignment displays the reduced polynomial.
            "10*x^2+x^4+2",
            "10*x^2+x^4+2",
            // ConvertOut without an indeterminate is the coefficient sequence,
            // constant term first.
            "2, 0, 10, 0, 1",
            "10*x^2+x^4+2",
            "10",
            "4",
            "0",
            "1",
            "2",
            "x",
            "11",
            "false",
            "false",
            "false",
            "0",
            "1",
            "5",
            "3*x^2",
            "4*x^3+9*x",
            "3",
            "2*x^2+10*x^4+x^6",
        ]
    );
}

#[test]
fn modp1_arithmetic_and_division() {
    let lines = run(
        r#"a := modp1(x^4-x^2+2, 11)
b := modp1(x^2+3*x+1, 11)
modp1(Add(a,b),11)
modp1(Subtract(a,b),11)
modp1(Multiply(a,b),11)
modp1(Power(b,3),11)
modp1(Quo(a,b),11)
modp1(Rem(a,b),11)
modp1(Divide(a,b),11)
modp1(Prem(a,b),11)
modp1(Gcd(a,b),11)
modp1(Gcdex(a,b),11)
modp1(Lcm(a,b),11)
modp1(Powmod(b,5,a),11)
modp1(Resultant(a,b),11)
modp1(Translate(b,2),11)
modp1(UNormal(b),11)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "10*x^2+x^4+2",
            "x^2+3*x+1",
            "x^4+3*x+3",
            "9*x^2+x^4+8*x+1",
            "x^2+8*x^3+3*x^5+x^6+6*x+2",
            "8*x^2+x^3+8*x^4+9*x^5+x^6+9*x+1",
            "x^2+8*x+7",
            "4*x+6",
            "false",
            "4*x+6",
            "1",
            "1",
            "x^2+8*x^3+3*x^5+x^6+6*x+2",
            "7*x^2+3*x^3+4*x+9",
            "2",
            "x^2+7*x",
            "x^2+3*x+1",
        ]
    );
}

#[test]
fn rounding_follows_the_maple_help_examples() {
    let lines = run(
        r#"trunc(7)
trunc(8/3)
trunc(-2.4)
trunc(pi)
trunc(3.5+4.2*I)
round(7)
round(8/3)
round(-2.4)
round(pi)
round(3.5+4.2*I)
frac(7)
frac(8/3)
frac(-2.4)
frac(pi)
frac(3.5+4.2*I)
floor(7)
floor(8/3)
floor(-2.4)
floor(pi)
floor(3.5+4.2*I)
ceil(7)
ceil(8/3)
ceil(-2.4)
ceil(pi)
ceil(3.5+4.2*I)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "7",
            "2",
            "-2",
            "3",
            "3+4*I",
            "7",
            "3",
            "-2",
            "3",
            "4+4*I",
            "0",
            "2/3",
            "-0.4",
            "pi-3",
            "0.5+0.2*I",
            "7",
            "2",
            "-3",
            "3",
            "3+4*I",
            "7",
            "3",
            "-2",
            "4",
            "4+4*I",
        ]
    );
}

#[test]
fn rand_and_randomize_follow_maple_generator_semantics() {
    let lines = run(
        r#"randomize(123)
rand()
rand()
roll := rand(1..6)
roll
roll()
roll()
sampleFloat := rand(1.0..6.0)
sampleFloat()
sampleFloat()
dice := rand(6)
dice()
randomize(123)
rand()
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "123",
            "555191053425",
            "259894160666",
            "rand(1..6)",
            "rand(1..6)",
            "3",
            "1",
            "rand(1.0..6.0)",
            "1.62637862",
            "3.546613573",
            "rand(0..5)",
            "5",
            "123",
            "555191053425",
        ]
    );
}

#[test]
fn modp2_follows_the_maple_help_examples() {
    let lines = run(
        r#"p := 11
a := x^4*y^2-1
a := modp2(ConvertIn(a,x,y),p)
modp2(ConvertOut(a,x,y),p)
b := modp2(Randpoly(3,4,x,y),p)
modp2(Prem(a,b),p)
c := modp2(Diff(a),p)
modp2(ConvertOut(c,x,y),p)
d := modp2(Diff(a,2),p)
modp2(ConvertOut(d,x,y),p)
modp2(Gcd(a,d),p)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "11",
            "x^4*y^2-1",
            "x^4*y^2+10 mod 11",
            "x^4*y^2+10",
            "x^3*y^4+3*x^3*y^3+7*x^2*y^4+7*x^3*y^2+4*x^2*y^3+3*x*y^4+10*x^3*y+9*x^2*y^2+5*x*y^3+6*y^4+2*x^3+10*x^2*y+4*x*y^2+9*y^3+x^2+10*x*y+5*y^2+y+10 mod 11",
            "2*x^2*y^10+9*x^2*y^9+4*x*y^10+3*x^2*y^8+9*x*y^9+9*y^10+4*x^2*y^7+x*y^8+10*y^9+6*x^2*y^6+3*y^8+2*x^2*y^5+x*y^6+8*y^7+10*x^2*y^4+8*x*y^5+5*y^6+3*x*y^4+2*y^5+x^2*y^2+7*x*y^3+3*y^4+2*x*y^2+4*y^3+3*y^2+4*y+7 mod 11",
            "4*x^3*y^2 mod 11",
            "4*x^3*y^2",
            "2*x^4*y mod 11",
            "2*x^4*y",
            "1 mod 11",
        ]
    );
}

#[test]
fn divide_assigns_the_quotient_when_the_division_succeeds() {
    // Help example: `(x^3+x^2+2*x+3)/(x+2)` is exact modulo 5.
    let lines = run(
        r#"mod(Divide(x^3+x^2+2*x+3, x+2, 'q'), 5)
q
mod(Divide(x^2+1, x+2, 'r'), 5)
r
mod(Divide(x^2+2, x+1, 's'), 5)
s
mod(Divide(x^2+(RootOf(t^2+t+1,t)+1)*x+RootOf(t^2+t+1,t), x+RootOf(t^2+t+1,t), 'qm'), 2)
qm
mod(Divide(x^2-2, x-RootOf(t^2-2), 'qr'), 5)
qr
mod(Divide(x^2-1, 0, 'z'), 5)
z
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "true", "x^2+4*x+4", "true", "x+3", "false", "s", "true", "x+1", "true",
            "RootOf(_Z^2+3)+x", "false", "z"
        ]
    );
}

#[test]
fn eval_a_divide_works_over_algebraic_and_radical_fields() {
    let lines = run(
        r#"a := x^2+x-2-RootOf(_Z^2-2)
b := x-RootOf(_Z^2-2)
evala(Divide(a, b, 'q1'))
q1
evala(Divide(x^2-z, x-sqrt(z), 'q2'))
q2
evala(Divide(x^2-1, x-2, 'q3'))
q3
evala(Divide(x^2-2, x-RootOf(t^2-2), 'q4'))
q4
evala(Divide(x^2-z, 2*x-2*sqrt(z), 'q5'))
q5
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "-RootOf(_Z^2-2)+x^2+x-2",
            "-RootOf(_Z^2-2)+x",
            "true",
            "RootOf(_Z^2-2)+x+1",
            "true",
            "sqrt(z)+x",
            "false",
            "q3",
            "true",
            "RootOf(_Z^2-2)+x",
            "true",
            "sqrt(z)/2+x/2",
        ]
    );
}

#[test]
fn modp1_divide_assigns_the_quotient() {
    let lines = run(
        r#"modp1(Divide(x^3+x^2+2*x+3, x+2, 'q'), 5)
q
modp1(Divide(x^2+1, x+2, 'r'), 5)
r
modp1(Divide(x^2+2, x+1, 's'), 5)
s
modp1(Divide(x^2-1, 0, 'z'), 5)
z
:quit
"#,
    );
    assert_eq!(
        lines,
        vec!["true", "x^2+4*x+4", "true", "x+3", "false", "s", "false", "z"]
    );
}

#[test]
fn modp1_roots_factors_and_sequences() {
    let lines = run(
        r#"b := modp1(x^2+3*x+1, 11)
a := modp1(x^4-x^2+2, 11)
modp1(Roots(b),11)
modp1(Factors(a),11)
modp1(Sqrfree(a),11)
modp1(Sqrfree(x^3+x^2),11)
modp1(Irreduc(x^2+1),11)
modp1(Irreduc(b),11)
modp1(Randpoly(3,x),11)
modp1(Prime(1))
modp1(Interp(list(0,1,2), list(1,2,5), x), 11)
modp1(ConvertIn(list(1,2,3), x), 11)
modp1(ConvertIn(1,2,3,x), 11)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "x^2+3*x+1",
            "10*x^2+x^4+2",
            // Roots and their multiplicities.
            "2, 1, 6, 1",
            // Unit, then each factor with its multiplicity.
            "1, x+4, 1, x+7, 1, x^2+4, 1",
            "1, 10*x^2+x^4+2, 1",
            "1, x+1, 1, x, 2",
            "true",
            "false",
            "6*x^2+x^3+2*x+1",
            "3037000453",
            "x^2+1",
            "3*x^2+2*x+1",
            "3*x^2+2*x+1",
        ]
    );
}

#[test]
fn modp1_convert_in_accepts_maple_help_forms() {
    let lines = run(
        r#"p := 11
b := modp1(ConvertIn(1,-2,3,4,x,p), p)
b
modp1(ConvertIn([1,-2,3,4],x),11)
zero := modp1(Zero(x),11)
evalb(zero = 0)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "11",
            "3*x^2+4*x^3+9*x+1",
            "3*x^2+4*x^3+9*x+1",
            "3*x^2+4*x^3+9*x+1",
            "0",
            "false",
        ]
    );
}

#[test]
fn modp1_matrix_commands_and_chrem() {
    let lines = run(
        r#"modp1(Det(<x,1;1,x>),3)
modp1(Det(<1,2;3,4>),5)
modp1(Smith(<x,1;0,x>),3)
modp1(Smith(<x,1;1,x>),3)
modp1(Chrem([x+1,x+2],[x,x+1]),5)
modp1(Chrem([0,1],[x,x+1]),5)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "x^2+2",
            "3",
            "Matrix(Vector(1, 0), Vector(0, x^2))",
            "Matrix(Vector(1, 0), Vector(0, x^2+2))",
            "1",
            "4*x",
        ]
    );
}

#[test]
fn top_level_chrem_handles_integers_polynomials_and_lists() {
    assert_eq!(eval("chrem([1,2],[5,7])"), "16");
    assert_eq!(eval("chrem([3*x+1,x+2*y+2],[5,7])"), "8*x+30*y+16");
    assert_eq!(eval("chrem([[3,0,1],[1,2,2]],[5,7])"), "[8, 30, 16]");
    // Non-coprime or non-positive moduli are not a CRT system.
    assert_eq!(eval("chrem([1,2],[5,10])"), "chrem([1, 2], [5, 10])");

    let lines = run(
        r#"mod := mods
chrem([3*x+1,x+2*y+2],[5,7])
`mod` := modp
chrem([1,2],[5,7])
:quit
"#,
    );
    assert_eq!(lines, vec!["mods", "8*x-5*y+16", "modp", "16"]);
}

#[test]
fn modp1_field_commands_refuse_a_composite_modulus() {
    // Quotients, gcds, roots, resultants and irreducibility need a field, so a
    // composite modulus leaves the whole call unevaluated.
    assert_eq!(
        eval("modp1(Quo(x^2-1, x-1), 4)"),
        "modp1(Quo(x^2-1, x-1), 4)"
    );
    assert_eq!(
        eval("modp1(Divide(x^2-1, x-1), 4)"),
        "modp1(Divide(x^2-1, x-1), 4)"
    );
    assert_eq!(
        eval("modp1(Gcd(x^2-1, x-1), 4)"),
        "modp1(Gcd(x^2-1, x-1), 4)"
    );
    assert_eq!(
        eval("modp1(Roots(x^2-1), 4)"),
        "modp1(Roots(x^2-1), 4)"
    );
    assert_eq!(
        eval("modp1(Resultant(x^2-1, x-1), 4)"),
        "modp1(Resultant(x^2-1, x-1), 4)"
    );
    assert_eq!(
        eval("modp1(Irreduc(x^2+1), 4)"),
        "modp1(Irreduc(x^2+1), 4)"
    );
    assert_eq!(
        eval("modp1(Factors(x^2-1), 4)"),
        "modp1(Factors(x^2-1), 4)"
    );
    // A coefficient that is not invertible modulo the modulus blocks `UNormal`.
    assert_eq!(
        eval("modp1(UNormal(2*x+1), 4)"),
        "modp1(UNormal(2*x+1), 4)"
    );
    // Matrix normal forms and Chinese remaindering need polynomial division.
    assert_eq!(
        eval("modp1(Det(<x,1;1,x>), 4)"),
        "modp1(Det(Matrix(Vector(x, 1), Vector(1, x))), 4)"
    );
    assert_eq!(
        eval("modp1(Smith(<x,1;0,x>), 4)"),
        "modp1(Smith(Matrix(Vector(x, 1), Vector(0, x))), 4)"
    );
    assert_eq!(
        eval("modp1(Chrem([x+1,x+2],[x,x+1]), 4)"),
        "modp1(Chrem([x+1, x+2], [x, x+1]), 4)"
    );
}

#[test]
fn berlekamp_factors_over_prime_fields() {
    // Maple's help-page example: a = x^6+x^5+x^4+x^3+2*x^2+2*x+1 mod 2.
    assert_eq!(
        eval("mod(Berlekamp(x^6+x^5+x^4+x^3+2*x^2+2*x+1,x),2)"),
        "{x^2+x+1, x^4+x+1}"
    );
    // The large-prime example from the same help page.
    assert_eq!(
        eval("mod(Berlekamp(x^4+2,x),9999999967)"),
        "{x^2+3027555332*x+9284865757, x^2+6972444635*x+9284865757}"
    );
    // An irreducible polynomial answers a one-element set.
    assert_eq!(eval("mod(Berlekamp(x^2+x+1,x),2)"), "{x^2+x+1}");
}

#[test]
fn berlekamp_factors_over_a_single_root_of_extension() {
    // alpha = RootOf(t^2+t+1, t) selects GF(4); the same sextic splits into
    // four factors over that extension.
    let lines = run(
        r#"mod(Berlekamp(x^6+x^5+x^4+x^3+2*x^2+2*x+1,x,RootOf(t^2+t+1,t)),2)
:quit
"#,
    );
    assert_eq!(
        lines,
        vec![
            "{x+RootOf(t^2+t+1, t), x+RootOf(t^2+t+1, t)+1, x^2+x+RootOf(t^2+t+1, t), x^2+x+RootOf(t^2+t+1, t)+1}"
        ]
    );
}

#[test]
fn berlekamp_handles_extension_coefficients_and_several_factors() {
    // (x+alpha)*(x+1) over GF(4), with alpha = RootOf(t^2+t+1, t).
    assert_eq!(
        eval("mod(Berlekamp(x^2+(RootOf(t^2+t+1,t)+1)*x+RootOf(t^2+t+1,t),x,RootOf(t^2+t+1,t)),2)"),
        "{x+RootOf(t^2+t+1, t), x+1}"
    );
    // x^4+x = x*(x+1)*(x^2+x+1) over GF(2).
    assert_eq!(eval("mod(Berlekamp(x^4+x,x),2)"), "{x, x+1, x^2+x+1}");
    // x^3+2*x = x*(x+1)*(x+2) over GF(3).
    assert_eq!(eval("mod(Berlekamp(x^3+2*x,x),3)"), "{x, x+1, x+2}");
}

#[test]
fn berlekamp_leaves_non_monic_or_repeated_input_unevaluated() {
    // The documented calling sequence requires a monic, square-free input.
    assert_eq!(
        eval("mod(Berlekamp(2*x^2+1,x),3)"),
        "Berlekamp(2*x^2+1, x) mod 3"
    );
    assert_eq!(
        eval("mod(Berlekamp(x^2+2*x+1,x),3)"),
        "Berlekamp(x^2+2*x+1, x) mod 3"
    );
    // A composite modulus has no finite field behind it.
    assert_eq!(
        eval("mod(Berlekamp(x^2+1,x),4)"),
        "Berlekamp(x^2+1, x) mod 4"
    );
}

#[test]
fn simplify_with_assumptions_settles_the_sign() {
    assert_eq!(eval("simplify(sqrt(x^2), assume=real)"), "x");
    assert_eq!(eval("simplify(sqrt(x^2), assume=positive)"), "x");
    assert_eq!(eval("simplify(sqrt(x^2), assume=nonnegative)"), "x");
    assert_eq!(eval("simplify(sqrt(x^2), assume=negative)"), "-x");
    assert_eq!(eval("simplify(sqrt(x^2), assume=nonpositive)"), "-x");
    assert_eq!(eval("simplify(sqrt(x^2), sqrt, symbolic)"), "x");
    // Without an option or an assumption, the branch-dependent rewrite stays
    // out of the plain form.
    assert_eq!(eval("simplify(sqrt(x^2))"), "sqrt(x^2)");
}

#[test]
fn simplify_with_factorial_and_gamma_options_cancels_shifts() {
    // Consecutive factorial factors cancel.
    assert_eq!(eval("simplify(n!/(n-1)!, factorial)"), "n");
    assert_eq!(eval("simplify((n+1)!/n!, factorial)"), "n+1");
    assert_eq!(eval("simplify((n+2)!/n!, factorial)"), "(n+1)*(n+2)");
    assert_eq!(eval("simplify(n!/(n-2)!, factorial)"), "(n-1)*n");
    // The recurrence runs forward inside a product.
    assert_eq!(eval("simplify(n!*(n+1), factorial)"), "(n+1)!");
    // Factors beside the factorial travel with the answer.
    assert_eq!(eval("simplify(n!*2*(n+1), factorial)"), "2*(n+1)!");
    assert_eq!(eval("simplify(2*n!/(n-1)!, factorial)"), "2*n");
    assert_eq!(eval("simplify((n+1)!/(2*n!), factorial)"), "(n+1)/2");
    // The option is required: the plain form keeps the quotient.
    assert_eq!(eval("simplify(n!/(n-1)!)"), "n!/(n-1)!");
    // GAMMA(n+1) = n*GAMMA(n), so the ratio leaves `n`.
    assert_eq!(eval("simplify(GAMMA(n+1)/GAMMA(n), GAMMA)"), "n");
    assert_eq!(eval("simplify(GAMMA(n)*n, GAMMA)"), "GAMMA(n+1)");
    assert_eq!(eval("simplify(2*GAMMA(n)*n, GAMMA)"), "2*GAMMA(n+1)");
    assert_eq!(eval("simplify(GAMMA(2*n)*2*n, GAMMA)"), "GAMMA(2*n+1)");
    assert_eq!(eval("simplify(GAMMA(n+2)/GAMMA(n), GAMMA)"), "(n+1)*n");
    assert_eq!(eval("simplify(GAMMA(n)/GAMMA(n+2), GAMMA)"), "1/(n*(n+1))");
    // `GAMMA` does not rewrite factorials, and `factorial` does not rewrite
    // GAMMA.
    assert_eq!(eval("simplify(n!/(n-1)!, GAMMA)"), "n!/(n-1)!");
    assert_eq!(
        eval("simplify(GAMMA(n+1)/GAMMA(n), factorial)"),
        "GAMMA(n+1)/GAMMA(n)"
    );
}

#[test]
fn simplify_with_binomial_option_uses_boundary_values() {
    assert_eq!(eval("simplify(binomial(n,0), binomial)"), "1");
    assert_eq!(eval("simplify(binomial(n,1), binomial)"), "n");
    assert_eq!(eval("simplify(binomial(n,n), binomial)"), "1");
    assert_eq!(eval("simplify(binomial(n,n-1), binomial)"), "n");
    // The option is required.
    assert_eq!(eval("simplify(binomial(n,0), factorial)"), "binomial(n, 0)");
}

#[test]
fn simplify_accepts_exp_log_and_size_spellings() {
    // `exp` is the exponential half of the power rules, `log` the logarithmic
    // half of `ln`.
    assert_eq!(eval("simplify(exp(x)*exp(y), exp)"), "exp(x+y)");
    assert_eq!(eval("simplify(exp(x)*exp(y), power)"), "exp(x+y)");
    assert_eq!(eval("simplify(ln(x)+ln(y), log)"), "ln(x*y)");
    assert_eq!(eval("simplify(ln(x)+ln(y), ln)"), "ln(x*y)");
    // The conservative `size` pass returns the collected input without
    // applying the identity rules.
    assert_eq!(
        eval("simplify(sin(x)^2+cos(x)^2, size)"),
        "cos(x)^2+sin(x)^2"
    );
    assert_eq!(eval("simplify(sin(x)^2+cos(x)^2)"), "1");
}

#[test]
fn simplify_with_assumptions_handles_abs_signum_and_multiples_of_pi() {
    // `abs`
    assert_eq!(eval("simplify(abs(x), assume=positive)"), "x");
    assert_eq!(eval("simplify(abs(x), assume=negative)"), "-x");
    assert_eq!(eval("simplify(abs(x), assume=real)"), "abs(x)");
    assert_eq!(eval("simplify(abs(x), assume=zero)"), "0");
    assert_eq!(eval("simplify(abs(x), assume=nonzero)"), "abs(x)");
    assert_eq!(eval("simplify(abs(x), assume=posint)"), "x");
    assert_eq!(eval("simplify(abs(x), assume=negint)"), "-x");
    assert_eq!(eval("simplify(abs(-x), assume=positive)"), "x");
    // `conjugate`
    assert_eq!(eval("simplify(conjugate(x), assume=real)"), "x");
    assert_eq!(
        eval("simplify(conjugate(x), assume=complex)"),
        "conjugate(x)"
    );
    // `signum` and `csgn`
    assert_eq!(eval("simplify(signum(x), assume=positive)"), "1");
    assert_eq!(eval("simplify(signum(x), assume=negative)"), "-1");
    assert_eq!(eval("simplify(signum(x), assume=zero)"), "0");
    assert_eq!(eval("simplify(csgn(x), assume=positive)"), "1");
    assert_eq!(eval("simplify(csgn(x), assume=negative)"), "-1");
    // Integer multiples of `pi`
    assert_eq!(eval("simplify(sin(n*pi), assume=integer)"), "0");
    assert_eq!(eval("simplify(sin(n*pi), assume=even)"), "0");
    assert_eq!(eval("simplify(tan(n*pi), assume=integer)"), "0");
    assert_eq!(eval("simplify(cos(n*pi), assume=even)"), "1");
    assert_eq!(eval("simplify(cos(n*pi), assume=odd)"), "-1");
    assert_eq!(eval("simplify(cos(n*pi), assume=integer)"), "(-1)^n");
    assert_eq!(eval("simplify(exp(I*n*pi), assume=integer)"), "(-1)^n");
    assert_eq!(eval("simplify(exp(I*n*pi), assume=even)"), "1");
    assert_eq!(eval("simplify(exp(I*2*pi), assume=integer)"), "1");
    assert_eq!(eval("simplify(exp(I*pi), assume=integer)"), "-1");
}

#[test]
fn an_equation_stays_an_equation_and_a_lone_name_assigns() {
    // An equation is a statement, so both sides may well be numbers.
    assert_eq!(eval("5=2"), "5=2");
    assert_eq!(eval("sin(x)=0"), "sin(x)=0");
    assert_eq!(eval("x^2=1"), "x^2=1");
    // …and a lone name on the left is still the plain form of `:=`.
    let lines = run("x = 2\nx+1\n:quit\n");
    assert_eq!(lines, vec!["2", "3"]);
}

#[test]
fn max_maple_semantics() {
    assert_eq!(eval("max(3/2, 1.49)"), "3/2");
    assert_eq!(eval("max(3/5, ln(2), 9/13, -infinity)"), "ln(2)");
    assert_eq!(eval("max(true, false)"), "true");
    assert_eq!(eval("max(3/2, 1.49, undefined, 2.5)"), "undefined");
    assert_eq!(eval("max[defined](3/2, 1.49, undefined, 2.5)"), "2.5");
    assert_eq!(eval("max(3/2, 1.49, undefined, infinity)"), "infinity");
    assert_eq!(eval("max(x+1, x+2, y)"), "max(y, x+2)");
    assert_eq!(eval("max()"), "-infinity");
    assert_eq!(eval("max([1, 9, 3])"), "9");
    assert_eq!(
        eval("convert(max(x^2-2, x+3), piecewise)"),
        "piecewise((x<=1/2-sqrt(21)/2), x^2-2, (x<=1/2+sqrt(21)/2), x+3, x^2-2)"
    );

    let lines = run("a := 24\nb := -3\nmax(a, b)\n:quit\n");
    assert_eq!(lines, vec!["24", "-3", "24"]);
}

#[test]
fn min_maple_semantics() {
    assert_eq!(eval("min(1)"), "1");
    assert_eq!(eval("min(3/2, 1.49, f(x))"), "min(1.49, f(x))");
    assert_eq!(eval("min(true, false)"), "false");
    assert_eq!(eval("min[defined](undefined, 8, -3446)"), "-3446");
    assert_eq!(eval("min()"), "infinity");
    assert_eq!(eval("min([4, 2, 9])"), "2");
    assert_eq!(
        eval("convert(min(x^3+8, x+8), piecewise)"),
        "piecewise((x<=-1), x^3+8, (x<=0), x+8, (x<=1), x^3+8, x+8)"
    );

    let lines = run("a := 24\nb := -3\nmin(a, b)\n:quit\n");
    assert_eq!(lines, vec!["24", "-3", "-3"]);
}

#[test]
fn new_maple_functions() {
    assert_eq!(eval("binomial(5,2)"), "10");
    assert_eq!(eval("binomial(6,3)"), "20");
    assert_eq!(eval("binomial(52,5)"), "2598960");
    assert_eq!(eval("binomial(-1,3)"), "-1");
    assert_eq!(eval("binomial(5,-1)"), "0");

    // `iquo` truncates toward zero; `irem` carries the dividend's sign.
    assert_eq!(eval("iquo(7,2)"), "3");
    assert_eq!(eval("irem(7,2)"), "1");
    assert_eq!(eval("iquo(-7,2)"), "-3");
    assert_eq!(eval("irem(-7,2)"), "-1");
    assert_eq!(eval("iquo(7,-2)"), "-3");
    assert_eq!(eval("irem(7,-2)"), "1");

    // `log[b](x)` flattens to `log(b, x)`.
    assert_eq!(eval("log[10](100)"), "2");
    assert_eq!(eval("log[2](8)"), "3");
    assert_eq!(eval("log[2](65536)"), "16");

    // `evalf` forces the floating-point view of an exact value.
    assert_eq!(eval("evalf(1/3)"), "0.3333333333");
    assert_eq!(eval("evalf(2)"), "2");
    // The second argument is how many significant digits to keep.
    assert_eq!(eval("evalf(1/3, 5)"), "0.33333");
}

#[test]
fn eval_placeholder_and_value() {
    // `Eval` stays inert; `value` substitutes the point and evaluates.
    assert_eq!(eval("Eval(x^7+x+1, x=1)"), "Eval(x^7+x+1, (x=1))");
    assert_eq!(eval("value(Eval(x^7+x+1, x=1))"), "3");
    // A list of equations and several equation arguments are equivalent.
    assert_eq!(eval("value(Eval(x^2+y, [x=3, y=2]))"), "11");
    assert_eq!(eval("value(Eval(x^2+y, x=3, y=2))"), "11");
    // `mod` evaluates the polynomial over GF(p).
    assert_eq!(eval("mod(Eval(x^2+y, [x=3, y=2]), 5)"), "1");
    assert_eq!(eval("mod(Eval(x^2+y, [x=3, y=2]), 7)"), "4");
    // An unsupported expression stays inert.
    assert_eq!(eval("Eval(int(f(x), x), x=y)"), "Eval(int(f(x), x), (x=y))");
}

#[test]
fn logarithms_follow_maple_onto_the_complex_plane() {
    // Maple's branch: `ln(-1)` is `I*Pi`, not undefined.
    assert_eq!(eval("ln(-1)"), "3.141592654*I");
    assert_eq!(eval("log(-1)"), "3.141592654*I");
    assert_eq!(eval("ln(-2)"), "0.6931471806+3.141592654*I");
    assert_eq!(eval("ln(I)"), "1.570796327*I");
    assert_eq!(eval("ln(-I)"), "-1.570796327*I");
    assert_eq!(eval("ln(2+3*I)"), "1.282474679+0.9827937232*I");
    // A base divides the complex log by its own `ln`.
    assert_eq!(eval("log10(-1)"), "1.364376354*I");
    assert_eq!(eval("log2(-1)"), "4.532360142*I");
    assert_eq!(eval("log[10](-100)"), "2+1.364376354*I");
    assert_eq!(eval("log2(-8)"), "3+4.532360142*I");
    // Zero stays real, at minus infinity, and positive reals are unchanged.
    assert_eq!(eval("ln(0)"), "-infinity");
    assert_eq!(eval("log10(0)"), "-infinity");
    assert_eq!(eval("ln(e)"), "1");
    assert_eq!(eval("log10(1000)"), "3");
}

#[test]
fn integer_logarithms() {
    // `ilog2` reports the integer exponent, not a real logarithm.
    assert_eq!(eval("ilog2(50)"), "5");
    assert_eq!(eval("ilog2(2^8)"), "8");
    assert_eq!(eval("ilog2(1/8)"), "-3");
    assert_eq!(eval("ilog2(-9)"), "3");
    assert_eq!(eval("ilog2(0)"), "-infinity");
    assert_eq!(eval("ilog2(infinity)"), "infinity");
    assert_eq!(eval("ilog2(undefined)"), "undefined");

    // `ilog10` is the base-10 spelling, including negative exponents and
    // Maple's `max` rule for complex arguments.
    assert_eq!(eval("ilog10(150)"), "2");
    assert_eq!(eval("ilog10(10^(-37))"), "-37");
    assert_eq!(eval("ilog10(2^14+I*3^10)"), "4");
    assert_eq!(eval("ilog10(1000)"), "3");
    assert_eq!(eval("ilog10(0)"), "-infinity");
    assert_eq!(eval("ilog10(infinity)"), "infinity");
    assert_eq!(eval("ilog10(undefined)"), "undefined");

    // The subscript form passes its base as the first argument.
    assert_eq!(eval("ilog[2](2^8)"), "8");
    assert_eq!(eval("ilog[3](10)"), "2");
    assert_eq!(eval("ilog[exp(1)](3)"), "1");
    assert_eq!(eval("ilog[2](50)"), "5");
    assert_eq!(eval("ilog[10](150)"), "2");
    assert_eq!(eval("ilog[2](2^14+I*3^10)"), "15");
    // A bare `ilog` uses Maple's default base, exp(1).
    assert_eq!(eval("ilog(3)"), "1");
    assert_eq!(eval("ilog(50)"), "3");
    assert_eq!(eval("ilog[1](10)"), "undefined");
}

#[test]
fn direct_transcendentals_follow_maple_onto_the_complex_plane() {
    // `exp(I*Pi)` is `-1`, not undefined.
    assert_eq!(eval("exp(I*pi)"), "-1");
    assert_eq!(eval("exp(1+I)"), "1.46869394+2.287355287*I");
    assert_eq!(eval("expm1(I)"), "-0.4596976941+0.8414709848*I");
    // `sin(I)` is `I*sinh(1)` and `cos(I)` is `cosh(1)`.
    assert_eq!(eval("sin(I)"), "1.175201194*I");
    assert_eq!(eval("cos(I)"), "1.543080635");
    assert_eq!(eval("sin(1+I)"), "1.298457581+0.6349639148*I");
    assert_eq!(eval("cos(1+I)"), "0.8337300251-0.9888977058*I");
    // The reciprocals and the hyperbolic pair agree with Maple too.
    assert_eq!(eval("tan(I)"), "0.761594156*I");
    assert_eq!(eval("cot(I)"), "-1.313035285*I");
    assert_eq!(eval("sec(I)"), "0.6480542737");
    assert_eq!(eval("csc(I)"), "-0.8509181282*I");
    assert_eq!(eval("sinh(I)"), "0.8414709848*I");
    assert_eq!(eval("cosh(I)"), "0.5403023059");
    assert_eq!(eval("tanh(I)"), "1.557407725*I");
    assert_eq!(eval("coth(I)"), "-0.6420926159*I");
    assert_eq!(eval("sech(I)"), "1.850815718");
    assert_eq!(eval("csch(I)"), "-1.188395106*I");
    // Real arguments keep the floating-point path.
    assert_eq!(eval("exp(-1)"), "0.3678794412");
    assert_eq!(eval("sin(1)"), "0.8414709848");
}

#[test]
fn inverse_trig_and_hyperbolic_names_match_maple() {
    // `arccot` takes Maple's branch, (0, pi): pi/2 - arctan(x).
    assert_eq!(eval("arccot(1)"), "0.7853981634");
    assert_eq!(eval("arccot(0)"), "1.570796327");
    assert_eq!(eval("arccot(-1)"), "2.35619449");
    // `arcsec` and `arccsc` invert `sec` and `csc`.
    assert_eq!(eval("arcsec(1)"), "0");
    assert_eq!(eval("arcsec(2)"), "1.047197551");
    assert_eq!(eval("arccsc(2)"), "0.5235987756");
    // `arctan2(y, x)` is `atan2` under Maple's name and argument order.
    assert_eq!(eval("arctan2(1,0)"), "1.570796327");
    assert_eq!(eval("arctan2(1,1)"), "0.7853981634");
    // The reciprocal hyperbolics beside `sinh`/`cosh`/`tanh`.
    assert_eq!(eval("sech(0)"), "1");
    assert_eq!(eval("sech(1)"), "0.6480542737");
    assert_eq!(eval("csch(1)"), "0.8509181282");
    assert_eq!(eval("coth(1)"), "1.313035285");
    // The inverse forms, each the reciprocal identity's answer.
    assert_eq!(eval("arccoth(2)"), "0.5493061443");
    assert_eq!(eval("arcsech(0.5)"), "1.316957897");
    assert_eq!(eval("arccsch(2)"), "0.4812118251");
    // A symbol argument keeps the call symbolic, as everywhere else.
    assert_eq!(eval("arccot(a)"), "arccot(a)");
    assert_eq!(eval("coth(a)"), "coth(a)");
    // Arbitrary precision carries the whole constant, not just the double.
    assert_eq!(eval("evalf(arccot(1), 20)"), "0.78539816339744830962");
    assert_eq!(eval("evalf(arcsec(2), 20)"), "1.0471975511965977462");
    assert_eq!(eval("evalf(arccoth(2), 20)"), "0.5493061443340548457");
    assert_eq!(eval("evalf(arccsch(2), 20)"), "0.4812118250596034475");
    assert_eq!(eval("evalf(coth(1), 20)"), "1.3130352854993313036");
}

#[test]
fn evalf_keeps_the_requested_precision() {
    assert_eq!(eval("evalf(Pi, 30)"), "3.14159265358979323846264338328");
    assert_eq!(eval("evalf(sqrt(2), 20)"), "1.4142135623730950488");
    assert_eq!(eval("evalf(1/3, 30)"), "0.333333333333333333333333333333");
    assert_eq!(eval("evalf(e, 25)"), "2.718281828459045235360287");
    assert_eq!(eval("evalf(ln(2), 30)"), "0.693147180559945309417232121458");
    assert_eq!(eval("evalf(sin(1), 20)"), "0.84147098480789650665");
    // Beyond the ~17 digits an f64 can hold.
    assert_eq!(eval("evalf(Pi, 100)").len(), 101);

    // A decimal literal stays inexact but keeps the requested precision too.
    assert_eq!(eval("evalf(pi + 0.5, 20)"), "3.6415926535897932385");
    // Exact integers come back exact.
    assert_eq!(eval("evalf(2^100, 20)"), "1.2676506002282294015e30");
    assert_eq!(eval("evalf(10!/7!)"), "720");
    // A complex result keeps its shape and reaches full precision too: the
    // imaginary layers carry their own real decimals, not an `f64`.
    assert_eq!(eval("evalf(I, 5)"), "I");
    assert_eq!(eval("evalf(2*I, 5)"), "2*I");
    assert_eq!(eval("evalf(1+I, 5)"), "1+I");
    assert_eq!(eval("evalf(pi*I, 10)"), "3.141592654*I");
    assert_eq!(eval("evalf(sqrt(-2), 5)"), "1.4142*I");
    assert_eq!(eval("evalf(sqrt(-2), 20)"), "1.4142135623730950488*I");
    assert_eq!(
        eval("evalf(ln(-1), 30)"),
        "3.14159265358979323846264338328*I"
    );
    assert_eq!(
        eval("evalf(exp(I*pi/3), 20)"),
        "0.5+0.86602540378443864676*I"
    );
    assert_eq!(eval("evalf((1+I)^2, 20)"), "2*I");
    assert_eq!(eval("evalf(abs(3+4*I), 20)"), "5");
    assert_eq!(eval("evalf(I^I, 20)"), "0.20787957635076190855");
}

#[test]
fn evalf_evaluates_root_of_numerically() {
    assert_eq!(eval("evalf[20](RootOf(x^2-2, x))"), "1.4142135623730950488");
    assert_eq!(
        eval("evalf[20](RootOf(x^3-2, x))"),
        "1.2599210498948731648"
    );
    // Without an explicit variable the defining polynomial is inspected.
    assert_eq!(eval("evalf[20](RootOf(x^3-2))"), "1.2599210498948731648");
}

#[test]
fn evalhf_evaluates_supported_numeric_functions() {
    assert_eq!(eval("evalhf(sqrt(2))"), "1.4142135623731");
    assert_eq!(eval("evalhf(sin(1/2))"), "0.479425538604203");
    assert_eq!(eval("evalhf(1/3+1/6)"), "0.5");
    // Functions outside fcnlist and symbolic input stay unevaluated.
    assert_eq!(eval("evalhf(x)"), "evalhf(x)");
    assert_eq!(eval("evalhf(hypot(3,4))"), "evalhf(hypot(3, 4))");
}

#[test]
fn gc_reports_the_command_line_memory_line() {
    assert_eq!(eval("gc()"), "bytes used=0, alloc=0, time=0.000");
}

#[test]
fn help_and_example_answer_bundled_topics() {
    assert_eq!(
        eval("help(sqrt)"),
        "sqrt(x) - the square root of x; sqrt(4) = 2 and sqrt(-4) = 2*I"
    );
    assert_eq!(
        eval("example(evalhf)"),
        "evalhf(sin(1/2)) = 0.479425538604203"
    );
    assert_eq!(
        eval("example('type')"),
        "type(1/2, rational) = true; whattype(x+y) = `+`"
    );
    assert_eq!(
        eval("help(unknown)"),
        "unknown: no bundled help topic; try :help for the calculator summary"
    );
}

#[test]
fn interface_queries_and_sets_display_options() {
    let lines = run(
        "interface(displayprecision)\ninterface(displayprecision=4)\ninterface(displayprecision)\ninterface(quiet)\ninterface(quiet=true)\ninterface(quiet)\ninterface(ansi)\ninterface(displayprecision,quiet)\n:quit\n",
    );
    assert_eq!(
        lines,
        vec!["-1", "-1", "4", "false", "false", "true", "false", "4, true"]
    );
}

#[test]
fn evalf_indexed_digits_and_session_digits() {
    // Maple's `evalf[n](expr)` spelling moves `n` into the second argument.
    assert_eq!(eval("evalf[15](Pi)"), "3.14159265358979");
    assert_eq!(eval("evalf[5](1/3)"), "0.33333");
    assert_eq!(eval("evalf[20](sqrt(2))"), "1.4142135623730950488");
    assert_eq!(eval("evalf[10](Pi)"), "3.141592654");
    assert_eq!(eval("kernelopts(maxdigits)"), "100000");

    // `Digits` is the session default; an explicit `evalf[n]` still wins.
    let lines = run("Digits := 20\nevalf(Pi)\nevalf[5](Pi)\nDigits\n:quit\n");
    assert_eq!(lines, ["Digits := 20", "3.1415926535897932385", "3.1416", "20"]);

    let lines = run("Digits := 0\nevalf(Pi)\n:quit\n");
    assert!(lines[0].starts_with("error: Digits expects an integer in 1..100000"));
    assert_eq!(lines[1], "3.141592654");
}

#[test]
fn evalf_warns_against_premature_rounding() {
    // The help page's cautionary example: exact arithmetic has a finite limit,
    // but rounding `1/3` to `Digits` digits first makes the product diverge.
    let lines = run(
        "limit(n*(1/3-1/(3+1/n)),n=infinity)\n\
         limit(n*(evalf(1/3)-1/(3+1/n)),n=infinity)\n:quit\n",
    );
    assert_eq!(lines, ["1/9", "-infinity"]);
}

#[test]
fn evalf_rejects_invalid_digit_counts() {
    assert!(eval("evalf(Pi, 0)").starts_with("error: evalf:"));
    assert!(eval("evalf(Pi, 1/2)").starts_with("error: evalf:"));
    assert!(eval("evalf(Pi, 100001)").starts_with("error: evalf:"));
}

#[test]
fn evalf_numerically_integrates_inert_and_active_forms() {
    // Maple keeps `Int` inert; `evalf` supplies the number at the requested
    // precision. The same hook catches a residual active `int` call.
    assert_eq!(eval("evalf(Int(exp(x^3), x = 0 .. 1))"), "1.341904418");
    assert_eq!(
        eval("evalf(Int(exp(x^3), x = 0 .. 1), 20)"),
        "1.3419044179774197412"
    );
    assert_eq!(eval("evalf(Int(sin(x), x = 0 .. Pi))"), "2");
    assert_eq!(eval("evalf(int(sin(x), x = 0 .. Pi))"), "2");
    // An endpoint singularity switches to a double-exponential rule.
    assert_eq!(eval("evalf(Int(1/sqrt(x), x = 0 .. 1))"), "2");
    // Reversing the bounds negates the answer; without `evalf` the inert form
    // is still printed unevaluated.
    assert_eq!(eval("evalf(Int(x, x = 1 .. 0))"), "-0.5");
    assert_eq!(eval("Int(exp(x^3), x = 0 .. 1)"), "Int(exp(x^3), (x=(0..1)))");
}

#[test]
fn evalf_numerically_sums_ranges_infinite_series_and_root_of() {
    // Finite `Sum` keeps its binder until `evalf` samples every index at the
    // requested precision.
    assert_eq!(eval("evalf(Sum(1/sqrt(x), x = 1 .. 1000))"), "61.80100877");
    assert_eq!(
        eval("evalf(Sum(1/sqrt(x), x = 1 .. 1000), 20)"),
        "61.801008765243232338"
    );
    // `1/x^2` on an infinite range is zeta(2); `pi^2/6` keeps all digits.
    assert_eq!(eval("evalf(sum(1/x^2, x = 1 .. infinity))"), "1.644934067");
    assert_eq!(
        eval("evalf(sum(1/x^2, x = 1 .. infinity), 20)"),
        "1.6449340668482264365"
    );
    // `x=RootOf(p)` sums `f` over every root of `p`, including complex pairs.
    assert_eq!(
        eval("evalf(sum(exp(x), x = RootOf(_Z^5 + _Z + 1)))"),
        "4.791792042"
    );
    assert_eq!(
        eval("evalf(sum(exp(x), x = RootOf(_Z^5 + _Z + 1)), 20)"),
        "4.7917920418665866355"
    );
    // Without `evalf`, both inert spellings stay unevaluated.
    assert_eq!(
        eval("Sum(1/sqrt(x), x = 1 .. 3)"),
        "Sum(1/sqrt(x), (x=(1..3)))"
    );
}

#[test]
fn evalhf_fcnlist_lists_hardware_functions() {
    let expected = "[abs, add, arccos, arccosh, arccot, arccoth, arccsc, arccsch, arcsec, arcsech, arcsin, arcsinh, arctan, arctanh, array, BesselI, BesselJ, BesselK, BesselY, binomial, ceil, cos, cosh, cot, coth, csc, csch, csgn, Dirac, erf, erfc, error, evalb, evalf, evalhf, exp, factorial, Float, floor, frac, GAMMA, HankelH1, HankelH2, Heaviside, iquo, irem, length, ln, lnGAMMA, log, log10, lprint, map, max, min, mod, modp, mods, mul, piecewise, print, Product, product, return, round, sec, sech, signum, sin, sinh, sqrt, Sum, sum, surd, tan, tanh, time, trunc, userinfo, zip, `**`, `*`, `+`, `/`, `^`]";
    let lines = run("evalhf/fcnlist\nevalhf[fcnlist]\n:quit\n");
    assert_eq!(lines, [expected, expected]);
}

#[test]
fn evalf_is_exact_at_pi_multiples() {
    // The decimal `pi` would leave `sin(pi)` at `6e-28`; the special angles
    // are answered exactly, real and imaginary alike.
    assert_eq!(eval("evalf(sin(pi), 10)"), "0");
    assert_eq!(eval("evalf(cos(pi/2), 20)"), "0");
    assert_eq!(eval("evalf(tan(pi), 20)"), "0");
    assert_eq!(eval("evalf(sin(2*pi), 20)"), "0");
    assert_eq!(eval("evalf(cos(pi), 20)"), "-1");
    assert_eq!(eval("evalf(sin(pi/6), 20)"), "0.5");
    assert_eq!(eval("evalf(sin(pi/4), 20)"), "0.7071067811865475244");
    // Euler's identity, on its own and inside a larger expression.
    assert_eq!(eval("evalf(exp(I*pi), 20)"), "-1");
    assert_eq!(eval("evalf(exp(2*I*pi), 20)"), "1");
    assert_eq!(eval("evalf(exp(I*pi) + 1, 20)"), "0");
    assert_eq!(eval("evalf(sinh(I*pi), 20)"), "0");
}

#[test]
fn floored_mod_matches_maple() {
    // The result always carries the divisor's sign.
    assert_eq!(eval("-10 mod 3"), "2");
    assert_eq!(eval("10 mod -3"), "-2");
    assert_eq!(eval("-10 mod -3"), "-1");
    assert_eq!(eval("mod(-10,-3)"), "-1");
    assert_eq!(eval("-10.5 mod 3"), "1.5");
}

#[test]
fn re_and_im_are_exact() {
    assert_eq!(eval("re(I)"), "0");
    assert_eq!(eval("im(I)"), "1");
    assert_eq!(eval("re(2+3*I)"), "2");
    assert_eq!(eval("im(2+3*I)"), "3");
    assert_eq!(eval("re(sqrt(2))"), "sqrt(2)");
    assert_eq!(eval("im(sqrt(2))"), "0");
}

#[test]
fn capital_complex_names_and_csgn_match_maple() {
    // Maple spells the parts `Re` and `Im`; the lowercase spellings stay.
    assert_eq!(eval("Re(1+2*I)"), "1");
    assert_eq!(eval("Im(1+2*I)"), "2");
    assert_eq!(eval("Re(-3/2)"), "-3/2");
    assert_eq!(eval("Im(5)"), "0");
    // `argument` is `arg` under its full name.
    assert_eq!(eval("argument(1+I)"), "0.7853981634");
    assert_eq!(eval("argument(-2)"), "3.141592654");
    assert_eq!(eval("argument(3)"), "0");
    // `csgn` orders by half-plane: the real part decides, then the imaginary.
    assert_eq!(eval("csgn(3)"), "1");
    assert_eq!(eval("csgn(-3)"), "-1");
    assert_eq!(eval("csgn(0)"), "0");
    assert_eq!(eval("csgn(1+2*I)"), "1");
    assert_eq!(eval("csgn(-2+I)"), "-1");
    assert_eq!(eval("csgn(I)"), "1");
    assert_eq!(eval("csgn(-I)"), "-1");
    // Symbolic arguments keep the call, as everywhere else.
    assert_eq!(eval("Re(a)"), "Re(a)");
    assert_eq!(eval("csgn(a)"), "csgn(a)");
    // Arbitrary precision: the complex argument is a full double-free angle.
    assert_eq!(eval("evalf(Re(3+4*I), 10)"), "3");
    assert_eq!(eval("evalf(Im(3+4*I), 10)"), "4");
    assert_eq!(eval("evalf(argument(1+I), 20)"), "0.78539816339744830962");
    // The complex hyperbolic forms keep their imaginary part at full digits.
    assert_eq!(eval("evalf(coth(1+I)*tanh(1+I), 15)"), "1");
}

#[test]
fn trivial_identities_collapse() {
    assert_eq!(eval("x + 0"), "x");
    assert_eq!(eval("x - 0"), "x");
    assert_eq!(eval("0 + x"), "x");
    assert_eq!(eval("x/x"), "1");
    assert_eq!(eval("x^0"), "1");
    assert_eq!(eval("x^1"), "x");
}

#[test]
fn trig_of_pi_multiples_is_exact() {
    assert_eq!(eval("sin(pi)"), "0");
    assert_eq!(eval("cos(pi)"), "-1");
    assert_eq!(eval("sin(pi/2)"), "1");
    assert_eq!(eval("cos(pi/2)"), "0");
    assert_eq!(eval("sin(pi/6)"), "1/2");
    assert_eq!(eval("cos(pi/3)"), "1/2");
    assert_eq!(eval("sin(pi/4)"), "sqrt(2)/2");
    assert_eq!(eval("cos(pi/6)"), "sqrt(3)/2");
    assert_eq!(eval("sin(3*pi)"), "0");
    assert_eq!(eval("sin(-pi/2)"), "-1");
    // Anything outside the special table still goes through the float path.
    assert_eq!(eval("sin(1)"), "0.8414709848");
}

#[test]
fn unicode_math_symbols_are_accepted() {
    assert_eq!(eval("2\u{d7}3"), "6");
    assert_eq!(eval("2\u{b2}"), "4");
    assert_eq!(eval("\u{3c0}"), "3.141592654");
    assert_eq!(eval("\u{221a}2"), "sqrt(2)");
    assert_eq!(eval("\u{221a}(9+16)"), "5");
}

#[test]
fn bessel_functions_reach_arbitrary_precision() {
    // The four Bessel families run through the big-float path, matching the
    // reference values to the requested digits.
    assert_eq!(eval("evalf(BesselJ(0, 1), 20)"), "0.76519768655796655145");
    assert_eq!(eval("evalf(BesselJ(2, 3), 20)"), "0.48609126058589107691");
    assert_eq!(eval("evalf(BesselY(0, 1), 20)"), "0.088256964215676957983");
    assert_eq!(eval("evalf(BesselY(1, 1), 20)"), "-0.78121282130028871655");
    assert_eq!(eval("evalf(BesselK(0, 1), 20)"), "0.42102443824070833334");
    assert_eq!(eval("evalf(BesselK(1, 1), 20)"), "0.60190723019723457474");
    assert_eq!(eval("evalf(BesselI(0, 1), 20)"), "1.2660658777520083356");
    // Integer negative orders follow the parity rules.
    assert_eq!(eval("evalf(BesselJ(-2, 3), 20)"), "0.48609126058589107691");
    assert_eq!(eval("evalf(BesselI(-2, 3), 20)"), "2.2452124409299511546");
    assert_eq!(
        eval("evalf(BesselK(-1, 20), 20)"),
        "5.8830579695570381792e-10"
    );
    // Large arguments leave the series for the asymptotic expansions, so the
    // cancelled leading terms no longer cost precision.
    assert_eq!(
        eval("evalf(BesselJ(0, 100), 20)"),
        "0.019985850304223122424"
    );
    // The `I`/`K` expansion also covers non-integer orders.
    assert_eq!(
        eval("evalf(BesselY(0.5, 20), 20)"),
        "-0.07280690478506184855"
    );
    assert_eq!(
        eval("evalf(BesselK(0.5, 20), 20)"),
        "5.7763739747074446528e-10"
    );
    // The `f64` path handles smaller arguments and rejects `x <= 0` for `Y`.
    assert_eq!(eval("BesselJ(0,1)"), "0.7651976866");
    assert_eq!(eval("BesselY(0,-1)"), "undefined");
}

#[test]
fn f64_bessel_asymptotics_stay_finite_for_large_arguments() {
    // The asymptotic expansions used to overflow one running product while the
    // other underflowed (`inf * 0`), answering `undefined` past about `x = 85`.
    for x in ["85", "90", "100", "150", "200"] {
        for f in ["BesselJ", "BesselY", "BesselI", "BesselK"] {
            let expr = format!("{f}(0,{x})");
            assert!(
                !eval(&expr).contains("undefined"),
                "{expr} must stay finite"
            );
        }
    }
    // Finite, and still tracking the arbitrary-precision path.
    assert_eq!(eval("BesselJ(0,100)"), "0.0199858503");
    assert_eq!(eval("BesselK(0,100)"), "4.656628229e-45");
    assert_eq!(eval("BesselY(0,100)"), "-0.07724431337");
    assert_eq!(eval("evalf(BesselJ(0,100), 20)"), "0.019985850304223122424");
    // The f64 and big-float paths agree where both can answer.
    assert_eq!(eval("BesselJ(0,30)"), "-0.08636798358");
    assert_eq!(eval("BesselY(2,50)"), "0.09579316873");
    assert_eq!(eval("BesselI(0,60)"), "5.894077056e24");
    assert_eq!(eval("BesselK(2,50)"), "3.547931839e-23");
}

#[test]
fn bessel_short_names_match_the_long_ones() {
    // `J`/`Y`/`I`/`K` are convenience shorthands for the `Bessel*` names.
    // Maple itself only offers these through a user-written `alias`.
    assert_eq!(eval("J(0,1)"), eval("BesselJ(0,1)"));
    assert_eq!(eval("Y(1,3)"), eval("BesselY(1,3)"));
    assert_eq!(eval("I(0,3)"), eval("BesselI(0,3)"));
    assert_eq!(eval("K(0.5,20)"), eval("BesselK(0.5,20)"));
    // The shorthand takes the same asymptotic path as the long name.
    assert_eq!(eval("J(0,100)"), eval("BesselJ(0,100)"));
    assert_eq!(eval("K(0,200)"), eval("BesselK(0,200)"));
    // A bare `I` is still the imaginary unit, not a Bessel call.
    assert_eq!(eval("I"), "I");
    assert_eq!(eval("sqrt(-1)"), "I");
    assert_eq!(eval("I*I"), "-1");
    assert_eq!(eval("evalf(x+I,10)"), "x+I");
}

#[test]
fn negative_base_rational_powers_take_the_real_root() {
    // An exact rational exponent with an odd denominator keeps the real root,
    // matching `(-8)^(1/3) = -2`; a float exponent follows the principal branch.
    assert_eq!(eval("(-8)^(1/3)"), "-2");
    assert_eq!(eval("(-27)^(2/3)"), "9");
    assert_eq!(eval("evalf((-8)^(1/3), 30)"), "-2");
    assert_eq!(eval("evalf((-8)^(2/3), 30)"), "4");
    assert_eq!(eval("evalf((-32)^(3/5), 20)"), "-8");
}

#[test]
fn trig_poles_answer_undefined() {
    // A zero cosine or sine is a real pole, not an f64 speck.
    assert_eq!(eval("tan(pi/2)"), "undefined");
    assert_eq!(eval("sec(pi/2)"), "undefined");
    assert_eq!(eval("csc(pi)"), "undefined");
    assert_eq!(eval("csc(0)"), "undefined");
    assert_eq!(eval("cot(0)"), "undefined");
    assert_eq!(eval("cot(pi)"), "undefined");
    // `sec` and `cot` still have real values at the angles their partners miss.
    assert_eq!(eval("sec(0)"), "1");
    assert_eq!(eval("cot(pi/2)"), "0");
    // The same poles survive `evalf`, which used to return a decimal speck.
    assert_eq!(eval("evalf(tan(pi/2), 20)"), "undefined");
    assert_eq!(eval("evalf(cot(pi), 20)"), "undefined");
    assert_eq!(eval("evalf(csc(0), 20)"), "undefined");
    assert_eq!(eval("evalf(1/0, 20)"), "infinity");
}

#[test]
fn hyperbolic_poles_answer_undefined_like_their_trig_twin() {
    // `coth` and `csch` are as pole-marked at zero as `cot` and `csc`.
    assert_eq!(eval("coth(0)"), "undefined");
    assert_eq!(eval("csch(0)"), "undefined");
    // The inverse forms have no real value at the ends of their domains.
    assert_eq!(eval("arccsc(0)"), "undefined");
    assert_eq!(eval("arcsec(0)"), "undefined");
    assert_eq!(eval("arccoth(0)"), "undefined");
    // At their own poles the reciprocal inverses grow without bound.
    assert_eq!(eval("arccoth(1)"), "infinity");
    assert_eq!(eval("arccoth(-1)"), "-infinity");
    assert_eq!(eval("arcsech(0)"), "infinity");
    assert_eq!(eval("arccsch(0)"), "infinity");
    assert_eq!(eval("arcsech(1)"), "0");
    // The same answers survive `evalf`.
    assert_eq!(eval("evalf(coth(0), 10)"), "undefined");
    assert_eq!(eval("evalf(arccsc(0), 10)"), "undefined");
    assert_eq!(eval("evalf(arccoth(1), 10)"), "infinity");
}

#[test]
fn evalf_keeps_free_symbols_symbolic() {
    // The numeric parts are evaluated; the symbolic ones are left alone.
    assert_eq!(eval("evalf(x+pi, 5)"), "x+3.1416");
    assert_eq!(eval("evalf(x^2, 5)"), "x^2");
    assert_eq!(eval("evalf(x+1.5, 5)"), "x+1.5");
}

#[test]
fn expand_distributes_products_over_sums() {
    // Maple's `expand`: every product is multiplied out, and the sum is ordered
    // the way Maple orders it — higher degree first, then the variables.
    assert_eq!(eval("expand((x+1)^2)"), "x^2+2*x+1");
    assert_eq!(eval("expand(a*(b+c))"), "a*b+a*c");
    assert_eq!(eval("expand((x+1)*(x-1))"), "x^2-1");
    assert_eq!(eval("expand((a+b)^2)"), "a^2+2*a*b+b^2");
    assert_eq!(eval("expand((a+b+c)^2)"), "a^2+2*a*b+2*a*c+b^2+2*b*c+c^2");
    assert_eq!(eval("expand((x-y)^2)"), "x^2-2*x*y+y^2");
    assert_eq!(eval("expand((a-b)^3)"), "a^3-3*a^2*b+3*a*b^2-b^3");
    assert_eq!(eval("expand((a+b)*(c+d))"), "a*c+a*d+b*c+b*d");
    assert_eq!(eval("expand(2*(x+1))"), "2*x+2");
    assert_eq!(eval("expand(-(a+b))"), "-a-b");

    // A sum in the exponent splits into a product of powers, each exponent
    // piece left whole so the products inside it stay together.
    assert_eq!(eval("expand(a^(b+c))"), "a^b*a^c");
    assert_eq!(eval("expand(a^(b-c))"), "a^b*a^(-c)");
    assert_eq!(eval("expand(a^(b+c+d))"), "a^b*a^c*a^d");
    assert_eq!(eval("expand(a^(-b-c))"), "a^(-b)*a^(-c)");
    // The arguments of functions are not expanded.
    assert_eq!(eval("expand(sin(a+b))"), "sin(a+b)");
    // A non-sum exponent keeps its shape.
    assert_eq!(eval("expand(a^x)"), "a^x");

    // A quotient splits only when the denominator is a single term; a fraction
    // of two sums stays whole, the way Maple keeps `(a+b)/(c+d)` together.
    assert_eq!(eval("expand((a+b)/c)"), "a/c+b/c");
    assert_eq!(eval("expand((a+b)/(c+d))"), "(a+b)/(c+d)");
    assert_eq!(eval("expand((a+b)*c/d)"), "(a*c)/d+(b*c)/d");
    assert_eq!(eval("expand(x/y)"), "x/y");
    assert_eq!(eval("expand(x/0)"), "x/0");

    // Numbers come back as plain numbers.
    assert_eq!(eval("expand(0)"), "0");
    assert_eq!(eval("expand(0*x)"), "0");
    assert_eq!(eval("expand(2)"), "2");
    assert_eq!(eval("expand(1/2)"), "1/2");
    assert_eq!(eval("expand((2+4)/3)"), "2");
    assert_eq!(eval("expand((x+1)/2)"), "x/2+1/2");

    // An expanded sum keeps its shape instead of being re-factored: the plain
    // `x*y+x` would print as `x*(y+1)`.
    assert_eq!(eval("x*y+x"), "x*(y+1)");
    assert_eq!(eval("expand(x*y+x)"), "x*y+x");
    assert_eq!(eval("a+expand(x*y+x)"), "x*y+a+x");
    assert_eq!(eval("2*expand(x+1)"), "2*x+2");
    assert_eq!(eval("expand(expand((x+1)^2))"), "x^2+2*x+1");
    assert_eq!(eval("expand((x+1)^2)^2"), "x^4+4*x^3+6*x^2+4*x+1");

    // A held call stays held, with its argument expanded.
    assert_eq!(eval("expand(sin(a+b))"), "sin(a+b)");
    assert_eq!(eval("expand(a, b)"), "expand(a, b)");

    // Non-positive, fractional and out-of-range powers stay as written.
    assert_eq!(eval("expand((a+b)^0)"), "1");
    assert_eq!(eval("expand((a+b)^(-1))"), "1/(a+b)");
    assert_eq!(eval("expand((a+b)^(1/2))"), "(a+b)^(1/2)");
    // A fractional exponent is not an integer power: repeated factors keep
    // their root instead of collapsing to `x^2`.
    assert_eq!(eval("expand(x^(1/2)*x^(1/2))"), "(x^(1/2))^2");
    assert_eq!(eval("expand(x^(1/3)*x^(1/3))"), "(x^(1/3))^2");
    assert_eq!(eval("expand((x+1)^100)"), "(x+1)^100");
    assert_eq!(eval("expand((x+1)^65)"), "(x+1)^65");
    // …while a power at the limit is fully multiplied out: 65 binomial terms.
    assert_eq!(eval("expand((x+1)^64)").split('+').count(), 65);

    // `evalf` sees through the marker without picking up extra parentheses.
    assert_eq!(eval("evalf(expand(x*(y+1)), 5)"), "x*y+x");
    assert_eq!(eval("evalf(expand(2*(x+1.5)), 3)"), "2*x+3");

    // An assignment keeps the expanded shape for later lines.
    let lines = run("p := expand((x+1)^2)\np\np+1\n:quit\n");
    assert_eq!(lines, ["x^2+2*x+1", "x^2+2*x+1", "x^2+2*x+2"]);
}

#[test]
fn special_functions_hold_arbitrary_precision() {
    assert_eq!(eval("evalf(erf(1), 20)"), "0.84270079294971486934");
    assert_eq!(eval("evalf(erfc(1), 20)"), "0.15729920705028513066");
    assert_eq!(eval("evalf(catalan, 20)"), "0.91596559417721901505");
    assert_eq!(eval("evalf(euler, 20)"), "0.57721566490153286061");
    // Bare `gamma` is Euler's constant, not the factorial function.
    assert_eq!(eval("evalf(gamma, 20)"), "0.57721566490153286061");
    // `GAMMA` and `Beta` keep the half-integer identities.
    assert_eq!(eval("GAMMA(0.5)"), "1.772453851");
    assert_eq!(eval("Beta(0.5,0.5)"), "3.141592654");
    assert_eq!(eval("GAMMA(0)"), "undefined");
    assert_eq!(
        eval("evalf(GAMMA(0.5), 30)"),
        "1.77245385090551602729816748334"
    );
    assert_eq!(
        eval("evalf(Beta(0.5,0.5), 30)"),
        "3.14159265358979323846264338328"
    );
    assert_eq!(eval("evalf(GAMMA(-0.5), 20)"), "-3.5449077018110320546");
}

#[test]
fn rational_functions_split_numerator_and_denominator() {
    assert_eq!(eval("numer((x+1)/(x-1))"), "x+1");
    assert_eq!(eval("denom((x+1)/(x-1))"), "x-1");
    assert_eq!(eval("numer(a/b)"), "a");
    assert_eq!(eval("denom(a/b)"), "b");
    // Non-rational expressions: numerator is itself, denominator is 1.
    assert_eq!(eval("numer(x)"), "x");
    assert_eq!(eval("denom(x)"), "1");
    assert_eq!(eval("numer(5)"), "5");
    assert_eq!(eval("denom(5)"), "1");
    assert_eq!(eval("numer(sin(x))"), "sin(x)");
    assert_eq!(eval("denom(sin(x))"), "1");
    // Nested division.
    assert_eq!(eval("numer((a/b)/c)"), "a/b");
    assert_eq!(eval("denom((a/b)/c)"), "c");
}

#[test]
fn coeff_extracts_polynomial_coefficients() {
    // Single-term polynomials.
    assert_eq!(eval("coeff(x, x, 1)"), "1");
    assert_eq!(eval("coeff(x^2, x, 2)"), "1");
    assert_eq!(eval("coeff(3*x, x, 1)"), "3");
    assert_eq!(eval("coeff(a*x^2, x, 2)"), "a");
    assert_eq!(eval("coeff(a*x, x, 1)"), "a");
    assert_eq!(eval("coeff(5, x, 0)"), "5");

    // Two-term polynomials.
    assert_eq!(eval("coeff(a*x^3+b*x, x, 3)"), "a");
    assert_eq!(eval("coeff(a*x^3+b*x, x, 1)"), "b");
    assert_eq!(eval("coeff(x+1, x, 0)"), "1");
    assert_eq!(eval("coeff(x+1, x, 1)"), "1");

    // Three-term polynomials (nested sums).
    assert_eq!(eval("coeff(a*x^2+b*x+c, x, 2)"), "a");
    assert_eq!(eval("coeff(a*x^2+b*x+c, x, 1)"), "b");
    assert_eq!(eval("coeff(a*x^2+b*x+c, x, 0)"), "c");

    // Mismatched degree or missing term.
    assert_eq!(eval("coeff(x^2+1, x, 1)"), "0");
    assert_eq!(eval("coeff(x, x, 2)"), "0");
    assert_eq!(eval("coeff(x^2, x, 1)"), "0");
    assert_eq!(eval("coeff(5*x, x, 0)"), "0");

    // Coefficient with symbolic factors.
    assert_eq!(eval("coeff(a*b*x, x, 1)"), "a*b");
    assert_eq!(eval("coeff(a*x^2+b, x, 2)"), "a");

    // `coeff(p, x)` is the coefficient of x^1.
    assert_eq!(eval("coeff(a*x^2+b*x+c, x)"), "b");
    assert_eq!(eval("coeff(3*y^3+2*x^2-5, x)"), "0");

    // `coeff(p, x^n)` is `coeff(p, x, n)` for n <> 0.
    assert_eq!(eval("coeff(3*y^3+2*x^2-5, x^2)"), "2");
    assert_eq!(eval("coeff(3*y^3+2*x^2-5, y^3)"), "3");

    // The constant term keeps the other variables.
    assert_eq!(eval("coeff(3*y^3+2*x^2-5, x, 0)"), "3*y^3-5");

    // The polynomial is expanded internally, and every factor free of x is
    // part of the coefficient.
    assert_eq!(
        eval("coeff(3*a*(x+1)^2+sin(a)*x^2*y-y^2*x+x-a, x)"),
        "-y^2+6*a+1"
    );
    assert_eq!(
        eval("coeff(3*a*(x+1)^2+sin(a)*x^2*y-y^2*x+x-a, x^2)"),
        "3*a+y*sin(a)"
    );
    assert_eq!(
        eval("coeff(3*a*(x+1)^2+sin(a)*x^2*y-y^2*x+x-a, x, 0)"),
        "2*a"
    );
    assert_eq!(eval("coeff(x^2-6*x*y+4*x+9, x)"), "-6*y+4");

    // A negative power asks for a coefficient a polynomial does not have.
    assert_eq!(eval("coeff(x^2, x, -1)"), "0");

    // A number or a product is not a valid second argument; the call stays
    // unevaluated, as do non-polynomial first arguments.
    assert_eq!(eval("coeff(x^2, 2)"), "coeff(x^2, 2)");
    assert_eq!(
        eval("coeff(x^2-6*x*y+4*x+9, x*y)"),
        "coeff(x^2-6*x*y+4*x+9, x*y)"
    );
    assert_eq!(eval("coeff(sin(x), x)"), "coeff(sin(x), x)");
}

#[test]
fn coeffs_extracts_all_polynomial_coefficients() {
    // With no indeterminate, every free variable is used.
    assert_eq!(eval("coeffs(3*v^2*y^2+2*v*y^3)"), "3, 2");
    assert_eq!(
        eval("coeffs(-4*x*y*z+23*x^2+7*z^2-6*x+3*y)"),
        "-4, 23, 7, -6, 3"
    );
    assert_eq!(eval("coeffs(x^2+2*x+1)"), "1, 2, 1");
    assert_eq!(eval("coeffs(5)"), "5");
    assert_eq!(eval("coeffs(0)"), "0");

    // One indeterminate keeps the other variables in the coefficients.
    assert_eq!(eval("coeffs(3*v^2*y^2+2*v*y^3, v)"), "3*y^2, 2*y^3");
    assert_eq!(eval("coeffs(3*v^2*y^2+2*v*y^3, y)"), "2*v, 3*v^2");
    assert_eq!(
        eval("coeffs(-4*x*y*z+23*x^2+7*z^2-6*x+3*y, x)"),
        "23, -4*y*z-6, 7*z^2+3*y"
    );
    assert_eq!(eval("coeffs(sin(a)*x^2, x)"), "sin(a)");

    // A list or set chooses the indeterminates and their order.
    assert_eq!(eval("coeffs(x^2-y^2-1, [x, y])"), "1, -1, -1");
    assert_eq!(eval("coeffs(x^2-y^2-1, {x, y})"), "1, -1, -1");
    assert_eq!(eval("coeffs((x+y)^2, x)"), "1, 2*y, y^2");

    // Coefficients that cancel to zero do not add spurious sequence elements.
    assert_eq!(eval("coeffs(a*x-a*x+x^2, x)"), "1");
    assert_eq!(eval("coeffs(a*x-a*x+y, [x, y])"), "1");

    // The polynomial need not be expanded first.
    assert_eq!(
        eval("coeffs(3*a*(x+1)^2+sin(a)*x^2*y-y^2*x+x-a, x)"),
        "3*a+y*sin(a), -y^2+6*a+1, 2*a"
    );

    // The third argument binds the matching terms.
    let lines = run("s := 3*v^2*y^2+2*v*y^3\ncoeffs(s, v, 't')\nt\n:quit\n");
    assert_eq!(lines[1], "3*y^2, 2*y^3");
    assert_eq!(lines[2], "v^2, v");

    let lines = run("r := -4*x*y*z+23*x^2+7*z^2-6*x+3*y\ncoeffs(r, x, 'k')\nk\n:quit\n");
    assert_eq!(lines[1], "23, -4*y*z-6, 7*z^2+3*y");
    assert_eq!(lines[2], "x^2, x, 1");

    let lines = run("coeffs(x^2-y^2-1, [x, y], 'l')\nl\n:quit\n");
    assert_eq!(lines[0], "1, -1, -1");
    assert_eq!(lines[1], "x^2, y^2, 1");

    // Quoting keeps the name unevaluated even after it has been bound.
    let lines = run("t := 7\ncoeffs(3*v^2*y^2+2*v*y^3, v, 't')\nt\n:quit\n");
    assert_eq!(lines[1], "3*y^2, 2*y^3");
    assert_eq!(lines[2], "v^2, v");

    // Input that is not polynomial in the chosen indeterminates stays
    // unevaluated, as do invalid indeterminate arguments.
    assert_eq!(eval("coeffs(sin(x), x)"), "coeffs(sin(x), x)");
    assert_eq!(eval("coeffs(1/x, x)"), "coeffs(1/x, x)");
    assert_eq!(eval("coeffs(x, [x, 2])"), "coeffs(x, [x, 2])");
    assert_eq!(eval("coeffs(x^2, 2)"), "coeffs(x^2, 2)");
}

#[test]
fn lcoeff_and_tcoeff_take_extreme_polynomial_coefficients() {
    // With no indeterminate, every free variable is used.
    let lines =
        run("s := 3*v^2*w^3*x^4+1\nlcoeff(s)\ntcoeff(s)\nlcoeff(s, [v, w], 't')\nt\n:quit\n");
    assert_eq!(lines[1], "3");
    assert_eq!(lines[2], "1");
    assert_eq!(lines[3], "3*x^4");
    assert_eq!(lines[4], "v^2*w^3");

    let lines = run(
        "p := -7*x^2+4*x*y+x+5*y\nlcoeff(p)\ntcoeff(p)\nlcoeff(p, x)\nlcoeff(p, y)\ntcoeff(p, x)\ntcoeff(p, y)\n:quit\n",
    );
    assert_eq!(lines[1], "-7");
    assert_eq!(lines[2], "5");
    assert_eq!(lines[3], "-7");
    assert_eq!(lines[4], "4*x+5");
    assert_eq!(lines[5], "5*y");
    assert_eq!(lines[6], "-7*x^2+x");

    // An explicit monomial order selects the leading or trailing monomial.
    let lines = run(
        "f := 5*x^2*z^2+2*x*y^2*z+4*x^3+1\nlcoeff(f, order=plex(x, y, z), 'm'), m\nlcoeff(f, order=grlex(x, y, z), 'm'), m\nlcoeff(f, order=tdeg(x, y, z), 'm'), m\n:quit\n",
    );
    assert_eq!(lines[1], "4, x^3");
    assert_eq!(lines[2], "5, x^2*z^2");
    assert_eq!(lines[3], "2, x*z*y^2");

    // Single-indeterminate forms agree with the highest and lowest powers.
    assert_eq!(eval("lcoeff(a*x^2+b*x+c, x)"), "a");
    assert_eq!(eval("tcoeff(a*x^2+b*x+c, x)"), "c");
    assert_eq!(eval("lcoeff(3*y^3+2*x^2-5, x)"), "2");
    assert_eq!(eval("tcoeff(3*y^3+2*x^2-5, x)"), "3*y^3-5");

    // A set works like a list, and a constant selects itself.
    assert_eq!(eval("lcoeff(x^2-y^2-1, {x, y})"), "1");
    assert_eq!(eval("tcoeff(x^2-y^2-1, [x, y])"), "-1");
    assert_eq!(eval("lcoeff(5)"), "5");
    assert_eq!(eval("tcoeff(5)"), "5");
    assert_eq!(eval("lcoeff(0)"), "0");

    // Input that is not polynomial in the chosen indeterminates stays
    // unevaluated, as do unsupported or invalid arguments and orders.
    assert_eq!(eval("lcoeff(sin(x), x)"), "lcoeff(sin(x), x)");
    assert_eq!(eval("tcoeff(1/x, x)"), "tcoeff(1/x, x)");
    assert_eq!(eval("lcoeff(x^2, 2)"), "lcoeff(x^2, 2)");
    assert_eq!(
        eval("lcoeff(x^2, order=lex(x, y))"),
        "lcoeff(x^2, (order=lex(x, y)))"
    );
    assert_eq!(eval("lcoeff(x^2, x, 2)"), "lcoeff(x^2, x, 2)");
}

#[test]
fn degree_and_ldegree_measure_polynomial_extremes() {
    // Maple's help example: total degree versus one indeterminate.
    assert_eq!(eval("degree(x^3*y^3-x^5+x^2*y+3*x*y^2)"), "6");
    assert_eq!(eval("degree(x^3*y^3-x^5+x^2*y+3*x*y^2, x)"), "5");
    assert_eq!(eval("degree(x^3*y^3-x^5+x^2*y+3*x*y^2, y)"), "3");
    assert_eq!(eval("ldegree(x^3*y^3-x^5+x^2*y+3*x*y^2)"), "3");
    assert_eq!(eval("ldegree(x^3*y^3-x^5+x^2*y+3*x*y^2, x)"), "1");
    assert_eq!(eval("ldegree(x^3*y^3-x^5+x^2*y+3*x*y^2, y)"), "0");

    // A list makes the variable order significant; a set does not.
    assert_eq!(eval("degree(x*y^3+x^2)"), "4");
    assert_eq!(eval("degree(x*y^3+x^2, {x, y})"), "4");
    assert_eq!(eval("degree(x*y^3+x^2, [x, y])"), "2");
    assert_eq!(eval("degree(x*y^3+x^2, [y, x])"), "4");
    assert_eq!(eval("ldegree(x*y^3+x^2, [x, y])"), "4");
    assert_eq!(eval("ldegree(x*y^3+x^2, [y, x])"), "2");

    // Negative integer powers are Laurent monomials, but their sums are not
    // polynomials. A monomial denominator is allowed.
    assert_eq!(eval("degree(1/x, x)"), "-1");
    assert_eq!(eval("ldegree(1/x+x, x)"), "-1");
    assert_eq!(eval("degree(x^(-2), x)"), "-2");
    assert_eq!(eval("degree((x^2+1)/x, x)"), "1");
    assert_eq!(eval("ldegree((x^2+1)/x, x)"), "-1");
    assert_eq!(eval("degree((x+1)/(a*x), x)"), "0");

    // The zero polynomial has no monomials; constants have degree zero.
    assert_eq!(eval("degree(0)"), "-infinity");
    assert_eq!(eval("ldegree(0)"), "infinity");
    assert_eq!(eval("degree(0, x)"), "-infinity");
    assert_eq!(eval("ldegree(0, {x, y})"), "infinity");
    assert_eq!(eval("degree(5)"), "0");
    assert_eq!(eval("ldegree(5, x)"), "0");

    // Coefficients in the other variables survive.
    assert_eq!(eval("degree(a*x^2+b*x+c, x)"), "2");
    assert_eq!(eval("ldegree(a*x^2+b*x+c, x)"), "0");
    assert_eq!(eval("degree(x^2*sin(a), x)"), "2");
    assert_eq!(eval("degree(x^2*y, {x, y})"), "3");

    // Large monomial powers are handled directly, and general powers by
    // repeated squaring instead of one multiplication per exponent.
    assert_eq!(eval("degree(x^1000000, x)"), "1000000");
    assert_eq!(eval("degree(x^(-1000000), x)"), "-1000000");
    assert_eq!(eval("degree((x+1)^100, x)"), "100");
    assert_eq!(eval("ldegree((x+1)^100, x)"), "0");

    // Non-polynomial input answers FAIL, while malformed calls stay inert.
    assert_eq!(eval("degree(sin(x), x)"), "FAIL");
    assert_eq!(eval("ldegree((x+1)/(x+2), x)"), "FAIL");
    assert_eq!(eval("degree(x^(1/2), x)"), "FAIL");
    assert_eq!(eval("degree(2^x, x)"), "FAIL");
    assert_eq!(eval("degree(x^2, 2)"), "degree(x^2, 2)");
    assert_eq!(eval("degree(x^2, [x, 2])"), "degree(x^2, [x, 2])");
    assert_eq!(eval("ldegree(x^2, x, y)"), "ldegree(x^2, x, y)");

    // Maple's help page examples.
    assert_eq!(eval("degree(x^4-10*x^2+1, x)"), "4");
    assert_eq!(eval("ldegree(x^4-10*x^2+1, x)"), "0");
    assert_eq!(eval("degree(1/x^2-2+3*x, x)"), "1");
    assert_eq!(eval("ldegree(1/x^2-2+3*x, x)"), "-2");
    assert_eq!(eval("degree(y*sin(x), x)"), "FAIL");
    assert_eq!(eval("degree(y*sin(x), y)"), "1");
    assert_eq!(eval("degree((x+1)/(x+2), x)"), "FAIL");
    assert_eq!(eval("degree(y*(x/(x+1)+1/(x+1)-1), x)"), "FAIL");
    assert_eq!(eval("degree(y*(x/(x+1)+1/(x+1)-1), y)"), "1");

    // `collect(..., normal)` cancels the coefficient, so the result is zero
    // and the degree is -infinity.
    assert_eq!(
        eval("degree(collect(y*(x/(x+1)+1/(x+1)-1), x, normal), x)"),
        "-infinity"
    );
    assert_eq!(
        eval("degree(collect(y*(x/(x+1)+1/(x+1)-1), y, normal), y)"),
        "-infinity"
    );

    // `expand` and `collect` markers are transparent to degree.
    assert_eq!(eval("degree(expand((x+1)*(x+2)-x^2), x)"), "1");
    assert_eq!(eval("degree(collect(x^2+a*x+x, x), x)"), "2");
    assert_eq!(eval("ldegree(collect(x^2+a*x+x, x), x)"), "1");

    // An empty selector has vector degree zero.
    assert_eq!(eval("degree(x*y, [])"), "0");
    assert_eq!(eval("ldegree(x*y, [])"), "0");
    assert_eq!(eval("degree(x*y, {})"), "0");
    assert_eq!(eval("degree(0, [])"), "-infinity");
    assert_eq!(eval("ldegree(0, [])"), "infinity");
}

#[test]
fn subs_substitutes_equation_bindings() {
    assert_eq!(eval("subs(x=2, x^2+1)"), "5");
    assert_eq!(eval("subs(x=2, a*x)"), "2*a");
    assert_eq!(eval("subs(x=2, x)"), "2");
    assert_eq!(eval("subs(x=0, x^2+1)"), "1");
    assert_eq!(eval("subs(x=-1, x^2)"), "1");
    assert_eq!(eval("subs(x=3, x+y)"), "y+3");
    assert_eq!(eval("subs(y=5, x*y)"), "5*x");
    // Substitution into a function argument.
    assert_eq!(eval("subs(x=2, x^2)"), "4");
    // Non-numeric substitution.
    assert_eq!(eval("subs(x=y, x+1)"), "y+1");
    assert_eq!(eval("subs(x=a+b, x*2)"), "2*(a+b)");
    // Substitution that enables further simplification.
    assert_eq!(eval("subs(x=1, (x+1)^2)"), "4");
    assert_eq!(eval("subs(n=5, n*(n+1)/2)"), "15");
}

#[test]
fn algsubs_reduces_polynomial_and_structural_patterns() {
    assert_eq!(eval("algsubs(x^2=y, x^4+x^2+1)"), "y^2+y+1");
    assert_eq!(eval("algsubs(x^2=y, x^5)"), "x*y^2");
    assert_eq!(eval("algsubs(x^2=y, x^3)"), "x*y");
    assert_eq!(eval("algsubs(f(x)=y, f(x)+1)"), "y+1");
    assert_eq!(eval("algsubs(x, y)"), "algsubs(x, y)");
}

#[test]
fn content_returns_the_gcd_of_polynomial_coefficients() {
    assert_eq!(eval("content(6*x^2+9*x, x)"), "3");
    assert_eq!(eval("content(6*x^2+9*x)"), "3");
    assert_eq!(eval("content(x^2*y+x*y^2, x)"), "y");
    assert_eq!(eval("content(y, x)"), "y");
    assert_eq!(eval("content(0, x)"), "0");
}

#[test]
fn sort_orders_lists_and_polynomial_terms() {
    assert_eq!(eval("sort([3,1,2])"), "[1, 2, 3]");
    assert_eq!(eval("sort([b,a,c])"), "[a, b, c]");
    assert_eq!(eval("sort(x+x^2, x)"), "x^2+x");
    assert_eq!(eval("sort(y+x, [x,y])"), "x+y");
    assert_eq!(eval("sort(x+x^3+x^2, x)"), "x^3+x^2+x");
}

#[test]
fn indets_returns_the_names_in_an_expression() {
    assert_eq!(eval("indets(x^2+y*sin(z))"), "{x, y, z}");
    assert_eq!(eval("indets(a*x^2+b*x+c, name)"), "{a, b, c, x}");
    assert_eq!(eval("indets(2/3)"), "{}");
    assert_eq!(eval("indets(f(x), function)"), "{f(x)}");
}

#[test]
fn has_tests_for_structural_subexpressions() {
    assert_eq!(eval("has(x^2+y, x)"), "true");
    assert_eq!(eval("has(x^2+y, x^2)"), "true");
    assert_eq!(eval("has(x^2+y, z)"), "false");
    assert_eq!(eval("has([a,b,c], b)"), "true");
    assert_eq!(eval("has(a+b, {c, b})"), "true");
    assert_eq!(eval("has(f(x), x)"), "true");
}

#[test]
fn subsop_replaces_operands_by_position() {
    assert_eq!(eval("subsop(2=x, [a,b,c])"), "[a, x, c]");
    assert_eq!(eval("subsop(2=NULL, [a,b,c])"), "[a, c]");
    assert_eq!(eval("subsop(1=x, f(a,b))"), "f(x, b)");
    assert_eq!(eval("subsop(0=g, f(a,b))"), "g(a, b)");
}

#[test]
fn evalindets_applies_a_function_by_type() {
    assert_eq!(eval("evalindets([1,4,9], integer, isqrt)"), "[1, 2, 3]");
    assert_eq!(eval("evalindets(f(x,4), integer, isqrt)"), "f(x, 2)");
    assert_eq!(eval("evalindets(5, integer, isqrt)"), "2");
}

#[test]
fn collect_gathers_like_powers_of_a_variable() {
    assert_eq!(eval("collect(x^2+a*x+x, x)"), "x^2+(a+1)*x");
    assert_eq!(eval("collect(a*x^2+b*x+c, x)"), "a*x^2+b*x+c");
    assert_eq!(eval("collect(2*x+3*x, x)"), "5*x");
    assert_eq!(eval("collect(x^2+2*x+1, x)"), "x^2+2*x+1");
    assert_eq!(eval("collect((x+1)^2, x)"), "x^2+2*x+1");
    assert_eq!(eval("collect(-a*x-x, x)"), "(-a-1)*x");
    assert_eq!(eval("collect(x*y+x*z+a*y+a*z, x)"), "(y+z)*x+a*y+a*z");
    assert_eq!(eval("collect(y^2+a*y+y, y)"), "y^2+(a+1)*y");
    // A variable that does not appear leaves the polynomial as it stands.
    assert_eq!(eval("collect(a*x^2+b*x+c, y)"), "a*x^2+b*x+c");
    // A constant expression has nothing to gather.
    assert_eq!(eval("collect(5, x)"), "5");
    // The third argument transforms each coefficient.
    assert_eq!(eval("collect(x^2/(x+1)+x/(x+1), x, normal)"), "x");
    assert_eq!(eval("collect(x^2/(x+1)+x/(x+1), x, simplify)"), "x");
    assert_eq!(
        eval("collect(y*(x/(x+1)+1/(x+1)-1), x, normal)"),
        "0"
    );
    assert_eq!(eval("collect((x+1)*(x+2), x, expand)"), "x^2+3*x+2");
    // An unknown transformation leaves the call unevaluated.
    assert_eq!(
        eval("collect(x^2, x, unknown)"),
        "collect(x^2, x, unknown)"
    );
}

#[test]
fn combine_folds_logarithms_exponentials_and_trig_products() {
    assert_eq!(eval("combine(ln(x)+ln(y))"), "ln(x*y)");
    assert_eq!(eval("combine(ln(x)-ln(y))"), "ln(x/y)");
    assert_eq!(eval("combine(2*ln(x))"), "ln(x^2)");
    assert_eq!(eval("combine(ln(x)+ln(y)+ln(z))"), "ln(x*y*z)");
    assert_eq!(eval("combine(log[2](x)+log[2](y))"), "log[2](x*y)");
    assert_eq!(eval("combine(exp(a)*exp(b))"), "exp(a+b)");
    assert_eq!(eval("combine(exp(a)/exp(b))"), "exp(a-b)");
    assert_eq!(eval("combine(a*exp(x)*exp(y))"), "a*exp(x+y)");
    assert_eq!(eval("combine(sin(x)*cos(y))"), "sin(x+y)/2+sin(x-y)/2");
    // A numeric coefficient rides into each half of a product-to-sum.
    assert_eq!(eval("combine(2*sin(x)*cos(y))"), "sin(x+y)+sin(x-y)");
    assert_eq!(
        eval("combine(3*sin(x)*cos(y))"),
        "3/2*sin(x+y)+3/2*sin(x-y)"
    );
    // Square roots and exponentials gather, and ln undoes exp.
    assert_eq!(eval("combine(sqrt(x)*sqrt(y))"), "sqrt(x*y)");
    assert_eq!(eval("combine(sqrt(x)/sqrt(y))"), "sqrt(x/y)");
    assert_eq!(eval("combine(sqrt(x)*sqrt(y)*sqrt(z))"), "sqrt(x*y*z)");
    assert_eq!(eval("combine(ln(exp(x)))"), "x");
    assert_eq!(eval("combine(exp(x)^2)"), "exp(2*x)");
    // Nothing to combine leaves the expression alone.
    assert_eq!(eval("combine(ln(x))"), "ln(x)");
    assert_eq!(eval("combine(ln(x)^2)"), "ln(x)^2");
}

#[test]
fn factor_splits_polynomials_into_products() {
    assert_eq!(eval("factor(2*x^2+4*x)"), "2*x*(x+2)");
    assert_eq!(eval("factor(x^2-y^2)"), "(x+y)*(x-y)");
    assert_eq!(eval("factor(x^2-4)"), "(x+2)*(x-2)");
    assert_eq!(eval("factor(x^2+2*x+1)"), "(x+1)^2");
    assert_eq!(eval("factor(x^2+3*x+2)"), "(x+1)*(x+2)");
    assert_eq!(eval("factor(x^3-1)"), "(x^2+x+1)*(x-1)");
    assert_eq!(eval("factor(6*x^2+5*x+1)"), "(2*x+1)*(3*x+1)");
    assert_eq!(eval("factor(x*y+x*z)"), "x*(y+z)");
    assert_eq!(eval("factor(a*x^2+a*x)"), "a*x*(x+1)");
    assert_eq!(eval("factor(x^2+2*x*y+y^2)"), "(x+y)^2");
    assert_eq!(eval("factor(x^3+y^3)"), "(x+y)*(x^2+y^2-x*y)");
    assert_eq!(eval("factor(-2*x^2-4*x)"), "-2*x*(x+2)");
    // Irreducible or non-polynomial terms are left alone.
    assert_eq!(eval("factor(x^2+1)"), "x^2+1");
    assert_eq!(eval("factor(sin(x))"), "sin(x)");
}

#[test]
fn afactor_is_inert_and_evala_computes_absolute_factors() {
    // `AFactor` itself is only a placeholder.
    assert_eq!(eval("AFactor(x^2-2*y^2)"), "AFactor(x^2-2*y^2)");
    // The help example: a binary quadratic over the algebraic closure.
    assert_eq!(
        eval("evala(AFactor(x^2-2*y^2))"),
        "(x-RootOf(_Z^2-2)*y)*(x+RootOf(_Z^2-2)*y)"
    );
    // A univariate quadratic splits into its two linear factors.
    assert_eq!(
        eval("evala(AFactor(x^2-2))"),
        "(x-RootOf(_Z^2-2))*(x+RootOf(_Z^2-2))"
    );
    assert_eq!(
        eval("evala(AFactor(x^2+1))"),
        "(x-RootOf(_Z^2+1))*(x+RootOf(_Z^2+1))"
    );
    assert_eq!(
        eval("evala(AFactor(2*x^2-4))"),
        "2*(x-RootOf(_Z^2-2))*(x+RootOf(_Z^2-2))"
    );
    assert_eq!(
        eval("evala(AFactor(x^2+x+1))"),
        "(x+1/2-1/2*RootOf(_Z^2+3))*(x+1/2+1/2*RootOf(_Z^2+3))"
    );
    // Constants, linears and rational factorizations pass through.
    assert_eq!(eval("evala(AFactor(7))"), "7");
    assert_eq!(eval("evala(AFactor(x+1))"), "x+1");
    assert_eq!(eval("evala(AFactor(x^2-y^2))"), "(x+y)*(x-y)");
    assert_eq!(eval("evala(AFactor(x^2+2*x*y+y^2))"), "(x+y)^2");
    // Unsafe or unsupported shapes stay unevaluated instead of guessing.
    assert_eq!(
        eval("evala(AFactor(x^3-2))"),
        "evala(AFactor(x^3-2))"
    );
}

#[test]
fn normal_puts_rational_expressions_in_lowest_terms() {
    // One fraction over a common denominator, expanded.
    assert_eq!(eval("normal(1/(x+1)+1/(x+2))"), "(2*x+3)/(x^2+3*x+2)");
    assert_eq!(eval("normal(1/x+1/x)"), "2/x");
    assert_eq!(eval("normal(1/x+1/(2*x))"), "3/(2*x)");
    assert_eq!(eval("normal(1/x+1/(x+1))"), "(2*x+1)/(x^2+x)");
    assert_eq!(
        eval("normal(1/x+1/(x+1)+1/(x+2))"),
        "(3*x^2+6*x+2)/(x^3+3*x^2+2*x)"
    );
    assert_eq!(
        eval("normal(1/(x+y)+1/(x+z))"),
        "(2*x+y+z)/(x^2+x*y+x*z+y*z)"
    );
    assert_eq!(eval("normal(2/(x+1)+4/(x+2))"), "(6*x+8)/(x^2+3*x+2)");
    // Shared factors cancel, on both sides of the fraction.
    assert_eq!(eval("normal((x+1)/(x^2-1))"), "1/(x-1)");
    assert_eq!(eval("normal((x^2-1)/(x-1))"), "x+1");
    assert_eq!(eval("normal((x^2-y^2)/(x-y))"), "x+y");
    assert_eq!(eval("normal((x^3-1)/(x-1))"), "x^2+x+1");
    // Numeric content is part of lowest terms.
    assert_eq!(eval("normal((2*x)/(4*y))"), "x/(2*y)");
    assert_eq!(eval("normal((6*x)/(9*y))"), "(2*x)/(3*y)");
    assert_eq!(eval("normal((2*x+2)/(4*y))"), "(x+1)/(2*y)");
    assert_eq!(eval("normal(x^2/(x+1)-1/(x+1))"), "x-1");
    assert_eq!(eval("normal(1/(x+1)-1/(x+1))"), "0");
    // Nested fractions flatten out.
    assert_eq!(eval("normal((1/x+1/y)/(x+1))"), "(x+y)/(x^2*y+x*y)");
    assert_eq!(eval("normal(1/(1/x+1/y))"), "(x*y)/(x+y)");
    // A polynomial is left expanded, a whole fraction untouched.
    assert_eq!(eval("normal(x^2+2*x+1)"), "x^2+2*x+1");
    assert_eq!(eval("normal((x+1)/(x+2))"), "(x+1)/(x+2)");
}

#[test]
fn convert_root_of_rewrites_radicals_and_i() {
    assert_eq!(eval("convert(sqrt(2), RootOf)"), "RootOf(_Z^2-2, index=1)");
    assert_eq!(eval("convert(I, RootOf)"), "RootOf(_Z^2+1, index=1)");
    assert_eq!(
        eval("convert(1+sqrt(2), RootOf)"),
        "1+RootOf(_Z^2-2, index=1)"
    );
    assert_eq!(eval("convert(x^(1/3), RootOf)"), "RootOf(_Z^3-x, index=1)");
}

#[test]
fn combine_conjugate_folds_products_and_sums() {
    assert_eq!(
        eval("combine(conjugate(x)*conjugate(y), conjugate)"),
        "conjugate(x*y)"
    );
    assert_eq!(
        eval("combine(conjugate(x)+conjugate(y), conjugate)"),
        "conjugate(x+y)"
    );
}

#[test]
fn charfcn_reports_membership_for_sets_and_ranges() {
    assert_eq!(eval("charfcn({1,2,3},2)"), "1");
    assert_eq!(eval("charfcn({1,2,3},4)"), "0");
    assert_eq!(eval("charfcn(1..3,2)"), "1");
    assert_eq!(eval("charfcn(1..3,5)"), "0");
    assert_eq!(eval("charfcn({1,2,3},x)"), "charfcn({1, 2, 3}, x)");
}

#[test]
fn convert_radical_handles_rootof_and_trig_constants() {
    assert_eq!(eval("convert(RootOf(_Z^2-2,index=1), radical)"), "sqrt(2)");
    assert_eq!(eval("convert(RootOf(_Z^2+1,index=1), radical)"), "I");
    assert_eq!(eval("convert(sin(pi/12), radical)"), "(sqrt(6)-sqrt(2))/4");
    assert_eq!(eval("convert(cos(pi/8), radical)"), "sqrt(2+sqrt(2))/2");
}

#[test]
fn polar_command_reports_radius_and_argument() {
    assert_eq!(eval("polar(3+4*I)"), "polar(5, arctan(4/3))");
    assert_eq!(eval("convert(3+4*I,polar)"), "polar(5, arctan(4/3))");
    assert_eq!(eval("convert(3*I,polar)"), "polar(3, pi/2)");
    assert_eq!(eval("polar(a+b*I)"), "polar(a+b*I, arg(a+b*I))");
}

#[test]
fn convert_rewrites_expressions_the_way_maple_does() {
    // exp: trigonometric and hyperbolic functions through exp.
    assert_eq!(eval("convert(sin(x),exp)"), "(exp(I*x)-exp(-(I*x)))/(2*I)");
    assert_eq!(eval("convert(cos(x),exp)"), "(exp(I*x)+exp(-(I*x)))/2");
    assert_eq!(
        eval("convert(tan(x),exp)"),
        "-I*((exp(I*x)-exp(-(I*x)))/(exp(I*x)+exp(-(I*x))))"
    );
    assert_eq!(eval("convert(sinh(x),exp)"), "(exp(x)-exp(-x))/2");
    assert_eq!(
        eval("convert(tanh(x),exp)"),
        "(exp(x)-exp(-x))/(exp(x)+exp(-x))"
    );
    // trig: exponentials back to circular or hyperbolic pairs.
    assert_eq!(eval("convert(exp(I*x),trig)"), "cos(x)+I*sin(x)");
    assert_eq!(eval("convert(exp(x),trig)"), "cosh(x)+sinh(x)");
    // tan: sin through tan, even powers of cos through 1+tan^2.
    assert_eq!(eval("convert(sin(x),tan)"), "cos(x)*tan(x)");
    assert_eq!(eval("convert(cos(x)^2,tan)"), "1/(1+tan(x)^2)");
    assert_eq!(eval("convert(sin(x)^2,tan)"), "tan(x)^2/(1+tan(x)^2)");
    // parfrac: a rational function split over its factors.
    assert_eq!(
        eval("convert(x^3/(x^2-1),parfrac,x)"),
        "x+1/(2*(x-1))+1/(2*(x+1))"
    );
    assert_eq!(eval("convert(x/(x^2+1),parfrac,x)"), "x/(1+x^2)");
    assert_eq!(
        eval("convert((x^2+3*x)/((x-1)*(x+1)^2),parfrac,x)"),
        "1/(x-1)+1/(x+1)^2"
    );
    assert_eq!(
        eval("convert(x^3/(x+1)^2,parfrac,x)"),
        "-2+x+(2+3*x)/(x+1)^2"
    );
    // A constant numerator still splits; the variable may be inferred.
    assert_eq!(
        eval("convert(1/(x^2-1),parfrac,x)"),
        "1/(2*(x-1))-1/(2*(x+1))"
    );
    assert_eq!(
        eval("convert(1/(x^2-1),parfrac)"),
        "1/(2*(x-1))-1/(2*(x+1))"
    );
    assert_eq!(
        eval("convert((x+1)^2/(x^2+1),parfrac,x)"),
        "1+(2*x)/(1+x^2)"
    );
    // horner: the polynomial nested for evaluation.
    assert_eq!(
        eval("convert(x^3-3*x^2+7*x+9,horner,x)"),
        "9+(7+(-3+x)*x)*x"
    );
    assert_eq!(eval("convert(x^2+2*x+1,horner,x)"), "1+(2+x)*x");
    // Symbolic coefficients survive: Maple nests in the named variable only.
    assert_eq!(eval("convert(x*y+x+3,horner,x)"), "3+(1+y)*x");
    assert_eq!(eval("convert(a*x^2+b*x+c,horner,x)"), "c+(b+a*x)*x");
    assert_eq!(eval("convert(x*y+x,horner,y)"), "x+x*y");
    // rational: decimals back into exact fractions.
    assert_eq!(eval("convert(1.25,rational)"), "5/4");
    assert_eq!(eval("convert(0.333,rational)"), "333/1000");
    assert_eq!(eval("convert(1.5,rational)"), "3/2");
    assert_eq!(eval("convert(2.5,rational)"), "5/2");
    assert_eq!(eval("convert(-0.125,rational)"), "-1/8");
    // An argument carrying I inside a product still becomes circular.
    assert_eq!(
        eval("convert(sin(2*x),exp)"),
        "(exp(I*(2*x))-exp(-(I*(2*x))))/(2*I)"
    );
    // A sum converts term by term.
    assert_eq!(
        eval("convert(sin(x)+cos(x),exp)"),
        "(exp(I*x)-exp(-(I*x)))/(2*I)+(exp(I*x)+exp(-(I*x)))/2"
    );
    // A form convert does not know hands the expression back unchanged.
    assert_eq!(eval("convert(x^2+1,parfrac,x)"), "x^2+1");
    assert_eq!(eval("convert(x,frobnicate)"), "x");
}

#[test]
fn convert_base_converts_between_radices() {
    // Decimal integers to any base; the answer is least significant first.
    assert_eq!(eval("convert(32, base, 16)"), "[0, 2]");
    assert_eq!(eval("convert(17, base, 3)"), "[2, 2, 1]");
    assert_eq!(eval("convert(0, base, 2)"), "[0]");
    assert_eq!(eval("convert(17, 'base', 3)"), "[2, 2, 1]");
    // A digit list starts in the base named right after `base`.
    assert_eq!(eval("convert([2,2,1], base, 3, 10)"), "[7, 1]");
    assert_eq!(eval("convert([0,0,0,1], base, 2, 8)"), "[0, 1]");
    assert_eq!(eval("convert([0,1], base, 8, 16)"), "[8]");
    assert_eq!(eval("convert([0,2], base, 16, 2)"), "[0, 0, 0, 0, 0, 1]");
    assert_eq!(eval("convert([0,2], base, 16, 32)"), "[0, 1]");
    // Unsupported bases and digits leave the call unevaluated.
    assert_eq!(eval("convert(17, base, 1)"), "convert(17, base, 1)");
    assert_eq!(
        eval("convert([3], base, 3, 10)"),
        "convert([3], base, 3, 10)"
    );
}

#[test]
fn convert_binary_writes_decimal_numbers_in_base_two() {
    assert_eq!(eval("convert(123, binary)"), "1111011");
    assert_eq!(eval("convert(-5, binary)"), "-101");
    assert_eq!(eval("convert(12.34, binary)"), "1100.010101");
    assert_eq!(eval("convert(123, 'binary')"), "1111011");
    assert_eq!(eval("convert(5, binary, 8)"), "101");
    assert_eq!(
        eval("convert(pi, binary, 53)"),
        "11.001001000011111101101010100010001000010110100011000"
    );
    assert_eq!(eval("convert(x, binary)"), "x");
}

#[test]
fn convert_decimal_reads_numerals_in_other_bases() {
    assert_eq!(eval("convert(101, decimal, binary)"), "5");
    assert_eq!(eval("convert(-23, decimal, octal)"), "-19");
    assert_eq!(eval(r#"convert("1A.C", decimal, hex)"#), "26.75000000");
    assert_eq!(
        eval(r#"convert("F39GA.CLH", decimal, 24)"#),
        "5.023690538 * 10^6"
    );
    assert_eq!(
        eval(r#"convert("HELLO.WORLD", decimal, 36)"#),
        "2.923465291 * 10^7"
    );
    assert_eq!(eval(r#"convert("38B", decimal, 4)"#), "91");
    assert_eq!(eval(r#"convert("abc", decimal, 16)"#), "2748");
}

#[test]
fn convert_hex_writes_non_negative_integers() {
    assert_eq!(eval("convert(123456, hex)"), "1E240");
    assert_eq!(eval("convert(100, hexadecimal)"), "64");
    assert_eq!(eval("convert(0, hex)"), "0");
    assert_eq!(eval("convert(-1, hex)"), "-1");
    assert_eq!(eval("convert(x, hex)"), "x");
}

#[test]
fn convert_octal_writes_non_negative_numbers() {
    assert_eq!(eval("convert(12345, octal)"), "30071");
    assert_eq!(eval("convert(100, octal)"), "144");
    assert_eq!(eval("convert(12.34, octal, 8)"), "14.256050");
    assert_eq!(eval("convert(-5, octal)"), "-5");
    assert_eq!(eval("convert(x, octal)"), "x");
}

#[test]
fn convert_units_multiplies_by_exact_factors() {
    assert_eq!(
        eval("convert(100.0, 'units', 'ft', 'm')"),
        "30.48000000"
    );
    assert_eq!(
        eval("convert(46145, units, yards, kilometers)"),
        "10548747/250000"
    );
    assert_eq!(
        eval("convert(120, units, W, hp)"),
        "2000000000000000/12428331193037837"
    );
    assert_eq!(
        eval("convert(1, units, permittivityAtomic, 1, 'energy'=true)"),
        "1"
    );
    assert_eq!(
        eval("convert(5*Unit(N*m/radius), units, N*m, 'symbolic'=true)"),
        "5*Unit(N*m)"
    );
    assert_eq!(
        eval("convert(1, units, m, s)"),
        "convert(1, units, m, s)"
    );
}

#[test]
fn convert_float_uses_maple_significant_digits() {
    assert_eq!(eval("convert(1/2, float)"), "0.5000000000");
    assert_eq!(eval("convert(Pi, float)"), "3.141592654");
    assert_eq!(eval("convert(Pi, float, 3)"), "3.14");
    assert_eq!(eval("convert(sin(1), float)"), "0.8414709848");
    assert_eq!(eval("convert(Pi, sfloat)"), "3.141592654");
    assert_eq!(eval("convert(x, float)"), "x");
}

#[test]
fn float_converts_exact_values_to_software_floats() {
    assert_eq!(eval("float(1/2)"), "0.5000000000");
    assert_eq!(eval("float(Pi)"), "3.141592654");
    assert_eq!(eval("float(Pi, 3)"), "3.14");
    assert_eq!(eval("float(sin(1))"), "0.8414709848");
    assert_eq!(eval("float(x)"), "x");
}

#[test]
fn identify_recognizes_common_closed_forms() {
    assert_eq!(eval("identify(1.4142135623730951)"), "sqrt(2)");
    assert_eq!(eval("identify(0.7071067811865476)"), "sqrt(2)/2");
    assert_eq!(eval("identify(7.0710678118654755)"), "5*sqrt(2)");
    assert_eq!(eval("identify(0.8660254037844386)"), "sqrt(3)/2");
    assert_eq!(eval("identify(0.3333333333333333)"), "1/3");
    // `pi`, `e` and `ln` already evaluate to floats in this calculator, so
    // these candidates come back at the same numeric precision.
    assert_eq!(eval("identify(3.14159265358979)"), "3.141592654");
    assert_eq!(eval("identify(2.718281828459045)"), "2.718281828");
    assert_eq!(eval("identify(0.6931471805599453)"), "0.6931471806");
    assert_eq!(eval("identify(2)"), "2");
    assert_eq!(eval("identify(x)"), "identify(x)");
}

// ---------------------------------------------------------------------------
// Containers, relations and the assumption system
// ---------------------------------------------------------------------------

#[test]
fn set_and_list_literals_print_the_way_they_were_typed() {
    assert_eq!(eval("{1,2,3}"), "{1, 2, 3}");
    assert_eq!(eval("{}"), "{}");
    assert_eq!(eval("[1,2,3]"), "[1, 2, 3]");
    assert_eq!(eval("[]"), "[]");
    // Containers nest and hold expressions, not just numbers.
    assert_eq!(eval("{x, x+1}"), "{x, x+1}");
    assert_eq!(eval("[[1,2],[3,4]]"), "[[1, 2], [3, 4]]");
}

#[test]
fn top_level_commas_build_an_expression_sequence() {
    assert_eq!(eval("1,2,3"), "1, 2, 3");
    assert_eq!(eval("a,b"), "a, b");
    // Each operand is evaluated on its own.
    assert_eq!(eval("1,2,3+4"), "1, 2, 7");
    // Function arguments and containers still use commas as separators.
    assert_eq!(eval("f(1,2),g(3)"), "f(1, 2), g(3)");
    assert_eq!(eval("{a,b},[1,2]"), "{a, b}, [1, 2]");
}

#[test]
fn relational_syntax_parses_as_an_infix_predicate() {
    // A relation is a statement, so it survives as an infix node instead of
    // being folded to a truth value.
    assert_eq!(eval("1<2"), "1<2");
    assert_eq!(eval("2<=2"), "2<=2");
    assert_eq!(eval("3>2"), "3>2");
    assert_eq!(eval("3>=4"), "3>=4");
    assert_eq!(eval("1<>2"), "1<>2");
    // Arithmetic binds tighter than a relation: `a < b+c`, not `(a<b)+c`.
    assert_eq!(eval("a<b+c"), "a<b+c");
    assert_eq!(eval("a+b<c"), "a+b<c");
    assert_eq!(eval("a*b<c+d"), "a*b<c+d");
    assert_eq!(eval("x::integer"), "x::integer");
    assert_eq!(eval("x+1::positive"), "x+1::positive");
}

#[test]
fn angle_bracket_literals_build_matrices_and_vectors() {
    // A single row is a column vector; semicolons separate matrix rows.
    assert_eq!(eval("<1,2>"), "Vector(1, 2)");
    assert_eq!(eval("<1,2,3>"), "Vector(1, 2, 3)");
    assert_eq!(eval("<a,b>"), "Vector(a, b)");
    assert_eq!(eval("<1,2;3,4>"), "Matrix(Vector(1, 2), Vector(3, 4))");
    assert_eq!(
        eval("<1,2;3,4;5,6>"),
        "Matrix(Vector(1, 2), Vector(3, 4), Vector(5, 6))"
    );
    // The literals feed the ordinary linear-algebra commands.
    assert_eq!(eval("Determinant(<1,2;3,4>)"), "-2");
    assert_eq!(
        eval("Transpose(<1,2;3,4>)"),
        "Matrix(Vector(1, 3), Vector(2, 4))"
    );
    assert_eq!(eval("Trace(<1,2;3,4>)"), "5");
    // Relational `<` still works in infix position.
    assert_eq!(eval("1<2"), "1<2");
    assert_eq!(eval("a<b+c"), "a<b+c");
}

#[test]
fn logical_connectives_parse_and_evaluate() {
    // `and` binds tighter than `or`; both print infix and re-parse.
    assert_eq!(eval("a or b and c"), "a or b and c");
    assert_eq!(eval("(a or b) and c"), "(a or b) and c");
    assert_eq!(eval("a and (b or c)"), "a and (b or c)");
    // Equations bind tighter than the connectives, so the two sides stay
    // separate statements: `(x=1) and (y=2)`.
    assert_eq!(eval("(x=1) and (y=2)"), "x=1 and y=2");
    // A conjunction/disjunction of predicates is decided from the session.
    let lines = run("assume(x>0)\nis(x>0 or x<0)\nis(x>0 and x>0)\nis(x<0 and x>1)\n:quit\n");
    assert_eq!(
        lines,
        vec!["assume(x>0)", "true", "true", "false"]
    );
}

#[test]
fn assume_records_a_property_for_the_session() {
    let lines = run("assume(x>0)\nis(x,positive)\nis(x,negative)\nis(x>0)\nis(x<0)\n:quit\n");
    assert_eq!(
        lines,
        vec!["assume(x>0)", "true", "false", "true", "false"]
    );
    // `coulditbe` only answers `false` when the property is refuted.
    let lines = run("assume(x>0)\ncoulditbe(x,integer)\ncoulditbe(x,negative)\n:quit\n");
    assert_eq!(lines, vec!["assume(x>0)", "true", "false"]);
    // `::` records the same kind of property.
    let lines = run("assume(n::odd)\nis(n,integer)\nis(n,odd)\nis(n,even)\n:quit\n");
    assert_eq!(lines, vec!["assume(n::odd)", "true", "true", "false"]);
    // A session assumption drives `simplify` as well.
    let lines = run("assume(x>0)\nsimplify(sqrt(x^2))\n:quit\n");
    assert_eq!(lines, vec!["assume(x>0)", "x"]);
    // `forget` drops it again, and an unknown property stays `FAIL`.
    let lines = run("assume(x>0)\nforget(x)\nis(x,positive)\n:quit\n");
    assert_eq!(lines, vec!["assume(x>0)", "forget(x)", "FAIL"]);
}

#[test]
fn about_reports_the_current_assumption() {
    let lines = run(
        "about(x)\nassume(x>0)\nabout(x)\nforget(x)\nabout(x)\nassume(n::odd)\nabout(n)\n:quit\n",
    );
    assert_eq!(
        lines,
        vec![
            "x: nothing known about this object",
            "assume(x>0)",
            "Originally x, renamed x~:\n  is assumed to be: RealRange(Open(0),infinity)",
            "forget(x)",
            "x: nothing known about this object",
            "assume(n::odd)",
            "Originally n, renamed n~:\n  is assumed to be: odd",
        ]
    );
}

#[test]
fn type_and_whattype_inspect_the_object() {
    let lines = run(
        "type(1,integer)\ntype(1/2,integer)\ntype(1/2,rational)\ntype(1.0,float)\ntype(x,symbol)\ntype([1,2],list(integer))\nwhattype(x+y)\nwhattype(-x)\nwhattype(x^2)\nwhattype(2+4*I)\nwhattype([1,2])\n:quit\n",
    );
    assert_eq!(
        lines,
        vec![
            "true",
            "false",
            "true",
            "true",
            "true",
            "true",
            "`+`",
            "`*`",
            "`^`",
            "complex(extended_numeric)",
            "list",
        ]
    );
}

#[test]
fn evalb_and_ifelse_decide_surface_conditions() {
    let lines = run(
        "evalb(1=1)\nevalb(1<>2)\nevalb(1<2 and 3>2)\nevalb(x=x)\nevalb(x=1)\nevalb(y<x)\nifelse(1<2,yes,no)\nifelse(x<2,yes,no)\n:quit\n",
    );
    assert_eq!(
        lines,
        vec![
            "true",
            "true",
            "true",
            "true",
            "false",
            "evalb((y<x))",
            "yes",
            "ifelse((x<2), yes, no)",
        ]
    );
}

#[test]
fn nops_and_op_extract_operands() {
    let lines = run(
        "nops([1,2,3])\nnops(x+y+z)\nop(2,[a,b,c])\nop(-1,[a,b,c])\nop(0,x+y)\nop(1..2,[a,b,c])\nop([2,1],[a,[b,c]])\n:quit\n",
    );
    assert_eq!(
        lines,
        vec!["3", "3", "b", "c", "+", "a, b", "b"]
    );
}

#[test]
fn assuming_is_a_local_hypothesis() {
    assert_eq!(eval("sqrt(y^2) assuming y<0"), "-y");
    assert_eq!(eval("sqrt(y^2) assuming y>0"), "y");
    assert_eq!(eval("is(y>0) assuming y<0"), "false");
    assert_eq!(eval("is(y>0) assuming y>0"), "true");
    // The hypothesis does not leak into the next input.
    let lines = run("is(y>0) assuming y<0\nis(y>0)\n:quit\n");
    assert_eq!(lines, vec!["false", "FAIL"]);
}

#[test]
fn number_theory_totient_and_divisor_functions() {
    assert_eq!(eval("phi(12)"), "4");
    assert_eq!(eval("phi(1)"), "1");
    assert_eq!(eval("Totient(36)"), "12");
    // `tau` counts the divisors; `sigma` sums them.
    assert_eq!(eval("tau(12)"), "6");
    assert_eq!(eval("sigma(12)"), "28");
    assert_eq!(eval("sigma(8)"), "15");
    // Maple's two-dimensional `sigma[k](n)` arrives as `sigma(k, n)`.
    assert_eq!(eval("sigma[2](52)"), "3570");
    assert_eq!(eval("SumOfDivisors(12)"), "28");
    assert_eq!(eval("SumOfDivisors(52,2)"), "3570");
    // The Möbius function is zero on non-squarefree integers.
    assert_eq!(eval("mobius(30)"), "-1");
    assert_eq!(eval("mobius(12)"), "0");
    assert_eq!(eval("mobius(1)"), "1");
    // Divisors come back as a sorted set.
    assert_eq!(eval("divisors(12)"), "{1, 2, 3, 4, 6, 12}");
    assert_eq!(eval("Divisors(1)"), "{1}");
    assert_eq!(eval("divisors(0)"), "{}");
    assert_eq!(eval("Divisors(0)"), "{}");
    // `ifactors` is Maple's `[sign, [[prime, exponent], ...]]` list form.
    assert_eq!(eval("ifactors(360)"), "[1, [[2, 3], [3, 2], [5, 1]]]");
    assert_eq!(eval("ifactors(-12)"), "[-1, [[2, 2], [3, 1]]]");
    assert_eq!(eval("ifactors(1)"), "[1, []]");
    assert_eq!(eval("ifactors(97)"), "[1, [[97, 1]]]");
    assert_eq!(eval("ifactors(0)"), "[0, []]");
    assert_eq!(eval("ifactors(3/4)"), "[1, [[2, -2], [3, 1]]]");
    assert_eq!(
        eval("ifactors(4*17^2*1212323432232323, easy)"),
        "[1, [[2, 2], [17, 2], [6353, 1], [_c12_1, 1]]]"
    );
}

#[test]
fn number_theory_extended_commands() {
    assert_eq!(eval("bigomega(1)"), "0");
    assert_eq!(eval("bigomega(962500)"), "9");
    assert_eq!(eval("bigomega(-12)"), "3");
    assert_eq!(eval("NumberTheory[bigomega](12)"), "3");
    assert_eq!(eval("bigomega(0)"), "bigomega(0)");
    assert_eq!(eval("factorset(96)"), "{2, 3}");
    assert_eq!(eval("factorset(1)"), "{}");
    assert_eq!(eval("isqrfree(61)"), "[1, [[61, 1]]]");
    assert_eq!(eval("isqrfree(180)"), "[1, [[5, 1], [6, 2]]]");
    assert_eq!(eval("isqrfree(-180)"), "[-1, [[5, 1], [6, 2]]]");
    assert_eq!(eval("isqrfree(1)"), "[1, []]");
    assert_eq!(eval("isqrfree(0)"), "[0, []]");
    assert_eq!(eval("issqrfree(20)"), "false");
    assert_eq!(eval("issqrfree(21)"), "true");
    assert_eq!(eval("pi(10)"), "4");
    assert_eq!(eval("pi(100)"), "25");
    assert_eq!(eval("safeprime(8)"), "11");
    assert_eq!(eval("safeprime(12)"), "23");
    assert_eq!(eval("mcombine(7,4,11,5)"), "60");
    assert_eq!(eval("mcombine(6,5,9,7)"), "FAIL");
    assert_eq!(eval("quadres(74,101)"), "-1");
    assert_eq!(eval("quadres(3,7)"), "-1");
    assert_eq!(eval("quadres(5,256)"), "-1");
    assert_eq!(eval("nthpow(4,2)"), "4");
    assert_eq!(eval("nthpow(250,3)"), "125");
    assert_eq!(eval("imagunit(5)"), "2");
    assert_eq!(eval("imagunit(7)"), "FAIL");
    assert_eq!(eval("mlog(9,4,11)"), "3");
    assert_eq!(eval("index(9,4,11)"), "3");
    assert_eq!(eval("mlog(5,2,7)"), "FAIL");
    assert_eq!(eval("invphi(4)"), "{5, 8, 10, 12}");
    assert_eq!(eval("mersenne(3)"), "7");
    assert_eq!(eval("mersenne(4)"), "false");
    assert_eq!(eval("mersenne([3])"), "31");
    assert_eq!(eval("fermat(0)"), "3");
    assert_eq!(eval("fermat(3)"), "257");
    assert_eq!(
        eval("fermat()"),
        "[3, 5, 17, 257, 65537, 4294967297, 18446744073709551617]"
    );
    assert_eq!(eval("pprimroot(1,41)"), "6");
    assert_eq!(eval("pprimroot(2,8)"), "3");
    assert_eq!(eval("pprimroot(24)"), "5");
    assert_eq!(eval("rootsunity(5,11)"), "[1, 3, 4, 5, 9]");
    assert_eq!(eval("rootsunity(3,11)"), "[1]");
    assert_eq!(eval("sum2sqr(17)"), "[[1, 4]]");
    assert_eq!(eval("sum2sqr(3)"), "[]");
    assert_eq!(
        eval("pdexpand(1/7)"),
        "PDEXPAND(1, 0, [], [1, 4, 2, 8, 5, 7])"
    );
    assert_eq!(eval("nthconver([3,7,15,1],3)"), "355/113");
    assert_eq!(eval("nthnumer([3,7,15,1],3)"), "355");
    assert_eq!(eval("nthdenom([3,7,15,1],3)"), "113");
    assert_eq!(eval("cyclotomic(1,x)"), "x-1");
    assert_eq!(eval("cyclotomic(20,z)"), "-z^2+z^4-z^6+z^8+1");
    assert_eq!(
        eval("iscyclotomic(x^4-x^3+x^2-x+1,x)"),
        "true"
    );
    assert_eq!(
        eval("iscyclotomic(x^5+x^4+x^3+x^2+x+1,x)"),
        "false"
    );
    assert_eq!(eval("ithrational(0)"), "1");
    assert_eq!(eval("ithrational(2)"), "1/2");
    assert_eq!(eval("ithrational(7)"), "3");
    assert_eq!(eval("GIgcd(24,12)"), "12");
    assert_eq!(eval("GIgcd(-345+515*I,1574+368*I)"), "41+117*I");
    assert_eq!(
        run("igcdex(2, 3, 's', 't')\ns\nt\n:quit\n"),
        ["1", "-1", "1"]
    );
    assert_eq!(eval("igcdex(6, 9)"), "3");
    assert_eq!(eval("migcdex(150,5,75,25)"), "[0, 0]");
    assert_eq!(eval("migcdex(150,9,75,25)"), "[1, 1]");
    assert_eq!(eval("sq2factor(3)"), "3");
    assert_eq!(eval("sq2factor(7)"), "(3+sqrt(2))*(3-sqrt(2))");
    assert_eq!(
        eval("thue(x^2+x*y+y^2=19,[x,y])"),
        concat!(
            "[x=-5, y=2], [x=-5, y=3], [x=-3, y=-2], [x=-3, y=5], ",
            "[x=-2, y=-3], [x=-2, y=5], [x=2, y=-5], [x=2, y=3], ",
            "[x=3, y=-5], [x=3, y=2], [x=5, y=-3], [x=5, y=-2]"
        )
    );
    assert_eq!(
        eval("kronecker([[1/2,1/3],[1/2,1/5]],[1/6,1/10],[1/1000,1/1000])"),
        "[-1, -7], [-3, -2]"
    );
    assert_eq!(
        eval("minkowski([[1/2,1/3],[1/2,1/5]],[1/1000,1/1000])"),
        "[-2, 0], [-1, -1]"
    );
    assert_eq!(eval("nearestp([[1,0],[1/2,1]],[3/4,1])"), "[0, 1]");
    assert_eq!(
        eval("cfracpol(x^2-2,3)"),
        "[[-2, 1, 1, 2, ...], [1, 2, 2, 2, ...]]"
    );
    assert_eq!(eval("cfracpol(x^2-5*x+6)"), "[[2], [3]]");
    assert_eq!(
        eval("factorEQ(65,-1)"),
        "[2+I, 2-I, 3+2*I, 3-2*I]"
    );
    assert_eq!(eval("factorEQ(7,2)"), "[3+sqrt(2), 3-sqrt(2)]");
    assert_eq!(eval("integral_basis(x^2-x-1)"), "[1, x]");
    assert_eq!(eval("integral_basis(x^2-5)"), "[1, (x+1)/2]");
    assert_eq!(eval("integral_basis(sqrt(5))"), "[1, (sqrt(5)+1)/2]");
}

#[test]
fn number_theory_prime_and_integer_commands() {
    assert_eq!(eval("isprime(1)"), "false");
    assert_eq!(eval("isprime(2)"), "true");
    assert_eq!(eval("isprime(17)"), "true");
    assert_eq!(eval("isprime(21)"), "false");
    assert_eq!(eval("isprime(97)"), "true");
    assert_eq!(eval("isprime(100)"), "false");
    assert_eq!(eval("isprime(factorial(11)+1)"), "true");
    assert_eq!(eval("isprime(2^30*3^30+7)"), "true");
    assert_eq!(eval("issqr(9)"), "true");
    assert_eq!(eval("issqr(10)"), "false");
    assert_eq!(eval("issqr(0)"), "true");
    assert_eq!(eval("issqr(-4)"), "false");
    assert_eq!(eval("ithprime(10)"), "29");
    assert_eq!(eval("isqrt(49)"), "7");
    assert_eq!(eval("iroot(27,3)"), "3");
    assert_eq!(eval("nextprime(10)"), "11");
    assert_eq!(eval("prevprime(10)"), "7");
    assert_eq!(eval("igcd()"), "0");
    assert_eq!(eval("ilcm()"), "1");
    assert_eq!(eval("igcd(-10, 6, -8)"), "2");
    assert_eq!(eval("ilcm(-10, 6, -8)"), "120");
    assert_eq!(eval("igcd(12,18)"), "6");
    assert_eq!(eval("ilcm(4,6)"), "12");
    assert_eq!(eval("igcd(a, a*b)"), "igcd(a, a*b)");
    assert_eq!(eval("igcd(a, b)"), "igcd(a, b)");
    assert_eq!(eval("ifactor(360)"), "(2)^3*(3)^2*(5)");
    assert_eq!(eval("ifactor(-12)"), "-(2)^2*(3)");
    assert_eq!(eval("ifactor(97)"), "(97)");
    assert_eq!(eval("ifactor(4/11)"), "(2)^2/(11)");
    assert_eq!(eval("ifactor(1)"), "1");
    assert_eq!(eval("ifactor(0)"), "0");

    // Method names are accepted; easy/easyfunc leave composite placeholders.
    assert_eq!(eval("ifactor(61, mpqs)"), "(61)");
    assert_eq!(eval("ifactor(60, easy)"), "(2)^2*(3)*(5)");
    // Large integer literal exceeds f64 integer precision in the parser; use
    // an equivalent product so the value is exact.
    assert_eq!(
        eval("ifactor(13*457*676278653*458498009, easy)"),
        "(13)*(457)*_c18_1"
    );
    assert_eq!(
        eval("ifactor(13*457*676278653*458498009, easyfunc)"),
        "(13)*(457)*_c_1(310072415929701877)"
    );
    assert_eq!(eval("ifactor(8051, pollard, 2)"), "(83)*(97)");
}

#[test]
fn iperfpow_assigns_the_exponent_of_a_perfect_power() {
    assert_eq!(eval("iperfpow(256)"), "16");
    assert_eq!(
        run("iperfpow(125, 'p')\np\n:quit\n"),
        ["5", "3"]
    );
    assert_eq!(eval("iperfpow(64)"), "8");
    assert_eq!(eval("iperfpow(17)"), "FAIL");
    assert_eq!(eval("iperfpow(1)"), "FAIL");
    assert_eq!(eval("iperfpow(x)"), "iperfpow(x)");
    assert!(eval("iperfpow(0)").contains("positive integer"));
    assert!(eval("iperfpow(2.3)").contains("positive integer"));
}

#[test]
fn irem_iquo_assign_the_other_half_of_integer_division() {
    assert_eq!(
        run("irem(23, 4, 'q')\nq\niquo(23, 4, 'r')\nr\n:quit\n"),
        ["3", "5", "5", "3"]
    );
    assert_eq!(eval("irem(-23, 4)"), "-3");
    assert_eq!(eval("iquo(-23, -4)"), "5");
    assert_eq!(eval("irem(x, 3)"), "irem(x, 3)");
    assert!(eval("irem(5, 2.3)").contains("expected integers"));
    assert!(eval("iquo(5, 0)").contains("division by zero"));
}

#[test]
fn isqrt_and_iroot_follow_maple_integer_approximations() {
    assert_eq!(eval("isqrt(4)"), "2");
    assert_eq!(eval("isqrt(5)"), "2");
    assert_eq!(eval("isqrt(8)"), "3");
    assert_eq!(eval("isqrt(10)"), "3");
    assert_eq!(eval("isqrt(-4)"), "0");
    // Maple rounds to the nearest integer, rather than truncating.
    assert_eq!(eval("iroot(100, 3)"), "5");
    assert_eq!(eval("iroot(200, 8)"), "2");
    assert_eq!(eval("iroot(-16, 4)"), "0");
    assert_eq!(
        run("iroot(10, 2, 'exact')\nexact\n:quit\n"),
        ["3", "false"]
    );
    assert_eq!(
        run("iroot(50653, 3, 'exact')\nexact\n:quit\n"),
        ["37", "true"]
    );
    assert_eq!(
        run("iroot(-27, 3, 'exact')\nexact\n:quit\n"),
        ["-3", "true"]
    );
    assert_eq!(
        run("iroot(-500, 5, 'exact')\nexact\n:quit\n"),
        ["-3", "false"]
    );
}

#[test]
fn iratrecon_reconstructs_rationals_and_containers() {
    assert_eq!(eval("iratrecon(7,13)"), "1/2");
    assert_eq!(eval("iratrecon(9,13)"), "FAIL");
    assert_eq!(eval("iratrecon(9,13,maxquo)"), "FAIL");
    assert_eq!(eval("iratrecon(9,13,maxquo,1)"), "1/3");
    assert_eq!(eval("iratrecon(9,13,3,3)"), "1/3");
    assert_eq!(eval("iratrecon(9,13,4,4)"), "-4");
    assert_eq!(
        eval("iratrecon([0,1,2,3,4,5,6,7,8,9,10,11,12],13)"),
        "[0, 1, 2, FAIL, FAIL, FAIL, -1/2, 1/2, FAIL, FAIL, FAIL, -2, -1]"
    );
    assert_eq!(eval("iratrecon(Vector(7,12),13)"), "Vector(1/2, -1)");
    assert_eq!(
        eval("iratrecon(Matrix(Vector(7,12),Vector(11,7)),13)"),
        "Matrix(Vector(1/2, -1), Vector(-2, 1/2))"
    );
    assert_eq!(eval("iratrecon(10*x+12,19)"), "x/2-2/3");
    assert_eq!(eval("iratrecon(10*x+12,19,scaled)"), "x/2-2/3");
    assert_eq!(
        eval("iratrecon(Vector(7,12),13,scaled)"),
        "Vector(1/2, -1)"
    );
    assert_eq!(
        run("iratrecon(Vector(7,12),13,2,2,num,den)\nnum\nden\n:quit\n"),
        ["true", "Vector(1, -2)", "2"]
    );
    assert_eq!(
        run("iratrecon(9,13,maxquo,1,n,d)\nn\nd\n:quit\n"),
        ["true", "1", "3"]
    );
}

#[test]
fn number_theory_residue_and_order_commands() {
    // Legendre requires an odd prime modulus; composite moduli stay unevaluated.
    assert_eq!(eval("legendre(2,7)"), "1");
    assert_eq!(eval("legendre(3,7)"), "-1");
    assert_eq!(eval("legendre(7,7)"), "0");
    assert_eq!(eval("legendre(5,13)"), "-1");
    // Jacobi accepts any odd modulus.
    assert_eq!(eval("jacobi(2,15)"), "1");
    assert_eq!(eval("jacobi(7,15)"), "-1");
    assert_eq!(eval("jacobi(5,21)"), "1");
    // Multiplicative order and the smallest primitive root.
    assert_eq!(eval("order(2,7)"), "3");
    assert_eq!(eval("order(3,7)"), "6");
    assert_eq!(eval("order(2,9)"), "6");
    assert_eq!(eval("primroot(2)"), "1");
    assert_eq!(eval("primroot(4)"), "3");
    assert_eq!(eval("primroot(5)"), "2");
    assert_eq!(eval("primroot(7)"), "3");
    // Carmichael's lambda is the exponent of the unit group.
    assert_eq!(eval("lambda(1)"), "1");
    assert_eq!(eval("lambda(8)"), "2");
    assert_eq!(eval("lambda(15)"), "4");
    assert_eq!(eval("lambda(360)"), "12");
}

#[test]
fn number_theory_leaves_unsupported_arguments_unevaluated() {
    // Zero is special only for `divisors`, whose answer is the empty set.
    // The other divisor sums have no safe answer and stay unevaluated.
    assert_eq!(eval("sigma(0)"), "sigma(0)");
    assert_eq!(eval("tau(0)"), "tau(0)");
    assert_eq!(eval("mobius(0)"), "mobius(0)");
    assert_eq!(eval("ifactors(0)"), "[0, []]");
    assert_eq!(eval("phi(x)"), "phi(x)");
    // Composite/even moduli, non-units, and missing primitive roots stay open.
    assert_eq!(eval("legendre(2,9)"), "legendre(2, 9)");
    assert_eq!(eval("jacobi(2,8)"), "jacobi(2, 8)");
    assert_eq!(eval("order(2,8)"), "order(2, 8)");
    assert_eq!(eval("primroot(8)"), "primroot(8)");
    assert_eq!(eval("lambda(x)"), "lambda(x)");
}

#[test]
fn number_theory_legendre_maple_functions() {
    // Legendre polynomials of the first kind, exact rational coefficients.
    assert_eq!(eval("LegendreP(0,x)"), "1");
    assert_eq!(eval("LegendreP(1,x)"), "x");
    assert_eq!(eval("LegendreP(2,x)"), "3/2*x^2-1/2");
    assert_eq!(eval("LegendreP(5,x)"), "63/8*x^5-35/4*x^3+15/8*x");
    // Associated Legendre functions carry the (1-x^2)^(m/2) factor.
    assert_eq!(eval("LegendreP(2,1,x)"), "-(1-x^2)^(1/2)*3*x");
    assert_eq!(eval("LegendreP(2,2,x)"), "3*(-x^2+1)");
    assert_eq!(eval("LegendreP(5,3,x)"), "-(1-x^2)^(3/2)*(945/2*x^2-105/2)");
    // Non-integer degree stays unevaluated, like Maple.
    assert_eq!(eval("LegendreP(1/2,x)"), "LegendreP(1/2, x)");
    // Legendre functions of the second kind involve ln((x+1)/(x-1))/2.
    assert_eq!(eval("LegendreQ(0,x)"), "ln((x+1)/(x-1))/2");
    assert_eq!(eval("LegendreQ(1,x)"), "x*ln((x+1)/(x-1))/2-1");
    assert_eq!(eval("LegendreQ(2,0,x)"), "-3/2*x+(3/2*x^2-1/2)*ln((x+1)/(x-1))/2");
    // Higher associated orders that the differentiator cannot reduce stay open.
    assert_eq!(eval("LegendreQ(1,1,x)"), "LegendreQ(1, 1, x)");
}

#[test]
fn number_theory_legendre_symbol_kronecker_extension() {
    // p = 2 follows Maple's Kronecker extension of the Legendre symbol.
    assert_eq!(eval("legendre(5,2)"), "-1");
    assert_eq!(eval("legendre(3,2)"), "-1");
    assert_eq!(eval("legendre(7,2)"), "1");
    assert_eq!(eval("legendre(2,2)"), "0");
    // Odd prime moduli still match Maple's numtheory[legendre] examples.
    assert_eq!(eval("legendre(74,101)"), "-1");
    assert_eq!(eval("legendre(-2342,1901)"), "1");
}

#[test]
fn number_theory_modular_roots_match_maple() {
    // Maple returns one square root and FAIL when none exists.
    assert_eq!(eval("msqrt(0,7)"), "0");
    assert_eq!(eval("msqrt(4,7)"), "2");
    assert_eq!(eval("msqrt(9,15)"), "3");
    assert_eq!(eval("msqrt(2,3)"), "FAIL");
    assert_eq!(eval("msqrt(7,8)"), "FAIL");
    // Check the large-prime Tonelli-Shanks answer by squaring it again.
    assert_eq!(eval("msqrt(3,12347)^2 mod 12347"), "3");

    // Maple's mroot needs a prime root order and answers FAIL when no root
    // exists.
    assert_eq!(eval("mroot(2,3,5)"), "3");
    assert_eq!(eval("mroot(5,2,11)"), "4");
    assert_eq!(eval("mroot(0,3,7)"), "0");
    assert_eq!(eval("mroot(2,3,7)"), "FAIL");
    assert_eq!(eval("mroot(2,2,3)"), "FAIL");
    // A composite root order stays unevaluated.
    assert_eq!(eval("mroot(8,4,7)"), "mroot(8, 4, 7)");
}

#[test]
fn number_theory_bernoulli_fibonacci_partitions() {
    // Maple's Bernoulli numbers use B_1 = -1/2.
    assert_eq!(eval("bernoulli(0)"), "1");
    assert_eq!(eval("bernoulli(1)"), "-1/2");
    assert_eq!(eval("bernoulli(2)"), "1/6");
    assert_eq!(eval("bernoulli(3)"), "0");
    assert_eq!(eval("bernoulli(4)"), "-1/30");
    assert_eq!(eval("bernoulli(10)"), "5/66");
    // Bernoulli polynomials: bernoulli(n, 0) is bernoulli(n).
    assert_eq!(eval("bernoulli(1,x)"), "x-1/2");
    assert_eq!(eval("bernoulli(2,x)"), "x^2-x+1/6");
    assert_eq!(eval("bernoulli(3,x)"), "x^3-3/2*x^2+x/2");

    // euler: Euler numbers and polynomials from their generating functions.
    assert_eq!(eval("euler(0)"), "1");
    assert_eq!(eval("euler(1)"), "0");
    assert_eq!(eval("euler(2)"), "-1");
    assert_eq!(eval("euler(4)"), "5");
    assert_eq!(eval("euler(6)"), "-61");
    assert_eq!(eval("euler(2,5)"), "20");
    assert_eq!(eval("euler(4,x)"), "x^4-2*x^3+x");
    assert_eq!(eval("euler(4,1/2)"), "5/16");
    assert_eq!(eval("euler(2,5*x)"), "25*x^2-5*x");
    // An unsupported index leaves the call unevaluated.
    assert_eq!(eval("euler(-1)"), "euler(-1)");
    assert_eq!(eval("euler(1/2)"), "euler(1/2)");

    // combinat[fibonacci]: numbers and polynomials.
    assert_eq!(eval("fibonacci(0)"), "0");
    assert_eq!(eval("fibonacci(10)"), "55");
    assert_eq!(eval("fibonacci(50)"), "12586269025");
    assert_eq!(eval("combinat[fibonacci](10)"), "55");
    assert_eq!(eval("NumberTheory[fibonacci](10)"), "55");
    assert_eq!(eval("fibonacci(3,x)"), "x^2+1");
    assert_eq!(eval("fibonacci(6,x)"), "x^5+4*x^3+3*x");
    // F(n) = F(n,1), and negative indices follow F(-n) = (-1)^(n+1) F(n).
    assert_eq!(eval("fibonacci(10,1)"), "55");
    assert_eq!(eval("fibonacci(-1)"), "1");
    assert_eq!(eval("fibonacci(-2)"), "-1");
    assert_eq!(eval("fibonacci(-9)"), "34");
    assert_eq!(eval("fibonacci(-10)"), "-55");
    assert_eq!(eval("fibonacci(-10,1)"), "-55");
    assert_eq!(eval("fibonacci(-3,x)"), "x^2+1");
    assert_eq!(eval("fibonacci(-4,x)"), "-x^3-2*x");
    // Non-integer indices and symbolic arguments stay unevaluated.
    assert_eq!(eval("fibonacci(1/2)"), "fibonacci(1/2)");
    assert_eq!(eval("fibonacci(n)"), "fibonacci(n)");

    // combinat[numbpart]: unrestricted and maximum-part forms.
    assert_eq!(eval("numbpart(0)"), "1");
    assert_eq!(eval("numbpart(10)"), "42");
    assert_eq!(eval("numbpart(20)"), "627");
    assert_eq!(eval("numbpart(100)"), "190569292");
    assert_eq!(eval("numbpart(5,2)"), "3");
    assert_eq!(eval("numbpart(5,3)"), "5");
    assert_eq!(eval("numbpart(4,1)"), "1");
    assert_eq!(eval("numbpart(0,0)"), "1");

    // combinat[permute]: integer, list and set inputs, with and without a
    // requested length. Duplicate list elements are kept but identical
    // permutations are reported once.
    assert_eq!(
        eval("permute(3)"),
        "[[1, 2, 3], [1, 3, 2], [2, 1, 3], [2, 3, 1], [3, 1, 2], [3, 2, 1]]"
    );
    assert_eq!(
        eval("combinat[permute](3,2)"),
        "[[1, 2], [1, 3], [2, 1], [2, 3], [3, 1], [3, 2]]"
    );
    assert_eq!(eval("permute([a,b])"), "[[a, b], [b, a]]");
    assert_eq!(eval("permute([a,a,b],2)"), "[[a, a], [a, b], [b, a]]");
    assert_eq!(eval("permute({a,b})"), "[[a, b], [b, a]]");

    // combinat[choose]: the full power set when no size is given, and the
    // requested size otherwise. Set input answers with a set of sets.
    assert_eq!(
        eval("choose(3,2)"),
        "[[1, 2], [1, 3], [2, 3]]"
    );
    assert_eq!(
        eval("combinat[choose]([a,b,b,c],2)"),
        "[[a, b], [a, c], [b, b], [b, c]]"
    );
    assert_eq!(eval("choose(2)"), "[[], [1], [2], [1, 2]]");
    assert_eq!(
        eval("choose({a,b,c})"),
        "{{}, {a}, {b}, {c}, {a, b}, {a, c}, {b, c}, {a, b, c}}"
    );
    // Out-of-range and unsupported sizes stay unevaluated or answer empty.
    assert_eq!(eval("choose(3,4)"), "[]");
    assert_eq!(eval("permute(-1)"), "permute(-1)");
}

#[test]
fn magma_predicates_match_maple() {
    // A three-element cyclic group.
    let cyclic = "[[1,2,3],[2,3,1],[3,1,2]]";
    assert_eq!(eval(&format!("IsAssociative({cyclic})")), "true");
    assert_eq!(eval(&format!("IsSemigroup({cyclic})")), "true");
    assert_eq!(eval(&format!("IsCommutative({cyclic})")), "true");
    assert_eq!(eval(&format!("IsGroup({cyclic})")), "true");
    assert_eq!(eval(&format!("IsLoop({cyclic})")), "true");
    assert_eq!(eval(&format!("IsMonoid({cyclic})")), "true");
    assert_eq!(eval(&format!("IsLeftInvertible({cyclic})")), "true");
    assert_eq!(eval(&format!("IsRightInvertible({cyclic})")), "true");
    assert_eq!(eval(&format!("IsPowerAssociative({cyclic})")), "true");
    assert_eq!(eval(&format!("IsDiassociative({cyclic})")), "true");
    assert_eq!(eval(&format!("IsAlternative({cyclic})")), "true");
    assert_eq!(eval(&format!("IsJordan({cyclic})")), "true");
    assert_eq!(eval(&format!("IsLeftBol({cyclic})")), "true");

    // The non-associative example from Maple's help pages.
    let bad = "[[1,2,3],[2,3,3],[3,1,2]]";
    assert_eq!(eval(&format!("IsAssociative({bad})")), "false");
    assert_eq!(eval(&format!("IsPower3Associative({bad})")), "false");
    assert_eq!(eval(&format!("IsGroup({bad})")), "false");

    // Simple magmas: one example returns true and one false in Maple.
    assert_eq!(eval("IsSimple([[1,1,3],[3,3,1],[1,1,2]])"), "true");
    assert_eq!(eval("IsSimple([[1,1,3],[3,1,1],[3,1,1]])"), "false");

    // Kei, quandle, rack, Steiner, and squag on the same table.
    let kei = "[[1,3,2],[3,2,1],[2,1,3]]";
    assert_eq!(eval(&format!("IsQuandle({kei})")), "true");
    assert_eq!(eval(&format!("IsRack({kei})")), "true");
    assert_eq!(eval(&format!("IsKei({kei})")), "true");
    assert_eq!(eval(&format!("IsSteiner({kei})")), "true");
    assert_eq!(eval(&format!("IsSquag({kei})")), "true");
    assert_eq!(eval(&format!("IsCrossedSet({kei})")), "true");

    // The remaining identity laws from the help pages.
    assert_eq!(eval("IsIdempotent([[1,1,2],[2,2,3],[1,2,3]])"), "true");
    assert_eq!(eval("IsBand([[1,1,1],[1,2,3],[3,3,3]])"), "true");
    assert_eq!(eval("IsZeropotent([[1,1,1],[2,1,2],[3,2,1]])"), "true");
    assert_eq!(eval("IsAntiCommutative([[1,1,3],[3,3,2],[2,1,1]])"), "true");
    assert_eq!(eval("IsQuasitrivial([[1,1,3],[2,2,3],[1,2,3]])"), "true");
    assert_eq!(eval("IsLeftInvolutary([[1,2,3],[1,2,3],[1,3,2]])"), "true");
    assert_eq!(eval("IsRightInvolutary([[1,1,3],[2,3,2],[3,2,1]])"), "true");
    assert_eq!(eval("IsSzasz([[1,1,1],[1,1,1],[1,2,1]])"), "true");

    // The package form is accepted as well as the unqualified name.
    assert_eq!(eval(&format!("Magma[IsAssociative]({cyclic})")), "true");
}

#[test]
fn magma_element_and_submagma_commands() {
    let cyclic = "[[1,2,3],[2,3,1],[3,1,2]]";
    assert_eq!(eval(&format!("Identity({cyclic})")), "1");
    assert_eq!(eval(&format!("LeftIdentity({cyclic})")), "1");
    assert_eq!(eval(&format!("RightIdentity({cyclic})")), "1");
    assert_eq!(eval(&format!("HasIdentity({cyclic})")), "true");
    assert_eq!(eval(&format!("IsIdentity({cyclic},1)")), "true");
    assert_eq!(eval(&format!("IsIdentity({cyclic},2)")), "false");

    assert_eq!(eval("Zero([[1,2,3],[2,2,2],[3,2,1]])"), "2");
    assert_eq!(eval("HasZero([[1,2,3],[2,2,2],[3,2,1]])"), "true");
    assert_eq!(eval("HasLeftZero([[1,2,3],[2,2,2],[3,1,1]])"), "true");
    assert_eq!(eval("IsLeftZero([[1,2,3],[2,2,2],[3,1,1]],2)"), "true");
    assert_eq!(eval("IsRightZero([[1,2,3],[1,3,1],[1,1,1]],1)"), "true");
    assert_eq!(eval("IsZero([[1,2,3],[2,2,2],[3,2,1]],2)"), "true");

    assert_eq!(eval("Squares([[1,2,3],[2,3,1],[3,1,1]])"), "{1, 3}");
    assert_eq!(eval("CountSquares([[1,2,3],[2,3,1],[3,1,1]])"), "2");
    assert_eq!(eval(&format!("IdempotentElements({cyclic})")), "{1}");
    assert_eq!(eval(&format!("CountIdempotents({cyclic})")), "1");

    assert_eq!(eval(&format!("Commutant({cyclic})")), "{1, 2, 3}");
    assert_eq!(eval(&format!("Nucleus({cyclic})")), "{1, 2, 3}");
    assert_eq!(eval(&format!("Center({cyclic})")), "{1, 2, 3}");
    assert_eq!(eval(&format!("Centralizer(2,{cyclic})")), "{1, 2, 3}");

    // The five-element example from Maple's submagma help pages.
    let m = "[[3,5,3,4,3],[2,5,2,3,3],[4,3,1,4,2],[3,2,1,1,1],[5,2,4,5,4]]";
    assert_eq!(eval(&format!("SubMagmaClosure({{1,3}},{m})")), "{1, 3, 4}");
    assert_eq!(eval(&format!("IsSubMagma({{1,3,4}},{m})")), "true");
    assert_eq!(eval(&format!("IsSubMagma({{1,2,3}},{m})")), "false");
    assert_eq!(
        eval(&format!("SubMagmaCayleyTable({{1,3,4}},{m})")),
        "[[2, 2, 3], [3, 1, 3], [2, 1, 1]]"
    );
}

#[test]
fn magma_rank_unrank_and_isomorphism_commands() {
    let cyclic = "[[1,2,3],[2,3,1],[3,1,2]]";
    assert_eq!(eval(&format!("Rank({cyclic})")), "4070");
    assert_eq!(eval("Rank([[1,2,3],[2,3,3],[3,1,2]])"), "4124");
    assert_eq!(eval("Unrank(2,3)"), "[[1, 1, 1], [1, 1, 1], [1, 1, 2]]");
    assert_eq!(eval("Unrank(12,3)"), "[[1, 1, 1], [1, 1, 1], [2, 1, 3]]");
    assert_eq!(eval("Rank(Unrank(123,3))"), "123");
    assert_eq!(eval(&format!("Magma[Rank]({cyclic})")), "4070");

    let relabeled = "[[2,3,1],[3,1,2],[1,2,3]]";
    assert_eq!(
        eval(&format!("AreIsomorphic({cyclic},{relabeled})")),
        "true"
    );
    assert_eq!(
        eval(&format!(
            "AreIsomorphic({cyclic},[[1,2,1],[2,3,2],[3,1,3]])"
        )),
        "false"
    );
    assert_eq!(
        eval(&format!("IsomorphicCopy({cyclic},[2,1,3])")),
        "[[3, 1, 2], [1, 2, 3], [2, 3, 1]]"
    );
    assert_eq!(
        eval(&format!("TransportStructure({cyclic},{cyclic},[2,1,3])")),
        "[[3, 1, 2], [1, 2, 3], [2, 3, 1]]"
    );
    assert!(eval(&format!("GetIsomorphism({cyclic},{relabeled})")).starts_with('['));

    assert_eq!(
        eval(&format!(
            "IsomorphismClassRepresentatives([{cyclic},{relabeled},[[1,2],[2,1]]])"
        )),
        "[[[1, 2, 3], [2, 3, 1], [3, 1, 2]], [[1, 2], [2, 1]]]"
    );
}

#[test]
fn magma_enumerate_and_format_commands() {
    assert_eq!(eval("Enumerate(2)"), "10");
    assert_eq!(eval("Enumerate(3)"), "3330");
    assert_eq!(eval("Enumerate(3,associative,commutative)"), "12");
    assert_eq!(
        eval("Enumerate(3,associative,commutative,output=list)"),
        "[[[1, 1, 1], [1, 1, 1], [1, 1, 1]], [[1, 1, 1], [1, 1, 1], [1, 1, 2]], \
         [[1, 1, 1], [1, 1, 1], [1, 1, 3]], [[1, 1, 1], [1, 1, 2], [1, 2, 3]], \
         [[1, 1, 1], [1, 2, 1], [1, 1, 3]], [[1, 1, 1], [1, 2, 2], [1, 2, 2]], \
         [[1, 1, 1], [1, 2, 2], [1, 2, 3]], [[1, 1, 1], [1, 2, 3], [1, 3, 2]], \
         [[1, 1, 3], [1, 1, 3], [3, 3, 1]], [[1, 1, 3], [1, 2, 3], [3, 3, 1]], \
         [[1, 2, 2], [2, 1, 1], [2, 1, 1]], [[1, 2, 3], [2, 3, 1], [3, 1, 2]]]"
    );

    assert_eq!(
        eval("Format([[1,2],[2,1]],format=latex)"),
        "\\begin{smallmatrix}1&2\\\\ 2&1\\end{smallmatrix}"
    );
}

#[test]
fn quadrant_angles_follow_the_parity_of_the_multiple() {
    // An odd multiple of pi/2: cos is zero, sin is a signed unit.
    assert_eq!(eval("simplify(cos(n*pi/2), assume=odd)"), "0");
    assert_eq!(
        eval("simplify(sin(n*pi/2), assume=odd)"),
        "(-1)^((n-1)/2)"
    );
    // An even multiple: cos is a signed unit, sin is zero.
    assert_eq!(eval("simplify(cos(n*pi/2), assume=even)"), "(-1)^(n/2)");
    assert_eq!(eval("simplify(sin(n*pi/2), assume=even)"), "0");
    // Merely being an integer leaves the quadrant open.
    assert_eq!(
        eval("simplify(cos(n*pi/2), assume=integer)"),
        "cos((n*pi)/2)"
    );
    // A session assumption behaves the same way.
    let lines = run("assume(n::odd)\nsimplify(cos(n*pi/2))\nsimplify(sin(n*pi/2))\n:quit\n");
    assert_eq!(lines, vec!["assume(n::odd)", "0", "(-1)^((n-1)/2)"]);
    let lines = run("assume(m::even)\nsimplify(cos(m*pi/2))\nsimplify(sin(m*pi/2))\n:quit\n");
    assert_eq!(lines, vec!["assume(m::even)", "(-1)^(m/2)", "0"]);
}

#[test]
fn algcurves_homogeneous_adds_the_missing_variable() {
    assert_eq!(eval("homogeneous(y^2-x^3, x, y, z)"), "-x^3+z*y^2");
    assert_eq!(eval("homogeneous(x^2-1, x, y, z)"), "x^2-z^2");
    assert_eq!(eval("homogeneous(x^2+y^2-1, x, y, z)"), "x^2+y^2-z^2");
    assert_eq!(
        eval("homogeneous(x^2+2*x*y+y^2-3*x+4*y-5, x, y, z)"),
        "x^2+y^2-5*z^2+2*x*y-3*x*z+4*y*z"
    );
    assert_eq!(eval("homogeneous(x+1, x, y, z)"), "x+z");
    // Constants keep their sign and degree.
    assert_eq!(eval("homogeneous(1, x, y, z)"), "1");
    assert_eq!(eval("homogeneous(-1, x, y, z)"), "-1");
    assert_eq!(eval("homogeneous(0, x, y, z)"), "0");
    // The package form is accepted as well.
    assert_eq!(
        eval("algcurves[homogeneous](y^2-x^3, x, y, z)"),
        "-x^3+z*y^2"
    );
    // A repeated variable cannot describe three homogeneous coordinates.
    assert_eq!(
        eval("homogeneous(x+y, x, x, z)"),
        "homogeneous(x+y, x, x, z)"
    );
}

#[test]
fn algcurves_genus_covers_the_provable_families() {
    // Hyperelliptic curves y^2 = g(x): floor((deg g - 1) / 2).
    assert_eq!(eval("genus(y^2-x^5-1, x, y)"), "2");
    assert_eq!(eval("genus(y^2-x^6+1, x, y)"), "2");
    assert_eq!(eval("genus(y^2-x^3+1, x, y)"), "1");
    assert_eq!(eval("genus(y^2-x^2+1, x, y)"), "0");
    // Curves that are linear in y are rational.
    assert_eq!(eval("genus(y-x^2, x, y)"), "0");
    assert_eq!(eval("genus(x*y-1, x, y)"), "0");
    // Smooth plane curves use (d-1)(d-2)/2 once the resultant test proves it.
    assert_eq!(eval("genus(x^2+y^2-1, x, y)"), "0");
    assert_eq!(eval("genus(x^3+y^3-1, x, y)"), "1");
    assert_eq!(eval("genus(x^4+y^4-1, x, y)"), "3");
    // A singular curve or an unproven one stays unevaluated instead of guessing.
    assert_eq!(eval("genus(y^2-x^3, x, y)"), "genus(y^2-x^3, x, y)");
    assert_eq!(
        eval("genus(x^4+x^2*y+y^2, x, y)"),
        "genus(x^4+x^2*y+y^2, x, y)"
    );
    assert_eq!(
        eval("algcurves[genus](x^4+x^2*y+y^2, x, y)"),
        "algcurves(genus, x^4+x^2*y+y^2, x, y)"
    );
}

#[test]
fn algcurves_is_hyperelliptic_uses_the_genus() {
    assert_eq!(eval("is_hyperelliptic(y^2-x^5-1, x, y)"), "true");
    assert_eq!(eval("is_hyperelliptic(y^2-x^3+1, x, y)"), "false");
    assert_eq!(eval("is_hyperelliptic(y^2-x^2+1, x, y)"), "false");
    assert_eq!(eval("is_hyperelliptic(x^2+y^2-1, x, y)"), "false");
    assert_eq!(eval("is_hyperelliptic(x^3+y^3-1, x, y)"), "false");
    assert_eq!(eval("is_hyperelliptic(x^4+y^4-1, x, y)"), "false");
    assert_eq!(
        eval("is_hyperelliptic(y^2-x^3, x, y)"),
        "is_hyperelliptic(y^2-x^3, x, y)"
    );
}

#[test]
fn algcurves_j_invariant_of_cubic_elliptic_curves() {
    assert_eq!(eval("j_invariant(y^2-x^3+x, x, y)"), "1728");
    assert_eq!(eval("j_invariant(y^2-x^3+1, x, y)"), "0");
    assert_eq!(eval("j_invariant(y^2-x^3-x-1, x, y)"), "6912/31");
    assert_eq!(eval("j_invariant(y^2-(x^3+x^2+x+1), x, y)"), "128");
    // Non-cubic models and singular cubics stay unevaluated.
    assert_eq!(
        eval("j_invariant(y^2-x^3, x, y)"),
        "j_invariant(y^2-x^3, x, y)"
    );
    assert_eq!(
        eval("j_invariant(y^2-x^4+1, x, y)"),
        "j_invariant(y^2-x^4+1, x, y)"
    );
}

#[test]
fn algcurves_other_commands_stay_unevaluated() {
    assert_eq!(
        eval("singularities(y^2-x^3, x, y)"),
        "singularities(y^2-x^3, x, y)"
    );
    assert_eq!(eval("puiseux(y^2-x^3, x, y)"), "puiseux(y^2-x^3, x, y)");
    assert_eq!(
        eval("algcurves[singularities](y^2-x^3, x, y)"),
        "algcurves(singularities, y^2-x^3, x, y)"
    );
    assert_eq!(
        eval("algcurves[puiseux](y^2-x^3, x, y)"),
        "algcurves(puiseux, y^2-x^3, x, y)"
    );
}
#[test]
fn fsolve_matches_the_maple_examples() {
    let input = "\
fsolve(2*x^5-11*x^4-7*x^3+12*x^2-4*x=0)
fsolve({3*x^4*y^2=17, x^3*y-5*x*y^2-2*y=1})
fsolve(tan(sin(x))=1)
fsolve({sin(x+y)-exp(x)*y=0, x^2-y=2})
fsolve(ln(v)=v^2)
fsolve(ln(v)-v^2, v, complex)
p := proc(t) options operator, arrow; ln(t)-t^2 end proc:
fsolve(p, complex)
fsolve(proc (t) options operator, arrow; ln(t)-t^2 end proc, complex)
fsolve(cos(x)=x, x=0..1)
fsolve(cos(x)=x, x, 0..1)
:quit
";
    assert_eq!(
        run(input),
        vec![
            "-1.334383488, 0., 5.929222024",
            "{x = 2.118203038, y = 0.5305528603}",
            "0.9033391108",
            "{x = -6.017327250, y = 34.20822723}",
            "fsolve(ln(v)=v^2, v)",
            "0.6143632454 - 0.6810654878 I",
            "p := proc(t) options operator, arrow; ln(t)-t^2 end proc:",
            "0.6143632454 - 0.6810654878 I",
            "0.6143632454 - 0.6810654878 I",
            "0.7390851332",
            "0.7390851332",
        ]
    );
}

#[test]
fn fsolve_matches_the_details_examples() {
    let input = "\
fsolve(23*x^5+105*x^4-10*x^2+17*x)
fsolve(23*x^5+105*x^4-10*x^2+17*x, x, maxsols=2)
fsolve(23*x^5+105*x^4-10*x^2+17*x, x, -1..1)
fsolve(23*x^5+105*x^4-10*x^2+17*x, x, complex)
fsolve({sin(x+y)-exp(x)*y=0, x^2-y=2}, {x=-1..1, y=-2..0})
p := proc(x,y) sin(x+y)-exp(x)*y end proc:
q := proc(x,y) x^2-y-2 end proc:
fsolve([p,q], -1..1, -2..0)
fsolve(ln(v)=v^2)
fsolve(ln(v)=v^2, v, v=-1-I..1+0.5*I, complex)
fsolve(ln(v)=v^2, v, v=-1-0.5*I..1+I, complex)
fsolve(sin(x), x=-5..8, avoid={x=0,x=Pi,x=-Pi})
fsolve(cos, -5..3, avoid={-1.570796327,1.570796327})
fsolve(sin(x), x=3.1)
fn := x->x-cos(x)
fsolve(fn,1.0)
S1 := fsolve(1-x^2-y^2, x^2+y^2-1, x=-1.0,y=0.1)
S2 := fsolve(1-x^2-y^2, x^2+y^2-1, x=1.0,y=-0.1,avoid=S1)
S3 := fsolve(1-x^2-y^2, x^2+y^2-1, x=0.1,y=0.5,avoid={S1,S2})
fsolve(1-x^2-y^2, x^2+y^2-1, x=-0.1,y=-0.5,avoid={S1,S2,S3})
:quit
";
    assert_eq!(
        run(input),
        vec![
            "-4.536168981, -0.6371813185, 0.",
            "-4.536168981, -0.6371813185",
            "-0.6371813185, 0.",
            "-4.53616898134311, -0.637181318531050, 0., 0.304066454284907 - 0.404061905751759 I, 0.304066454284907 + 0.404061905751759 I",
            "{x = -0.6687012050, y = -1.552838698}",
            "p := proc(x,y) sin(x+y)-exp(x)*y end proc:",
            "q := proc(x,y) x^2-y-2 end proc:",
            "-0.66870120500236006, -1.5528386984284155",
            "fsolve(ln(v)=v^2, v)",
            "0.6143632454 - 0.6810654878 I",
            "0.6143632454 + 0.6810654878 I",
            "6.283185307",
            "-4.712388980",
            "3.141592654",
            "fn := x->x-cos(x)",
            "0.7390851332",
            "{x = -0.9949874371, y = 0.1}",
            "{x = 0.9949874371, y = -0.1}",
            "{x = 0.1, y = 0.9949874371}",
            "{x = -0.1, y = -0.9949874371}",
        ]
    );
}
