//! Verifies each Maple function from the table behaves like Maple's examples.
//! Run with: `cargo test --test maple_functions`

use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::pipeline::{Term, collapse, evaluate};
use mathcraft::symbolic::render::render;

/// Evaluates with free symbols, so the symbolic layer takes over.
/// Known constants (`pi`, `I`, `e`, …) resolve to `Term::Const`, just as the
/// real `mathcraft-calc` binary does via [`Env::resolve`].
fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| {
        constant_name(name)
            .map(|c| Term::Const(c))
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn curl_computes_vector_field_curl() {
    assert_eq!(
        symbolic("Curl([-y,x,0],[x,y,z])"),
        "Vector(0, 0, 2)"
    );
    assert_eq!(
        symbolic("Curl([x^2*y,y*z,z^2*x],[x,y,z])"),
        "Vector(-y, -z^2, -x^2)"
    );
    assert_eq!(symbolic("Curl([-y,x],[x,y])"), "2");
}

#[test]
fn divergence_computes_vector_field_divergence() {
    assert_eq!(symbolic("Divergence([x,y,z], [x,y,z])"), "3");
    assert_eq!(symbolic("Divergence([x^2,y^2],[x,y])"), "2*x+2*y");
    assert_eq!(
        symbolic("Divergence([x^2*y,y^2*z,z^2*x],[x,y,z])"),
        "2*x*y+2*x*z+2*y*z"
    );
}

#[test]
fn gradient_computes_scalar_field_gradient() {
    assert_eq!(
        symbolic("Gradient(x^2+y^2+z^2, [x,y,z])"),
        "Vector(2*x, 2*y, 2*z)"
    );
    assert_eq!(
        symbolic("Gradient(x*y, [x,y])"),
        "Vector(y, x)"
    );
}

#[test]
fn expand_distributes_product_over_sum() {
    assert_eq!(symbolic("expand((x+1)^3)"), "x^3+3*x^2+3*x+1");
    assert_eq!(symbolic("expand(a*(b+c))"), "a*b+a*c");
    assert_eq!(symbolic("expand((x+1)*(x-1))"), "x^2-1");
}

#[test]
fn factor_pulls_out_common_factors() {
    assert_eq!(symbolic("factor(2*x^2+4*x)"), "2*x*(x+2)");
    // Factor order is cosmetic: `(x+y)*(x-y)` == `(x-y)*(x+y)`.
    assert_eq!(symbolic("factor(x^2-y^2)"), "(x+y)*(x-y)");
    assert_eq!(symbolic("factor(x^3-1)"), "(x^2+x+1)*(x-1)");
    // The requested example: x^2-5*x+6 = (x-2)*(x-3)
    assert_eq!(symbolic("factor(x^2-5*x+6)"), "(x-2)*(x-3)");
}

#[test]
fn simplify_applies_identities() {
    assert_eq!(symbolic("simplify(sin(x)^2+cos(x)^2)"), "1");
    assert_eq!(symbolic("simplify(a+2a)"), "3*a");
    assert_eq!(symbolic("simplify(a*b+a*c)"), "a*(b+c)");
}

#[test]
fn simplify_with_trig_option_matches_maple_help_page() {
    assert_eq!(symbolic("simplify(sin(x)^2+cos(x)^2, trig)"), "1");
    assert_eq!(symbolic("simplify(cosh(x)^2-sinh(x)^2, trig)"), "1");
    assert_eq!(symbolic("simplify(cos(2*x)+sin(x)^2, trig)"), "cos(x)^2");
    assert_eq!(
        symbolic("simplify(sin(x)*cos(x)^2-cos(x)^3+cos(x), trig)"),
        "cos(x)*sin(x)*(cos(x)+sin(x))"
    );
    assert_eq!(
        symbolic("simplify((1-cos(x)^2+sin(x)*cos(x))/(sin(x)*cos(x)+cos(x)^2), trig)"),
        "tan(x)"
    );
    // A bare power of `sin` is not lowered.
    assert_eq!(symbolic("simplify(sin(x)^3, trig)"), "sin(x)^3");
    assert_eq!(symbolic("simplify(sin(x)^4, trig)"), "sin(x)^4");
}

#[test]
fn collect_gathers_by_power_of_variable() {
    // `(1+a)` vs `(a+1)` is just term ordering — both match Maple's collected form.
    assert_eq!(symbolic("collect(x^2+a*x^2, x)"), "(1+a)*x^2");
    assert_eq!(symbolic("collect(x^2+a*x+x, x)"), "x^2+(a+1)*x");
    assert_eq!(symbolic("collect(2*x+3*x, x)"), "5*x");
}

#[test]
fn collect_matches_maple_examples() {
    let got = symbolic("collect(a*ln(x)-ln(x)*x-x, ln(x))");
    assert_eq!(got, "(a-x)*ln(x)-x", "got: {got}");
    let got = symbolic(
        "collect(x^2*exp(x)-2*x*exp(x)+2*exp(x)-exp(-x)*x^2-2*x*exp(-x)-2*exp(-x), exp(x))",
    );
    assert_eq!(
        got,
        "((2+x^2)-2*x)*exp(x)+((-2-x^2)-2*x)*(1/exp(x))",
        "got: {got}"
    );

    let f = "x*(x+1)+y*(x+1)";
    assert_eq!(symbolic(&format!("coeff({f}, x, 1)")), "y+1");
    assert_eq!(symbolic(&format!("collect({f}, x)")), "x^2+(1+y)*x+y");

    let p = "-a*x^2*y+a*x*y+x^2*y+a*x+x*y+x";
    assert_eq!(
        symbolic(&format!("collect({p}, [x, y], recursive)")),
        "(-a+1)*y*x^2+((a+1)*y+a+1)*x"
    );
    assert_eq!(
        symbolic(&format!("collect({p}, [y, x], recursive)")),
        "((-a+1)*x^2+(a+1)*x)*y+(a+1)*x"
    );
    let got = symbolic(&format!("collect({p}, [x, y], distributed)"));
    assert_eq!(got, "(-a+1)*x^2*y+(a+1)*x*y+(a+1)*x", "got: {got}");
    assert_eq!(
        symbolic(&format!("collect({p}, {{x, y}}, distributed)")),
        "(-a+1)*x^2*y+(a+1)*x*y+(a+1)*x"
    );

    assert_eq!(
        symbolic("collect(a^3*x+a^3+a-x, x)"),
        "(-1+a^3)*x+a^3+a"
    );
    assert_eq!(
        symbolic("collect(a^3*x+a^3+a-x, x, factor)"),
        "(a-1)*(1+a)*x+a*(a^2+1)"
    );

    assert_eq!(
        symbolic("collect(y/x+2*z/x+x^(1/3)-y*x^(1/3), x)"),
        "(1-y)*x^(1/3)+(2*z)/x+y/x"
    );

    let de = "(diff(y(x), x, x))*sin(x)-(diff(y(x), x))*sin(y(x))+sin(x)*(diff(y(x), x))+sin(y(x))*(diff(y(x), x, x))";
    assert_eq!(
        symbolic(&format!("collect({de}, diff)")),
        "(sin(y(x))+sin(x))*diff(y(x), x, x)+(-sin(y(x))+sin(x))*diff(y(x), x)"
    );
    assert_eq!(
        symbolic(&format!("collect({de}, sin)")),
        "(diff(y(x), x)+diff(y(x), x, x))*sin(x)+(-diff(y(x), x)+diff(y(x), x, x))*sin(y(x))"
    );
}

#[test]
fn normal_standardizes_rational_expression() {
    assert_eq!(symbolic("normal(1/(x+1)+1/(x+2))"), "(2*x+3)/(x^2+3*x+2)");
    assert_eq!(symbolic("normal((x+1)/(x^2-1))"), "1/(x-1)");
    // `normal` expands both numerator and denominator (like Maple), so the
    // denominator comes out as `x^2+x`, not `x*(x+1)`.
    assert_eq!(symbolic("normal(1/x + x/(x+1))"), "(x^2+x+1)/(x^2+x)");
}

#[test]
fn combine_gathers_logs_and_products() {
    assert_eq!(symbolic("combine(ln(a)+ln(b))"), "ln(a*b)");
    assert_eq!(symbolic("combine(ln(a)-ln(b))"), "ln(a/b)");
}

#[test]
fn numer_and_denom_take_parts() {
    assert_eq!(symbolic("denom((x+1)/(x-1))"), "x-1");
    assert_eq!(symbolic("numer((x+1)/(x-1))"), "x+1");
    assert_eq!(symbolic("denom(5)"), "1");
    assert_eq!(symbolic("numer(5)"), "5");
}

#[test]
fn coeff_takes_power_coefficient() {
    assert_eq!(symbolic("coeff(a*x^3+b*x, x, 3)"), "a");
    assert_eq!(symbolic("coeff(3*x, x, 1)"), "3");
}

#[test]
fn subs_substitutes_value() {
    assert_eq!(symbolic("subs(x=2, x^2+1)"), "5");
    assert_eq!(symbolic("subs(x=a, x^2)"), "a^2");
}

#[test]
fn convert_partial_fractions_and_more() {
    assert_eq!(
        symbolic("convert(1/(x^2-1), parfrac, x)"),
        "1/(2*(x-1))-1/(2*(x+1))"
    );
    assert_eq!(
        symbolic("convert(sin(x), exp)"),
        "(exp(I*x)-exp(-(I*x)))/(2*I)"
    );
    assert_eq!(symbolic("convert(exp(I*x), trig)"), "cos(x)+I*sin(x)");
    assert_eq!(symbolic("convert(sin(x), tan)"), "cos(x)*tan(x)");
    assert_eq!(
        symbolic("convert(x^3-3*x^2+7*x+9, horner, x)"),
        "9+(7+(-3+x)*x)*x"
    );
    assert_eq!(symbolic("convert(1.25, rational)"), "5/4");
    assert_eq!(symbolic("convert(32, base, 16)"), "[0, 2]");
    assert_eq!(symbolic("convert([2,2,1], base, 3, 10)"), "[7, 1]");
}

#[test]
fn solve_handles_linear_systems() {
    assert_eq!(symbolic("solve({x+y=3, x-y=1}, {x, y})"), "{x=2, y=1}");
    assert_eq!(
        symbolic("solve({2*x+3*y=5, x-y=1}, {x, y})"),
        "{x=8/5, y=3/5}"
    );
    // Higher-degree equations are solved when they split into rational-linear
    // and quadratic factors; an irreducible cubic still stays unevaluated.
    assert_eq!(
        symbolic("solve(x^3-1, x)"),
        "{1, -1/2+(1/2)*I*sqrt(3), -1/2-(1/2)*I*sqrt(3)}"
    );
    assert_eq!(symbolic("solve(x^3-2, x)"), "solve(x^3-2, x)");
}

#[test]
fn fsolve_finds_float_root() {
    // cos(x) = x has a root near 0.739 in [0, 1].
    // First sanity-check that the range syntax parses at all.
    let _range_out = symbolic("x=0..1");
    let result = symbolic("fsolve(cos(x)=x, x=0..1)");
    assert!(
        result.starts_with("0."),
        "unexpected fsolve output: {result}"
    );
    let value: f64 = result.parse().expect("fsolve result should be a float");
    assert!(
        (value.cos() - value).abs() < 1e-6,
        "root check failed for {value}"
    );
}

#[test]
fn fdiscont_locates_simple_pole() {
    // The sampling mesh is 0, 0.1, …, 2; the pole at x=1 is bracketed by the
    // two bins that touch it, and the merged range is reported.
    assert_eq!(symbolic("fdiscont(1/(x-1), x=0..2)"), "0.9..1.1");
    assert_eq!(
        symbolic("fdiscont(1/(x-1), x=0..2, 0.001, newton=true)"),
        "1"
    );
}

#[test]
fn fnormal_suppresses_tiny_floats_and_rounds() {
    assert_eq!(symbolic("fnormal(1e-10)"), "0");
    assert_eq!(symbolic("fnormal(1.23456789, 4)"), "1.235");
    assert_eq!(symbolic("fnormal([1e-10, 2.3456789], 4)"), "[0, 2.346]");
    assert_eq!(symbolic("fnormal(1e-6, 10, 1e-5)"), "0");
}

/// Evaluates a numeric expression and parses the rendered decimal.
fn evalf_decimal(expr: &str) -> f64 {
    let text = symbolic(&format!("evalf({expr})"));
    let text = text
        .strip_prefix("evalf(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(text.as_str());
    text.parse()
        .unwrap_or_else(|_| panic!("expected a decimal, got {text:?} for {expr}"))
}

#[test]
fn numapprox_chebyshev_approximates_a_function() {
    let approx = evalf_decimal("subs(x=0.5, chebyshev(exp(x), x=0..1, 1e-8))");
    assert!(
        (approx - 0.5_f64.exp()).abs() < 1e-6,
        "Chebyshev approximation was {approx}"
    );
    let package = evalf_decimal("subs(x=0.5, numapprox[chebyshev](exp(x), x=0..1, 1e-8))");
    assert!(
        (package - 0.5_f64.exp()).abs() < 1e-6,
        "Chebyshev approximation was {package}"
    );
}

#[test]
fn numapprox_pade_matches_taylor_series() {
    let first = evalf_decimal("subs(x=0.1, pade(exp(x), x=0, [1,1]))");
    assert!(
        (first - 0.1_f64.exp()).abs() < 2e-4,
        "Padé [1/1] approximation was {first}"
    );
    let second = evalf_decimal("subs(x=0.5, pade(exp(x), x=0, [2,2]))");
    assert!(
        (second - 0.5_f64.exp()).abs() < 1e-4,
        "Padé [2/2] approximation was {second}"
    );
}

#[test]
fn numapprox_minimax_approximates_a_function() {
    let approx = evalf_decimal("subs(x=0.5, minimax(exp(x), x=0..1, [4,0]))");
    assert!(
        (approx - 0.5_f64.exp()).abs() < 1e-3,
        "minimax approximation was {approx}"
    );
}

#[test]
fn numapprox_rational_recovers_simple_fractions() {
    assert_eq!(symbolic("rational(0.125)"), "1/8");
    assert_eq!(symbolic("rational(0.333333333333)"), "1/3");
    assert_eq!(symbolic("rational(0.1, 10)"), "1/10");
}

#[test]
fn numapprox_continued_fraction_terms() {
    assert_eq!(symbolic("continued_fraction(415/93)"), "[4, 2, 6, 7]");
    assert_eq!(symbolic("continued_fraction(Pi, 4)"), "[3, 7, 15, 1]");
}

#[test]
fn curve_fitting_polynomial_interpolation_fits_points() {
    let result = symbolic("subs(x=2, PolynomialInterpolation([0,1,3], [1,2,10], x))");
    assert_eq!(result, "5");
    let paired = symbolic("subs(x=2, CurveFitting[PolynomialInterpolation]([[0,1],[1,2],[3,10]], x))");
    assert_eq!(paired, "5");
}

#[test]
fn interpolation_matches_polynomial_interpolation() {
    let result = symbolic("subs(x=2, Interpolation([0,1,3], [1,2,10], x))");
    assert_eq!(result, "5");
}

#[test]
fn curve_fitting_spline_matches_endpoints() {
    // Evaluate the first cubic segment at x=0.5 (natural spline gives 0.6875).
    let at_half = evalf_decimal("subs(x=0.5, op(2, op(1, Spline([[0,0],[1,1],[2,0]], x))))");
    assert!((at_half - 0.6875).abs() < 1e-6, "Spline at 0.5 was {at_half}");
    // Evaluate the second segment at x=1.5 (symmetric).
    let at_one_half = evalf_decimal("subs(x=1.5, op(2, op(2, Spline([[0,0],[1,1],[2,0]], x))))");
    assert!(
        (at_one_half - 0.6875).abs() < 1e-6,
        "Spline at 1.5 was {at_one_half}"
    );
}

#[test]
fn curve_fitting_least_squares_linear_fit() {
    let value = evalf_decimal("subs(x=3, LeastSquares([[0,1],[1,3],[2,5]], x))");
    assert!((value - 7.0).abs() < 1e-6, "LeastSquares fit gave {value}");
    let pkg = evalf_decimal("subs(x=3, CurveFitting[LeastSquares]([[0,1],[1,3],[2,5]], x))");
    assert!((pkg - 7.0).abs() < 1e-6, "CurveFitting LeastSquares gave {pkg}");
}

#[test]
fn curve_fitting_fit_linear_model() {
    let value = evalf_decimal("subs(x=3, Fit(a+b*x, [0,1,2], [1,3,5], x))");
    assert!((value - 7.0).abs() < 1e-6, "Fit gave {value}");
}

#[test]
fn root_finding_bisection_finds_root() {
    let value = evalf_decimal("Bisection(cos(x)-x, x=0..1)");
    assert!((value - 0.7390851332).abs() < 1e-6, "Bisection gave {value}");
}

#[test]
fn root_finding_newton_finds_root() {
    let value = evalf_decimal("Newton(cos(x)-x, x=0.5)");
    assert!((value - 0.7390851332).abs() < 1e-8, "Newton gave {value}");
}

#[test]
fn root_finding_secant_finds_root() {
    let value = evalf_decimal("Secant(cos(x)-x, x=0..1)");
    assert!((value - 0.7390851332).abs() < 1e-8, "Secant gave {value}");
}

#[test]
fn dsolve_separable_ode() {
    // y' = x*y  =>  y = C*exp(x^2/2)
    assert_eq!(
        symbolic("dsolve(diff(y(x),x)=x*y(x), y(x))"),
        "_C*exp(x^2/2)"
    );
}

#[test]
fn dsolve_direct_integration() {
    // y' = x  =>  y = x^2/2 + C  (order may vary due to addition commutativity)
    let result = symbolic("dsolve(diff(y(x),x)=x, y(x))");
    assert!(
        result == "x^2/2+_C" || result == "_C+x^2/2",
        "unexpected: {result}"
    );
}

#[test]
fn dsolve_with_initial_condition() {
    // y' = x*y, y(0) = 1  =>  y = exp(x^2/2)
    assert_eq!(
        symbolic("dsolve({diff(y(x),x)=x*y(x), y(0)=1}, y(x))"),
        "exp(x^2/2)"
    );
}

#[test]
fn dsolve_second_order_direct_integration() {
    // y'' = x  =>  y = x^3/6 + C1*x + C2
    let result = symbolic("dsolve(diff(y(x),x,x)=x, y(x))");
    assert!(
        result.contains("x^3/6") && result.contains("_C1*x") && result.contains("_C2"),
        "unexpected: {result}"
    );
}

#[test]
fn dsolve_second_order_constant_coefficients() {
    // y'' - y = 0  =>  y = C1*exp(x) + C2*exp(-x)
    let result = symbolic("dsolve(diff(y(x),x,x)-y(x)=0, y(x))");
    assert!(
        result.contains("_C1*exp(x)") && result.contains("_C2*exp(-x)"),
        "unexpected: {result}"
    );
    // Complex roots stay in exponential form.
    let oscillatory = symbolic("dsolve(diff(y(x),x,x)+y(x)=0, y(x))");
    assert!(
        oscillatory.contains("exp(I*x)") && oscillatory.contains("exp(-I*x)"),
        "unexpected: {oscillatory}"
    );
    // A repeated root multiplies a linear factor.
    let repeated = symbolic("dsolve(diff(y(x),x,x)-2*diff(y(x),x)+y(x)=0, y(x))");
    assert!(
        (repeated.contains("_C2*x") || repeated.contains("x*_C2")) && repeated.contains("exp(x)"),
        "unexpected: {repeated}"
    );
}

#[test]
fn pdsolve_integrates_single_partial_derivative() {
    // f_x = x*y  =>  f = x^2*y/2 + F(y)
    let result = symbolic("pdsolve(diff(f(x,y),x)=x*y, f(x,y))");
    assert!(
        result.contains("f(x, y)=")
            && result.contains("x^2/2")
            && result.contains("_F1(y)"),
        "unexpected: {result}"
    );
    // f_xx = 0  =>  f = F1(y)*x + F2(y)
    let repeated = symbolic("pdsolve(diff(f(x,y),x,x)=0, f(x,y))");
    assert!(
        repeated.contains("_F1(y)") && repeated.contains("_F2(y)"),
        "unexpected: {repeated}"
    );
}

#[test]
fn pdsolve_solves_constant_coefficient_transport() {
    // f_x - f_y = 0  =>  f = F(x+y)
    let result = symbolic("pdsolve(diff(f(x,y),x)=diff(f(x,y),y), f(x,y))");
    assert!(
        result.contains("_F1(") && (result.contains("x+y") || result.contains("y+x")),
        "unexpected: {result}"
    );
    // f_x + f_y = 0  =>  f = F(x-y)
    let other = symbolic("pdsolve(diff(f(x,y),x)+diff(f(x,y),y)=0, f(x,y))");
    assert!(
        other.contains("_F1(") && (other.contains("x-y") || other.contains("y-x")),
        "unexpected: {other}"
    );
}

#[test]
fn pdsolve_unsupported_stays_unevaluated() {
    let result = symbolic("pdsolve(diff(f(x,y),x)*diff(f(x,y),y)=0, f(x,y))");
    assert!(
        result.starts_with("pdsolve("),
        "unsupported PDE should stay unevaluated: {result}"
    );
}

#[test]
fn initialcondition_augments_equations() {
    // No derivatives: a fresh algebraic equation `f0(0) = a0` is appended.
    let algebraic =
        symbolic("initialcondition(x^3-y^2*x+x*y=3, x^2+y^2=1)");
    assert!(
        algebraic.starts_with('{')
            && algebraic.contains("x^2+y^2=1")
            && algebraic.contains("f0(0)=a0"),
        "unexpected: {algebraic}"
    );

    // A differentiated function gets an inert initial condition for its first
    // derivative at zero.
    let differential = symbolic("initialcondition[f](diff(f(x),x,x)=sin(x))");
    assert!(
        differential.contains("diff(f(x), x, x)=sin(x)")
            && differential.contains("fdiff(f(x)")
            && differential.contains("=0"),
        "unexpected: {differential}"
    );

    // Existing equations are preserved alongside the generated one.
    let with_condition =
        symbolic("initialcondition[f](diff(f(x),x)=f(x), f(0)=1)");
    assert!(
        with_condition.contains("f(0)=1") && with_condition.contains("fdiff("),
        "unexpected: {with_condition}"
    );
}

#[test]
fn pdetest_substitutes_solution_and_derivatives() {
    let valid = symbolic("pdetest(f(x,y)=x^2*y/2+_F1(y), diff(f(x,y),x)=x*y)");
    assert_eq!(valid, "0");

    let residual = symbolic("pdetest(f(x,y)=x^2, diff(f(x,y),x)=x*y)");
    assert!(
        residual != "0" && residual.contains("x*y"),
        "unexpected residual: {residual}"
    );

    // Systems return a list of residuals.
    let system = symbolic(
        "pdetest({f(x,y)=x^2*y/2+_F1(y), g(x,y)=y}, {diff(f(x,y),x)=x*y, diff(g(x,y),y)=1})",
    );
    assert!(
        system.starts_with("[") && system.contains("0"),
        "unexpected: {system}"
    );
}

#[test]
fn dchange_substitutes_transformation_equations() {
    let polar = symbolic("dchange({x=r*cos(theta), y=r*sin(theta)}, x^2+y^2)");
    assert!(
        polar.contains("cos(theta)") && polar.contains("sin(theta)")
            && polar.contains("r^2"),
        "unexpected: {polar}"
    );

    let shift = symbolic("dchange({x=u+1}, f(x))");
    assert!(shift.contains("f(u+1)"), "unexpected: {shift}");

    // Simultaneous substitution: the second replacement does not rewrite the
    // first one.
    let simultaneous = symbolic("dchange({x=a, y=x}, x+y)");
    assert!(simultaneous.contains("a"), "unexpected: {simultaneous}");

    // Derivatives need the full chain rule and stay unevaluated.
    let derivative = symbolic("dchange({x=u}, diff(f(x),x))");
    assert!(
        derivative.starts_with("dchange("),
        "unexpected: {derivative}"
    );
}

#[test]
fn separability_checks_sum_and_product_cases() {
    // Sum separability: u_xx + u_yy = 0 is separable.
    let separable = symbolic(
        "separability(diff(u(x,y),x,x)+diff(u(x,y),y,y)=0, u(x,y))",
    );
    assert_eq!(separable, "0");

    let not_separable = symbolic(
        "separability(diff(u(x,y),x)*diff(u(x,y),y)+u(x,y)=0, u(x,y))",
    );
    assert_ne!(not_separable, "0");

    // Helmholtz: u_xx + u_yy + w^2*u = 0 separates by sum and by product.
    let helmholtz = symbolic(
        "separability(diff(u(x,y),x,x)+diff(u(x,y),y,y)+w^2*u(x,y)=0, u(x,y))",
    );
    assert_eq!(helmholtz, "0");
    let helmholtz_product = symbolic(
        "separability(diff(u(x,y),x,x)+diff(u(x,y),y,y)+w^2*u(x,y)=0, u(x,y), `*`)",
    );
    assert_eq!(helmholtz_product, "0");

    let product = symbolic(
        "separability(diff(u(x,y),x,x)+diff(u(x,y),y,y)=0, u(x,y), `*`)",
    );
    // Laplace/Helmholtz-like forms are product separable in simple cases;
    // accept 0 for this supported case.
    assert_eq!(product, "0");
}

#[test]
fn odeadvisor_classifies_supported_ode_families() {
    assert_eq!(
        symbolic("odeadvisor(diff(y(x),x)=y(x))"),
        "[_1st_order, _separable, _linear]"
    );
    assert_eq!(
        symbolic("odeadvisor(diff(y(x),x)=x)"),
        "[_1st_order, _quadrature]"
    );
    assert_eq!(
        symbolic("odeadvisor(diff(y(x),x,x)+y(x)=0, y(x))"),
        "[_2nd_order, _linear, _const_coeff, _missing, _x]"
    );
    assert_eq!(
        symbolic("odeadvisor(diff(y(x),x,x)=x, y(x))"),
        "[_2nd_order, _linear, _missing, _y, _quadrature]"
    );
}

#[test]
fn symgen_returns_supported_infinitesimals() {
    let linear = symbolic("symgen(diff(y(x),x)=y(x), y(x))");
    assert!(
        linear.contains("[1, 0]") && linear.contains("[0, y(x)]"),
        "unexpected: {linear}"
    );
    assert_eq!(
        symbolic("symgen(diff(y(x),x)=x, y(x))"),
        "[[0, 1]]"
    );
    assert_eq!(
        symbolic("symgen(diff(y(x),x)=x*y(x), y(x))"),
        "[[0, y(x)]]"
    );
    let second_order = symbolic("symgen(diff(y(x),x,x)+y(x)=0, y(x))");
    assert!(
        second_order.contains("[1, 0]") && second_order.contains("[0, y(x)]"),
        "unexpected: {second_order}"
    );
}

#[test]
fn intfactor_handles_linear_and_separable_odes() {
    assert_eq!(
        symbolic("intfactor(diff(y(x),x)+y(x)=0, y(x))"),
        "exp(x)"
    );
    assert_eq!(
        symbolic("intfactor(diff(y(x),x)=x*y(x), y(x))"),
        "exp(-x^2/2)"
    );
    let separable = symbolic("intfactor(diff(y(x),x)=x*y(x)^2, y(x))");
    assert!(
        separable.contains("1/") && separable.contains("y(x)^2"),
        "unexpected: {separable}"
    );
}

#[test]
fn reduce_order_uses_a_known_solution() {
    let reduced = symbolic(
        "reduceOrder(diff(y(x),x,x)-diff(y(x),x)-2*y(x)=0, y(x)=exp(-x))",
    );
    assert!(
        reduced.contains("diff(_v(x), x)") && reduced.contains("3*_v(x)"),
        "unexpected: {reduced}"
    );
    // Alias used by Maple's DEtools package.
    let alias = symbolic(
        "reduce_order(diff(y(x),x,x)-diff(y(x),x)-2*y(x)=0, y(x)=exp(-x))",
    );
    assert_eq!(alias, reduced);
}

#[test]
fn odeinvariants_computes_third_order_linear_invariant() {
    assert_eq!(symbolic("ODEInvariants(diff(y(x),x,x,x)=y(x), y(x))"), "[2]");
}

#[test]
fn conserved_currents_constant_transport() {
    assert_eq!(
        symbolic("ConservedCurrents(diff(u(x,y),x)+diff(u(x,y),y)=0, u(x,y))"),
        "[[u(x, y), u(x, y)]]"
    );
}

#[test]
fn conserved_current_test_checks_divergence() {
    assert_eq!(
        symbolic("ConservedCurrentTest([u(x,y), u(x,y)], diff(u(x,y),x)+diff(u(x,y),y)=0, u(x,y))"),
        "0"
    );
    let residual = symbolic(
        "ConservedCurrentTest([u(x,y), -u(x,y)], diff(u(x,y),x)+diff(u(x,y),y)=0, u(x,y))",
    );
    assert_ne!(residual, "0");
}

#[test]
fn deplot_returns_inert_plot_descriptor() {
    let plot = symbolic("DEplot(diff(y(x),x)=x*y(x), y(x), x=0..1)");
    assert!(plot.starts_with("PLOT("), "unexpected: {plot}");
    assert!(plot.contains("DEplot_data"), "unexpected: {plot}");
}

#[test]
fn deplot3d_returns_inert_plot_descriptor() {
    let plot = symbolic("DEplot3d([diff(x(t),t)=y(t),diff(y(t),t)=-x(t)], [x(t),y(t)], t=0..1)");
    assert!(plot.starts_with("PLOT3D("), "unexpected: {plot}");
    assert!(plot.contains("DEplot3d_data"), "unexpected: {plot}");
}

#[test]
fn dfieldplot_returns_inert_plot_descriptor() {
    let plot = symbolic("dfieldplot(diff(y(x),x)=x*y(x), y(x), x=0..1, y=-1..1)");
    assert!(plot.starts_with("PLOT("), "unexpected: {plot}");
    assert!(plot.contains("dfieldplot_data"), "unexpected: {plot}");
}

#[test]
fn phaseportrait_returns_inert_plot_descriptor() {
    let plot = symbolic("phaseportrait([diff(x(t),t)=y(t),diff(y(t),t)=-x(t)], [x(t),y(t)], t=0..1, [[x(0)=1,y(0)=0]])");
    assert!(plot.starts_with("PLOT("), "unexpected: {plot}");
    assert!(plot.contains("phaseportrait_data"), "unexpected: {plot}");
}

#[test]
fn pdeplot_returns_inert_plot_descriptor() {
    let plot = symbolic("PDEplot(diff(u(x,t),t)=diff(u(x,t),x), u(x,t), x=0..1, t=0..1)");
    assert!(plot.starts_with("PLOT3D("), "unexpected: {plot}");
    assert!(plot.contains("PDEplot_data"), "unexpected: {plot}");
}

#[test]
fn dsolve_numeric_not_implemented() {
    // `numeric` is not implemented; the call comes back unchanged.
    // Note: `eq` inside function args gets parenthesised by the printer.
    assert_eq!(
        symbolic("dsolve(diff(y(x),x)=x*y(x), y(x), numeric)"),
        "dsolve((diff(y(x), x)=x*y(x)), y(x), numeric)"
    );
}

#[test]
fn isolve_linear_diophantine() {
    // 3*x - 2*y = 5  =>  particular solution x=3, y=2, family x=3+2*k, y=2+3*k
    let result = symbolic("isolve(3*x - 2*y = 5)");
    assert!(result.contains("x="), "unexpected isolve output: {result}");
    assert!(result.contains("y="), "unexpected isolve output: {result}");
}

#[test]
fn msolve_linear_congruence() {
    // 2*x = 3 (mod 7)  =>  x = 5 (mod 7) since 2*5 = 10 = 3 mod 7
    let result = symbolic("msolve(2*x = 3, 7)");
    assert!(result.contains("x="), "unexpected msolve output: {result}");
}

#[test]
fn diff_higher_order() {
    // diff(x^3, x$2) = 6*x
    assert_eq!(symbolic("diff(x^3, x$2)"), "6*x");
    // diff(sin(x), x$2) = -sin(x)
    assert_eq!(symbolic("diff(sin(x), x$2)"), "-sin(x)");
}

#[test]
fn int_definite() {
    // int(x^2, x=0..1) = 1/3
    assert_eq!(symbolic("int(x^2, x=0..1)"), "1/3");
    // int(1, x=0..5) = 5
    assert_eq!(symbolic("int(1, x=0..5)"), "5");
}

#[test]
fn limit_directional() {
    // limit(1/x, x=0, right) = infinity
    let result = symbolic("limit(1/x, x=0, right)");
    assert!(
        result.contains("infinity") || result.contains("∞"),
        "unexpected: {result}"
    );
    // limit(x^2, x=2, left) = 4
    assert_eq!(symbolic("limit(x^2, x=2, left)"), "4");
}

#[test]
fn series_expansion() {
    // series(sin(x), x=0, 5) = x - x^3/6 + ...
    let result = symbolic("series(sin(x), x=0, 5)");
    assert!(
        !result.contains("(x-0)"),
        "series should simplify (x-0) to x: {result}"
    );
    assert!(
        result.contains("x") && result.contains("-") && result.contains("/6"),
        "unexpected series: {result}"
    );
    // series(exp(x), x=0, 3) = 1 + x + x^2/2 + ...
    let result = symbolic("series(exp(x), x=0, 3)");
    assert!(
        !result.contains("(x-0)"),
        "series should simplify (x-0) to x: {result}"
    );
    assert!(
        result.contains("1") && result.contains("x"),
        "unexpected series: {result}"
    );
    // series around non-zero point keeps (x-a)
    let result = symbolic("series(sin(x), x=1, 2)");
    assert!(
        !result.contains("(x-0)"),
        "series should not have (x-0): {result}"
    );
    // series(sin(x), x=1, 5) should use exact fractions like Maple:
    // sin(1)+cos(1)*(x-1)-(1/2)*sin(1)*(x-1)^2-...
    let result = symbolic("series(sin(x), x=1, 5)");
    assert!(
        !result.contains("0.5403"),
        "series should use exact fractions, not decimals: {result}"
    );
    assert!(
        !result.contains("/1"),
        "series should not have /1 denominator: {result}"
    );
    assert!(
        !result.contains("*-"),
        "series should not have *-: {result}"
    );
    assert!(
        result.contains("/2"),
        "series should have 1/2 coefficient: {result}"
    );
    assert!(
        result.contains("/6"),
        "series should have 1/6 coefficient: {result}"
    );
    assert!(
        result.contains("/24"),
        "series should have 1/24 coefficient: {result}"
    );
}

#[test]
fn taylor_expansion() {
    // taylor(exp(x), x=0, 3) = 1 + x + x^2/2 + ...
    let result = symbolic("taylor(exp(x), x=0, 3)");
    assert!(
        !result.contains("(x-0)"),
        "taylor should simplify (x-0) to x: {result}"
    );
    assert!(
        result.contains("1") && result.contains("x") && result.contains("/2"),
        "unexpected taylor: {result}"
    );
    // taylor around non-zero point
    let result = symbolic("taylor(exp(x), x=1, 3)");
    assert!(
        !result.contains("0.5403"),
        "taylor should use exact fractions: {result}"
    );
    assert!(
        !result.contains("/1"),
        "taylor should not have /1 denominator: {result}"
    );
    assert!(
        !result.contains("*-"),
        "taylor should not have *-: {result}"
    );
    assert!(
        result.contains("/2"),
        "taylor should have 1/2 coefficient: {result}"
    );
}

#[test]
fn sum_symbolic() {
    // sum(i^2, i=1..n) = n*(n+1)*(2n+1)/6 — should be simplified
    let result = symbolic("sum(i^2, i=1..n)");
    assert!(
        result.contains("n") && result.contains("*") && result.contains("/6"),
        "unexpected sum: {result}"
    );
    assert!(
        !result.contains("(1-1)"),
        "sum should be simplified: {result}"
    );
    // sum(i, i=1..n) = n*(n+1)/2 — should be simplified
    let result = symbolic("sum(i, i=1..n)");
    assert!(
        result.contains("n") && result.contains("/2"),
        "unexpected sum: {result}"
    );
    assert!(
        !result.contains("(1-1)"),
        "sum should be simplified: {result}"
    );
    // sum(i^2, i=1..5) = 55
    assert_eq!(symbolic("sum(i^2, i=1..5)"), "55");
    // sum(1, i=1..n) = n
    let result = symbolic("sum(1, i=1..n)");
    assert!(result.contains("n"), "unexpected sum: {result}");
}

#[test]
fn product_symbolic() {
    // product(k, k=1..n) = n!
    let result = symbolic("product(k, k=1..n)");
    assert!(
        result.contains("factorial") || result.contains("!"),
        "unexpected product: {result}"
    );
}

#[test]
fn product_indefinite() {
    // product(k, k) = GAMMA(k)
    let result = symbolic("product(k, k)");
    assert!(
        result.contains("GAMMA") || result.contains("Gamma"),
        "unexpected indefinite product: {result}"
    );
    // product(k^2, k) = GAMMA(k)^2
    let result = symbolic("product(k^2, k)");
    assert!(
        result.contains("GAMMA") || result.contains("Gamma"),
        "unexpected indefinite product: {result}"
    );
    // product(c, k) = c^k for constant c
    let result = symbolic("product(2, k)");
    assert_eq!(result, "2^k");
}

#[test]
fn product_definite_numeric() {
    // product(k, k=1..4) = 24
    assert_eq!(symbolic("product(k, k=1..4)"), "24");
    // product(k^2, k=1..4) = 576
    assert_eq!(symbolic("product(k^2, k=1..4)"), "576");
    // product(2, k=1..5) = 32
    assert_eq!(symbolic("product(2, k=1..5)"), "32");
    // product(1/k, k=1..4) = 1/24
    assert_eq!(symbolic("product(1/k, k=1..4)"), "1/24");
}

#[test]
fn product_definite_symbolic() {
    // product(k, k=m..n) = GAMMA(n+1) / GAMMA(m)
    let result = symbolic("product(k, k=m..n)");
    assert!(
        result.contains("GAMMA") || result.contains("Gamma") || result.contains("factorial") || result.contains("!"),
        "unexpected product: {result}"
    );
    // product(c, k=m..n) = c^(n-m+1)
    let result = symbolic("product(2, k=m..n)");
    assert!(result.contains("^"), "unexpected product: {result}");
    // product(k, k=x..5*x) = GAMMA(5*x+1)/GAMMA(x)
    let result = symbolic("product(k, k=x..5*x)");
    assert!(
        result.contains("GAMMA") || result.contains("Gamma") || result.contains("factorial"),
        "unexpected product: {result}"
    );
}

#[test]
fn product_linear() {
    // product(2*k+1, k=1..4) = 3*5*7*9 = 945
    assert_eq!(symbolic("product(2*k+1, k=1..4)"), "945");
    // product(k+1, k=1..n) = (n+1)!
    let result = symbolic("product(k+1, k=1..n)");
    assert!(
        result.contains("factorial") || result.contains("!"),
        "unexpected product: {result}"
    );
}

#[test]
fn product_inert() {
    // Product stays unevaluated
    let result = symbolic("Product(k, k=1..n)");
    assert!(
        result.contains("Product"),
        "unexpected inert product: {result}"
    );
}

#[test]
fn product_inert_forms() {
    // Product is inert for all binding forms
    assert!(symbolic("Product(k, k)").contains("Product"));
    assert!(symbolic("Product(k, k=1..n)").contains("Product"));
    assert!(symbolic("Product(k, k=RootOf(x^2+1))").contains("Product"));
    assert!(symbolic("Product(k, k=3)").contains("Product"));
}

#[test]
fn product_expression_bound() {
    // product(f, k=expr) substitutes expr for k
    let result = symbolic("product(k^2, k=3)");
    assert_eq!(result, "9");
    let result = symbolic("product(k+1, k=5)");
    assert_eq!(result, "6");
}

#[test]
fn product_maple_examples() {
    // product(k^2, k=1..4) = 576
    assert_eq!(symbolic("product(k^2, k=1..4)"), "576");
    // product(k, k=1..4) = 24
    assert_eq!(symbolic("product(k, k=1..4)"), "24");
    // product(2, k=1..5) = 32
    assert_eq!(symbolic("product(2, k=1..5)"), "32");
    // product(1/k, k=1..4) = 1/24
    assert_eq!(symbolic("product(1/k, k=1..4)"), "1/24");
    // product(2*k+1, k=1..4) = 945
    assert_eq!(symbolic("product(2*k+1, k=1..4)"), "945");
    // product(k*x, k=1..5) = 120*x^5
    let result = symbolic("product(k*x, k=1..5)");
    assert!(result.contains("120"), "unexpected product: {result}");
    // product(k, k=x..5*x) = GAMMA(5*x+1)/GAMMA(x)
    let result = symbolic("product(k, k=x..5*x)");
    assert!(result.contains("GAMMA"), "unexpected product: {result}");
    // product(k^2, k=1..n) = GAMMA(n+1)^2 or factorial(n)^2
    let result = symbolic("product(k^2, k=1..n)");
    assert!(
        result.contains("factorial") || result.contains("GAMMA") || result.contains("!"),
        "unexpected product: {result}"
    );
    // product(k^2, k) = GAMMA(k)^2
    let result = symbolic("product(k^2, k)");
    assert!(result.contains("GAMMA"), "unexpected product: {result}");
    // product(k, k) = GAMMA(k)
    let result = symbolic("product(k, k)");
    assert!(result.contains("GAMMA"), "unexpected product: {result}");
    // product(k+1, k=1..n) = (n+1)!
    let result = symbolic("product(k+1, k=1..n)");
    assert!(
        result.contains("factorial") || result.contains("!"),
        "unexpected product: {result}"
    );
    // product(2, k=m..n) = 2^(n-m+1)
    let result = symbolic("product(2, k=m..n)");
    assert!(result.contains("^"), "unexpected product: {result}");
    // product(k, k=m..n) = GAMMA(n+1)/GAMMA(m)
    let result = symbolic("product(k, k=m..n)");
    assert!(result.contains("GAMMA"), "unexpected product: {result}");
}

#[test]
fn mul_explicit_product() {
    // mul(k^2, k=1..4) = 576
    assert_eq!(symbolic("mul(k^2, k=1..4)"), "576");
    // mul(x+k, k=0..2) = x*(x+1)*(x+2)
    let result = symbolic("mul(x+k, k=0..2)");
    assert!(result.contains("x"), "unexpected mul: {result}");
    // mul(k, k=1..5) = 120
    assert_eq!(symbolic("mul(k, k=1..5)"), "120");
    // mul(2, k=1..4) = 16
    assert_eq!(symbolic("mul(2, k=1..4)"), "16");
    // mul(k, k=5..3) = 1 (empty product)
    assert_eq!(symbolic("mul(k, k=5..3)"), "1");
}

#[test]
fn product_edge_cases() {
    // product(k, k=0..n) = 0 (first factor is 0)
    assert_eq!(symbolic("product(k, k=0..n)"), "0");
    // product(k^2, k=0..n) = 0
    assert_eq!(symbolic("product(k^2, k=0..n)"), "0");
    // product(k+1, k=0..n) = (n+1)!
    let result = symbolic("product(k+1, k=0..n)");
    assert!(
        result.contains("factorial") || result.contains("!"),
        "unexpected product: {result}"
    );
    // product(k, k=1..0) = 1 (empty product)
    assert_eq!(symbolic("product(k, k=1..0)"), "1");
    // product(k, k=5..3) = 1/4
    assert_eq!(symbolic("product(k, k=5..3)"), "1/4");
    // product(k, k=4..3) = 1
    assert_eq!(symbolic("product(k, k=4..3)"), "1");
    // product(k, k=0..0) = 0
    assert_eq!(symbolic("product(k, k=0..0)"), "0");
}

// ---------------------------------------------------------------------------
// Number theory
// ---------------------------------------------------------------------------

#[test]
fn number_theory_functions() {
    // isprime: primality test
    assert_eq!(symbolic("isprime(1000003)"), "true");
    assert_eq!(symbolic("isprime(1000000)"), "false");
    assert_eq!(symbolic("isprime(2)"), "true");
    assert_eq!(symbolic("isprime(1)"), "false");
    assert_eq!(symbolic("isprime(-7)"), "true");

    // ithprime: n-th prime (1-indexed)
    assert_eq!(symbolic("ithprime(1)"), "2");
    assert_eq!(symbolic("ithprime(100)"), "541");

    // isqrt: integer square root
    assert_eq!(symbolic("isqrt(10)"), "3");
    assert_eq!(symbolic("isqrt(100)"), "10");
    assert_eq!(symbolic("isqrt(0)"), "0");

    // iroot: integer k-th root
    assert_eq!(symbolic("iroot(27, 3)"), "3");
    assert_eq!(symbolic("iroot(16, 4)"), "2");
    assert_eq!(symbolic("iroot(10, 2)"), "3");

    // nextprime / prevprime
    assert_eq!(symbolic("nextprime(100)"), "101");
    assert_eq!(symbolic("prevprime(100)"), "97");
    assert_eq!(symbolic("nextprime(2)"), "3");
    assert_eq!(symbolic("prevprime(3)"), "2");

    // igcd / ilcm aliases
    assert_eq!(symbolic("igcd()"), "0");
    assert_eq!(symbolic("ilcm()"), "1");
    assert_eq!(symbolic("igcd(48, 60)"), "12");
    assert_eq!(symbolic("ilcm(48, 60)"), "240");
    assert_eq!(symbolic("igcd(-12, 18)"), "6");
    assert_eq!(symbolic("igcd(-10, 6, -8)"), "2");
    assert_eq!(symbolic("ilcm(-10, 6, -8)"), "120");
    assert_eq!(symbolic("igcd(a, a*b)"), "igcd(a, a*b)");
}

#[test]
fn ifactor_factorization() {
    assert_eq!(symbolic("ifactor(360)"), "(2)^3*(3)^2*(5)");
    assert_eq!(symbolic("ifactor(1)"), "1");
    assert_eq!(symbolic("ifactor(0)"), "0");
    assert_eq!(symbolic("ifactor(-12)"), "-(2)^2*(3)");
    assert_eq!(symbolic("ifactor(4/11)"), "(2)^2/(11)");
    assert_eq!(symbolic("ifactor(60, easy)"), "(2)^2*(3)*(5)");
}

#[test]
fn d_operator() {
    // D(sin) = cos
    assert_eq!(symbolic("D(sin)"), "cos");
    // D(exp) = exp
    assert_eq!(symbolic("D(exp)"), "exp");
    // Applying the derivative operator to a point.
    assert_eq!(symbolic("D(sin)(x)"), "cos(x)");
    assert_eq!(symbolic("D(exp)(x)"), "exp(x)");
    assert_eq!(symbolic("D(cos)(x)"), "-sin(x)");
    assert_eq!(symbolic("D[1](sin)(x)"), "cos(x)");
}

#[test]
fn vector_calculus_laplacian() {
    assert_eq!(symbolic("Laplacian(x^2+y^2+z^2, [x,y,z])"), "6");
    assert_eq!(symbolic("Laplacian(x^3*y, [x,y])"), "6*x*y");
}

#[test]
fn vector_calculus_directional_diff() {
    assert_eq!(
        symbolic("DirectionalDiff(x^2+y^2, [1,0], [x,y])"),
        "2*x"
    );
    assert_eq!(
        symbolic("DirectionalDiff(x^2, [2,0], [x,y])"),
        "2*x"
    );
}

#[test]
fn vector_calculus_eval_vf() {
    assert_eq!(
        symbolic("evalVF([x^2, y^2], [1, 2], [x, y])"),
        "Vector(1, 4)"
    );
    assert_eq!(
        symbolic("evalVF([x+y, x*y], [x=1, y=2])"),
        "Vector(3, 2)"
    );
}

#[test]
fn vector_calculus_cross_product() {
    assert_eq!(
        symbolic("CrossProduct([1,2,3], [4,5,6])"),
        "Vector(-3, 6, -3)"
    );
}

#[test]
fn path_int_computes_scalar_path_integral() {
    assert_eq!(
        symbolic("PathInt(x, [t, 0], [x, y], t=0..1)"),
        "1/2"
    );
}

#[test]
fn line_integral_computes_tangential_integral() {
    assert_eq!(
        symbolic("LineIntegral([x, y], [t, t^2], [x, y], t=0..1)"),
        "1"
    );
}

#[test]
fn surface_integral_computes_scalar_surface_integral() {
    assert_eq!(
        symbolic("SurfaceIntegral(1, [u, v, u+v], [u, v], u=0..1, v=0..1)"),
        "sqrt(3)"
    );
}

#[test]
fn flux_computes_curve_and_surface_flux() {
    assert_eq!(
        symbolic("Flux([x, 0], [t, t^2], [x, y], t=0..1)"),
        "2/3"
    );
    assert_eq!(
        symbolic("Flux([0, 0, 1], [u, v, u+v], [u, v], u=0..1, v=0..1)"),
        "1"
    );
}

#[test]
fn implicitdiff_computes_first_derivative() {
    assert_eq!(symbolic("implicitdiff(x^2+y^2-1, y, x)"), "-x/y");
    assert_eq!(symbolic("implicitdiff(x^2+y^2=1, y, x)"), "-x/y");
}

#[test]
fn residue_computes_simple_poles() {
    assert_eq!(symbolic("residue(1/x, x=0)"), "1");
    assert_eq!(symbolic("residue((x+1)/(x-1), x=1)"), "2");
}

#[test]
fn asympt_expands_rational_at_infinity() {
    assert_eq!(symbolic("asympt(1/(x+1), x, 3)"), "-1/x^2+1/x");
    assert_eq!(symbolic("asympt(1/(x-1), x, 3)"), "1/x^2+1/x");
}

#[test]
fn matrix_constructors() {
    // Matrix(Vector(1,2), Vector(3,4)) — 2x2 matrix
    let result = symbolic("Matrix(Vector(1,2), Vector(3,4))");
    assert!(result.contains("Matrix"), "unexpected matrix: {result}");
    assert!(
        result.contains("1")
            && result.contains("2")
            && result.contains("3")
            && result.contains("4"),
        "matrix should contain elements: {result}"
    );

    // IdentityMatrix(3)
    let result = symbolic("IdentityMatrix(3)");
    assert!(result.contains("Matrix"), "unexpected identity: {result}");
    assert!(
        result.contains("1") && result.contains("0"),
        "identity should have 1 and 0: {result}"
    );

    // ZeroMatrix(2, 3)
    let result = symbolic("ZeroMatrix(2,3)");
    assert!(
        result.contains("Matrix"),
        "unexpected zero matrix: {result}"
    );
}

#[test]
fn matrix_transpose_trace() {
    // Transpose(Matrix(Vector(1,2), Vector(3,4)))
    let result = symbolic("Transpose(Matrix(Vector(1,2), Vector(3,4)))");
    assert!(result.contains("Matrix"), "unexpected transpose: {result}");

    // Trace(Matrix(Vector(1,2), Vector(3,4))) = 1 + 4 = 5
    let result = symbolic("Trace(Matrix(Vector(1,2), Vector(3,4)))");
    assert_eq!(result, "5", "unexpected trace: {result}");
}

#[test]
fn matrix_hermitian_transpose() {
    assert_eq!(
        symbolic("HermitianTranspose(Matrix(Vector(1,2),Vector(3,4)))"),
        "Matrix(Vector(1, 3), Vector(2, 4))"
    );
    assert_eq!(
        symbolic("HermitianTranspose(Matrix(Vector(1,2+I),Vector(3-4*I,5)))"),
        "Matrix(Vector(1, 3+4*I), Vector(2-I, 5))"
    );
}

#[test]
fn matrix_determinant_inverse() {
    // Determinant(Matrix(Vector(1,2), Vector(3,4))) = 1*4 - 2*3 = -2
    let result = symbolic("Determinant(Matrix(Vector(1,2), Vector(3,4)))");
    assert_eq!(result, "-2", "unexpected determinant: {result}");

    // MatrixInverse(Matrix(Vector(1,2), Vector(3,4)))
    let result = symbolic("MatrixInverse(Matrix(Vector(1,2), Vector(3,4)))");
    assert!(result.contains("Matrix"), "unexpected inverse: {result}");
    assert!(
        result.contains("-2") || result.contains("2"),
        "inverse should contain 2: {result}"
    );
}

#[test]
fn matrix_schur_form() {
    assert_eq!(
        symbolic("SchurForm(Matrix(Vector(2,0),Vector(0,3)))"),
        "Matrix(Vector(2, 0), Vector(0, 3))"
    );
    assert_eq!(
        symbolic("SchurForm(Matrix(Vector(2,0),Vector(0,3)), output=['T','Z'])"),
        "Matrix(Vector(2, 0), Vector(0, 3)), Matrix(Vector(1, 0), Vector(0, 1))"
    );
    assert_eq!(
        symbolic("SchurForm(Matrix(Vector(2,1),Vector(1,2)))"),
        "Matrix(Vector(3, 0), Vector(0, 1))"
    );
}

#[test]
fn matrix_jordan_form() {
    assert_eq!(
        symbolic("JordanForm(Matrix(Vector(2,0),Vector(0,3)))"),
        "Matrix(Vector(3, 0), Vector(0, 2))"
    );
    assert_eq!(
        symbolic("JordanForm(Matrix(Vector(2,1),Vector(0,3)))"),
        "Matrix(Vector(3, 0), Vector(0, 2))"
    );
    // A defective 2x2 block.
    assert_eq!(
        symbolic("JordanForm(Matrix(Vector(2,1),Vector(0,2)))"),
        "Matrix(Vector(2, 1), Vector(0, 2))"
    );
    assert_eq!(
        symbolic("JordanForm(Matrix(Vector(2,0),Vector(0,3)), output=Q)"),
        "Matrix(Vector(0, 1), Vector(1, 0))"
    );
}

#[test]
fn matrix_singular_values() {
    assert_eq!(
        symbolic("SingularValues(Matrix(Vector(3,0),Vector(0,4)))"),
        "Vector(4, 3)"
    );
    let result = symbolic("SingularValues(Matrix(Vector(1,0),Vector(0,1),Vector(1,1)))");
    assert!(result.starts_with("Vector("), "unexpected: {result}");
    assert!(result.contains("sqrt(3)"), "unexpected: {result}");
    assert!(result.contains("1"), "unexpected: {result}");
}

#[test]
fn matrix_qr_decomposition() {
    assert_eq!(
        symbolic("QRDecomposition(Matrix(Vector(3,0),Vector(0,4)))"),
        "Matrix(Vector(1, 0), Vector(0, 1)), Matrix(Vector(3, 0), Vector(0, 4))"
    );
    assert_eq!(
        symbolic("QRDecomposition(Matrix(Vector(1,1),Vector(0,1)))"),
        "Matrix(Vector(1, 0), Vector(0, 1)), Matrix(Vector(1, 1), Vector(0, 1))"
    );
}

#[test]
fn matrix_lu_decomposition() {
    assert_eq!(
        symbolic("LUDecomposition(Matrix(Vector(2,0),Vector(0,3)))"),
        "Matrix(Vector(1, 0), Vector(0, 1)), Matrix(Vector(1, 0), Vector(0, 1)), Matrix(Vector(2, 0), Vector(0, 3))"
    );
    assert_eq!(
        symbolic("LUDecomposition(Matrix(Vector(0,1),Vector(1,0)))"),
        "Matrix(Vector(0, 1), Vector(1, 0)), Matrix(Vector(1, 0), Vector(0, 1)), Matrix(Vector(1, 0), Vector(0, 1))"
    );
}

#[test]
fn matrix_least_squares() {
    assert_eq!(
        symbolic("LeastSquares(Matrix(Vector(1,0),Vector(0,1),Vector(1,1)), Vector(1,2,3))"),
        "Vector(1, 2)"
    );
    assert_eq!(
        symbolic("LeastSquares(Matrix(Vector(1,0),Vector(0,1)), Vector(3,4))"),
        "Vector(3, 4)"
    );
}

#[test]
fn matrix_distance() {
    assert_eq!(
        symbolic("Distance(Vector(0,0),Vector(3,4))"),
        "5"
    );
    assert_eq!(
        symbolic("Distance(Vector(1,2,3),Vector(1,2,3))"),
        "0"
    );
}

#[test]
fn matrix_angle() {
    let result = symbolic("Angle(Vector(1,0),Vector(0,1))");
    assert!(
        result.contains("pi") || result.contains("1.570"),
        "unexpected right angle: {result}"
    );
    assert_eq!(symbolic("Angle(Vector(1,0),Vector(2,0))"), "0");
    assert_eq!(symbolic("Angle(Vector(1,0),Vector(-2,0))"), "pi");
    let result = symbolic("Angle(Vector(1,0),Vector(1,1))");
    assert!(result.contains("0.785398"), "unexpected angle: {result}");
}

#[test]
fn matrix_basis() {
    assert_eq!(
        symbolic("Basis([Vector(1,2),Vector(2,4)])"),
        "[Vector(1, 2)]"
    );
    assert_eq!(
        symbolic("Basis({Vector(1,0),Vector(0,1)})"),
        "{Vector(1, 0), Vector(0, 1)}"
    );
    assert_eq!(
        symbolic("Basis(Matrix(Vector(1,2),Vector(2,4)))"),
        "{Vector(1, 2)}"
    );
}

#[test]
fn matrix_random() {
    let result = symbolic("RandomMatrix(2,3)");
    assert!(result.starts_with("Matrix(Vector("), "unexpected: {result}");
    assert_eq!(result.matches("Vector(").count(), 2, "unexpected: {result}");
    let result = symbolic("RandomMatrix(2)");
    assert_eq!(result.matches("Vector(").count(), 2, "unexpected: {result}");
}

#[test]
fn matrix_diagonal() {
    assert_eq!(
        symbolic("DiagonalMatrix(Vector(1,2,3))"),
        "Matrix(Vector(1, 0, 0), Vector(0, 2, 0), Vector(0, 0, 3))"
    );
    assert_eq!(
        symbolic("DiagonalMatrix([1,2])"),
        "Matrix(Vector(1, 0), Vector(0, 2))"
    );
}

#[test]
fn matrix_normalize() {
    assert_eq!(
        symbolic("Normalize(Vector(3,4))"),
        "Vector(3/4, 1)"
    );
    assert_eq!(
        symbolic("Normalize(Vector(3,4),2)"),
        "Vector(3/5, 4/5)"
    );
    assert_eq!(
        symbolic("Normalize(Matrix(Vector(1,2),Vector(3,4)))"),
        "Matrix(Vector(1/7, 2/7), Vector(3/7, 4/7))"
    );
}

#[test]
fn matrix_outer_product() {
    assert_eq!(
        symbolic("OuterProduct(Vector(1,2), Vector(3,4))"),
        "Matrix(Vector(3, 4), Vector(6, 8))"
    );
}

#[test]
fn matrix_dimension() {
    assert_eq!(symbolic("Dimension(Vector(1,2,3))"), "3");
    assert_eq!(
        symbolic("Dimension(Matrix(Vector(1,2,3),Vector(4,5,6)))"),
        "2, 3"
    );
}

#[test]
fn matrix_gaussian_elimination() {
    assert_eq!(
        symbolic("GaussianElimination(Matrix(Vector(1,2),Vector(3,4)))"),
        "Matrix(Vector(1, 2), Vector(0, -2))"
    );
    assert_eq!(
        symbolic("GaussianElimination(Matrix(Vector(1,2,3),Vector(4,5,6)))"),
        "Matrix(Vector(1, 2, 3), Vector(0, -3, -6))"
    );
}

#[test]
fn matrix_gauss_jordan() {
    assert_eq!(
        symbolic("GaussJordan(Matrix(Vector(1,2),Vector(3,4)))"),
        "Matrix(Vector(1, 0), Vector(0, 1))"
    );
    assert_eq!(
        symbolic("GaussJordan(Matrix(Vector(1,2),Vector(2,4)))"),
        "Matrix(Vector(1, 2), Vector(0, 0))"
    );
    assert_eq!(
        symbolic("ReducedRowEchelonForm(Matrix(Vector(1,2),Vector(3,4)))"),
        "Matrix(Vector(1, 0), Vector(0, 1))"
    );
}

#[test]
fn matrix_rank() {
    // MatrixRank(Matrix(Vector(1,2), Vector(3,4))) = 2
    let result = symbolic("MatrixRank(Matrix(Vector(1,2), Vector(3,4)))");
    assert_eq!(result, "2", "unexpected rank: {result}");

    // MatrixRank(Matrix(Vector(1,2), Vector(2,4))) = 1 (rows are proportional)
    let result = symbolic("MatrixRank(Matrix(Vector(1,2), Vector(2,4)))");
    assert_eq!(result, "1", "unexpected rank: {result}");

    // Canonical LinearAlgebra name.
    assert_eq!(symbolic("Rank(Matrix(Vector(1,2), Vector(3,4)))"), "2");
    assert_eq!(symbolic("Rank(Matrix(Vector(1,2), Vector(2,4)))"), "1");
}

#[test]
fn matrix_dot_product_norm() {
    // DotProduct(Vector(1,2,3), Vector(4,5,6)) = 1*4+2*5+3*6 = 32
    let result = symbolic("DotProduct(Vector(1,2,3), Vector(4,5,6))");
    assert_eq!(result, "32", "unexpected dot product: {result}");

    // Maple default vector norm is infinity norm.
    let result = symbolic("Norm(Vector(3,4))");
    assert_eq!(result, "4", "unexpected norm: {result}");
}

#[test]
fn matrix_norms() {
    assert_eq!(symbolic("Norm(Vector(3,4),1)"), "7");
    assert_eq!(symbolic("Norm(Vector(3,4),2)"), "5");
    assert_eq!(symbolic("Norm(Vector(3,-4),infinity)"), "4");
    assert_eq!(symbolic("Norm(Vector(3,4),0)"), "2");
    // A matrix defaults to the infinity norm (largest absolute row sum).
    assert_eq!(
        symbolic("Norm(Matrix(Vector(1,2),Vector(3,4)))"),
        "7"
    );
    assert_eq!(
        symbolic("Norm(Matrix(Vector(1,2),Vector(3,4)),1)"),
        "6"
    );
    assert_eq!(
        symbolic("Norm(Matrix(Vector(1,2),Vector(3,4)),Frobenius)"),
        "sqrt(30)"
    );
    // The spectral 2-norm of a diagonal matrix is its largest entry.
    assert_eq!(
        symbolic("Norm(Matrix(Vector(3,0),Vector(0,4)),2)"),
        "4"
    );
}

#[test]
fn matrix_multiply() {
    // MatrixMultiply(Matrix(Vector(1,2), Vector(3,4)), Matrix(Vector(5,6), Vector(7,8)))
    // = [[1*5+2*7, 1*6+2*8], [3*5+4*7, 3*6+4*8]] = [[19, 22], [43, 50]]
    let result = symbolic(
        "MatrixMultiply(Matrix(Vector(1,2), Vector(3,4)), Matrix(Vector(5,6), Vector(7,8)))",
    );
    assert!(
        result.contains("19")
            && result.contains("22")
            && result.contains("43")
            && result.contains("50"),
        "unexpected matrix multiply: {result}"
    );

    // A.B infix operator
    let result = symbolic("Matrix(Vector(1,2), Vector(3,4)).Matrix(Vector(5,6), Vector(7,8))");
    assert!(
        result.contains("19")
            && result.contains("22")
            && result.contains("43")
            && result.contains("50"),
        "unexpected infix matrix multiply: {result}"
    );

    // Canonical LinearAlgebra name.
    assert_eq!(
        symbolic("Multiply(Matrix(Vector(1,2),Vector(3,4)), Vector(5,6))"),
        "Vector(17, 39)"
    );
    assert_eq!(
        symbolic("Multiply(2, Matrix(Vector(1,2),Vector(3,4)))"),
        "Matrix(Vector(2, 4), Vector(6, 8))"
    );
    assert_eq!(symbolic("Multiply(Vector(1,2,3), Vector(4,5,6))"), "32");
}

#[test]
fn matrix_linear_solve() {
    // LinearSolve(Matrix(Vector(1,2), Vector(3,4)), Vector(5, 11))
    // x + 2y = 5, 3x + 4y = 11 -> x = 1, y = 2
    let result = symbolic("LinearSolve(Matrix(Vector(1,2), Vector(3,4)), Vector(5,11))");
    assert!(
        result.contains("Vector"),
        "unexpected linear solve: {result}"
    );
    assert!(
        result.contains("1") && result.contains("2"),
        "linear solve should contain 1 and 2: {result}"
    );
}

#[test]
fn matrix_characteristic_polynomial() {
    // CharacteristicPolynomial(Matrix(Vector(1,2), Vector(3,4)), x)
    // = det([[1-x, 2], [3, 4-x]]) = (1-x)(4-x) - 6 = x^2 - 5x - 2
    let result = symbolic("CharacteristicPolynomial(Matrix(Vector(1,2), Vector(3,4)), x)");
    assert!(result.contains("x"), "unexpected charpoly: {result}");
}

#[test]
fn lazy_forms_and_value() {
    // value(Limit(sin(x)/x, x=0)) = 1
    let result = symbolic("value(Limit(sin(x)/x, x=0))");
    assert_eq!(result, "1", "unexpected value(Limit): {result}");
    // value(Diff(x^3, x)) = 3*x^2
    let result = symbolic("value(Diff(x^3, x))");
    assert_eq!(result, "3*x^2", "unexpected value(Diff): {result}");
    // value(Int(x^2, x)) = x^3/3
    let result = symbolic("value(Int(x^2, x))");
    assert!(result.contains("x^3"), "unexpected value(Int): {result}");

    // Eval is a placeholder; value substitutes the point and evaluates.
    let result = symbolic("Eval(x^7+x+1, x=1)");
    assert!(result.starts_with("Eval("), "unexpected Eval: {result}");
    let result = symbolic("value(Eval(x^7+x+1, x=1))");
    assert_eq!(result, "3", "unexpected value(Eval): {result}");
    // A list of equations and several equation arguments are equivalent.
    let result = symbolic("value(Eval(x^2+y, [x=3, y=2]))");
    assert_eq!(result, "11", "unexpected list value(Eval): {result}");
    let result = symbolic("value(Eval(x^2+y, x=3, y=2))");
    assert_eq!(result, "11", "unexpected multi-point value(Eval): {result}");
    // mod evaluates the polynomial over GF(p).
    let result = symbolic("mod(Eval(x^2+y, [x=3, y=2]), 5)");
    assert_eq!(result, "1", "unexpected mod Eval: {result}");
    let result = symbolic("mod(Eval(x^2+y, [x=3, y=2]), 7)");
    assert_eq!(result, "4", "unexpected mod Eval: {result}");
    // An expression that is not a polynomial stays inert under mod.
    let result = symbolic("mod(Eval(int(f(x), x), x=y), 5)");
    assert!(
        result.starts_with("Eval("),
        "unexpected inert mod Eval: {result}"
    );
}

fn numeric(expr: &str) -> f64 {
    let resolve = |name: &str| {
        constant_name(name)
            .map(|constant| Term::Const(constant))
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    let value = collapse(&term)
        .unwrap_or_else(|message| panic!("evaluation failed for {expr}: {message}"))
        .unwrap_or_else(|| panic!("no numeric value for {expr}"));
    value.to_f64()
}

#[test]
fn erfc_is_available_and_stable() {
    assert!((numeric("erfc(0.0)") - 1.0).abs() < 1e-12);
    assert!((numeric("erfc(1.0)") - 0.157_299_207_050_285_1).abs() < 1e-10);
    // Reflection: erfc(-x) = 2 - erfc(x), even far in the tail.
    let positive = numeric("erfc(5.0)");
    let negative = numeric("erfc(-5.0)");
    assert!((negative - (2.0 - positive)).abs() < 1e-12);
}

#[test]
fn maxnorm_takes_the_infinity_norm_of_coefficients() {
    assert_eq!(symbolic("maxnorm(x-3*y)"), "3");
    assert_eq!(symbolic("maxnorm((3-4*I)*x-(3*I)*y)"), "4");
}

#[test]
fn mipolys_counts_monic_irreducible_polynomials() {
    assert_eq!(symbolic("mipolys(3,5)"), "40");
    assert_eq!(symbolic("mipolys(1,2,4)"), "16");
    assert_eq!(symbolic("NumberTheory[mipolys](3,5)"), "40");
    assert_eq!(symbolic("mipolys(3,p,4)"), "p^12/3-p^4/3");
    assert_eq!(symbolic("mipolys(3,p,k)"), "-p^k/3+(p^k)^3/3");
    assert_eq!(symbolic("mipolys(1,p)"), "p");
    assert_eq!(symbolic("mipolys(2,p)"), "p^2/2-p/2");
    assert_eq!(symbolic("mipolys(4,p)"), "p^4/4-p^2/4");
}

#[test]
fn polynomial_rem_gcd_lcm() {
    assert_eq!(symbolic("rem(x^2+1, x+1, x)"), "2");
    assert_eq!(symbolic("rem(x^3-1, x-1, x)"), "0");
    assert_eq!(symbolic("rem(x^2-1, x-1)"), "0");

    assert_eq!(symbolic("gcd(x^2-1, x^2-2*x+1)"), "x-1");
    let least_common = symbolic("lcm(x^2-1, x^2-2*x+1)");
    assert_eq!(symbolic(&format!("eval({least_common}, x=2)")), "3");
    // Integer content is retained, as in Maple.
    assert_eq!(symbolic("gcd(2*x+2, 4*x+4)"), "2*x+2");
    assert_eq!(symbolic("lcm(2*x, 4*x)"), "4*x");

    // Numeric forms still take the integer path.
    assert_eq!(symbolic("gcd(48, 18)"), "6");
    assert_eq!(symbolic("lcm(48, 18)"), "144");
}

#[test]
fn polynomial_division_matches_maple_examples() {
    assert_eq!(symbolic("quo(x^3+x+1, x^2+x+1, x)"), "x-1");
    assert_eq!(symbolic("rem(x^3+x+1, x^2+x+1, x)"), "x+2");
    assert_eq!(symbolic("divide(x^3+x+1, x^2+x+1)"), "false");
    assert_eq!(symbolic("divide(x^3-1, x-1)"), "true");
    // The variable is inferred when the two-argument form is unambiguous.
    assert_eq!(symbolic("quo(x^4-3*x+2, x^2-x-1)"), "x^2+x+2");
    assert_eq!(symbolic("rem(x^4-3*x+2, x^2-x-1)"), "4");
    // Coefficients may still contain other variables.
    assert_eq!(symbolic("rem(x^2+a*x+1, x+a, x)"), "1");
    assert_eq!(symbolic("quo(x^2+a*x+1, x+a, x)"), "x");
    assert_eq!(symbolic("rem(a*x^2+b*x+c, x-1, x)"), "a+b+c");
    assert_eq!(symbolic("quo(a*x^2+b*x+c, x-1, x)"), "a*x+a+b");
    assert_eq!(symbolic("rem(x^3-y^3, x-y, x)"), "0");
    assert_eq!(symbolic("quo(x^3-y^3, x-y, x)"), "x^2+x*y+y^2");
    // A zero divisor is an error for rem/quo, but divide just answers false.
    assert!(symbolic("rem(x^2+1, 0, x)").contains("division by zero"));
    assert!(symbolic("quo(x^2+1, 0, x)").contains("division by zero"));
    assert_eq!(symbolic("divide(x^2+1, 0)"), "false");
    // A non-polynomial operand is reported instead of left unevaluated.
    assert!(symbolic("rem(sin(x), x+1, x)").contains("polynomials in x"));
}

#[test]
fn realroot_matches_maple_examples() {
    // The documented degree-eight example: exact roots are point intervals,
    // and the irrational roots are isolated on the dyadic grid.
    assert_eq!(
        symbolic("realroot(x^8+5*x^7-4*x^6-20*x^5+4*x^4+20*x^3, 1/1000)"),
        "[[-5, -5], [-5793/4096, -11585/8192], [0, 0], [11585/8192, 5793/4096]]"
    );
    assert_eq!(
        symbolic("realroot(x^8+5*x^7-4*x^6-20*x^5+4*x^4+20*x^3)"),
        "[[-5, -5], [-5793/4096, -11585/8192], [0, 0], [11585/8192, 5793/4096]]"
    );
    // `widthgoal` refines the default interval when it is smaller.
    assert_eq!(symbolic("realroot(x^3+37*x-21)"), "[[1/2, 3/4]]");
    assert_eq!(symbolic("realroot(x^3+37*x-21, 1/100)"), "[[9/16, 73/128]]");
    assert_eq!(
        symbolic("realroot(x^2-2)"),
        "[[-23/16, -11/8], [11/8, 23/16]]"
    );
    assert_eq!(symbolic("realroot(x^2+1)"), "[]");
    assert_eq!(symbolic("realroot(3*x-1)"), "[[1/3, 1/3]]");
    assert_eq!(
        symbolic("realroot((x-1)^2*(x+2))"),
        "[[-2, -2], [1, 1]]"
    );
    // A higher-degree polynomial whose two real roots are both irrational.
    assert_eq!(
        symbolic("realroot(x^10-x-1)"),
        "[[-218911/262144, -1751287/2097152], [564011/524288, 2256045/2097152]]"
    );
    // Errors instead of a result for non-polynomial or non-positive input.
    assert!(symbolic("realroot(x^2-2, 0)").contains("widthgoal"));
    assert!(symbolic("realroot(x^2+y)").contains("univariate"));
}

#[test]
fn roots_matches_maple_examples() {
    // Rational roots with multiplicities, sorted.
    assert_eq!(
        symbolic("roots(2*x^3+11*x^2+12*x-9)"),
        "[[-3, 2], [1/2, 1]]"
    );
    // With no requested field, irrational and complex quadratic roots still
    // come back in radicals, the way Maple reports them.
    assert_eq!(
        symbolic("roots(x^4-4)"),
        "[[-sqrt(2), 1], [-I*sqrt(2), 1], [I*sqrt(2), 1], [sqrt(2), 1]]"
    );
    assert_eq!(
        symbolic("roots(x^4-4, x)"),
        "[[-sqrt(2), 1], [-I*sqrt(2), 1], [I*sqrt(2), 1], [sqrt(2), 1]]"
    );
    assert_eq!(symbolic("roots(x^2-2)"), "[[-sqrt(2), 1], [sqrt(2), 1]]");
    assert_eq!(
        symbolic("roots(x^2+2*x+5)"),
        "[[-1-2*I, 1], [-1+2*I, 1]]"
    );
    // Symbolic coefficients: only the root independent of the parameters is
    // reported.
    assert_eq!(
        symbolic("roots(x^3+(-6-b-a)*x^2+(a*b+6*a+5*b+5)*x-5*a-5*a*b, x)"),
        "[[5, 1]]"
    );
    // The same answer when the input carries an `expand` marker.
    assert_eq!(symbolic("roots(expand((x-5)*(x-a)*(x-b)), x)"), "[[5, 1]]");
    // Quadratic extensions.
    assert_eq!(
        symbolic("roots(x^4-4, sqrt(2))"),
        "[[-sqrt(2), 1], [sqrt(2), 1]]"
    );
    assert_eq!(
        symbolic("roots(x^4-4, {I, sqrt(2)})"),
        "[[-sqrt(2), 1], [-I*sqrt(2), 1], [I*sqrt(2), 1], [sqrt(2), 1]]"
    );
    assert_eq!(symbolic("roots(x^2+1, I)"), "[[-I, 1], [I, 1]]");
    // A repeated quadratic root doubles the multiplicity.
    assert_eq!(
        symbolic("roots((x^2-2)^2, sqrt(2))"),
        "[[-sqrt(2), 2], [sqrt(2), 2]]"
    );
    // A quadratic `RootOf` extension; the linear factor has a symbolic root,
    // which Maple ignores.
    assert_eq!(
        symbolic("roots((x^4-4)*(x-a), x, RootOf(x^2-2))"),
        "[[-RootOf(x^2-2), 1], [RootOf(x^2-2), 1]]"
    );
    // A set of two generators spans a biquadratic field.
    assert_eq!(
        symbolic("roots(x^4-4, {RootOf(x^2-2), RootOf(x^2+2)})"),
        "[[-RootOf(x^2-2), 1], [-RootOf(x^2+2), 1], [RootOf(x^2+2), 1], [RootOf(x^2-2), 1]]"
    );
    // A non-polynomial is an error instead of an unevaluated call.
    assert!(symbolic("roots(sin(x), x)").contains("polynomial in x"));
}

#[test]
fn polynomial_gcd_lcm_match_maple_examples() {
    // Arbitrary arity, with the sign of each input respected.
    assert_eq!(symbolic("lcm(6, -8, 3, 4, 12)"), "24");

    // Multivariate GCD and LCM.
    assert_eq!(symbolic("gcd(x^2-y^2, x^3-y^3)"), "x-y");
    assert_eq!(symbolic("lcm(x^2-y^2, x^3-y^3)"), "(x+y)*(x^3-y^3)");

    // Algebraic coefficients: numeric radicals stay exact.
    assert_eq!(
        symbolic("gcd(x^2-x*3^(1/2)-2^(1/2)*x+2^(1/2)*3^(1/2), x^2-2)"),
        "x-sqrt(2)"
    );
    // A non-algebraic object is frozen and treated as an indeterminate.
    assert_eq!(
        symbolic("gcd(sin(x)^2-2, RootOf(x^2-2)-sin(x))"),
        "sin(x)-RootOf(_Z^2-2)"
    );
    // A symbolic radical belongs to the coefficient field Q(sqrt(x)).
    assert_eq!(symbolic("gcd(y^2-1/x, y-1/sqrt(x))"), "y-1/sqrt(x)");

    // Rational constants use exact arithmetic: gcd(a/b, c/d) is
    // gcd(a, c)/lcm(b, d) and lcm(a/b, c/d) is lcm(a, c)/gcd(b, d).
    assert_eq!(symbolic("gcd(1/2, 1/3)"), "1/6");
    assert_eq!(symbolic("lcm(1/2, 1/3)"), "1");
    assert_eq!(symbolic("gcd(2/3, 4/9)"), "2/9");
    // The lcm of polynomials follows the primitive unit convention.
    assert_eq!(symbolic("lcm(-2*x, 3*x)"), "6*x");
    assert_eq!(symbolic("lcm(2*x, -3*x)"), "6*x");
}

#[test]
fn polynomial_roots_match_maple_examples() {
    assert_eq!(symbolic("psqrt(9)"), "3");
    assert_eq!(symbolic("proot(9, 2)"), "3");
    assert_eq!(symbolic("proot(27, 3)"), "3");
    assert_eq!(symbolic("psqrt(x^2+2*x*y+y^2)"), "x+y");
    assert_eq!(symbolic("psqrt(9*x^2+12*x*y+4*y^2)"), "3*x+2*y");
    assert_eq!(symbolic("proot(x^3+3*x^2+3*x+1, 3)"), "x+1");
    assert_eq!(symbolic("psqrt(x^2-y^2)"), "_NOSQRT");
    assert_eq!(
        symbolic("proot(81*x^4+108*x^3+54*x^2+12*x+1, 4)"),
        "3*x+1"
    );
    assert_eq!(symbolic("psqrt(x+y)"), "_NOSQRT");
    assert_eq!(symbolic("proot(x+y, 3)"), "_NOROOT");
    assert_eq!(symbolic("proot(x^3+y^3, 3)"), "_NOROOT");
}

#[test]
fn rsolve_constant_coefficients() {
    assert_eq!(symbolic("rsolve({f(n)=2*f(n-1), f(0)=3}, f)"), "3*2^n");
    assert_eq!(
        symbolic("rsolve({f(n)=2*f(n-1)-f(n-2), f(0)=0, f(1)=1}, f)"),
        "n"
    );
    assert_eq!(symbolic("rsolve({f(n)=f(n-1)+1, f(0)=0}, f)"), "n");
    assert_eq!(
        symbolic("eval(rsolve({f(n)=2*f(n-1), f(0)=3}, f), n=4)"),
        "48"
    );

    // Binet's formula is kept symbolic with its quadratic surd.
    let result = symbolic("rsolve({f(n)=f(n-1)+f(n-2), f(0)=0, f(1)=1}, f)");
    assert!(result.contains("^n"), "Binet should depend on n: {result}");
    assert!(
        result.contains("sqrt(5)"),
        "Binet should contain sqrt(5): {result}"
    );
}

#[test]
fn eigenvalues_and_nullspace() {
    let values = symbolic("Eigenvalues(Matrix(Vector(1,2), Vector(3,4)))");
    assert!(
        values.contains("Vector"),
        "unexpected eigenvalues: {values}"
    );
    assert!(
        values.contains("33"),
        "2x2 roots should use sqrt(33): {values}"
    );

    let triangular = symbolic("Eigenvalues(Matrix(Vector(1,2,3), Vector(0,4,5), Vector(0,0,6)))");
    assert_eq!(triangular, "Vector(1, 4, 6)");

    let null = symbolic("NullSpace(Matrix(Vector(1,2), Vector(2,4)))");
    assert_eq!(null, "[Vector(-2, 1)]");

    let pair = symbolic("Eigenvectors(Matrix(Vector(2,0), Vector(0,3)))");
    // Maple returns an expression sequence: values, vectors.
    assert!(!pair.starts_with('['), "unexpected eigenvectors: {pair}");
    assert!(
        pair.contains("Vector(") && pair.contains("Matrix("),
        "unexpected eigenvectors: {pair}"
    );
    assert!(
        pair.contains("2") && pair.contains("3"),
        "missing eigenvalues: {pair}"
    );
}

#[test]
fn powseries_package_tpsform_and_with() {
    // powseries[powpoly] constructs a formal power series from a polynomial.
    assert_eq!(
        symbolic("powseries[powpoly](2*x^5+4*x^4-x+5, x)"),
        "powpoly((2*x^5+4*x^4)-x+5, x)"
    );
    assert_eq!(
        symbolic("tpsform(powseries[powpoly](2*x^5+4*x^4-x+5, x), s, 5)"),
        "5-s+4*s^4+O(s^5)"
    );
    assert_eq!(
        symbolic("tpsform(powseries[powpoly](2*x^5+4*x^4-x+5, x), s, 4)"),
        "5-s+O(s^4)"
    );
    // default order is 6
    assert_eq!(
        symbolic("tpsform(powseries[powpoly](2*x^5+4*x^4-x+5, x), s)"),
        "5-s+4*s^4+2*s^5+O(s^6)"
    );
    // unqualified names and with()
    assert_eq!(
        symbolic("tpsform(powpoly(2*x^5+4*x^4-x+5, x), s, 5)"),
        "5-s+4*s^4+O(s^5)"
    );
    assert_eq!(symbolic("with(powseries)"), "[powpoly, tpsform]");
    assert_eq!(symbolic("with(powseries, powpoly)"), "[powpoly]");
}

#[test]
fn prem_and_sprem_match_maple_pseudo_division() {
    use mathcraft::symbolic::calculus::take_pending_assignments;
    use std::collections::HashMap;

    let render_pending = |expr: &str| {
        let value = symbolic(expr);
        let pending: HashMap<String, Term> = take_pending_assignments().into_iter().collect();
        (value, pending)
    };

    let (r, pending) = render_pending("prem(2*x^3+x+1, 2*x^2+1, x, 'm', 'q')");
    assert_eq!(r, "4");
    assert_eq!(render(pending.get("m").expect("m assigned"), 10), "4");
    assert_eq!(render(pending.get("q").expect("q assigned"), 10), "4*x");

    let (r, pending) = render_pending("sprem(2*x^3+x+1, 2*x^2+1, x, 'm', 'q')");
    assert_eq!(r, "2");
    assert_eq!(render(pending.get("m").expect("m assigned"), 10), "2");
    assert_eq!(render(pending.get("q").expect("q assigned"), 10), "2*x");

    let (r, pending) = render_pending("prem(x^4+x^3+1, 2*x^2+1, x, 'm', 'q')");
    assert_eq!(r, "-4*x+10");
    assert_eq!(render(pending.get("m").expect("m assigned"), 10), "8");
    assert_eq!(
        render(pending.get("q").expect("q assigned"), 10),
        "4*x^2+4*x-2"
    );

    assert_eq!(symbolic("degree(prem(2*x^3+x+1, 2*x^2+1, x), x)"), "0");
    assert_eq!(symbolic("degree(sprem(2*x^3+x+1, 2*x^2+1, x), x)"), "0");

    // pseudo-division identity m*a = b*q + r
    assert_eq!(
        symbolic("simplify(4*(2*x^3+x+1) - (2*x^2+1)*(4*x) - 4)"),
        "0"
    );
    assert_eq!(
        symbolic("simplify(2*(2*x^3+x+1) - (2*x^2+1)*(2*x) - 2)"),
        "0"
    );

    // coefficients may contain other variables
    let (r, pending) = render_pending("prem(a*x^2+b*x+c, x-1, x, 'm', 'q')");
    assert_eq!(r, "a+b+c");
    assert_eq!(render(pending.get("m").expect("m assigned"), 10), "1");
    assert_eq!(render(pending.get("q").expect("q assigned"), 10), "a*x+a+b");

    assert!(symbolic("prem(x^2+1, 0, x)").contains("division by zero"));
    assert!(symbolic("sprem(x^2+1, 0, x)").contains("division by zero"));
}

fn approx(expr: &str, expected: f64) {
    let rendered = symbolic(expr);
    let value: f64 = rendered
        .parse()
        .unwrap_or_else(|_| panic!("expected a number from {expr}, got {rendered}"));
    assert!(
        (value - expected).abs() < 1e-7,
        "{expr}: expected {expected}, got {rendered}"
    );
}

#[test]
fn statistics_distributions_and_queries() {
    assert_eq!(symbolic("RandomVariable(Normal(0, 1))"), "Normal(0, 1)");
    assert_eq!(symbolic("Normal(0, 1)"), "Normal(0, 1)");
    assert_eq!(
        symbolic("Statistics[Normal](0, 1)"),
        "Normal(0, 1)"
    );

    approx("PDF(Normal(0, 1), 0)", 0.398_942_280_4);
    approx("CDF(Normal(0, 1), 0)", 0.5);
    approx("Quantile(Normal(0, 1), 0.5)", 0.0);

    approx("PDF(Uniform(0, 2), 1)", 0.5);
    approx("PDF(Binomial(10, 0.5), 5)", 0.246_093_75);
    approx("CDF(Binomial(10, 0.5), 5)", 0.623_046_875);
    approx("PDF(Poisson(3), 2)", 0.224_041_807_7);
    approx("CDF(Poisson(3), 2)", 0.423_190_082_1);
    approx("CDF(Exponential(1), 1)", 0.632_120_558_8);
    approx("PDF(Statistics[Beta](2, 3), 0.5)", 1.5);
    assert_eq!(symbolic("Statistics[Beta](2, 3)"), "Beta(2, 3)");
    // The unqualified name stays the Beta function, not a distribution.
    assert_eq!(symbolic("Beta(2, 3)"), "Beta(2, 3)");
    approx("CDF(Gamma(2, 1), 1)", 0.264_241_117_7);
    approx("CDF(ChiSquare(2), 2)", 0.632_120_558_8);
    approx("CDF(StudentT(10), 0)", 0.5);
    approx("PDF(Bernoulli(0.3), 1)", 0.3);
    approx("PDF(DiscreteUniform(1, 6), 3)", 1.0 / 6.0);
    approx("PDF(Geometric(0.5), 1)", 0.5);
    approx("CDF(LogNormal(0, 1), 1)", 0.5);
    approx("CDF(Weibull(2, 1), 1)", 1.0 - (-1.0_f64).exp());

    let exported = symbolic("with(Statistics)");
    assert!(
        exported.contains("Normal") && exported.contains("Mean") && exported.contains("Weibull"),
        "unexpected export list: {exported}"
    );
}

#[test]
fn statistics_probability_events() {
    approx("Probability(Normal(0, 1) <= 0)", 0.5);
    approx("Probability(0 <= Normal(0, 1))", 0.5);
    approx("Probability(-1 <= Normal(0, 1) and Normal(0, 1) <= 1)", 0.682_689_492_1);
    approx("Probability(Uniform(0, 2) < 1)", 0.5);
    // A continuous variable has probability zero of hitting an exact point.
    approx("Probability(Normal(0, 1) = 0)", 0.0);
    approx("Probability(Normal(0, 1) <> 0)", 1.0);
    approx("Probability(Binomial(10, 0.5) = 5)", 0.246_093_75);
    approx("Probability(Binomial(10, 0.5) <> 5)", 0.753_906_25);
}

#[test]
fn statistics_descriptive_commands() {
    assert_eq!(symbolic("Mean([1, 2, 3, 4])"), "2.5");
    assert_eq!(symbolic("Mean([1, 2, 3, 4], 2)"), "Mean([1, 2, 3, 4], 2)");
    assert_eq!(symbolic("Mean(Normal(3, 2))"), "3");
    assert_eq!(symbolic("Median([1, 2, 3, 4])"), "2.5");
    assert_eq!(symbolic("Mode([1, 2, 2, 3])"), "2");
    assert_eq!(symbolic("Mode([1, 1, 2, 2])"), "[1, 2]");
    approx("Variance([1, 2, 3, 4])", 5.0 / 3.0);
    approx("Variance(Normal(0, 2))", 4.0);
    approx("StandardDeviation([1, 2, 3, 4])", (5.0_f64 / 3.0).sqrt());
    approx("Skewness([1, 2, 3, 4, 5])", 0.0);
    approx("Kurtosis([1, 2, 3, 4, 5])", 1.36);
    approx("Covariance([1, 2, 3], [2, 4, 6])", 2.0);
    approx("Correlation([1, 2, 3], [2, 4, 6])", 1.0);
    let describe = symbolic("Describe([1, 2, 3, 4])");
    assert!(describe.starts_with("record("), "unexpected: {describe}");
    assert!(describe.contains("mean=2.5"), "unexpected: {describe}");
    assert!(describe.contains("median=2.5"), "unexpected: {describe}");
}

#[test]
fn statistics_sampling_and_visualisation() {
    assert_eq!(symbolic("nops(Sample(Normal(0, 1), 5))"), "5");
    let samples = symbolic("Sample(DiscreteUniform(1, 6), 20, 42)");
    assert!(samples.starts_with('['), "unexpected: {samples}");
    assert_eq!(samples.matches(',').count(), 19);

    let histogram = symbolic("Histogram([1, 2, 3, 4], 2)");
    assert!(histogram.starts_with("Histogram("), "unexpected: {histogram}");
    assert!(histogram.contains("2"), "missing counts: {histogram}");

    let scatter = symbolic("ScatterPlot([1, 2, 3], [2, 4, 6])");
    assert!(scatter.starts_with("ScatterPlot("), "unexpected: {scatter}");
    assert!(scatter.contains("[1, 2]"), "unexpected: {scatter}");

    // BoxPlot quartiles follow Maple default Quantile method 7.
    assert_eq!(
        symbolic("BoxPlot([1, 2, 3, 4, 5])"),
        "BoxPlot([1, 1.666666667, 3, 4.333333333, 5])"
    );
    assert_eq!(symbolic("Mean(DataSeries([1, 2, 3]))"), "2");
}

#[test]
fn statistics_regression_and_tests() {
    assert_eq!(symbolic("LinearFit([1, 2, 3], [3, 5, 7], x)"), "2*x+1");
    assert_eq!(symbolic("Regression([1, 2, 3], [3, 5, 7], x)"), "2*x+1");
    assert_eq!(
        symbolic("LinearFit([1, x], [1, 2, 3], [3, 5, 7], x)"),
        "2*x+1"
    );
    assert_eq!(symbolic("LinearFit([[1, 3], [2, 5], [3, 7]], x)"), "2*x+1");
    assert_eq!(symbolic("Regression([1, 2, 3], [3, 5, 7])"), "[1, 2]");

    let one = symbolic("OneTTest([1, 2, 3, 4, 5], 3)");
    assert!(one.starts_with("record("), "unexpected: {one}");
    assert!(one.contains("statistic=0"), "unexpected: {one}");
    assert!(one.contains("pvalue=1"), "unexpected: {one}");

    let two = symbolic("TwoTTest([1, 2, 3], [4, 5, 6])");
    assert!(two.starts_with("record("), "unexpected: {two}");
    assert!(two.contains("pvalue"), "unexpected: {two}");

    let chi = symbolic("OneSampleChiSquareTest([1, 2, 3, 4, 5], 1)");
    assert!(chi.contains("statistic=10"), "unexpected: {chi}");
    assert!(chi.contains("pvalue"), "unexpected: {chi}");

    let anova = symbolic("OneWayANOVA([[1, 2, 3], [4, 5, 6]])");
    assert!(anova.starts_with("record("), "unexpected: {anova}");
    assert!(anova.contains("F="), "unexpected: {anova}");
    assert!(anova.contains("pvalue"), "unexpected: {anova}");
}
