//! Maple-style linear algebra commands.
//!
//! Matrices are represented as `Term::Call("Matrix", rows)` where each row is
//! `Term::Call("Vector", elems)`.  Vectors are `Term::Call("Vector", elems)`.
//! All arithmetic is exact where possible (using [`Value::Exact`]/`Rat`).
//!
//! Commands are dispatched from [`crate::symbolic::calculus::command`].

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::Value;
use rand::Rng;

/// A matrix: rows of exact (or float) values.
type Matrix = Vec<Vec<Value>>;

/// Extract a `Matrix` from a `Term::Call("Matrix", rows)`.
fn extract_matrix(term: &Term) -> Option<Matrix> {
    match term {
        Term::Call(name, args) if name == "Matrix" && !args.is_empty() => {
            let mut rows = Vec::with_capacity(args.len());
            for row_arg in args {
                match row_arg {
                    Term::Call(rname, elems) if rname == "Vector" => {
                        let mut row = Vec::with_capacity(elems.len());
                        for elem in elems {
                            match collapse(elem) {
                                Ok(Some(v)) => row.push(v),
                                _ => return None,
                            }
                        }
                        rows.push(row);
                    }
                    _ => return None,
                }
            }
            Some(rows)
        }
        _ => None,
    }
}

/// Extract a vector (as a flat `Vec<Value>`) from a `Term::Call("Vector", ...)`.
fn extract_vector(term: &Term) -> Option<Vec<Value>> {
    match term {
        Term::Call(name, elems) if name == "Vector" => {
            let mut v = Vec::with_capacity(elems.len());
            for elem in elems {
                match collapse(elem) {
                    Ok(Some(val)) => v.push(val),
                    _ => return None,
                }
            }
            Some(v)
        }
        _ => None,
    }
}

/// Build a `Term::Call("Matrix", rows)` from a `Matrix`.
fn build_matrix(rows: &Matrix) -> Term {
    let row_terms: Vec<Term> = rows
        .iter()
        .map(|row| {
            let elems: Vec<Term> = row.iter().map(|v| Term::Num(*v)).collect();
            Term::Call("Vector".to_owned(), elems)
        })
        .collect();
    Term::Call("Matrix".to_owned(), row_terms)
}

/// Build a `Term::Call("Vector", elems)` from a `Vec<Value>`.
fn build_vector(elems: &[Value]) -> Term {
    let elems: Vec<Term> = elems.iter().map(|v| Term::Num(*v)).collect();
    Term::Call("Vector".to_owned(), elems)
}

// ============================================================================
// Command dispatch
// ============================================================================

/// `linear_algebra_command(name, children)` — lowers Maple linear-algebra
/// commands.  Returns `None` for unknown names.
pub fn linear_algebra_command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Matrix" => matrix_command(children),
        "Vector" => vector_command(children),
        "IdentityMatrix" => identity_matrix_command(children),
        "ZeroMatrix" => zero_matrix_command(children),
        "DiagonalMatrix" => diagonal_matrix_command(children),
        "RandomMatrix" => random_matrix_command(children),
        "Transpose" => transpose_command(children),
        "HermitianTranspose" => hermitian_transpose_command(children),
        "Dimension" => dimension_command(children),
        "Trace" => trace_command(children),
        "Determinant" => determinant_command(children),
        "MatrixInverse" => inverse_command(children),
        "GaussianElimination" => gaussian_elimination_command(children),
        "GaussJordan" => gauss_jordan_command(children),
        "ReducedRowEchelonForm" => gauss_jordan_command(children),
        "LUDecomposition" => lu_decomposition_command(children),
        "QRDecomposition" => qr_decomposition_command(children),
        "SingularValues" => singular_values_command(children),
        "MatrixRank" => rank_command(children),
        "Rank" => rank_command(children),
        "CharacteristicPolynomial" => charpoly_command(children),
        "Eigenvalues" => eigenvalues_command(children),
        "Eigenvectors" => eigenvectors_command(children),
        "JordanForm" => jordan_form_command(children),
        "SchurForm" => schur_form_command(children),
        "MatrixExponential" => inert_matrix_command("MatrixExponential", children),
        "MatrixFunction" => inert_matrix_command("MatrixFunction", children),
        "LinearSolve" => linear_solve_command(children),
        "LeastSquares" => least_squares_command(children),
        "NullSpace" => nullspace_command(children),
        "GramSchmidt" => gram_schmidt_command(children),
        "Basis" => basis_command(children),
        "DotProduct" => dot_product_command(children),
        "OuterProduct" => outer_product_command(children),
        "Angle" => angle_command(children),
        "Distance" => distance_command(children),
        "Multiply" => multiply_command(children),
        "Norm" => norm_command(children),
        "Normalize" => normalize_command(children),
        "MatrixMultiply" => matrix_mul_command(children),
        _ => None,
    }
}

/// Keeps a matrix function call inert; no numeric series evaluation is attempted.
fn inert_matrix_command(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}

// ============================================================================
// Constructors
// ============================================================================

fn as_list(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" || name == "exprseq" => Some(args),
        _ => None,
    }
}

fn as_nonneg_int(term: &Term) -> Option<usize> {
    match collapse(term).ok()?? {
        Value::Exact(r) if r.den == 1 && r.num >= 0 => usize::try_from(r.num).ok(),
        _ => None,
    }
}

fn matrix_from_list_of_lists(term: &Term) -> Option<Matrix> {
    let rows_terms = as_list(term)?;
    if rows_terms.is_empty() {
        return Some(Vec::new());
    }
    // Only accept explicit list-of-lists (conservative; avoids ambiguous 1D list cases).
    if !rows_terms.iter().all(|row| as_list(row).is_some()) {
        return None;
    }
    let mut rows: Matrix = Vec::with_capacity(rows_terms.len());
    let mut expected_cols: Option<usize> = None;
    for row_term in rows_terms {
        let elems = as_list(row_term)?;
        if let Some(cols) = expected_cols {
            if elems.len() != cols {
                return None;
            }
        } else {
            expected_cols = Some(elems.len());
        }
        let mut row = Vec::with_capacity(elems.len());
        for elem in elems {
            row.push(collapse(elem).ok()??);
        }
        rows.push(row);
    }
    Some(rows)
}

/// `Matrix([row1], [row2], ...)` — build a matrix from row vectors.
fn matrix_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    // Matrix([[...], ...]) list-of-lists form.
    if children.len() == 1 {
        if let Some(rows) = matrix_from_list_of_lists(&children[0]) {
            return Some(build_matrix(&rows));
        }
    }
    // Matrix(r,c) / Matrix(r,c,fill) / Matrix(r,c,flat_list) explicit numeric constructors.
    if children.len() == 2 || children.len() == 3 {
        if let (Some(r), Some(c)) = (as_nonneg_int(&children[0]), as_nonneg_int(&children[1])) {
            if children.len() == 2 {
                let rows = vec![vec![Value::from_int(0); c]; r];
                return Some(build_matrix(&rows));
            }
            let third = &children[2];
            if let Some(items) = as_list(third) {
                // Conservative subset: flat scalar list only (no nested lists/vectors/matrices),
                // row-major fill, pad missing entries with 0. Extra entries are rejected.
                if items.iter().any(|item| as_list(item).is_some() || matches!(item, Term::Call(name, _) if name == "Vector" || name == "Matrix")) {
                    // leave unsupported forms unevaluated
                } else if items.len() <= r.saturating_mul(c) {
                    let mut values = Vec::with_capacity(items.len());
                    let mut ok = true;
                    for item in items {
                        match collapse(item).ok().flatten() {
                            Some(value) => values.push(value),
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        let mut rows: Matrix = Vec::with_capacity(r);
                        let mut index = 0usize;
                        for _ in 0..r {
                            let mut row = Vec::with_capacity(c);
                            for _ in 0..c {
                                let value = values.get(index).copied().unwrap_or_else(|| Value::from_int(0));
                                row.push(value);
                                index += 1;
                            }
                            rows.push(row);
                        }
                        return Some(build_matrix(&rows));
                    }
                }
            } else if !matches!(third, Term::Call(name, _) if name == "Vector" || name == "Matrix") {
                if let Some(fill) = collapse(third).ok()? {
                    let rows = vec![vec![fill; c]; r];
                    return Some(build_matrix(&rows));
                }
            }
        }
    }
    let mut rows: Matrix = Vec::with_capacity(children.len());
    for child in children {
        match child {
            Term::Call(name, elems) if name == "Vector" => {
                let mut row = Vec::with_capacity(elems.len());
                for elem in elems {
                    match collapse(elem) {
                        Ok(Some(v)) => row.push(v),
                        _ => return None,
                    }
                }
                rows.push(row);
            }
            _ => return None,
        }
    }
    Some(build_matrix(&rows))
}

