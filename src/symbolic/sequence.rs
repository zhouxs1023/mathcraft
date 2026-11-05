#![allow(missing_docs)]
//! Maple sequence and list operations.
//!
//! Provides: `nops`, `op`, `seq`, `map`, `select`, `remove`, `add` (sum),
//! `zip`, `sort`, `member`, `subs`.

/// Number of elements in a list/sequence.
/// Maple: `nops(L)`
pub fn nops(data: &[f64]) -> usize {
    data.len()
}

/// Get the i-th element (1-based) or expand sequence.
/// Maple: `op(i, L)` or `op(L)`
pub fn op(data: &[f64], index: Option<usize>) -> Vec<f64> {
    match index {
        Some(i) => {
            // 1-based indexing (Maple style)
            if i == 0 || i > data.len() {
                vec![]
            } else {
                vec![data[i - 1]]
            }
        }
        None => data.to_vec(),
    }
}

/// Generate a sequence.
/// Maple: `seq(f(i), i=1..n)`
pub fn seq<F>(f: F, start: f64, end: f64) -> Vec<f64>
where
    F: Fn(f64) -> f64,
{
    let mut result = Vec::new();
    let mut i = start;
    while i <= end {
        result.push(f(i));
        i += 1.0;
    }
    result
}

/// Apply function to each element.
/// Maple: `map(f, L)`
pub fn map<F>(f: F, data: &[f64]) -> Vec<f64>
where
    F: Fn(f64) -> f64,
{
    data.iter().map(|&x| f(x)).collect()
}

/// Filter elements by condition.
/// Maple: `select(cond, L)`
pub fn select<F>(cond: F, data: &[f64]) -> Vec<f64>
where
    F: Fn(f64) -> bool,
{
    data.iter().filter(|&&x| cond(x)).copied().collect()
}

/// Remove elements by condition.
/// Maple: `remove(cond, L)`
pub fn remove<F>(cond: F, data: &[f64]) -> Vec<f64>
where
    F: Fn(f64) -> bool,
{
    data.iter().filter(|&&x| !cond(x)).copied().collect()
}

/// Numerical sum of sequence.
/// Maple: `add(f(i), i=1..n)`
pub fn add<F>(f: F, start: f64, end: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    let mut sum = 0.0;
    let mut i = start;
    while i <= end {
        sum += f(i);
        i += 1.0;
    }
    sum
}

/// Pairwise operation on two lists.
/// Maple: `zip(f, L1, L2)`
pub fn zip<F>(f: F, data1: &[f64], data2: &[f64]) -> Vec<f64>
where
    F: Fn(f64, f64) -> f64,
{
    let len = data1.len().min(data2.len());
    (0..len).map(|i| f(data1[i], data2[i])).collect()
}

/// Sort list.
/// Maple: `sort(L)`
pub fn sort(data: &[f64]) -> Vec<f64> {
    let mut result = data.to_vec();
    result.sort_by(|a, b| a.partial_cmp(b).unwrap());
    result
}

/// Membership check.
/// Maple: `member(x, L)`
pub fn member(x: f64, data: &[f64]) -> bool {
    data.iter().any(|&v| (v - x).abs() < 1e-10)
}

/// Substitution (simplified).
/// Maple: `subs(x=a, expr)`
pub fn subs(expr: &str, var: &str, val: f64) -> String {
    // Keep the decimal point so a float value reads back as a float.
    format!("subs({var}={val:?}, {expr})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nops() {
        assert_eq!(nops(&[1.0, 2.0, 3.0]), 3);
    }

    #[test]
    fn test_op() {
        // Maple indexes from 1, so `op(2, [10, 20, 30])` is 20, not 30.
        assert_eq!(op(&[10.0, 20.0, 30.0], Some(2)), vec![20.0]);
        assert_eq!(op(&[10.0, 20.0], None), vec![10.0, 20.0]);
    }

    #[test]
    fn test_seq() {
        let result = seq(|i| i * i, 1.0, 3.0);
        assert_eq!(result, vec![1.0, 4.0, 9.0]);
    }

    #[test]
    fn test_map() {
        let result = map(|x| x * 2.0, &[1.0, 2.0, 3.0]);
        assert_eq!(result, vec![2.0, 4.0, 6.0]);
    }

    #[test]
    fn test_select() {
        let result = select(|x| x > 2.0, &[1.0, 3.0, 2.0, 4.0]);
        assert_eq!(result, vec![3.0, 4.0]);
    }

    #[test]
    fn test_remove() {
        let result = remove(|x| x > 2.0, &[1.0, 3.0, 2.0, 4.0]);
        assert_eq!(result, vec![1.0, 2.0]);
    }

    #[test]
    fn test_add() {
        assert!((add(|i| i * i, 1.0, 3.0) - 14.0).abs() < 1e-10);
    }

    #[test]
    fn test_zip() {
        let result = zip(|a, b| a + b, &[1.0, 2.0], &[10.0, 20.0]);
        assert_eq!(result, vec![11.0, 22.0]);
    }

    #[test]
    fn test_sort() {
        let result = sort(&[3.0, 1.0, 2.0]);
        assert_eq!(result, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_member() {
        assert!(member(2.0, &[1.0, 2.0, 3.0]));
        assert!(!member(4.0, &[1.0, 2.0, 3.0]));
    }

    #[test]
    fn test_subs() {
        assert!(subs("x^2", "x", 3.0).contains("3.0"));
    }
}
