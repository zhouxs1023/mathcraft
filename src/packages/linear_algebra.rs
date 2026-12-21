//! Maple `LinearAlgebra` package (partial).
//!
//! Delegates to the symbolic linear algebra implementation in
//! `symbolic::linear_algebra` (and `symbolic::vector_calculus` for
//! `CrossProduct`).

use crate::symbolic::pipeline::Term;

/// Commands exposed by the `LinearAlgebra` package.
pub const COMMANDS: &[&str] = &[
    "Matrix",
    "Vector",
    "Determinant",
    "Eigenvalues",
    "Eigenvectors",
    "Rank",
    "MatrixRank",
    "Inverse",
    "MatrixInverse",
    "Transpose",
    "HermitianTranspose",
    "Norm",
    "DotProduct",
    "CrossProduct",
    "LUDecomposition",
    "QRDecomposition",
    "SVD",
    "SingularValues",
    "IdentityMatrix",
    "ZeroMatrix",
    "DiagonalMatrix",
    "RandomMatrix",
    "Dimension",
    "Trace",
    "GaussianElimination",
    "GaussJordan",
    "ReducedRowEchelonForm",
    "LinearSolve",
    "LeastSquares",
    "NullSpace",
    "GramSchmidt",
    "Basis",
    "Multiply",
    "MatrixMultiply",
    "Normalize",
    "OuterProduct",
    "Angle",
    "Distance",
    "CharacteristicPolynomial",
    "JordanForm",
    "SchurForm",
    "MatrixExponential",
    "MatrixFunction",
];

/// Routes `LinearAlgebra` package commands.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        // Maple matrix inverse in LinearAlgebra is `MatrixInverse`.
        // Accept `Inverse` as a package alias.
        "Inverse" => {
            crate::symbolic::linear_algebra::linear_algebra_command("MatrixInverse", children)
        }
        // Maple documents `SingularValues`; expose `SVD` as a conservative alias.
        "SVD" => crate::symbolic::linear_algebra::linear_algebra_command("SingularValues", children),
        "CrossProduct" => crate::symbolic::vector_calculus::command("CrossProduct", children),
        _ => crate::symbolic::linear_algebra::linear_algebra_command(name, children),
    }
}