/// `Vector(e1, e2, ...)` — build a column vector.
fn vector_command(children: &[Term]) -> Option<Term> {
    let mut elems = Vec::with_capacity(children.len());
    for child in children {
        match collapse(child) {
            Ok(Some(v)) => elems.push(v),
            _ => return None,
        }
    }
    Some(build_vector(&elems))
}

/// `IdentityMatrix(n)` — n×n identity matrix.
fn identity_matrix_command(children: &[Term]) -> Option<Term> {
    let n = match children.first() {
        Some(Term::Num(Value::Exact(r))) if r.den == 1 => r.num as usize,
        _ => return None,
    };
    if n == 0 {
        return Some(build_matrix(&Vec::new()));
    }
    let mut rows: Matrix = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = vec![Value::from_int(0); n];
        row[i] = Value::from_int(1);
        rows.push(row);
    }
    Some(build_matrix(&rows))
}

/// `ZeroMatrix(m, n)` — m×n zero matrix.
fn zero_matrix_command(children: &[Term]) -> Option<Term> {
    let (m, n) = match children {
        [Term::Num(Value::Exact(a)), Term::Num(Value::Exact(b))] if a.den == 1 && b.den == 1 => {
            (a.num as usize, b.num as usize)
        }
        _ => return None,
    };
    let rows = vec![vec![Value::from_int(0); n]; m];
    Some(build_matrix(&rows))
}

/// `DiagonalMatrix(V)` — a diagonal matrix from a vector or list.
fn diagonal_matrix_command(children: &[Term]) -> Option<Term> {
    let argument = children.first()?;
    let values: Vec<Value> = match argument {
        Term::Call(name, elems) if name == "Vector" || name == "list" => {
            let mut values = Vec::with_capacity(elems.len());
            for elem in elems {
                values.push(collapse(elem).ok()??);
            }
            values
        }
        _ => return None,
    };
    let n = values.len();
    let mut rows = vec![vec![Value::from_int(0); n]; n];
    for (index, value) in values.into_iter().enumerate() {
        if let Some(entry) = rows.get_mut(index).and_then(|row| row.get_mut(index)) {
            *entry = value;
        }
    }
    Some(build_matrix(&rows))
}

/// `RandomMatrix(r)` / `RandomMatrix(r, c)` — an `r x c` matrix of random
/// integers in `-99..=99`.  `c` defaults to `r` and `r` defaults to zero.
fn random_matrix_command(children: &[Term]) -> Option<Term> {
    let dimension = |term: &Term| -> Option<usize> {
        match collapse(term) {
            Ok(Some(Value::Exact(r))) if r.den == 1 && r.num >= 0 => usize::try_from(r.num).ok(),
            _ => None,
        }
    };
    let (rows, columns) = match children {
        [] => (0, 0),
        [single] => {
            let n = dimension(single)?;
            (n, n)
        }
        [first, second] => (dimension(first)?, dimension(second)?),
        _ => return None,
    };
    if rows == 0 || columns == 0 {
        return Some(build_matrix(&Vec::new()));
    }
    let mut generator = rand::thread_rng();
    let mut data: Matrix = Vec::with_capacity(rows);
    for _ in 0..rows {
        let mut row = Vec::with_capacity(columns);
        for _ in 0..columns {
            let value = generator.gen_range(-99..=99);
            row.push(Value::from_int(value));
        }
        data.push(row);
    }
    Some(build_matrix(&data))
}

// ============================================================================
// Basic operations
// ============================================================================

/// `Transpose(A)` — matrix transpose.
fn transpose_command(children: &[Term]) -> Option<Term> {
    let m = extract_matrix(&children[0])?;
    if m.is_empty() {
        return Some(Term::Call("Matrix".to_owned(), Vec::new()));
    }
    let cols = m[0].len();
    let mut result: Matrix = Vec::with_capacity(cols);
    for j in 0..cols {
        let mut row = Vec::with_capacity(m.len());
        for i in 0..m.len() {
            row.push(m[i][j]);
        }
        result.push(row);
    }
    Some(build_matrix(&result))
}

/// `HermitianTranspose(A)` — conjugate transpose of a matrix.
fn hermitian_transpose_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let columns = matrix.first()?.len();
    if matrix.iter().any(|row| row.len() != columns) {
        return None;
    }
    let mut rows: Matrix = Vec::with_capacity(columns);
    for column in 0..columns {
        let mut row = Vec::with_capacity(matrix.len());
        for source in &matrix {
            row.push(source.get(column)?.conjugate());
        }
        rows.push(row);
    }
    Some(build_matrix(&rows))
}

/// `Dimension(V)` / `Dimension(A)` — length of a vector or `(rows, columns)`.
fn dimension_command(children: &[Term]) -> Option<Term> {
    let argument = children.first()?;
    if let Some(vector) = extract_vector(argument) {
        return Some(Term::Num(Value::from_int(vector.len() as i128)));
    }
    let matrix = extract_matrix(argument)?;
    let rows = matrix.len();
    let columns = matrix.first().map_or(0, Vec::len);
    if matrix.iter().any(|row| row.len() != columns) {
        return None;
    }
    Some(Term::Call(
        "exprseq".to_owned(),
        vec![
            Term::Num(Value::from_int(rows as i128)),
            Term::Num(Value::from_int(columns as i128)),
        ],
    ))
}

/// `Trace(A)` — sum of diagonal elements.
fn trace_command(children: &[Term]) -> Option<Term> {
    let m = extract_matrix(&children[0])?;
    if m.is_empty() || m[0].is_empty() {
        return Some(Term::Num(Value::from_int(0)));
    }
    let n = m.len().min(m[0].len());
    let mut acc = Value::from_int(0);
    for i in 0..n {
        acc = acc.add(m[i][i]);
    }
    Some(Term::Num(acc))
}

/// `Multiply(A, B, ...)` — scalar, matrix, and vector products.
///
/// The arguments are folded left to right.  Scalars scale a vector or matrix,
/// matrix × matrix and matrix × vector use the usual row-by-column rule, and a
/// vector × vector is the dot product.
fn multiply_command(children: &[Term]) -> Option<Term> {
    let (first, rest) = children.split_first()?;
    let mut product = first.clone();
    for factor in rest {
        product = multiply_pair(&product, factor)?;
    }
    Some(product)
}

fn multiply_pair(left: &Term, right: &Term) -> Option<Term> {
    if let (Ok(Some(a)), Ok(Some(b))) = (collapse(left), collapse(right)) {
        return Some(Term::Num(a.mul(b)));
    }
    if let Ok(Some(scalar)) = collapse(left) {
        return scale_term(right, scalar);
    }
    if let Ok(Some(scalar)) = collapse(right) {
        return scale_term(left, scalar);
    }
    if let Some(matrix) = extract_matrix(left) {
        if let Some(vector) = extract_vector(right) {
            return matrix_vector_product(&matrix, &vector);
        }
        if let Some(other) = extract_matrix(right) {
            return matrix_product(&matrix, &other);
        }
        return None;
    }
    if let Some(vector) = extract_vector(left) {
        if let Some(other) = extract_vector(right) {
            if vector.len() != other.len() {
                return None;
            }
            let mut total = Value::from_int(0);
            for (a, b) in vector.iter().zip(other.iter()) {
                total = total.add(a.mul(*b));
            }
            return Some(Term::Num(total));
        }
        if let Some(matrix) = extract_matrix(right) {
            return vector_matrix_product(&vector, &matrix);
        }
    }
    None
}

/// Multiplies every entry of a vector or matrix by `scalar`.
fn scale_term(term: &Term, scalar: Value) -> Option<Term> {
    if let Some(vector) = extract_vector(term) {
        let scaled: Vec<Value> = vector.iter().map(|value| value.mul(scalar)).collect();
        return Some(build_vector(&scaled));
    }
    if let Some(matrix) = extract_matrix(term) {
        let scaled: Matrix = matrix
            .iter()
            .map(|row| row.iter().map(|value| value.mul(scalar)).collect())
            .collect();
        return Some(build_matrix(&scaled));
    }
    None
}

/// The matrix product `A B`, or `None` when the dimensions do not agree.
fn matrix_product(a: &Matrix, b: &Matrix) -> Option<Term> {
    if a.is_empty() || b.is_empty() || a[0].len() != b.len() {
        return None;
    }
    let rows = a.len();
    let columns = b[0].len();
    let inner = b.len();
    let mut result: Matrix = Vec::with_capacity(rows);
    for row in a {
        if row.len() != inner {
            return None;
        }
        let mut out = Vec::with_capacity(columns);
        for column in 0..columns {
            let mut total = Value::from_int(0);
            for (k, value) in row.iter().enumerate() {
                total = total.add(value.mul(*b.get(k)?.get(column)?));
            }
            out.push(total);
        }
        result.push(out);
    }
    Some(build_matrix(&result))
}

