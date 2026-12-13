use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn sym(input: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    render(&evaluate(input, resolve).expect("parses"), 10)
}

#[test]
fn statistics_quantile_distribution() {
    let q = sym("Statistics[Quantile](Statistics[Normal](0,1), 0.5)");
    let v: f64 = q.parse().expect("numeric");
    assert!((v - 0.0).abs() < 1e-10, "{q}");
}

#[test]
fn statistics_quantile_data() {
    // Maple default method 7: q = 1/3 + (n + 1/3)*p
    assert_eq!(sym("Statistics[Quantile]([1,2,3,4,5], 0.25)"), "1.666666667");
    assert_eq!(sym("Quantile([1,2,3,4,5], 0.5)"), "3");
}

#[test]
fn statistics_quantile_matrix_columns() {
    // Maple: Quantile(Matrix, p) computes quantile of each column (default method 7).
    let r = sym("Statistics[Quantile](Matrix(Vector(3,1130,114694),Vector(4,1527,127368),Vector(3,907,88464),Vector(2,878,96484),Vector(4,995,128007)), 3/7)");
    assert!(r.contains('3') && r.contains("961.4761905") && r.contains("107756.8571"), "{r}");
    assert!(!r.contains("Quantile("), "{r}");
}

#[test]
fn statistics_fit_dispatch() {
    // Maple Statistics[Fit] fits a model to data; this aligns with CurveFitting Fit form.
    let r = sym("Statistics[Fit](a*x+b, [1,2,3], [1,2,3], x)");
    assert!(r.contains("x"), "{r}");
    assert!(!r.contains("Fit("), "{r}");
}

#[test]
fn statistics_fit_xy_form() {
    let r = sym("Statistics[Fit](a*x+b, [[1,1],[2,2],[3,3]], x)");
    assert!(r.contains("x"), "{r}");
    assert!(!r.contains("Fit("), "{r}");
}

#[test]
fn statistics_fit_matrix_xy_form() {
    // Maple: Fit(f, XY, v) accepts an n-by-2 Matrix of data points.
    let r = sym("Statistics[Fit](a*x+b, Matrix(Vector(1,2),Vector(2,4),Vector(3,6)), x)");
    assert!(r.contains("2") && r.contains("x"), "{r}");
    assert!(!r.contains("Fit("), "{r}");
}

#[test]
fn statistics_fit_vector_columns() {
    // Maple: Fit(f, X, Y, v) accepts X and Y as Vectors or single-column Matrices.
    let r = sym("Statistics[Fit](a*x+b, Vector(1,2,3), Vector(2,4,6), x)");
    assert!(r.contains("2") && r.contains("x"), "{r}");
    assert!(!r.contains("Fit("), "{r}");
}

#[test]
fn statistics_random_variable_wraps_distribution() {
    // Maple: RandomVariable(T) wraps a distribution and is accepted by distribution queries.
    assert_eq!(
        sym("Statistics[RandomVariable](Statistics[Normal](2,3))"),
        "Normal(2, 3)"
    );
    assert_eq!(
        sym("Statistics[Mean](Statistics[RandomVariable](Statistics[Normal](2,3)))"),
        "2"
    );
    let pdf = sym("Statistics[PDF](Statistics[RandomVariable](Statistics[Normal](0,1)), 0)");
    let v: f64 = pdf.parse().expect("numeric");
    assert!((v - 0.3989422804).abs() < 1e-9, "{pdf}");
}

#[test]
fn statistics_random_variable_rejects_extra_options() {
    // Maple has no extra RandomVariable options; unknown forms stay unevaluated.
    let r = sym("Statistics[RandomVariable](Statistics[Normal](0,1), numeric=true)");
    assert!(r.contains("RandomVariable") && r.contains("numeric"), "{r}");
}

#[test]
fn statistics_exponential_scale_parameter() {
    // Maple: Exponential(b) uses scale parameter b (mean = b).
    assert_eq!(sym("Statistics[Mean](Statistics[Exponential](2))"), "2");
    assert_eq!(sym("Statistics[Variance](Statistics[Exponential](2))"), "4");
    let cdf = sym("Statistics[CDF](Statistics[Exponential](2), 2)");
    let v: f64 = cdf.parse().expect("numeric");
    assert!((v - (1.0 - (-1.0f64).exp())).abs() < 1e-10, "{cdf}");
}

#[test]
fn statistics_sample_matrix_dims() {
    // Maple: Sample(X, [m,n]) returns an m-by-n Matrix sample.
    let r = sym("Statistics[Sample](Statistics[Normal](0,1), [2,3], 42)");
    assert!(r.starts_with("[[") && r.ends_with("]]"), "{r}");
    assert_eq!(r.matches('[').count(), 3, "{r}");
    assert!(!r.contains("Sample("), "{r}");
}

#[test]
fn statistics_sample_default_method_option() {
    let r = sym("Statistics[Sample](Statistics[Normal](0,1), 3, method=default, 42)");
    assert!(r.starts_with('[') && r.ends_with(']'), "{r}");
    assert!(!r.contains("Sample("), "{r}");
}

#[test]
fn statistics_mean_matrix_columns() {
    // Maple: Mean(Matrix) computes mean of each column.
    let r = sym("Statistics[Mean](Matrix(Vector(3,1130,114694),Vector(4,1527,127368),Vector(3,907,88464),Vector(2,878,96484),Vector(4,995,128007)))");
    assert!(r.contains("3.2") && r.contains("1087.4") && r.contains("111003.4"), "{r}");
    assert!(!r.contains("Mean("), "{r}");
}

#[test]
fn statistics_median_matrix_columns() {
    // Maple: Median(Matrix) computes median of each column.
    let r = sym("Statistics[Median](Matrix(Vector(3,1130,114694),Vector(4,1527,127368),Vector(3,907,88464),Vector(2,878,96484),Vector(4,995,128007)))");
    assert!(r.contains('3') && r.contains("995") && r.contains("114694"), "{r}");
    assert!(!r.contains("Median("), "{r}");
}

#[test]
fn statistics_variance_matrix_columns() {
    // Maple: Variance(Matrix) computes sample variance (n-1) of each column.
    let r = sym("Statistics[Variance](Matrix(Vector(3,1130,114694),Vector(4,1527,127368),Vector(3,907,88464),Vector(2,878,96484),Vector(4,995,128007)))");
    assert!(r.contains("0.7") && r.contains("69998.3") && r.contains("322345150.8"), "{r}");
    assert!(!r.contains("Variance("), "{r}");
}

#[test]
fn statistics_standarddeviation_matrix_columns() {
    // Maple: StandardDeviation(Matrix) computes sample stddev (n-1) of each column.
    let r = sym("Statistics[StandardDeviation](Matrix(Vector(3,1130,114694),Vector(4,1527,127368),Vector(3,907,88464),Vector(2,878,96484),Vector(4,995,128007)))");
    assert!(r.contains("0.8366600265") && r.contains("264.57191") && r.contains("17953.9731"), "{r}");
    assert!(!r.contains("StandardDeviation("), "{r}");
}
