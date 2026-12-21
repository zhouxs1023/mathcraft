//! Verifies top-level `Table` and `Array` constructors.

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
fn table_command() {
    assert_eq!(
        symbolic("Table([1,2,3])"),
        "Table([1, 2, 3])"
    );
}

#[test]
fn array_command() {
    assert_eq!(
        symbolic("Array([1,2,3])"),
        "Array([1, 2, 3])"
    );
}
