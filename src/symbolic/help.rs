//! Bundled `help(topic)` and `example(topic)` synopses.
//!
//! Maple opens a help page for the requested topic. The calculator has no help
//! browser, so these calls answer a short, deterministic synopsis from the
//! same command set the REPL actually implements.

fn normalize(topic: &str) -> String {
    topic
        .trim()
        .trim_matches(|c: char| c == '\'' || c == '`' || c == '"')
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The synopsis `help(topic)` prints.
#[must_use]
pub fn help(topic: Option<&str>) -> String {
    let Some(topic) = topic else {
        return "help topics: sqrt, abs, exp, ln, evalf, evalhf, fsolve, solve, diff, assume, about, type, whattype, nops, op, interface, help, example, gc".to_owned();
    };
    match normalize(topic).as_str() {
        "sqrt" => "sqrt(x) - the square root of x; sqrt(4) = 2 and sqrt(-4) = 2*I".to_owned(),
        "evalf" => "evalf(expr[, n]) - numeric evaluation with n significant digits; evalf[n](expr) is the same command".to_owned(),
        "evalhf" => "evalhf(expr) - numeric evaluation at hardware-float precision (15 digits); evalhf/fcnlist lists the supported functions".to_owned(),
        "fsolve" => "fsolve(expr, x) - numeric roots; accepts intervals, starting values, avoid, maxsols and procedure lists".to_owned(),
        "solve" => "solve(expr, x) - exact roots for equations up to degree two".to_owned(),
        "diff" => "diff(expr, x) - derivative with respect to x; repeat x for higher derivatives".to_owned(),
        "assume" | "about" => "assume(x>0) records a property for x, forget(x) clears it and about(x) reports it".to_owned(),
        "type" | "whattype" => "type(expr, t) is a structural type test; whattype(expr) reports the top-level type".to_owned(),
        "nops" | "op" => "nops(expr) counts operands; op(i, expr) extracts one and op(0, expr) gives the head".to_owned(),
        "interface" => "interface(name) queries a display option; interface(name=value) sets it and answers the old value".to_owned(),
        "help" | "example" => "help(topic) prints a short synopsis; example(topic) prints a matching example".to_owned(),
        "gc" => "gc() performs garbage collection and reports bytes used, allocated and time".to_owned(),
        other => format!("{other}: no bundled help topic; try :help for the calculator summary"),
    }
}

/// The example `example(topic)` prints.
#[must_use]
pub fn example(topic: Option<&str>) -> String {
    let Some(topic) = topic else {
        return "example(sqrt) -> sqrt(4) = 2; example(evalf) -> evalf(sqrt(2), 20)".to_owned();
    };
    match normalize(topic).as_str() {
        "sqrt" => "sqrt(4) = 2, sqrt(-4) = 2*I".to_owned(),
        "evalf" => "evalf(sqrt(2), 20) = 1.4142135623730950488".to_owned(),
        "evalhf" => "evalhf(sin(1/2)) = 0.479425538604203".to_owned(),
        "fsolve" => "fsolve(x^2-2, x) returns the two real roots".to_owned(),
        "solve" => "solve(x^2-1, x) -> {{1, -1}}".to_owned(),
        "diff" => "diff(x^2, x) = 2*x".to_owned(),
        "assume" | "about" => "assume(x>0): about(x) reports RealRange(Open(0),infinity)".to_owned(),
        "type" | "whattype" => "type(1/2, rational) = true; whattype(x+y) = `+`".to_owned(),
        "nops" | "op" => "nops([a,b,c]) = 3; op(2,[a,b,c]) = b".to_owned(),
        "interface" => "interface(displayprecision=4) returns -1".to_owned(),
        "help" | "example" => "help(sqrt) prints the square-root synopsis".to_owned(),
        "gc" => "gc() reports bytes used=0, alloc=0, time=0.000".to_owned(),
        other => format!("{other}: no bundled example; try :help for the calculator summary"),
    }
}
