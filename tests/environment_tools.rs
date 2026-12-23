//! Verifies the Maple environment and expression tools that already exist.

use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    use mathcraft::symbolic::bigfloat;
    use mathcraft::symbolic::pipeline::collapse;
    use mathcraft::symbolic::render::format_value;

    let resolve = |name: &str| match mathcraft::symbolic::builtins::constant_name(name) {
        Some(canonical) => Term::Const(canonical),
        None => Term::Var(name.to_owned()),
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    if let Some(text) = bigfloat::render(&term, 10) {
        return text;
    }
    match collapse(&term) {
        Ok(Some(value)) => format_value(&value, bigfloat::digits_for(&term, 10)),
        _ => render(&term, 10),
    }
}

#[test]
fn unprotect_allows_assignment_again() {
    use mathcraft::symbolic::calculus::{is_protected, take_pending_assignments};
    use mathcraft::symbolic::value::Value;

    assert_eq!(symbolic("protect(q_env)"), "NULL");
    assert_eq!(symbolic("unprotect(q_env)"), "NULL");
    assert!(!is_protected("q_env"));
    assert_eq!(symbolic("assign(q_env = 9)"), "NULL");
    assert!(
        take_pending_assignments()
            .iter()
            .any(|(name, value)| name == "q_env" && value == &Term::Num(Value::from_int(9)))
    );
}

#[test]
fn protect_blocks_assignment_to_protected_names() {
    use mathcraft::symbolic::calculus::{is_protected, take_pending_assignments};

    assert_eq!(symbolic("protect(p_env)"), "NULL");
    assert!(is_protected("p_env"));
    assert!(symbolic("assign(p_env = 1)").starts_with("assign("));
    assert!(take_pending_assignments().is_empty());
}

#[test]
fn unassign_clears_session_bindings() {
    use mathcraft::symbolic::calculus::take_pending_assignments;

    assert_eq!(symbolic("unassign(c_env, d_env)"), "NULL");
    let pending = take_pending_assignments();
    for name in ["c_env", "d_env"] {
        assert!(
            pending
                .iter()
                .any(|(binding, value)| binding == name && value == &Term::Var(name.to_owned())),
            "unexpected bindings: {pending:?}"
        );
    }
}

#[test]
fn assign_queues_session_bindings() {
    use mathcraft::symbolic::calculus::take_pending_assignments;
    use mathcraft::symbolic::value::Value;

    assert_eq!(symbolic("assign(a_env = 3+4)"), "NULL");
    let pending = take_pending_assignments();
    assert!(
        pending
            .iter()
            .any(|(name, value)| name == "a_env" && value == &Term::Num(Value::from_int(7))),
        "unexpected bindings: {pending:?}"
    );
    assert_eq!(symbolic("assign(b_env, 5)"), "NULL");
    let pending = take_pending_assignments();
    assert!(
        pending
            .iter()
            .any(|(name, value)| name == "b_env" && value == &Term::Num(Value::from_int(5))),
        "unexpected bindings: {pending:?}"
    );
}

#[test]
fn depends_detects_variable_dependencies() {
    assert_eq!(symbolic("depends(x^2+y, x)"), "true");
    assert_eq!(symbolic("depends(x^2+y, z)"), "false");
    assert_eq!(symbolic("depends(x^2+y, [z, y])"), "true");
    assert_eq!(symbolic("depends(f(x), x)"), "true");
    assert_eq!(symbolic("depends(3, x)"), "false");
    assert_eq!(symbolic("depends(x^2+y)"), "{x, y}");
}

#[test]
fn evalc_evaluates_complex_expressions() {
    assert_eq!(symbolic("evalc((1+I)*(1-I))"), "2");
    assert_eq!(symbolic("evalc(Re(3+4*I))"), "3");
    assert_eq!(symbolic("evalc(Im(3+4*I))"), "4");
}

#[test]
fn existing_environment_and_expression_tools_work() {
    assert_eq!(symbolic("eval(x^2, x=3)"), "9");
    assert_eq!(symbolic("evalb(1<2)"), "true");
    assert_eq!(symbolic("evalf(Pi, 20)"), "3.1415926535897932385");
    assert_eq!(symbolic("evalf[20](Pi)"), "3.1415926535897932385");
    assert_eq!(symbolic("subs(x=2, x^2+1)"), "5");
    assert_eq!(symbolic("subsop(1=9, [1,2,3])"), "[9, 2, 3]");
    assert_eq!(symbolic("op(1, f(a,b))"), "a");
    assert_eq!(symbolic("nops([1,2,3])"), "3");
    assert_eq!(symbolic("indets(x^2+y)"), "{x, y}");
    assert_eq!(symbolic("has(x^2+y, y)"), "true");
}