/// The matrix-vector product `A v`.
fn matrix_vector_product(a: &Matrix, v: &[Value]) -> Option<Term> {
    if a.is_empty() {
        return Some(build_vector(&[]));
    }
    if a.iter().any(|row| row.len() != v.len()) {
        return None;
    }
    let mut result = Vec::with_capacity(a.len());
    for row in a {
        let mut total = Value::from_int(0);
        for (value, factor) in row.iter().zip(v.iter()) {
            total = total.add(value.mul(*factor));
        }
        result.push(total);
    }
    Some(build_vector(&result))
}

/// The row-vector times matrix product `v A`.
fn vector_matrix_product(v: &[Value], a: &Matrix) -> Option<Term> {
    let columns = a.first()?.len();
    if a.len() != v.len() || a.iter().any(|row| row.len() != columns) {
        return None;
    }
    let mut result = Vec::with_capacity(columns);
    for column in 0..columns {
        let mut total = Value::from_int(0);
        for (row, factor) in a.iter().zip(v.iter()) {
            total = total.add(row.get(column)?.mul(*factor));
        }
        result.push(total);
    }
    Some(build_vector(&result))
}

/// `DotProduct(u, v)` — dot product of two vectors.
///
/// Accepts Maple's optional `conjugate=true|false` option (3rd arg).  Current
/// numeric values are real/rational, so conjugation is an identity; the option
/// is accepted for Maple-call compatibility.
fn dot_product_command(children: &[Term]) -> Option<Term> {
    let u = extract_vector(children.first()?)?;
    let v = extract_vector(children.get(1)?)?;
    if u.len() != v.len() {
        return None;
    }
    if let Some(opt) = children.get(2) {
        // Only accept Maple's conjugate option; unknown options stay unevaluated.
        let _conjugate = dot_product_conjugate_option(opt)?;
    }
    let mut acc = Value::from_int(0);
    for (a, b) in u.iter().zip(v.iter()) {
        acc = acc.add(a.mul(*b));
    }
    Some(Term::Num(acc))
}

fn dot_product_conjugate_option(term: &Term) -> Option<bool> {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            let key = match &args[0] {
                Term::Var(s) => s.as_str(),
                Term::Const(s) => *s,
                _ => return None,
            };
            if key != "conjugate" {
                return None;
            }
            let val = match &args[1] {
                Term::Var(s) => s.as_str(),
                Term::Const(s) => *s,
                _ => return None,
            };
            match val {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            }
        }
        Term::Var(s) if s == "conjugate" => Some(true),
        Term::Const(s) if *s == "conjugate" => Some(true),
        _ => None,
    }
}

/// `OuterProduct(u, v)` — the matrix `u v^T` (no conjugation, like `DotProduct`).
fn outer_product_command(children: &[Term]) -> Option<Term> {
    let u = extract_vector(children.first()?)?;
    let v = extract_vector(children.get(1)?)?;
    let mut rows: Matrix = Vec::with_capacity(u.len());
    for left in &u {
        let row: Vec<Value> = v.iter().map(|right| left.mul(*right)).collect();
        rows.push(row);
    }
    Some(build_matrix(&rows))
}

/// `Angle(u, v)` — the angle between two vectors, `arccos((u·v)/|u||v|)`.
fn angle_command(children: &[Term]) -> Option<Term> {
    let u = extract_vector(children.first()?)?;
    let v = extract_vector(children.get(1)?)?;
    if u.len() != v.len() || u.is_empty() {
        return None;
    }
    let mut dot = Value::from_int(0);
    let mut u_squared = Value::from_int(0);
    let mut v_squared = Value::from_int(0);
    for (left, right) in u.iter().zip(v.iter()) {
        dot = dot.add(left.mul(*right));
        u_squared = u_squared.add(left.mul(*left));
        v_squared = v_squared.add(right.mul(*right));
    }
    let denominator = u_squared.sqrt().mul(v_squared.sqrt());
    if denominator.is_zero() {
        return None;
    }
    let ratio = dot.div(denominator).to_f64();
    if !ratio.is_finite() || ratio > 1.0 + 1e-9 || ratio < -1.0 - 1e-9 {
        return None;
    }
    let ratio = ratio.clamp(-1.0, 1.0);
    if ratio.abs() <= 1e-12 {
        let half = Term::Num(Value::from_int(1).div(Value::from_int(2)));
        return Some(Term::Op(
            OpKind::Mul,
            vec![half, Term::Const("pi")],
        ));
    }
    if (ratio - 1.0).abs() <= 1e-12 {
        return Some(Term::Num(Value::from_int(0)));
    }
    if (ratio + 1.0).abs() <= 1e-12 {
        return Some(Term::Const("pi"));
    }
    Some(Term::Num(Value::Float(ratio.acos())))
}

/// `Distance(u, v)` — Euclidean distance between two vectors.
fn distance_command(children: &[Term]) -> Option<Term> {
    let u = extract_vector(children.first()?)?;
    let v = extract_vector(children.get(1)?)?;
    if u.len() != v.len() {
        return None;
    }
    let mut total = Value::from_int(0);
    for (left, right) in u.iter().zip(v.iter()) {
        let difference = left.sub(*right);
        total = total.add(difference.mul(difference));
    }
    Some(Term::Num(total.sqrt()))
}

/// `Norm(v)` / `Norm(A, p)` — vector and matrix norms.
///
/// Maple defaults to the infinity norm for both vectors and matrices.  Explicit
/// orders `0`, `1`, `2`, `infinity`, `-infinity`, `Euclidean`, and `Frobenius`
/// are supported; other positive orders use floating-point arithmetic.
/// `conjugate=true|false` is accepted for Maple-call compatibility (numeric
/// values are real/rational, so conjugation is an identity).
fn norm_command(children: &[Term]) -> Option<Term> {
    let mut order: Option<NormOrder> = None;
    for arg in children.iter().skip(1) {
        if norm_conjugate_option(arg).is_some() {
            continue;
        }
        if order.is_none() {
            order = Some(norm_order(arg)?);
        } else {
            // Unknown extra argument.
            return None;
        }
    }
    if let Some(vector) = extract_vector(children.first()?) {
        return vector_norm(&vector, order.unwrap_or(NormOrder::Infinity));
    }
    if let Some(matrix) = extract_matrix(children.first()?) {
        return matrix_norm(&matrix, order.unwrap_or(NormOrder::Infinity));
    }
    None
}

#[derive(Clone, Copy)]
enum NormOrder {
    Zero,
    One,
    Two,
    Infinity,
    NegativeInfinity,
    Frobenius,
    General(f64),
}

/// Reads the optional norm-order argument.  Returns `None` for an argument the
/// command does not understand, which leaves the call unevaluated.
fn norm_conjugate_option(term: &Term) -> Option<bool> {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            let key = match &args[0] {
                Term::Var(s) => s.as_str(),
                Term::Const(s) => *s,
                _ => return None,
            };
            if key != "conjugate" {
                return None;
            }
            let val = match &args[1] {
                Term::Var(s) => s.as_str(),
                Term::Const(s) => *s,
                _ => return None,
            };
            match val {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            }
        }
        Term::Var(s) if s == "conjugate" => Some(true),
        Term::Const(s) if *s == "conjugate" => Some(true),
        _ => None,
    }
}

fn norm_order(term: &Term) -> Option<NormOrder> {
    match term {
        Term::Const("infinity") => Some(NormOrder::Infinity),
        Term::Var(name) if name == "infinity" => Some(NormOrder::Infinity),
        Term::Op(OpKind::Neg, parts)
            if matches!(parts.as_slice(), [Term::Const("infinity")]) =>
        {
            Some(NormOrder::NegativeInfinity)
        }
        Term::Const(name) if name.eq_ignore_ascii_case("frobenius") => {
            Some(NormOrder::Frobenius)
        }
        Term::Var(name) if name.eq_ignore_ascii_case("frobenius") => {
            Some(NormOrder::Frobenius)
        }
        Term::Const(name) if name.eq_ignore_ascii_case("euclidean") => Some(NormOrder::Two),
        Term::Var(name) if name.eq_ignore_ascii_case("euclidean") => Some(NormOrder::Two),
        _ => match collapse(term) {
            Ok(Some(Value::Exact(r))) if r.den == 1 && r.num == 0 => Some(NormOrder::Zero),
            Ok(Some(Value::Exact(r))) if r.den == 1 && r.num == 1 => Some(NormOrder::One),
            Ok(Some(Value::Exact(r))) if r.den == 1 && r.num == 2 => Some(NormOrder::Two),
            Ok(Some(Value::Float(f))) if f.is_infinite() => Some(if f.is_sign_negative() {
                NormOrder::NegativeInfinity
            } else {
                NormOrder::Infinity
            }),
            Ok(Some(value)) if value.to_f64().is_finite() && value.to_f64() >= 0.0 => {
                Some(NormOrder::General(value.to_f64()))
            }
            _ => None,
        },
    }
}

