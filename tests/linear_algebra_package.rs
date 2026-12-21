use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn sym(input: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    render(&evaluate(input, resolve).expect("parses"), 10)
}

#[test]
fn linearalgebra_package_matrix_and_vector() {
    let m = sym("LinearAlgebra[Matrix](Vector(1,2),Vector(3,4))");
    assert!(m.contains("Matrix("), "{m}");
    let v = sym("LinearAlgebra[Vector](1,2,3)");
    assert!(v.contains("Vector("), "{v}");
}

#[test]
fn linearalgebra_matrix_list_of_lists() {
    // Maple: Matrix([[1,2,3],[4,5,6]]) constructs from list-of-lists.
    let m = sym("LinearAlgebra[Matrix]([[1,2,3],[4,5,6]])");
    assert_eq!(m, "Matrix(Vector(1, 2, 3), Vector(4, 5, 6))");
}

#[test]
fn linearalgebra_matrix_dims_fill() {
    // Maple: Matrix(r,c) fills with 0; Matrix(r,c,fill) fills with scalar.
    assert_eq!(sym("LinearAlgebra[Matrix](2,3)"), "Matrix(Vector(0, 0, 0), Vector(0, 0, 0))");
    assert_eq!(sym("LinearAlgebra[Matrix](2,2,5)"), "Matrix(Vector(5, 5), Vector(5, 5))");
}

#[test]
fn linearalgebra_matrix_dims_flat_list() {
    // Maple: Matrix(r,c,list) fills row-major and pads missing entries with 0.
    assert_eq!(sym("LinearAlgebra[Matrix](3,2,[1,2,3,4,5])"), "Matrix(Vector(1, 2), Vector(3, 4), Vector(5, 0))");
}

#[test]
fn linearalgebra_package_determinant() {
    assert_eq!(
        sym("LinearAlgebra[Determinant](Matrix(Vector(1,2),Vector(3,4)))"),
        "-2"
    );
}

#[test]
fn linearalgebra_package_eigenvalues() {
    let ev = sym("LinearAlgebra[Eigenvalues](Matrix(Vector(2,0),Vector(0,3)))");
    assert!(ev.contains("2") && ev.contains("3"), "{ev}");
}

#[test]
fn linearalgebra_package_eigenvectors() {
    let ev = sym("LinearAlgebra[Eigenvectors](Matrix(Vector(2,0),Vector(0,3)))");
    // Maple default: expression sequence (values, vectors), not a list.
    assert!(ev.contains("Vector(") && ev.contains("Matrix("), "{ev}");
    assert!(!ev.starts_with("list("), "{ev}");
    let vals = sym("LinearAlgebra[Eigenvectors](Matrix(Vector(2,0),Vector(0,3)), output=values)");
    assert!(vals.starts_with("Vector("), "{vals}");
    let vecs = sym("LinearAlgebra[Eigenvectors](Matrix(Vector(2,0),Vector(0,3)), output=vectors)");
    assert!(vecs.starts_with("Matrix("), "{vecs}");
}

#[test]
fn linearalgebra_package_rank() {
    assert_eq!(
        sym("LinearAlgebra[Rank](Matrix(Vector(1,2),Vector(2,4)))"),
        "1"
    );
}

#[test]
fn linearalgebra_package_inverse_alias() {
    let inv = sym("LinearAlgebra[Inverse](Matrix(Vector(4,7),Vector(2,6)))");
    assert!(inv.contains("3/5") || inv.contains("-7/10") || inv.contains("0.6"), "{inv}");
    let inv2 = sym("LinearAlgebra[MatrixInverse](Matrix(Vector(4,7),Vector(2,6)))");
    assert!(inv2.contains("3/5") || inv2.contains("-7/10") || inv2.contains("0.6"), "{inv2}");
}

#[test]
fn linearalgebra_package_transpose() {
    let t = sym("LinearAlgebra[Transpose](Matrix(Vector(1,2),Vector(3,4)))");
    assert!(t.contains("Matrix("), "{t}");
}

#[test]
fn linearalgebra_package_hermitian_transpose() {
    let t = sym("LinearAlgebra[HermitianTranspose](Matrix(Vector(1,2),Vector(3,4)))");
    assert!(t.contains("Matrix("), "{t}");
}

#[test]
fn linearalgebra_package_norm() {
    // Maple default is infinity norm for vectors and matrices.
    assert_eq!(sym("LinearAlgebra[Norm](Vector(-1,2,-3))"), "3");
    assert_eq!(sym("LinearAlgebra[Norm](Vector(3,4), 2)"), "5");
    assert_eq!(
        sym("LinearAlgebra[Norm](Matrix(Vector(1,2),Vector(3,4)))"),
        "7"
    );
}

#[test]
fn linearalgebra_package_crossproduct() {
    let cp = sym("LinearAlgebra[CrossProduct](Vector(1,0,0), Vector(0,1,0))");
    assert!(cp.contains("Vector(") && cp.contains("1"), "{cp}");
}

#[test]
fn linearalgebra_package_lu() {
    let lu = sym("LinearAlgebra[LUDecomposition](Matrix(Vector(4,3),Vector(6,3)))");
    assert!(lu.contains("Matrix("), "{lu}");
}

#[test]
fn linearalgebra_package_qr() {
    let qr = sym("LinearAlgebra[QRDecomposition](Matrix(Vector(1,0),Vector(0,1)))");
    assert!(qr.contains("Matrix("), "{qr}");
}

#[test]
fn linearalgebra_package_svd_alias() {
    let sv = sym("LinearAlgebra[SVD](Matrix(Vector(1,0),Vector(0,2)))");
    assert!(sv.contains("2") && sv.contains("1"), "{sv}");
    // Maple SingularValues includes zero singular values (count = min(m,n)).
    let sv0 = sym("LinearAlgebra[SingularValues](Matrix(Vector(1,0),Vector(0,0)))");
    assert!(sv0.contains("1") && sv0.contains("0"), "{sv0}");
}

#[test]
fn linearalgebra_package_matrix_exponential() {
    let exp = sym("LinearAlgebra[MatrixExponential](Matrix(Vector(1,0),Vector(0,2)))");
    assert!(exp.starts_with("MatrixExponential("), "{exp}");
    let exp_top = sym("MatrixExponential(Matrix(Vector(1,0),Vector(0,2)))");
    assert!(exp_top.starts_with("MatrixExponential("), "{exp_top}");
}

#[test]
fn linearalgebra_package_matrix_function() {
    let mf = sym("LinearAlgebra[MatrixFunction](exp, Matrix(Vector(1,0),Vector(0,2)))");
    assert!(mf.starts_with("MatrixFunction("), "{mf}");
    let mf_top = sym("MatrixFunction(exp, Matrix(Vector(1,0),Vector(0,2)))");
    assert!(mf_top.starts_with("MatrixFunction("), "{mf_top}");
}
