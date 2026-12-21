//! Verifies the registered conservative XML/JSON package surfaces.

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
fn xml_tools_package_is_registered() {
    assert!(handles("XMLTools"));
}

#[test]
fn xml_tools_parse_xml() {
    assert!(handles("ParseXML"));
    let parsed = symbolic("XMLTools[ParseXML](\"<a/>\")");
    assert!(parsed.starts_with("ParseXML("), "{parsed}");
}

#[test]
fn xml_tools_build_xml() {
    assert!(handles("BuildXML"));
    let built = symbolic("XMLTools[BuildXML](\"a\", \"text\")");
    assert!(built.starts_with("BuildXML("), "{built}");
}

#[test]
fn json_tools_package_is_registered() {
    assert!(handles("JSONTools"));
}

#[test]
fn json_tools_parse_json() {
    assert!(handles("ParseJSON"));
    let parsed = symbolic("JSONTools[ParseJSON](\"{}\")");
    assert!(parsed.starts_with("ParseJSON("), "{parsed}");
}

#[test]
fn json_tools_encode_json() {
    assert!(handles("EncodeJSON"));
    let encoded = symbolic("JSONTools[EncodeJSON]([1,2,3])");
    assert!(encoded.starts_with("EncodeJSON("), "{encoded}");
}