/// A vector `p`-norm.
fn vector_norm(vector: &[Value], order: NormOrder) -> Option<Term> {
    let magnitudes: Vec<Value> = vector.iter().map(|value| value.abs()).collect();
    match order {
        NormOrder::Zero => {
            let count = magnitudes.iter().filter(|value| !value.is_zero()).count();
            Some(Term::Num(Value::from_int(count as i128)))
        }
        NormOrder::One => {
            let mut total = Value::from_int(0);
            for value in &magnitudes {
                total = total.add(*value);
            }
            Some(Term::Num(total))
        }
        NormOrder::Two | NormOrder::Frobenius => {
            let mut total = Value::from_int(0);
            for value in &magnitudes {
                total = total.add(value.mul(*value));
            }
            Some(Term::Num(total.sqrt()))
        }
        NormOrder::Infinity => {
            let maximum = magnitudes
                .into_iter()
                .max_by(|a, b| a.to_f64().total_cmp(&b.to_f64()))?;
            Some(Term::Num(maximum))
        }
        NormOrder::NegativeInfinity => {
            let minimum = magnitudes
                .into_iter()
                .min_by(|a, b| a.to_f64().total_cmp(&b.to_f64()))?;
            Some(Term::Num(minimum))
        }
        NormOrder::General(p) => {
            if p == 0.0 {
                return vector_norm(vector, NormOrder::Zero);
            }
            let mut total = 0.0;
            for value in &magnitudes {
                total += value.to_f64().powf(p);
            }
            Some(Term::Num(Value::Float(total.powf(1.0 / p))))
        }
    }
}

/// A matrix `p`-norm.  The default infinity norm is the largest absolute row
/// sum; `1` is the largest absolute column sum; `2` is the spectral norm.
fn matrix_norm(matrix: &Matrix, order: NormOrder) -> Option<Term> {
    let columns = matrix.first()?.len();
    if matrix.iter().any(|row| row.len() != columns) {
        return None;
    }
    match order {
        NormOrder::One => {
            let mut best = Value::from_int(0);
            for column in 0..columns {
                let mut total = Value::from_int(0);
                for row in matrix {
                    total = total.add(row.get(column)?.abs());
                }
                if total.to_f64() > best.to_f64() {
                    best = total;
                }
            }
            Some(Term::Num(best))
        }
        NormOrder::Infinity => {
            let mut best = Value::from_int(0);
            for row in matrix {
                let mut total = Value::from_int(0);
                for value in row {
                    total = total.add(value.abs());
                }
                if total.to_f64() > best.to_f64() {
                    best = total;
                }
            }
            Some(Term::Num(best))
        }
        NormOrder::Two => {
            let values = singular_value_list(matrix)?;
            Some(Term::Num(*values.first()?))
        }
        NormOrder::Frobenius => {
            let mut total = Value::from_int(0);
            for row in matrix {
                for value in row {
                    total = total.add(value.mul(*value));
                }
            }
            Some(Term::Num(total.sqrt()))
        }
        NormOrder::Zero | NormOrder::NegativeInfinity => None,
        NormOrder::General(p) => {
            let mut total = 0.0;
            for row in matrix {
                for value in row {
                    total += value.abs().to_f64().powf(p);
                }
            }
            Some(Term::Num(Value::Float(total.powf(1.0 / p))))
        }
    }
}

/// The singular values of a numeric matrix, in decreasing order.
///
/// Exact eigenvalues of `A^T A` are used when its dimension is one or two, and
/// diagonal matrices are read off directly.  Other matrices stay unevaluated.
fn singular_value_list(matrix: &Matrix) -> Option<Vec<Value>> {
    let rows = matrix.len();
    let columns = matrix.first()?.len();
    if matrix.iter().any(|row| row.len() != columns) {
        return None;
    }
    if rows == 0 || columns == 0 {
        return Some(Vec::new());
    }
    let mut values = if columns <= 2 {
        let gram = gram_matrix(matrix)?;
        let eigenvalues = eigenvalue_list(&gram)?;
        eigenvalues
            .into_iter()
            .map(Value::sqrt)
            .collect::<Vec<_>>()
    } else if rows <= 2 {
        let transposed = transpose_matrix(matrix);
        let gram = gram_matrix(&transposed)?;
        let eigenvalues = eigenvalue_list(&gram)?;
        eigenvalues.into_iter().map(Value::sqrt).collect::<Vec<_>>()
    } else if is_diagonal_matrix(matrix) {
        (0..rows.min(columns))
            .map(|index| matrix.get(index)?.get(index).map(|value| value.abs()))
            .collect::<Option<Vec<_>>>()?
    } else {
        return None;
    };
    // Maple returns min(m,n) singular values, including zeros.
    values.sort_by(|a, b| b.to_f64().total_cmp(&a.to_f64()));
    Some(values)
}

/// The transpose of a numeric matrix (used for `A A^T`).
fn transpose_matrix(matrix: &Matrix) -> Matrix {
    let columns = matrix.first().map_or(0, Vec::len);
    let mut result = Vec::with_capacity(columns);
    for column in 0..columns {
        let mut row = Vec::with_capacity(matrix.len());
        for source in matrix {
            row.push(source[column]);
        }
        result.push(row);
    }
    result
}

/// `SingularValues(A)` — the singular values as a column vector, largest first.
fn singular_values_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    Some(build_vector(&singular_value_list(&matrix)?))
}

/// `LeastSquares(A, b)` — the vector `x` minimizing `|A x - b|`.
///
/// The normal equations `A^T A x = A^T b` are solved exactly.  Matrices whose
/// columns are linearly dependent stay unevaluated rather than returning a
/// non-unique minimizer.
fn least_squares_command(children: &[Term]) -> Option<Term> {
    let a = extract_matrix(children.first()?)?;
    let b = extract_vector(children.get(1)?)?;
    let rows = a.len();
    let columns = a.first()?.len();
    if rows == 0 || columns == 0 || b.len() != rows || a.iter().any(|row| row.len() != columns) {
        return None;
    }
    let mut normal = vec![vec![Value::from_int(0); columns]; columns];
    let mut rhs = vec![Value::from_int(0); columns];
    for i in 0..columns {
        for j in 0..columns {
            let mut total = Value::from_int(0);
            for row in &a {
                total = total.add(row.get(i)?.mul(*row.get(j)?));
            }
            *normal.get_mut(i)?.get_mut(j)? = total;
        }
        let mut total = Value::from_int(0);
        for (row, value) in a.iter().zip(b.iter()) {
            total = total.add(row.get(i)?.mul(*value));
        }
        *rhs.get_mut(i)? = total;
    }
    solve_exact_system(&normal, &rhs).map(|solution| build_vector(&solution))
}

/// Solves the square system `A x = b` exactly, or returns `None`.
fn solve_exact_system(a: &Matrix, b: &[Value]) -> Option<Vec<Value>> {
    let n = a.len();
    if n == 0 || b.len() != n || a.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut augmented: Vec<Vec<Value>> = Vec::with_capacity(n);
    for (row, value) in a.iter().zip(b.iter()) {
        let mut extended = row.clone();
        extended.push(*value);
        augmented.push(extended);
    }
    for column in 0..n {
        let pivot = (column..n).find(|row| {
            augmented
                .get(*row)
                .and_then(|values| values.get(column))
                .is_some_and(|value| !value.is_zero())
        })?;
        augmented.swap(column, pivot);
        let pivot_value = *augmented.get(column)?.get(column)?;
        for value in augmented.get_mut(column)? {
            *value = value.div(pivot_value);
        }
        for row in 0..n {
            if row == column {
                continue;
            }
            let factor = *augmented.get(row)?.get(column)?;
            if factor.is_zero() {
                continue;
            }
            let pivot_row = augmented.get(column)?.clone();
            let target = augmented.get_mut(row)?;
            for (value, pivot_value) in target.iter_mut().zip(pivot_row.iter()) {
                *value = value.sub(factor.mul(*pivot_value));
            }
        }
    }
    (!augmented.is_empty()).then(|| {
        augmented
            .iter()
            .filter_map(|row| row.last().copied())
            .collect()
    })
}

/// `A^T A` for a numeric matrix.
fn gram_matrix(matrix: &Matrix) -> Option<Matrix> {
    let columns = matrix.first()?.len();
    if matrix.iter().any(|row| row.len() != columns) {
        return None;
    }
    let mut result = vec![vec![Value::from_int(0); columns]; columns];
    for i in 0..columns {
        for j in 0..columns {
            let mut total = Value::from_int(0);
            for row in matrix {
                total = total.add(row.get(i)?.mul(*row.get(j)?));
            }
            if let Some(entry) = result.get_mut(i).and_then(|values| values.get_mut(j)) {
                *entry = total;
            }
        }
    }
    Some(result)
}

