//! Verifies the conservative `StringTools` package surface.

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
fn string_tools_length() {
    assert_eq!(symbolic("StringTools[Length](\"hello\")"), "5");
    assert_eq!(symbolic("Length(\"a b c\")"), "5");
    assert_eq!(symbolic("Length(\"\")"), "0");
    assert_eq!(symbolic("Length(x)"), "Length(x)");
    assert_eq!(symbolic("Length(\"a\", \"b\")"), "Length(\"a\", \"b\")");
}

#[test]
fn string_tools_join() {
    assert_eq!(symbolic("StringTools[Join]([\"a\", \"b\", \"c\"])"), "\"abc\"");
    assert_eq!(symbolic("Join([\"a\", \"b\", \"c\"], \",\")"), "\"a,b,c\"");
    assert_eq!(symbolic("Join([], \"-\")"), "\"\"");
    assert_eq!(symbolic("Join([x, \"b\"])"), "Join([x, \"b\"])");
    assert_eq!(symbolic("Join([\"a\"], x)"), "Join([\"a\"], x)");
}

#[test]
fn string_tools_split() {
    assert_eq!(symbolic("StringTools[Split](\"a b  c\")"), "[\"a\", \"b\", \"\", \"c\"]");
    assert_eq!(symbolic("Split(\"a,b,c\", \",\")"), "[\"a\", \"b\", \"c\"]");
    assert_eq!(symbolic("Split(\"a,,b\", \",\")"), "[\"a\", \"\", \"b\"]");
    assert_eq!(symbolic("Split(\"abc\", \"\")"), "Split(\"abc\", \"\")");
    assert_eq!(symbolic("Split(x, \",\")"), "Split(x, \",\")");
}

#[test]
fn string_tools_lower_case() {
    assert_eq!(symbolic("StringTools[LowerCase](\"AbC\")"), "\"abc\"");
    assert_eq!(symbolic("LowerCase(\"ALREADY\")"), "\"already\"");
    assert_eq!(symbolic("LowerCase(x)"), "LowerCase(x)");
    assert_eq!(symbolic("LowerCase(\"AbC\", 2..3)"), "LowerCase(\"AbC\", (2..3))");
}

#[test]
fn string_tools_upper_case() {
    assert_eq!(symbolic("StringTools[UpperCase](\"AbC\")"), "\"ABC\"");
    assert_eq!(symbolic("UpperCase(\"already\")"), "\"ALREADY\"");
    assert_eq!(symbolic("UpperCase(x)"), "UpperCase(x)");
    assert_eq!(symbolic("UpperCase(\"AbC\", 2..3)"), "UpperCase(\"AbC\", (2..3))");
}

#[test]
fn string_tools_trim() {
    assert_eq!(symbolic("StringTools[Trim](\"  a b  \")"), "\"a b\"");
    assert_eq!(symbolic("Trim(\"..ab..\", \".\")"), "\"ab\"");
    assert_eq!(symbolic("Trim(\"-+ab+-\", \"+-\")"), "\"ab\"");
    assert_eq!(symbolic("Trim(\"ab\")"), "\"ab\"");
    assert_eq!(symbolic("Trim(x)"), "Trim(x)");
    assert_eq!(symbolic("Trim(\"ab\", x)"), "Trim(\"ab\", x)");
}

#[test]
fn string_tools_replace() {
    assert_eq!(symbolic("StringTools[Replace](\"ababa\", \"ab\", \"x\")"), "\"xxa\"");
    assert_eq!(symbolic("Replace(\"hello\", \"l\", \"L\")"), "\"heLLo\"");
    assert_eq!(symbolic("Replace(\"abc\", \"\", \"x\")"), "Replace(\"abc\", \"\", \"x\")");
    assert_eq!(symbolic("Replace(x, \"a\", \"b\")"), "Replace(x, \"a\", \"b\")");
}

