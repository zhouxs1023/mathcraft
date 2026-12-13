use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn sym(input: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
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