fn is_diagonal_matrix(matrix: &Matrix) -> bool {
    matrix.iter().enumerate().all(|(i, row)| {
        row.iter().enumerate().all(|(j, value)| {
            i == j || value.is_zero()
        })
    })
}

/// `Normalize(V)` / `Normalize(A, p)` — divide by the infinity norm (or `p`).
fn normalize_command(children: &[Term]) -> Option<Term> {
    let order = match children.get(1) {
        Some(term) => norm_order(term)?,
        None => NormOrder::Infinity,
    };
    let argument = children.first()?;
    if let Some(vector) = extract_vector(argument) {
        let Term::Num(norm) = vector_norm(&vector, order)? else {
            return None;
        };
        if norm.is_zero() {
            return None;
        }
        let scaled: Vec<Value> = vector.iter().map(|value| value.div(norm)).collect();
        return Some(build_vector(&scaled));
    }
    let matrix = extract_matrix(argument)?;
    let Term::Num(norm) = matrix_norm(&matrix, order)? else {
        return None;
    };
    if norm.is_zero() {
        return None;
    }
    let scaled: Matrix = matrix
        .iter()
        .map(|row| row.iter().map(|value| value.div(norm)).collect())
        .collect();
    Some(build_matrix(&scaled))
}

/// `MatrixMultiply(A, B)` — matrix multiplication.
fn matrix_mul_command(children: &[Term]) -> Option<Term> {
    let a = extract_matrix(&children[0])?;
    let b = extract_matrix(&children[1])?;
    matrix_product(&a, &b)
}

// ============================================================================
// Determinant and inverse (Gaussian elimination over exact rationals)
// ============================================================================

/// `Determinant(A)` — determinant via Gaussian elimination.
fn determinant_command(children: &[Term]) -> Option<Term> {
    let m = extract_matrix(&children[0])?;
    let n = m.len();
    if n == 0 {
        return Some(Term::Num(Value::from_int(1)));
    }
    if m.iter().any(|row| row.len() != n) {
        return None; // not square
    }
    // Work on a copy of exact values.
    let mut mat: Vec<Vec<Value>> = m;
    let mut det = Value::from_int(1);
    for col in 0..n {
        // Find pivot.
        let mut pivot = None;
        for row in col..n {
            if !mat[row][col].is_zero() {
                pivot = Some(row);
                break;
            }
        }
        let Some(pivot) = pivot else {
            return Some(Term::Num(Value::from_int(0)));
        };
        if pivot != col {
            mat.swap(col, pivot);
            det = det.neg();
        }
        let pivot_val = mat[col][col];
        det = det.mul(pivot_val);
        for row in col + 1..n {
            if mat[row][col].is_zero() {
                continue;
            }
            let factor = mat[row][col].div(pivot_val);
            for k in col..n {
                mat[row][k] = mat[row][k].sub(factor.mul(mat[col][k]));
            }
        }
    }
    Some(Term::Num(det))
}

/// `MatrixInverse(A)` — inverse via Gauss-Jordan elimination.
fn inverse_command(children: &[Term]) -> Option<Term> {
    let m = extract_matrix(&children[0])?;
    let n = m.len();
    if n == 0 {
        return Some(Term::Call("Matrix".to_owned(), Vec::new()));
    }
    if m.iter().any(|row| row.len() != n) {
        return None;
    }
    // Build augmented matrix [A | I].
    let mut aug: Vec<Vec<Value>> = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = Vec::with_capacity(2 * n);
        for j in 0..n {
            row.push(m[i][j]);
        }
        for j in 0..n {
            row.push(if i == j {
                Value::from_int(1)
            } else {
                Value::from_int(0)
            });
        }
        aug.push(row);
    }
    // Gauss-Jordan.
    for col in 0..n {
        // Find pivot.
        let mut pivot = None;
        for row in col..n {
            if !aug[row][col].is_zero() {
                pivot = Some(row);
                break;
            }
        }
        let Some(pivot) = pivot else {
            return None; // singular
        };
        if pivot != col {
            aug.swap(col, pivot);
        }
        let pivot_val = aug[col][col];
        for j in 0..2 * n {
            aug[col][j] = aug[col][j].div(pivot_val);
        }
        for row in 0..n {
            if row == col || aug[row][col].is_zero() {
                continue;
            }
            let factor = aug[row][col];
            for j in 0..2 * n {
                aug[row][j] = aug[row][j].sub(factor.mul(aug[col][j]));
            }
        }
    }
    // Extract right half.
    let mut inv_rows: Matrix = Vec::with_capacity(n);
    for i in 0..n {
        inv_rows.push(aug[i][n..].to_vec());
    }
    Some(build_matrix(&inv_rows))
}

/// `GaussianElimination(A)` — the upper echelon factor `U` of `A`.
///
/// The pivots are used as found (they are not scaled to one) and only the
/// entries below each pivot are cleared, matching Maple's plain Gaussian
/// elimination output.
fn gaussian_elimination_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let rows = matrix.len();
    let columns = matrix.first()?.len();
    if matrix.iter().any(|row| row.len() != columns) {
        return None;
    }
    let mut working = matrix;
    let mut pivot_row = 0usize;
    for column in 0..columns {
        if pivot_row >= rows {
            break;
        }
        let Some(found) = (pivot_row..rows).find(|row| {
            working
                .get(*row)
                .and_then(|values| values.get(column))
                .is_some_and(|value| !value.is_zero())
        }) else {
            continue;
        };
        working.swap(pivot_row, found);
        let pivot = *working.get(pivot_row)?.get(column)?;
        for row in pivot_row + 1..rows {
            let factor = *working.get(row)?.get(column)?;
            if factor.is_zero() {
                continue;
            }
            let factor = factor.div(pivot);
            let pivot_values = working.get(pivot_row)?.clone();
            let target = working.get_mut(row)?;
            for (value, pivot_value) in target.iter_mut().zip(pivot_values.iter()) {
                *value = value.sub(factor.mul(*pivot_value));
            }
        }
        pivot_row += 1;
    }
    Some(build_matrix(&working))
}

/// `GaussJordan(A)` / `ReducedRowEchelonForm(A)` — the reduced row echelon form.
fn gauss_jordan_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let (reduced, _) = rref(&matrix)?;
    Some(build_matrix(&reduced))
}

/// `LUDecomposition(A)` — `P, L, U` with `A = P L U`.
///
/// Partial pivoting chooses the largest available pivot.  The returned
/// expression sequence is ordered `P, L, U`, like Maple's default.
fn lu_decomposition_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut lu = matrix;
    let mut permutation: Vec<usize> = (0..n).collect();
    for column in 0..n {
        let pivot = (column..n)
            .filter(|row| {
                lu.get(*row)
                    .and_then(|values| values.get(column))
                    .is_some_and(|value| !value.is_zero())
            })
            .max_by(|a, b| {
                let left = lu[*a][column].abs().to_f64();
                let right = lu[*b][column].abs().to_f64();
                left.total_cmp(&right)
            })?;
        if pivot != column {
            lu.swap(column, pivot);
            permutation.swap(column, pivot);
        }
        let pivot_value = *lu.get(column)?.get(column)?;
        for row in column + 1..n {
            let factor = lu[row][column].div(pivot_value);
            *lu.get_mut(row)?.get_mut(column)? = factor;
            for j in column + 1..n {
                lu[row][j] = lu[row][j].sub(factor.mul(lu[column][j]));
            }
        }
    }
    let mut lower = vec![vec![Value::from_int(0); n]; n];
    let mut upper = vec![vec![Value::from_int(0); n]; n];
    for i in 0..n {
        for j in 0..n {
            if i > j {
                lower[i][j] = lu[i][j];
            } else {
                upper[i][j] = lu[i][j];
            }
            if i == j {
                lower[i][j] = Value::from_int(1);
            }
        }
    }
    let mut p = vec![vec![Value::from_int(0); n]; n];
    for i in 0..n {
        for j in 0..n {
            if permutation[j] == i {
                p[i][j] = Value::from_int(1);
            }
        }
    }
    Some(Term::Call(
        "exprseq".to_owned(),
        vec![build_matrix(&p), build_matrix(&lower), build_matrix(&upper)],
    ))
}