#[test]
fn string_tools_reverse() {
    assert_eq!(symbolic("StringTools[Reverse](\"abc\")"), "\"cba\"");
    assert_eq!(symbolic("Reverse(\"a b\")"), "\"b a\"");
    assert_eq!(symbolic("Reverse(\"\")"), "\"\"");
    assert_eq!(symbolic("Reverse(x)"), "Reverse(x)");
}

#[test]
fn string_tools_find() {
    assert_eq!(symbolic("StringTools[Find](\"hello\", \"ll\")"), "3");
    assert_eq!(symbolic("Find(\"abc\", \"a\")"), "1");
    assert_eq!(symbolic("Find(\"abc\", \"d\")"), "0");
    assert_eq!(symbolic("Find(\"café\", \"é\")"), "4");
    assert_eq!(symbolic("Find(\"abc\", \"\")"), "Find(\"abc\", \"\")");
    assert_eq!(symbolic("Find(x, \"a\")"), "Find(x, \"a\")");
}

#[test]
fn string_tools_regexp_match() {
    assert_eq!(
        symbolic("StringTools[RegExpMatch](\"abc\", \"a.*\")"),
        "StringTools(RegExpMatch, \"abc\", \"a.*\")"
    );
    assert_eq!(
        symbolic("RegExpMatch(\"abc\", \"a.*\")"),
        "RegExpMatch(\"abc\", \"a.*\")"
    );
    assert_eq!(symbolic("RegExpMatch(x, \"a\")"), "RegExpMatch(x, \"a\")");
}

#[test]
fn string_tools_encode() {
    assert_eq!(
        symbolic("StringTools[Encode](\"a string\", \"base64\")"),
        "\"YSBzdHJpbmc=\""
    );
    assert_eq!(
        symbolic("Encode(\"a string\", encoding=base64)"),
        "\"YSBzdHJpbmc=\""
    );
    assert_eq!(symbolic("Encode(\"abc\", \"rot13\")"), "\"nop\"");
    assert_eq!(symbolic("Encode(\"a b\", \"percent\")"), "\"a%20b\"");
    assert_eq!(symbolic("Encode(\"abc\")"), "\"abc\"");
    assert_eq!(symbolic("Encode(\"abc\", \"unknown\")"), "Encode(\"abc\", \"unknown\")");
    assert_eq!(symbolic("Encode(x, \"base64\")"), "Encode(x, \"base64\")");
}

#[test]
fn string_tools_escape() {
    assert_eq!(
        symbolic("StringTools[Escape](\"a<b>&\")"),
        "\"a&lt;b&gt;&amp;\""
    );
    assert_eq!(
        symbolic("Escape(\"it's\", \"xml\")"),
        "\"it&apos;s\""
    );
    assert_eq!(
        symbolic("Escape(\"a<b>&'\", \"html\")"),
        "\"a&lt;b&gt;&amp;'\""
    );
    assert_eq!(
        symbolic("Escape(\"a.b+c?\", \"regexp\")"),
        "\"a\\.b\\+c\\?\""
    );
    assert_eq!(symbolic("Escape(x, \"xml\")"), "Escape(x, \"xml\")");
    assert_eq!(
        symbolic("Escape(\"abc\", \"unknown\")"),
        "Escape(\"abc\", \"unknown\")"
    );
}

#[test]
fn string_tools_substring() {
    assert_eq!(symbolic("StringTools[SubString](\"abcdef\", 2..4)"), "\"bcd\"");
    assert_eq!(symbolic("SubString(\"abcdef\", -2..-1)"), "\"ef\"");
    assert_eq!(symbolic("SubString(\"abcdef\", 3, 3)"), "\"c\"");
    assert_eq!(symbolic("SubString(\"abcdef\", 4..2)"), "\"\"");
    assert_eq!(symbolic("SubString(s, 1..2)"), "SubString(s, (1..2))");
    assert_eq!(
        symbolic("SubString(\"abcdef\", 0..2)"),
        "SubString(\"abcdef\", (0..2))"
    );
}
