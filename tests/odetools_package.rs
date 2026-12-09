use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn sym(input: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    render(&evaluate(input, resolve).expect("parses"), 10)
}

#[test]
fn odetest_accepts_valid_ode_solution() {
    assert_eq!(
        sym("odetest(y(x)=_C1*exp(x^2/2), diff(y(x),x)=x*y(x))"),
        "0"
    );
}

#[test]
fn odetest_returns_residual_for_bad_solution() {
    let residual = sym("odetest(y(x)=x, diff(y(x),x)=x*y(x))");
    assert_ne!(residual, "0");
    assert!(residual.contains("x"), "unexpected: {residual}");
}

#[test]
fn pdsolve_and_pdetest_round_trip() {
    let sol = sym("pdsolve(diff(f(x,y),x)=x*y, f(x,y))");
    assert!(sol.contains("_F1"), "unexpected: {sol}");
    let check = sym("pdetest(f(x,y)=x^2*y/2+_F1(y), diff(f(x,y),x)=x*y)");
    assert_eq!(check, "0");
}

#[test]
fn detools_package_qualified_commands() {
    // Qualified package access should resolve.
    let adv = sym("DEtools[odeadvisor](diff(y(x),x)=x*y(x), y(x))");
    assert!(adv.contains("_separable") || adv.contains("_1st_order"), "unexpected: {adv}");

    let sol_check = sym("DEtools[reduceOrder](diff(y(x),x,x)-diff(y(x),x)-2*y(x)=0, y(x)=exp(-x))");
    assert!(sol_check.contains("diff(_v(x), x)"), "unexpected: {sol_check}");
}

#[test]
fn pdetools_package_qualified_commands() {
    let sep = sym("PDEtools[separability](diff(f(x,y),x,x)+diff(f(x,y),y,y), f(x,y))");
    assert_eq!(sep, "0");

    let check = sym("PDEtools[dchange]({x=u}, x^2+1)");
    assert_eq!(check, "u^2+1");
}

#[test]
fn dsolve_still_works() {
    let sol = sym("dsolve(diff(y(x),x)=x, y(x))");
    assert!(sol.contains("x^2/2"), "unexpected: {sol}");
    assert!(sol.contains("_C"), "unexpected: {sol}");
}