/// `QRDecomposition(A)` — `Q, R` with `A = Q R` via Gram-Schmidt.
///
/// `Q` has orthonormal columns and `R` is upper triangular.  Full-column-rank
/// numeric matrices with at least as many rows as columns are supported.
fn qr_decomposition_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let rows = matrix.len();
    let columns = matrix.first()?.len();
    if rows == 0 || columns == 0 || rows < columns || matrix.iter().any(|row| row.len() != columns)
    {
        return None;
    }
    // Columns of the input, in order.
    let mut source_columns: Vec<Vec<Value>> = Vec::with_capacity(columns);
    for column in 0..columns {
        let mut values = Vec::with_capacity(rows);
        for row in &matrix {
            values.push(*row.get(column)?);
        }
        source_columns.push(values);
    }
    let mut orthonormal: Vec<Vec<Value>> = Vec::with_capacity(columns);
    let mut upper = vec![vec![Value::from_int(0); columns]; columns];
    for column in 0..columns {
        let mut work = source_columns[column].clone();
        for previous in 0..column {
            let mut projection = Value::from_int(0);
            for (value, direction) in source_columns[column].iter().zip(orthonormal[previous].iter())
            {
                projection = projection.add(value.mul(*direction));
            }
            *upper.get_mut(previous)?.get_mut(column)? = projection;
            for (value, direction) in work.iter_mut().zip(orthonormal[previous].iter()) {
                *value = value.sub(projection.mul(*direction));
            }
        }
        let mut squared = Value::from_int(0);
        for value in &work {
            squared = squared.add(value.mul(*value));
        }
        let norm = squared.sqrt();
        if norm.is_zero() {
            return None;
        }
        *upper.get_mut(column)?.get_mut(column)? = norm;
        let direction: Vec<Value> = work.iter().map(|value| value.div(norm)).collect();
        orthonormal.push(direction);
    }
    let q = build_matrix_columns(&orthonormal);
    let r = build_matrix(&upper);
    Some(Term::Call("exprseq".to_owned(), vec![q, r]))
}

/// `MatrixRank(A)` — rank via Gaussian elimination.
fn rank_command(children: &[Term]) -> Option<Term> {
    let m = extract_matrix(&children[0])?;
    if m.is_empty() {
        return Some(Term::Num(Value::from_int(0)));
    }
    let rows = m.len();
    let cols = m[0].len();
    let mut mat = m;
    let mut rank = 0;
    for col in 0..cols {
        if rank >= rows {
            break;
        }
        let mut pivot = None;
        for row in rank..rows {
            if !mat[row][col].is_zero() {
                pivot = Some(row);
                break;
            }
        }
        if let Some(pivot) = pivot {
            mat.swap(rank, pivot);
            let pivot_val = mat[rank][col];
            for j in col..cols {
                mat[rank][j] = mat[rank][j].div(pivot_val);
            }
            for row in 0..rows {
                if row != rank && !mat[row][col].is_zero() {
                    let factor = mat[row][col];
                    for j in col..cols {
                        mat[row][j] = mat[row][j].sub(factor.mul(mat[rank][j]));
                    }
                }
            }
            rank += 1;
        }
    }
    Some(Term::Num(Value::from_int(rank as i128)))
}

// ============================================================================
// Characteristic polynomial
// ============================================================================

/// `CharacteristicPolynomial(A, x)` — det(A - x*I).
fn charpoly_command(children: &[Term]) -> Option<Term> {
    let m = extract_matrix(&children[0])?;
    let n = m.len();
    if n == 0 || m.iter().any(|row| row.len() != n) {
        return None;
    }
    let x = &children[1];

    // Build A - x*I symbolically as a matrix of Terms, then compute
    // determinant via expansion (cofactor) for small n.
    // det(A - xI) where A - xI has entries a_ij - x*delta_ij.
    // Use symbolic determinant: sum over permutations is too slow;
    // instead use Gaussian elimination symbolically... complex.
    // For now, use a recursive cofactor expansion on symbolic entries.
    let mut mat: Vec<Vec<Term>> = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = Vec::with_capacity(n);
        for j in 0..n {
            let entry = if i == j {
                Term::Op(
                    OpKind::Sub,
                    vec![
                        Term::Num(m[i][j]),
                        Term::Op(OpKind::Mul, vec![x.clone(), Term::Num(Value::from_int(1))]),
                    ],
                )
            } else {
                Term::Num(m[i][j])
            };
            row.push(entry);
        }
        mat.push(row);
    }
    Some(determinant_symbolic(&mat))
}

/// Compute determinant of a symbolic matrix via cofactor expansion.
fn determinant_symbolic(mat: &[Vec<Term>]) -> Term {
    let n = mat.len();
    if n == 0 {
        return Term::Num(Value::from_int(1));
    }
    if n == 1 {
        return mat[0][0].clone();
    }
    if n == 2 {
        // ad - bc
        let a = &mat[0][0];
        let b = &mat[0][1];
        let c = &mat[1][0];
        let d = &mat[1][1];
        return Term::Op(
            OpKind::Sub,
            vec![
                Term::Op(OpKind::Mul, vec![a.clone(), d.clone()]),
                Term::Op(OpKind::Mul, vec![b.clone(), c.clone()]),
            ],
        );
    }
    // Expand along first row.
    let mut result = Term::Num(Value::from_int(0));
    for col in 0..n {
        // Minor: remove row 0, column col.
        let mut minor: Vec<Vec<Term>> = Vec::with_capacity(n - 1);
        for i in 1..n {
            let mut row = Vec::with_capacity(n - 1);
            for j in 0..n {
                if j != col {
                    row.push(mat[i][j].clone());
                }
            }
            minor.push(row);
        }
        let minor_det = determinant_symbolic(&minor);
        let term = Term::Op(OpKind::Mul, vec![mat[0][col].clone(), minor_det]);
        let signed = if col % 2 == 0 {
            term
        } else {
            Term::Op(OpKind::Neg, vec![term])
        };
        result = Term::Op(OpKind::Add, vec![result, signed]);
    }
    result
}

/// `Eigenvalues(A)` — exact eigenvalues for 1×1, 2×2 and triangular matrices.
///
/// Larger non-triangular matrices are left unevaluated instead of returning a
/// characteristic polynomial in place of eigenvalues.
fn eigenvalues_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let values = eigenvalue_list(&matrix)?;
    Some(build_vector(&values))
}

/// `Eigenvectors(A)` — eigenvalues and eigenvectors.
///
/// Default result is the Maple-style expression sequence `values, vectors`,
/// where `values` is a column `Vector` and `vectors` is a `Matrix` whose
/// columns are eigenvectors in the same order.  `output=values` /
/// `output=vectors` (or a list of those names) is accepted.  Unsupported forms
/// (generalized problem, `output=list`) stay unevaluated.
fn eigenvectors_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    // Reject generalized/problem forms we don't support (second arg is a matrix,
    // not an `output=...` option).
    if children.len() > 1 && !matches!(&children[1], Term::Call(name, args) if name == "eq" && args.len() == 2) {
        return None;
    }
    let values = eigenvalue_list(&matrix)?;
    let columns = eigenvector_columns(&matrix, &values)?;
    let vectors = build_matrix_columns(&columns);
    let outputs = [
        ("values", build_vector(&values)),
        ("vectors", vectors),
    ];
    let selection = if children.len() == 1 {
        vec!["values".to_owned(), "vectors".to_owned()]
    } else {
        let selected = output_selection(children, "values")?;
        // Default from output_selection is meaningless here; only accept explicit.
        if selected.is_empty() {
            return None;
        }
        // Reject unsupported output names like "list".
        if selected
            .iter()
            .any(|name| name != "values" && name != "vectors")
        {
            return None;
        }
        selected
    };
    select_outputs(&outputs, &selection)
}

/// One eigenvector column per eigenvalue, or `None` when the null spaces do
/// not supply a full basis.
fn eigenvector_columns(matrix: &Matrix, values: &[Value]) -> Option<Vec<Vec<Value>>> {
    let n = matrix.len();
    let mut columns: Vec<Vec<Value>> = Vec::new();
    for value in values {
        let shifted = shift_matrix(matrix, *value)?;
        for vector in nullspace_basis(&shifted)? {
            if !columns.contains(&vector) {
                columns.push(vector);
            }
            if columns.len() == n {
                break;
            }
        }
        if columns.len() == n {
            break;
        }
    }
    // A triangular matrix can be defective: if the null spaces do not supply a
    // full basis, leave the answer unevaluated instead of returning a matrix
    // with fewer columns than unknowns.
    if columns.len() != n {
        return None;
    }
    Some(columns)
}

/// Reads an output name, unwrapping Maple's unevaluation quotes (`'T'`).
fn output_name(term: &Term) -> Option<String> {
    match term {
        Term::Var(name) => Some(name.clone()),
        Term::Call(name, args) if name == "uneval" && args.len() == 1 => {
            let Term::Var(value) = &args[0] else {
                return None;
            };
            Some(value.clone())
        }
        _ => None,
    }
}

