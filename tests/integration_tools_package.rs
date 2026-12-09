use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn integrationtools_basic_queries() {
    assert_eq!(
        symbolic("IntegrationTools[GetIntegrand](Int(x^2, x))"),
        "x^2"
    );
    assert_eq!(
        symbolic("IntegrationTools[GetVariable](Int(x^2, x=0..1))"),
        "x"
    );
    let range = symbolic("IntegrationTools[GetRange](Int(x^2, x=0..1))");
    assert!(range == "0..1" || range == "0 .. 1", "{range}");
}

#[test]
fn integrationtools_transformations() {
    let flipped = symbolic("IntegrationTools[Flip](Int(x, x=0..1))");
    assert!(flipped.contains("Int(") && (flipped.contains("1..0") || flipped.contains("1 .. 0")), "{flipped}");

    let expanded = symbolic("IntegrationTools[Expand](Int(x+1, x))");
    assert!(expanded.contains("Int(x, x)") && expanded.contains("Int(1, x)"), "{expanded}");

    let changed = symbolic("IntegrationTools[Change](Int(x, x), x = u)");
    assert!(changed == "Int(u, u)" || changed.contains("Int(u"), "{changed}");
}
