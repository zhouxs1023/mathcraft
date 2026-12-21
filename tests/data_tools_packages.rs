//! Verifies the registered conservative data-tool package surfaces.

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
fn data_sets_package_is_registered() {
    assert!(handles("DataSets"));
    assert!(symbolic("with(DataSets)").contains("DataSets"));
    assert_eq!(symbolic("DataSets(\"sample\")"), "DataSets(\"sample\")");
}

#[test]
fn import_package_is_registered() {
    assert!(handles("Import"));
    assert!(symbolic("with(Import)").contains("Import"));
    assert_eq!(
        symbolic("Import(\"data.csv\")"),
        "Import(\"data.csv\")"
    );
}

#[test]
fn export_package_is_registered() {
    assert!(handles("Export"));
    assert!(symbolic("with(Export)").contains("Export"));
    assert_eq!(
        symbolic("Export([1,2,3], \"data.txt\")"),
        "Export([1, 2, 3], \"data.txt\")"
    );
}
