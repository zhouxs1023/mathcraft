//! Verifies symbolic orthogonal polynomial evaluators.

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
fn chebyshev_t_symbolic() {
    assert_eq!(symbolic("ChebyshevT(0, x)"), "1");
    assert_eq!(symbolic("ChebyshevT(1, x)"), "x");
    assert_eq!(symbolic("ChebyshevT(2, x)"), "2*x^2-1");
    assert_eq!(symbolic("ChebyshevT(3, x)"), "4*x^3-3*x");
}

#[test]
fn chebyshev_u_symbolic() {
    assert_eq!(symbolic("ChebyshevU(0, x)"), "1");
    assert_eq!(symbolic("ChebyshevU(1, x)"), "2*x");
    assert_eq!(symbolic("ChebyshevU(2, x)"), "4*x^2-1");
    assert_eq!(symbolic("ChebyshevU(3, x)"), "8*x^3-4*x");
}

#[test]
fn hermite_h_symbolic() {
    assert_eq!(symbolic("HermiteH(0, x)"), "1");
    assert_eq!(symbolic("HermiteH(1, x)"), "2*x");
    assert_eq!(symbolic("HermiteH(2, x)"), "4*x^2-2");
    assert_eq!(symbolic("HermiteH(3, x)"), "8*x^3-12*x");
}

#[test]
fn laguerre_l_symbolic() {
    assert_eq!(symbolic("LaguerreL(0, x)"), "1");
    assert_eq!(symbolic("LaguerreL(1, x)"), "-x+1");
    assert_eq!(symbolic("LaguerreL(2, x)"), "x^2/2-2*x+1");
    assert_eq!(symbolic("LaguerreL(3, x)"), "-x^3/6+3/2*x^2-3*x+1");
}

#[test]
fn jacobi_p_symbolic() {
    assert_eq!(symbolic("JacobiP(0, a, b, x)"), "1");
    assert_eq!(symbolic("JacobiP(1, 0, 0, x)"), "x");
    assert_eq!(symbolic("JacobiP(2, 0, 0, x)"), "3/2*x^2-1/2");
    assert_eq!(symbolic("JacobiP(1, 1, 0, x)"), "3/2*x+1/2");
    assert!(symbolic("JacobiP(1/2, 0, 0, x)").starts_with("JacobiP("));
    assert!(symbolic("JacobiP(2, a, 0, x)").starts_with("JacobiP("));
}

#[test]
fn gegenbauer_c_symbolic() {
    assert_eq!(symbolic("GegenbauerC(0, lambda, x)"), "1");
    assert_eq!(symbolic("GegenbauerC(1, 1, x)"), "2*x");
    assert_eq!(symbolic("GegenbauerC(2, 1, x)"), "4*x^2-1");
    assert_eq!(symbolic("GegenbauerC(2, 1/2, x)"), "3/2*x^2-1/2");
    assert!(symbolic("GegenbauerC(1/2, 1, x)").starts_with("GegenbauerC("));
    assert!(symbolic("GegenbauerC(2, lambda, x)").starts_with("GegenbauerC("));
}
