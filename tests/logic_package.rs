//! Verifies the registered conservative `Logic` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| {
        constant_name(name)
            .map(Term::Const)
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn logic_package_exports_names() {
    assert!(handles("Logic"));
    for name in [
        "And",
        "Or",
        "Not",
        "Xor",
        "Equivalent",
        "Implies",
        "TruthTable",
        "Satisfy",
        "Tautology",
        "SimplifyBoolean",
        "CNF",
        "DNF",
    ] {
        assert!(handles(name), "{name} should be owned by Logic");
    }

    let exports = symbolic("with(Logic)");
    for name in ["And", "Or", "Not", "TruthTable"] {
        assert!(exports.contains(name), "missing {name} in {exports}");
    }
}

#[test]
fn logic_commands_stay_unevaluated_for_unsupported_forms() {
    assert_eq!(symbolic("And(x, y)"), "And(x, y)");
    assert_eq!(symbolic("Logic[Or](x, y)"), "Logic(Or, x, y)");
    assert_eq!(symbolic("Not(x)"), "Not(x)");
    assert_eq!(symbolic("TruthTable(And(x,y), [x,y])"), "TruthTable(And(x, y), [x, y])");
}

#[test]
fn logic_and_literal_forms() {
    assert_eq!(symbolic("And(true, true)"), "true");
    assert_eq!(symbolic("And(true, false)"), "false");
    assert_eq!(symbolic("Logic[And]([true, true, true])"), "true");
    assert_eq!(symbolic("And({true, false})"), "false");
    assert_eq!(symbolic("And(true, x)"), "And(true, x)");
    assert_eq!(symbolic("And()"), "And()");
    assert_eq!(symbolic("And([])"), "And([])");
}

#[test]
fn logic_or_literal_forms() {
    assert_eq!(symbolic("Or(true, false)"), "true");
    assert_eq!(symbolic("Or(false, false)"), "false");
    assert_eq!(symbolic("Logic[Or]([false, false, true])"), "true");
    assert_eq!(symbolic("Or({false, false})"), "false");
    assert_eq!(symbolic("Or(false, x)"), "Or(false, x)");
    assert_eq!(symbolic("Or()"), "Or()");
    assert_eq!(symbolic("Or([])"), "Or([])");
}

#[test]
fn logic_not_literal_forms() {
    assert_eq!(symbolic("Not(true)"), "false");
    assert_eq!(symbolic("Not(false)"), "true");
    assert_eq!(symbolic("Logic[Not](true)"), "false");
    assert_eq!(symbolic("Not(x)"), "Not(x)");
    assert_eq!(symbolic("Not(true, false)"), "Not(true, false)");
}

#[test]
fn logic_xor_literal_forms() {
    assert_eq!(symbolic("Xor(true, false)"), "true");
    assert_eq!(symbolic("Xor(true, true)"), "false");
    assert_eq!(symbolic("Xor(true, true, true)"), "true");
    assert_eq!(symbolic("Logic[Xor]([false, false, true])"), "true");
    assert_eq!(symbolic("Xor({true, false})"), "true");
    assert_eq!(symbolic("Xor(true, x)"), "Xor(true, x)");
    assert_eq!(symbolic("Xor()"), "Xor()");
    assert_eq!(symbolic("Xor([])"), "Xor([])");
}

#[test]
fn logic_equivalent_literal_forms() {
    assert_eq!(symbolic("Equivalent(true, true)"), "true");
    assert_eq!(symbolic("Equivalent(false, false)"), "true");
    assert_eq!(symbolic("Equivalent(true, false)"), "false");
    assert_eq!(symbolic("Equivalent(true, true, true)"), "true");
    assert_eq!(symbolic("Logic[Equivalent]([false, false, true])"), "false");
    assert_eq!(symbolic("Equivalent({false, false})"), "true");
    assert_eq!(symbolic("Equivalent(true, x)"), "Equivalent(true, x)");
    assert_eq!(symbolic("Equivalent()"), "Equivalent()");
    assert_eq!(symbolic("Equivalent([true])"), "Equivalent([true])");
}

#[test]
fn logic_implies_literal_forms() {
    assert_eq!(symbolic("Implies(true, true)"), "true");
    assert_eq!(symbolic("Implies(true, false)"), "false");
    assert_eq!(symbolic("Implies(false, true)"), "true");
    assert_eq!(symbolic("Implies(false, false)"), "true");
    assert_eq!(symbolic("Logic[Implies](true, false)"), "false");
    assert_eq!(symbolic("Implies(true, x)"), "Implies(true, x)");
    assert_eq!(symbolic("Implies(true)"), "Implies(true)");
    assert_eq!(symbolic("Implies(true, false, true)"), "Implies(true, false, true)");
}
