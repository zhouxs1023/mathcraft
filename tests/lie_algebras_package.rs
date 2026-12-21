//! Verifies the registered conservative `LieAlgebras` package surface.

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
fn lie_algebras_package_is_registered() {
    assert!(handles("LieAlgebras"));
    assert_eq!(symbolic("with(LieAlgebras)"), "[]");
}
