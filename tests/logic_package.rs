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
    assert_eq!(symbolic("TruthTable(And(x,y), [x])"), "TruthTable(And(x, y), [x])");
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

#[test]
fn logic_truth_table_supported_forms() {
    assert_eq!(
        symbolic("TruthTable(And(x,y), [x,y])"),
        "Matrix(Vector(x, y, And(x, y)), Vector(false, false, false), Vector(false, true, false), Vector(true, false, false), Vector(true, true, true))"
    );
    assert_eq!(
        symbolic("TruthTable(Not(x))"),
        "Matrix(Vector(x, Not(x)), Vector(false, true), Vector(true, false))"
    );
    assert_eq!(
        symbolic("TruthTable(Implies(x,y), [x,y])"),
        "Matrix(Vector(x, y, Implies(x, y)), Vector(false, false, true), Vector(false, true, true), Vector(true, false, false), Vector(true, true, true))"
    );
    assert_eq!(symbolic("TruthTable(And(x,y), [x])"), "TruthTable(And(x, y), [x])");
    assert_eq!(symbolic("TruthTable(And(x,y), x)"), "TruthTable(And(x, y), x)");
    assert_eq!(symbolic("TruthTable(f(x), [x])"), "TruthTable(f(x), [x])");
}

#[test]
fn logic_satisfy_supported_forms() {
    assert_eq!(symbolic("Satisfy(Not(x))"), "{x = false}");
    assert_eq!(symbolic("Satisfy(And(x, Not(y)))"), "{x = true, y = false}");
    assert_eq!(symbolic("Satisfy(Or(x,y))"), "{x = false, y = true}");
    assert_eq!(symbolic("Satisfy(And(x, Not(x)))"), "false");
    assert_eq!(symbolic("Satisfy(f(x))"), "Satisfy(f(x))");
    assert_eq!(symbolic("Satisfy(And(x,y), [x])"), "Satisfy(And(x, y), [x])");
}

#[test]
fn logic_tautology_supported_forms() {
    assert_eq!(symbolic("Tautology(Or(x, Not(x)))"), "true");
    assert_eq!(symbolic("Tautology(Implies(x, x))"), "true");
    assert_eq!(symbolic("Tautology(And(x, Not(x)))"), "false");
    assert_eq!(symbolic("Tautology(true)"), "true");
    assert_eq!(symbolic("Tautology(false)"), "false");
    assert_eq!(symbolic("Tautology(f(x))"), "Tautology(f(x))");
    assert_eq!(symbolic("Tautology(Or(x,y), [x])"), "Tautology(Or(x, y), [x])");
}

#[test]
fn logic_simplify_boolean_supported_forms() {
    assert_eq!(symbolic("SimplifyBoolean(And(x, true))"), "x");
    assert_eq!(symbolic("SimplifyBoolean(Or(x, false))"), "x");
    assert_eq!(symbolic("SimplifyBoolean(Not(Not(x)))"), "x");
    assert_eq!(symbolic("SimplifyBoolean(And(x, x))"), "x");
    assert_eq!(symbolic("SimplifyBoolean(And(x, Not(x)))"), "false");
    assert_eq!(symbolic("SimplifyBoolean(Or(x, Not(x)))"), "true");
    assert_eq!(symbolic("SimplifyBoolean(Xor(x, x))"), "false");
    assert_eq!(symbolic("SimplifyBoolean(Implies(x, x))"), "true");
    assert_eq!(symbolic("SimplifyBoolean(Equivalent(true, x))"), "x");
    assert_eq!(symbolic("SimplifyBoolean(Implies(x, y))"), "Implies(x, y)");
    assert_eq!(symbolic("SimplifyBoolean(f(x))"), "SimplifyBoolean(f(x))");
}

#[test]
fn logic_cnf_supported_forms() {
    assert_eq!(symbolic("CNF(Or(x,y))"), "Or(x, y)");
    assert_eq!(symbolic("CNF(Implies(x,y))"), "Or(Not(x), y)");
    assert_eq!(
        symbolic("CNF(And(x,y))"),
        "And(Or(x, y), Or(x, Not(y)), Or(Not(x), y))"
    );
    assert_eq!(symbolic("CNF(Or(x, Not(x)))"), "true");
    assert_eq!(symbolic("CNF(And(x, Not(x)))"), "false");
    assert_eq!(symbolic("CNF(f(x))"), "CNF(f(x))");
    assert_eq!(symbolic("CNF(Implies(x,y), [x])"), "CNF(Implies(x, y), [x])");
}

#[test]
fn logic_dnf_supported_forms() {
    assert_eq!(symbolic("DNF(And(x,y))"), "And(x, y)");
    assert_eq!(
        symbolic("DNF(Or(x,y))"),
        "Or(And(Not(x), y), And(x, Not(y)), And(x, y))"
    );
    assert_eq!(
        symbolic("DNF(Implies(x,y))"),
        "Or(And(Not(x), Not(y)), And(Not(x), y), And(x, y))"
    );
    assert_eq!(symbolic("DNF(Or(x, Not(x)))"), "true");
    assert_eq!(symbolic("DNF(And(x, Not(x)))"), "false");
    assert_eq!(symbolic("DNF(f(x))"), "DNF(f(x))");
    assert_eq!(symbolic("DNF(Implies(x,y), [x])"), "DNF(Implies(x, y), [x])");
}
