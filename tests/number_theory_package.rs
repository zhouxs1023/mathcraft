use mathcraft::packages::handles;
use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn sym(input: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    render(&evaluate(input, resolve).expect("parses"), 10)
}

/// Like [`sym`], but resolves named constants the way the CLI does. This is
/// what makes `NumberTheory[phi]` arrive with `phi` as a constant.
fn sym_maple(input: &str) -> String {
    let resolve = |name: &str| match constant_name(name) {
        Some(canonical) => Term::Const(canonical),
        None => Term::Var(name.to_owned()),
    };
    render(&evaluate(input, resolve).expect("parses"), 10)
}

#[test]
fn number_theory_nextprime() {
    // Maple: nextprime(n) is the smallest prime strictly larger than n.
    assert_eq!(sym("nextprime(1)"), "2");
    assert_eq!(sym("nextprime(0)"), "2");
    assert_eq!(sym("nextprime(25)"), "29");
    assert_eq!(sym("nextprime(29)"), "31");
    assert_eq!(sym("NumberTheory[nextprime](25)"), "29");
    assert_eq!(sym("nextprime(n)"), "nextprime(n)");
}

#[test]
fn number_theory_prevprime() {
    // Maple: prevprime(n) is the largest prime strictly smaller than n.
    assert_eq!(sym("prevprime(3)"), "2");
    assert_eq!(sym("prevprime(25)"), "23");
    assert_eq!(sym("prevprime(2338714)"), "2338703");
    assert_eq!(sym("NumberTheory[prevprime](25)"), "23");
    // No prime is smaller than 2, so Maple raises an error; stay unevaluated.
    assert_eq!(sym("prevprime(2)"), "prevprime(2)");
    assert_eq!(sym("prevprime(-5)"), "prevprime(-5)");
    assert_eq!(sym("prevprime(n)"), "prevprime(n)");
}

#[test]
fn number_theory_gcd() {
    // Maple: gcd(a, b) is the greatest common divisor of two polynomials.
    assert_eq!(sym("gcd(48, 18)"), "6");
    assert_eq!(sym("gcd(-12, 18)"), "6");
    assert_eq!(sym("gcd(0, 12)"), "12");
    assert_eq!(sym("gcd(0, 0)"), "0");
    assert_eq!(sym("gcd(1/2, 1/3)"), "1/6");
    // Distinct names are coprime polynomials.
    assert_eq!(sym("gcd(a, b)"), "1");
    assert_eq!(sym("gcd(a, a*b)"), "a");
}

#[test]
fn number_theory_lcm() {
    // Maple: lcm accepts any number of polynomials.
    assert_eq!(sym("lcm(48, 18)"), "144");
    assert_eq!(sym("lcm(-4, 6)"), "12");
    assert_eq!(sym("lcm(0, 12)"), "0");
    assert_eq!(sym("lcm(1/2, 1/3)"), "1");
    assert_eq!(sym("lcm(6, -8, 3, 4, 12)"), "24");
    assert_eq!(sym("lcm(a, b)"), "a*b");
    assert_eq!(sym("lcm(a, a*b)"), "a*b");
}

#[test]
fn number_theory_phi() {
    // Maple: phi(n) / Totient(n) is Euler's totient function.
    assert_eq!(sym("phi(12)"), "4");
    assert_eq!(sym("phi(36)"), "12");
    assert_eq!(sym("Totient(36)"), "12");
    assert_eq!(sym("NumberTheory[Totient](36)"), "12");
    // `phi` is also the golden-ratio constant, so the qualified name must
    // still dispatch as a command.
    assert_eq!(sym_maple("phi(12)"), "4");
    assert_eq!(sym_maple("NumberTheory[phi](12)"), "4");
    // No definition for non-positive or symbolic arguments in Maple.
    assert_eq!(sym("phi(0)"), "phi(0)");
    assert_eq!(sym("phi(-7)"), "phi(-7)");
    assert_eq!(sym("phi(n)"), "phi(n)");
}