/// Reads the optional `output=...` argument.
///
/// The default selection is used when no `output` option is present.  A single
/// symbol and a list of symbols (`output=['J','Q']`) are both accepted.
fn output_selection(children: &[Term], default: &str) -> Option<Vec<String>> {
    let mut selected = vec![default.to_owned()];
    for option in children.iter().skip(1) {
        match option {
            Term::Call(name, args) if name == "eq" && args.len() == 2 => {
                let Term::Var(key) = &args[0] else {
                    return None;
                };
                if key != "output" {
                    return None;
                }
                selected = match &args[1] {
                    Term::Var(_) | Term::Call(..) => {
                        if let Some(name) = output_name(&args[1]) {
                            vec![name]
                        } else {
                            let Term::Call(list, items) = &args[1] else {
                                return None;
                            };
                            if list != "list" {
                                return None;
                            }
                            let mut names = Vec::with_capacity(items.len());
                            for item in items {
                                names.push(output_name(item)?);
                            }
                            names
                        }
                    }
                    _ => return None,
                };
            }
            _ => return None,
        }
    }
    Some(selected)
}

/// Picks the requested outputs, returning one term or an expression sequence.
fn select_outputs(outputs: &[(&str, Term)], selection: &[String]) -> Option<Term> {
    let mut chosen = Vec::with_capacity(selection.len());
    for name in selection {
        let value = outputs.iter().find(|(key, _)| key == name)?;
        chosen.push(value.1.clone());
    }
    if chosen.len() == 1 {
        chosen.pop()
    } else {
        Some(Term::Call("exprseq".to_owned(), chosen))
    }
}

/// `JordanForm(A)` / `JordanForm(A, output=Q)` — Jordan form and transition.
///
/// Supported for the matrices [`eigenvalue_list`] handles, including the
/// defective 2×2 Jordan block.  Larger non-diagonalizable matrices stay
/// unevaluated.
fn jordan_form_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let values = eigenvalue_list(&matrix)?;
    let mut jordan = vec![vec![Value::from_int(0); n]; n];
    for (index, value) in values.iter().enumerate() {
        jordan[index][index] = *value;
    }
    let columns = match eigenvector_columns(&matrix, &values) {
        Some(columns) => columns,
        None if n == 2 && values[0] == values[1] => {
            jordan[0][1] = Value::from_int(1);
            let shifted = shift_matrix(&matrix, values[0])?;
            let vector = nullspace_basis(&shifted)?.into_iter().next()?;
            let generalized = solve_consistent_system(&shifted, &vector)?;
            vec![vector, generalized]
        }
        None => return None,
    };
    let outputs = [
        ("J", build_matrix(&jordan)),
        ("Q", build_matrix_columns(&columns)),
    ];
    let selection = output_selection(children, "J")?;
    select_outputs(&outputs, &selection)
}

/// Solves a consistent (possibly rank-deficient) system, setting free
/// variables to zero.
fn solve_consistent_system(a: &Matrix, b: &[Value]) -> Option<Vec<Value>> {
    let n = a.len();
    if n == 0 || b.len() != n || a.iter().any(|row| row.len() != n) {
        return None;
    }
    let mut augmented: Vec<Vec<Value>> = Vec::with_capacity(n);
    for (row, value) in a.iter().zip(b.iter()) {
        let mut extended = row.clone();
        extended.push(*value);
        augmented.push(extended);
    }
    let (reduced, pivots) = rref(&augmented)?;
    for row in &reduced {
        let coefficients = row.get(..n)?;
        if coefficients.iter().all(|value| value.is_zero())
            && row.get(n).is_some_and(|value| !value.is_zero())
        {
            return None;
        }
    }
    let mut solution = vec![Value::from_int(0); n];
    for (row, column) in pivots.iter().enumerate() {
        if *column < n {
            *solution.get_mut(*column)? = *reduced.get(row)?.get(n)?;
        }
    }
    Some(solution)
}

/// `SchurForm(A)` / `SchurForm(A, output=['T','Z'])` — Schur form.
///
/// Supports diagonal matrices and real-eigenvalue 2×2 matrices, where `Z` is a
/// rotation built from a real eigenvector.  Complex-eigenvalue matrices and
/// larger non-diagonal matrices stay unevaluated.
fn schur_form_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    let (t, z) = if n == 1 {
        (matrix.clone(), vec![vec![Value::from_int(1)]])
    } else if is_diagonal_matrix(&matrix) {
        (matrix.clone(), identity_values(n))
    } else if n == 2 {
        let values = eigenvalue_list(&matrix)?;
        if values
            .iter()
            .any(|value| matches!(value, Value::Complex(..) | Value::FloatComplex(..)))
        {
            return None;
        }
        let shifted = shift_matrix(&matrix, values[0])?;
        let vector = nullspace_basis(&shifted)?.into_iter().next()?;
        let mut squared = Value::from_int(0);
        for value in &vector {
            squared = squared.add(value.mul(*value));
        }
        let norm = squared.sqrt();
        if norm.is_zero() {
            return None;
        }
        let cosine = vector[0].div(norm);
        let sine = vector[1].div(norm);
        let z = vec![
            vec![cosine, sine.neg()],
            vec![sine, cosine],
        ];
        let z_transpose = transpose_matrix(&z);
        let left = matrix_product_values(&z_transpose, &matrix)?;
        let t = matrix_product_values(&left, &z)?;
        (t, z)
    } else {
        return None;
    };
    let outputs = [("T", build_matrix(&t)), ("Z", build_matrix(&z))];
    let selection = output_selection(children, "T")?;
    select_outputs(&outputs, &selection)
}

/// The `n x n` identity matrix as exact values.
fn identity_values(n: usize) -> Matrix {
    let mut rows = vec![vec![Value::from_int(0); n]; n];
    for (index, row) in rows.iter_mut().enumerate() {
        row[index] = Value::from_int(1);
    }
    rows
}

/// Exact matrix product over [`Value`] entries.
fn matrix_product_values(a: &Matrix, b: &Matrix) -> Option<Matrix> {
    let columns = b.first()?.len();
    if a.first()?.len() != b.len() || b.iter().any(|row| row.len() != columns) {
        return None;
    }
    let mut result = Vec::with_capacity(a.len());
    for row in a {
        if row.len() != b.len() {
            return None;
        }
        let mut output = Vec::with_capacity(columns);
        for column in 0..columns {
            let mut total = Value::from_int(0);
            for (k, value) in row.iter().enumerate() {
                total = total.add(value.mul(*b.get(k)?.get(column)?));
            }
            output.push(total);
        }
        result.push(output);
    }
    Some(result)
}

/// The exact eigenvalues of a small or triangular matrix.
fn eigenvalue_list(matrix: &Matrix) -> Option<Vec<Value>> {
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return None;
    }
    if n == 1 {
        return Some(vec![*matrix.first()?.first()?]);
    }
    if n == 2 {
        let a = *matrix.first()?.first()?;
        let b = *matrix.first()?.get(1)?;
        let c = *matrix.get(1)?.first()?;
        let d = *matrix.get(1)?.get(1)?;
        let trace = a.add(d);
        let determinant = a.mul(d).sub(b.mul(c));
        let discriminant = trace.mul(trace).sub(Value::from_int(4).mul(determinant));
        let root = discriminant.sqrt();
        let two = Value::from_int(2);
        return Some(vec![trace.add(root).div(two), trace.sub(root).div(two)]);
    }
    if is_triangular(matrix) {
        return Some(
            (0..n)
                .map(|index| matrix.get(index)?.get(index).copied())
                .collect::<Option<Vec<_>>>()?,
        );
    }
    None
}

fn is_triangular(matrix: &Matrix) -> bool {
    let n = matrix.len();
    let upper = (0..n).all(|row| {
        (0..row).all(|column| {
            matrix
                .get(row)
                .and_then(|values| values.get(column))
                .is_some_and(|value| value.is_zero())
        })
    });
    let lower = (0..n).all(|row| {
        ((row + 1)..n).all(|column| {
            matrix
                .get(row)
                .and_then(|values| values.get(column))
                .is_some_and(|value| value.is_zero())
        })
    });
    upper || lower
}

/// `A - lambda*I`, used for the eigenvector null space.
fn shift_matrix(matrix: &Matrix, lambda: Value) -> Option<Matrix> {
    let n = matrix.len();
    let mut shifted = Vec::with_capacity(n);
    for (row_index, row) in matrix.iter().enumerate() {
        let mut shifted_row = Vec::with_capacity(row.len());
        for (column_index, value) in row.iter().enumerate() {
            if row_index == column_index {
                shifted_row.push(value.sub(lambda));
            } else {
                shifted_row.push(*value);
            }
        }
        shifted.push(shifted_row);
    }
    Some(shifted)
}

