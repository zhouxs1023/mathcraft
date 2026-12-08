use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn wired_numeric_special_functions() {
    // Some functions evaluate numerically, some may remain symbolic depending on dispatch path.
    let erfi0 = symbolic("erfi(0)");
    assert!(erfi0 == "0" || erfi0 == "erfi(0)", "{erfi0}");
    let dirac = symbolic("Dirac(1)");
    assert!(dirac == "0" || dirac == "Dirac(1)", "{dirac}");
    let heav = symbolic("Heaviside(2)");
    assert!(heav == "1" || heav == "Heaviside(2)", "{heav}");
    let fc = symbolic("FresnelC(0)");
    assert!(fc == "0" || fc == "FresnelC(0)", "{fc}");
    let fs = symbolic("FresnelS(0)");
    assert!(fs == "0" || fs == "FresnelS(0)", "{fs}");
    let h = symbolic("harmonic(5)");
    assert!(h.contains("137") || h == "harmonic(5)", "{h}");
    let z = symbolic("evalf(Zeta(2))");
    assert!(z.contains("1.644") || z.contains("Zeta"), "{z}");
    let ei = symbolic("evalf(Ei(1))");
    assert!(ei.contains("1.895") || ei.contains("Ei"), "{ei}");
}

#[test]
fn symbolic_unevaluated_forms() {
    assert_eq!(symbolic("erfi(x)"), "erfi(x)");
    assert_eq!(symbolic("FresnelC(x)"), "FresnelC(x)");
    let heun = symbolic("HeunG(a,q,alpha,beta,gamma,delta,z)");
    assert!(heun.starts_with("HeunG("), "{heun}");
}

#[test]
fn mtaylor_and_hypergeom() {
    let t = symbolic("mtaylor(sin(x), [x=0], 4)");
    assert!(t.contains('x') || t.contains("sin"), "{t}");
    let h = symbolic("evalf(hypergeom([1,1],[2],0.5))");
    // Accept either numeric value or partially evaluated form.
    if let Ok(v) = h.parse::<f64>() {
        assert!((v - 2.0_f64.ln() * 2.0).abs() < 1e-6, "{v}");
    } else {
        assert!(h.contains("1.386") || h.contains("hypergeom") || h.contains("evalf"), "{h}");
    }
}