#[test]
fn number_theory_mod() {
    // Maple's `mod` is the floored remainder and also reduces polynomial
    // coefficients.
    assert_eq!(sym("mod(7, 3)"), "1");
    assert_eq!(sym("mod(-7, 3)"), "2");
    assert_eq!(sym("-7 mod 3"), "2");
    assert_eq!(sym("mod(3*x^2+2*x+1, 2)"), "x^2+1");
    assert_eq!(sym("mod(a, b)"), "a mod b");
}

#[test]
fn number_theory_chinese_remainder() {
    // Maple: NumberTheory[ChineseRemainder](r, m) solves the generalized
    // system, so the moduli need not be pairwise coprime.
    assert_eq!(sym("ChineseRemainder([11, 5], [31, 17])"), "73");
    assert_eq!(sym("NumberTheory[ChineseRemainder]([11, 5], [31, 17])"), "73");
    assert_eq!(sym("ChineseRemainder([3, 7], [4, 6])"), "7");
    assert_eq!(sym("ChineseRemainder([1, 2, 5, 5], [2, 3, 6, 12])"), "5");
    assert_eq!(sym("ChineseRemainder([3, 7, 6, 1], [4, 12, 11, 6])"), "127");
    // An inconsistent system answers FAIL.
    assert_eq!(sym("ChineseRemainder([2, 7], [4, 6])"), "FAIL");
    assert_eq!(sym("ChineseRemainder([1, 3], [5, 5])"), "FAIL");
    // Unsupported argument shapes stay unevaluated.
    assert_eq!(
        sym("ChineseRemainder([a], [5])"),
        "ChineseRemainder([a], [5])"
    );
    assert_eq!(
        sym("ChineseRemainder([1, 2], [5])"),
        "ChineseRemainder([1, 2], [5])"
    );
}

#[test]
fn number_theory_factor_integer() {
    // Non-Maple spelling: a nested list of [prime, exponent] pairs.
    assert_eq!(sym("FactorInteger(12)"), "[[2, 2], [3, 1]]");
    assert_eq!(sym("FactorInteger(248951)"), "[[103, 1], [2417, 1]]");
    assert_eq!(sym("FactorInteger(2^10)"), "[[2, 10]]");
    assert_eq!(sym("FactorInteger(97)"), "[[97, 1]]");
    assert_eq!(sym("FactorInteger(1)"), "[]");
    assert_eq!(sym("NumberTheory[FactorInteger](12)"), "[[2, 2], [3, 1]]");
    // Unsupported inputs stay unevaluated.
    assert_eq!(sym("FactorInteger(0)"), "FactorInteger(0)");
    assert_eq!(sym("FactorInteger(-12)"), "FactorInteger(-12)");
    assert_eq!(sym("FactorInteger(n)"), "FactorInteger(n)");
}

#[test]
fn number_theory_isprime() {
    // Maple: isprime(n) is a primality test over integers.
    assert_eq!(sym("isprime(1)"), "false");
    assert_eq!(sym("isprime(2)"), "true");
    assert_eq!(sym("isprime(17)"), "true");
    assert_eq!(sym("isprime(21)"), "false");
    assert_eq!(sym("isprime(97)"), "true");
    assert_eq!(sym("isprime(factorial(11)+1)"), "true");
    assert_eq!(sym("isprime(2^30*3^30+7)"), "true");
    assert_eq!(sym("NumberTheory[isprime](17)"), "true");
    assert_eq!(sym("isprime(n)"), "isprime(n)");
}

#[test]
fn number_theory_continued_fractions_stays_unevaluated() {
    assert!(handles("ContinuedFractions"));
    assert!(sym("with(NumberTheory)").contains("ContinuedFractions"));
    let out = sym("NumberTheory[ContinuedFractions](x)");
    assert!(out.starts_with("NumberTheory(ContinuedFractions"), "unexpected: {out}");
}
