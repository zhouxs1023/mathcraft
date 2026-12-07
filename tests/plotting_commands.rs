//! Verifies the Maple-style plotting commands return inert descriptors.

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
fn plot_command() {
    let out = symbolic("plot(sin(x), x=0..2*Pi)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
    let out = symbolic("plots[plot](x^2, x=-1..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}