/// Reduced row echelon form and its pivot columns.
fn rref(matrix: &Matrix) -> Option<(Matrix, Vec<usize>)> {
    let rows = matrix.len();
    let columns = matrix.first()?.len();
    if matrix.iter().any(|row| row.len() != columns) {
        return None;
    }
    let mut reduced = matrix.clone();
    let mut pivots = Vec::new();
    let mut pivot_row = 0usize;
    for column in 0..columns {
        if pivot_row >= rows {
            break;
        }
        let Some(found) = (pivot_row..rows).find(|row| {
            reduced
                .get(*row)
                .and_then(|values| values.get(column))
                .is_some_and(|value| !value.is_zero())
        }) else {
            continue;
        };
        reduced.swap(pivot_row, found);
        let pivot = *reduced.get(pivot_row)?.get(column)?;
        let row = reduced.get_mut(pivot_row)?;
        for value in row.iter_mut() {
            *value = value.div(pivot);
        }
        for other in 0..rows {
            if other == pivot_row {
                continue;
            }
            let factor = *reduced.get(other)?.get(column)?;
            if factor.is_zero() {
                continue;
            }
            let pivot_values = reduced.get(pivot_row)?.clone();
            let row = reduced.get_mut(other)?;
            for (value, pivot_value) in row.iter_mut().zip(pivot_values.iter()) {
                *value = value.sub(factor.mul(*pivot_value));
            }
        }
        pivots.push(column);
        pivot_row += 1;
    }
    Some((reduced, pivots))
}

/// A basis for the null space of `matrix`, using the free columns of its RREF.
fn nullspace_basis(matrix: &Matrix) -> Option<Vec<Vec<Value>>> {
    let columns = matrix.first()?.len();
    let (reduced, pivots) = rref(matrix)?;
    let mut basis = Vec::new();
    for free in 0..columns {
        if pivots.contains(&free) {
            continue;
        }
        let mut vector = vec![Value::from_int(0); columns];
        if let Some(entry) = vector.get_mut(free) {
            *entry = Value::from_int(1);
        }
        for (row, column) in pivots.iter().enumerate() {
            let value = *reduced.get(row)?.get(free)?;
            if let Some(entry) = vector.get_mut(*column) {
                *entry = value.neg();
            }
        }
        basis.push(vector);
    }
    Some(basis)
}

fn build_matrix_columns(columns: &[Vec<Value>]) -> Term {
    let rows = columns.first().map_or(0, Vec::len);
    if rows == 0 || columns.is_empty() {
        return Term::Call("Matrix".to_owned(), Vec::new());
    }
    let mut data = vec![vec![Value::from_int(0); columns.len()]; rows];
    for (column_index, column) in columns.iter().enumerate() {
        for (row_index, value) in column.iter().enumerate() {
            if let Some(row) = data.get_mut(row_index)
                && let Some(entry) = row.get_mut(column_index)
            {
                *entry = *value;
            }
        }
    }
    build_matrix(&data)
}

// ============================================================================
// Linear solve
// ============================================================================

/// `LinearSolve(A, b)` — solve A x = b via Gaussian elimination.
fn linear_solve_command(children: &[Term]) -> Option<Term> {
    let a = extract_matrix(&children[0])?;
    let b = extract_vector(&children[1])?;
    let n = a.len();
    if n == 0 || a.iter().any(|row| row.len() != n) || b.len() != n {
        return None;
    }
    // Augmented matrix [A | b].
    let mut aug: Vec<Vec<Value>> = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = Vec::with_capacity(n + 1);
        for j in 0..n {
            row.push(a[i][j]);
        }
        row.push(b[i]);
        aug.push(row);
    }
    // Forward elimination.
    for col in 0..n {
        let mut pivot = None;
        for row in col..n {
            if !aug[row][col].is_zero() {
                pivot = Some(row);
                break;
            }
        }
        let Some(pivot) = pivot else {
            return None;
        };
        aug.swap(col, pivot);
        let pivot_val = aug[col][col];
        for j in col..=n {
            aug[col][j] = aug[col][j].div(pivot_val);
        }
        for row in col + 1..n {
            if aug[row][col].is_zero() {
                continue;
            }
            let factor = aug[row][col];
            for j in col..=n {
                aug[row][j] = aug[row][j].sub(factor.mul(aug[col][j]));
            }
        }
    }
    // Back substitution.
    let mut x = vec![Value::from_int(0); n];
    for i in (0..n).rev() {
        let mut acc = aug[i][n];
        for j in i + 1..n {
            acc = acc.sub(aug[i][j].mul(x[j]));
        }
        x[i] = acc; // aug[i][i] should be 1 after elimination
    }
    Some(build_vector(&x))
}

/// `NullSpace(A)` — a basis for the null space of `A` as a list of vectors.
fn nullspace_command(children: &[Term]) -> Option<Term> {
    let matrix = extract_matrix(children.first()?)?;
    let basis = nullspace_basis(&matrix)?;
    let vectors = basis.iter().map(|vector| build_vector(vector)).collect();
    Some(Term::Call("list".to_owned(), vectors))
}

/// `Basis(list)` / `Basis(set)` / `Basis(A)` — a basis for the span.
///
/// A list argument answers with a list; sets, matrices, and a single vector
/// answer with a set, matching Maple's return type for those forms.
fn basis_command(children: &[Term]) -> Option<Term> {
    let (vectors, as_list) = match children {
        [only] => match only {
            Term::Call(name, elems) if name == "list" || name == "set" => {
                let mut vectors = Vec::with_capacity(elems.len());
                for elem in elems {
                    vectors.push(extract_vector(elem)?);
                }
                (vectors, name == "list")
            }
            Term::Call(name, _) if name == "Matrix" => {
                let matrix = extract_matrix(only)?;
                (matrix, false)
            }
            _ => (vec![extract_vector(only)?], false),
        },
        many if !many.is_empty() => {
            let mut vectors = Vec::with_capacity(many.len());
            for child in many {
                vectors.push(extract_vector(child)?);
            }
            (vectors, false)
        }
        _ => return None,
    };
    if vectors.is_empty() {
        return Some(Term::Call(
            if as_list { "list" } else { "set" }.to_owned(),
            Vec::new(),
        ));
    }
    let dimension = vectors.first()?.len();
    if vectors.iter().any(|vector| vector.len() != dimension) {
        return None;
    }
    let mut independent: Vec<Vec<Value>> = Vec::new();
    for vector in vectors {
        if vector.iter().all(|value| value.is_zero()) {
            continue;
        }
        let mut candidate = independent.clone();
        candidate.push(vector);
        let (_, pivots) = rref(&candidate)?;
        if pivots.len() > independent.len() {
            independent = candidate;
        }
    }
    let terms: Vec<Term> = independent.iter().map(|vector| build_vector(vector)).collect();
    Some(Term::Call(
        if as_list { "list" } else { "set" }.to_owned(),
        terms,
    ))
}

/// `GramSchmidt([v1, v2, ...])` — orthogonalize vectors.
fn gram_schmidt_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    // children[0] should be a Vector of Vectors, or multiple Vector args.
    let vecs: Vec<Vec<Value>> = if children.len() == 1 {
        match extract_vector(&children[0]) {
            Some(_outer) => {
                // outer is actually a vector of vectors? Treat each elem as a vector term.
                // We need to re-extract: children[0] is Vector(Vector(...), Vector(...), ...)
                match &children[0] {
                    Term::Call(_, elems) => {
                        let mut vs = Vec::with_capacity(elems.len());
                        for elem in elems {
                            match extract_vector(elem) {
                                Some(v) => vs.push(v),
                                None => return None,
                            }
                        }
                        vs
                    }
                    _ => return None,
                }
            }
            None => return None,
        }
    } else {
        let mut vs = Vec::with_capacity(children.len());
        for child in children {
            match extract_vector(child) {
                Some(v) => vs.push(v),
                None => return None,
            }
        }
        vs
    };

    if vecs.is_empty() {
        return None;
    }
    let dim = vecs[0].len();
    if vecs.iter().any(|v| v.len() != dim) {
        return None;
    }

    let mut ortho: Vec<Vec<Value>> = Vec::with_capacity(vecs.len());
    for v in &vecs {
        let mut u = v.clone();
        for prev in &ortho {
            // proj = (v · prev / prev · prev) * prev
            let mut num = Value::from_int(0);
            let mut den = Value::from_int(0);
            for (a, b) in v.iter().zip(prev.iter()) {
                num = num.add(a.mul(*b));
            }
            for b in prev.iter() {
                den = den.add(b.mul(*b));
            }
            if den.is_zero() {
                continue;
            }
            let factor = num.div(den);
            for j in 0..dim {
                u[j] = u[j].sub(factor.mul(prev[j]));
            }
        }
        // Skip zero vectors (linearly dependent).
        if u.iter().all(|x| x.is_zero()) {
            continue;
        }
        ortho.push(u);
    }

    // Build output as a Vector of Vectors.
    let row_terms: Vec<Term> = ortho.iter().map(|v| build_vector(v)).collect();
    Some(Term::Call("Vector".to_owned(), row_terms))
}
