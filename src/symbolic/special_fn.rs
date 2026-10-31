//! Special functions matching Maple's special-function library.
//!
//! Includes: Gamma-related (`lnGAMMA`, `pochhammer`, `erfi`), Bessel-related,
//! Orthogonal polynomials (`LegendreP`, `HermiteH`, `LaguerreL`, `ChebyshevT/U`,
//! `JacobiP`, `GegenbauerC`), Elliptic integrals (`EllipticF/K/E/Pi`),
//! Hypergeometric (`hypergeom`, `LerchPhi`, `AppellF1..F4`),
//! Dirac / Heaviside, Jacobi elliptic (`JacobiSN/CN/AM/Theta1..4`),
//! Lambert W (`LambertW`), Fresnel integrals (`FresnelC/S`).

use crate::symbolic::value::Value;

/// Log-gamma: `ln(GAMMA(x))`.
/// Maple: `lnGAMMA(x)`
pub fn ln_gamma(x: f64) -> f64 {
    libm::lgamma(x)
}

/// Pochhammer symbol (rising factorial): `(x)_n = x*(x+1)*...*(x+n-1)`.
/// Maple: `pochhammer(x, n)`
pub fn pochhammer(x: f64, n: u64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    let mut result = 1.0;
    for i in 0..n {
        result *= x + i as f64;
    }
    result
}

/// Imaginary error function: `erfi(x) = -i * erf(i*x)`.
/// Maple: `erfi(x)`
pub fn erfi(x: f64) -> f64 {
    -std::f64::consts::FRAC_2_SQRT_PI * libm::erf(-x)
}

/// Legendre polynomial of the first kind.
/// Maple: `LegendreP(n, x)`
pub fn legendre_p(n: u64, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    if n == 1 {
        return x;
    }
    // Use recurrence: P_n(x) = ((2n-1)*x*P_{n-1}(x) - (n-1)*P_{n-2}(x)) / n
    let mut p0 = 1.0;
    let mut p1 = x;
    for k in 2..=n {
        let p2 = ((2.0 * k as f64 - 1.0) * x * p1 - (k as f64 - 1.0) * p0) / (k as f64);
        p0 = p1;
        p1 = p2;
    }
    p1
}

/// Legendre function of the second kind.
/// Maple: `LegendreQ(n, x)` — approximate via hypergeometric representation.
pub fn legendre_q(n: u64, x: f64) -> f64 {
    // Approximate: Q_n(x) ≈ 0.5 * ln((1+x)/(1-x)) * P_n(x) - ...
    // Simplified approximation for |x| < 1
    if (x.abs() - 1.0).abs() < 1e-10 {
        return f64::NAN;
    }
    let p_n = legendre_p(n, x);
    0.5 * ((1.0 + x) / (1.0 - x)).ln() * p_n
}

/// Hermite polynomial (physicist's convention).
/// Maple: `HermiteH(n, x)`
pub fn hermite_h(n: u64, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    if n == 1 {
        return 2.0 * x;
    }
    let mut h0 = 1.0;
    let mut h1 = 2.0 * x;
    for k in 2..=n {
        let h2 = 2.0 * x * h1 - 2.0 * (k as f64 - 1.0) * h0;
        h0 = h1;
        h1 = h2;
    }
    h1
}

/// Laguerre polynomial.
/// Maple: `LaguerreL(n, x)`
pub fn laguerre_l(n: u64, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    if n == 1 {
        return 1.0 - x;
    }
    let mut l0 = 1.0;
    let mut l1 = 1.0 - x;
    for k in 2..=n {
        let l2 = ((2.0 * k as f64 - 1.0 - x) * l1 - (k as f64 - 1.0) * l0) / (k as f64);
        l0 = l1;
        l1 = l2;
    }
    l1
}

/// Chebyshev polynomial of the first kind.
/// Maple: `ChebyshevT(n, x)`
pub fn chebyshev_t(n: u64, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    if n == 1 {
        return x;
    }
    let mut t0 = 1.0;
    let mut t1 = x;
    for _k in 2..=n {
        let t2 = 2.0 * x * t1 - t0;
        t0 = t1;
        t1 = t2;
    }
    t1
}

/// Chebyshev polynomial of the second kind.
/// Maple: `ChebyshevU(n, x)`
pub fn chebyshev_u(n: u64, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    if n == 1 {
        return 2.0 * x;
    }
    let mut u0 = 1.0;
    let mut u1 = 2.0 * x;
    for _k in 2..=n {
        let u2 = 2.0 * x * u1 - u0;
        u0 = u1;
        u1 = u2;
    }
    u1
}

/// Jacobi polynomial.
/// Maple: `JacobiP(n, a, b, x)` — simplified approximation.
pub fn jacobi_p(n: u64, a: f64, b: f64, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    // Simplified: use recurrence relation approximation
    let mut p0 = 1.0;
    let mut p1 = 0.5 * (a - b + (a + b + 2.0) * x);
    for k in 2..=n {
        let ak = 2.0 * k as f64 + a + b;
        let bk = (k as f64 + a) * (k as f64 + b);
        let p2 = ((ak - 1.0) * (ak + 1.0) * x * p1 - 2.0 * (k as f64 + a + b) * bk * p0)
            / (2.0 * k as f64 * (k as f64 + a + b));
        p0 = p1;
        p1 = p2;
    }
    p1
}

/// Gegenbauer polynomial.
/// Maple: `GegenbauerC(n, lambda, x)`
pub fn gegenbauer_c(n: u64, lambda: f64, x: f64) -> f64 {
    if lambda == 0.0 {
        return if n == 0 { 1.0 } else { 0.0 };
    }
    // Simplified approximation using Chebyshev relation for lambda = 0.5
    if (lambda - 0.5).abs() < 1e-10 {
        return chebyshev_t(n, x);
    }
    // General approximation
    let mut c0 = 1.0;
    let mut c1 = 2.0 * lambda * x;
    if n == 0 {
        return c0;
    }
    if n == 1 {
        return c1;
    }
    for k in 2..=n {
        let c2 = (2.0 * (k as f64 + lambda - 1.0) * x * c1 - (k as f64 + 2.0 * lambda - 2.0) * c0)
            / (k as f64);
        c0 = c1;
        c1 = c2;
    }
    c1
}

/// Complete elliptic integral of the first kind.
/// Maple: `EllipticK(k)`
pub fn elliptic_k(k: f64) -> f64 {
    // Approximation using arithmetic-geometric mean
    let a = 1.0;
    let b = (1.0 - k * k).sqrt();
    let mut a_n = a;
    let mut b_n = b;
    for _ in 0..10 {
        let a_next = (a_n + b_n) / 2.0;
        let b_next = (a_n * b_n).sqrt();
        a_n = a_next;
        b_n = b_next;
    }
    std::f64::consts::PI / (2.0 * a_n)
}

/// Complete elliptic integral of the second kind.
/// Maple: `EllipticE(k)`
pub fn elliptic_e(k: f64) -> f64 {
    let k2 = k * k;
    // Approximation
    std::f64::consts::PI / 2.0 * (1.0 - k2 / 4.0 - 3.0 * k2 * k2 / 64.0)
}

/// Incomplete elliptic integral of the first kind.
/// Maple: `EllipticF(phi, k)`
pub fn elliptic_f(phi: f64, k: f64) -> f64 {
    // Approximation via series
    let sin_phi = phi.sin();
    let mut sum = 0.0;
    let mut term = phi;
    let k2 = k * k;
    for n in 1..=20 {
        sum += term;
        term *= (2.0 * n as f64 - 1.0) / (2.0 * n as f64) * k2 * sin_phi * sin_phi / (n as f64);
    }
    sum
}

/// Incomplete elliptic integral of the second kind.
/// Maple: `EllipticE(phi, k)`
pub fn elliptic_e_incomplete(phi: f64, k: f64) -> f64 {
    phi - elliptic_f(phi, k) * k * k / 2.0
}

/// Complete elliptic integral of the third kind.
/// Maple: `EllipticPi(n, k)` — simplified approximation.
pub fn elliptic_pi(n: f64, k: f64) -> f64 {
    std::f64::consts::PI / 2.0 / (1.0 - n) / (1.0 - n * k * k).sqrt()
}

/// Gaussian hypergeometric function `2F0` approximation.
/// Maple: `hypergeom([a,b], [c], z)`
pub fn hypergeom(a: &[f64], b: &[f64], z: f64) -> f64 {
    // Simplified approximation for small |z|
    let mut sum = 1.0;
    let mut term = 1.0;
    for n in 1..=20 {
        term *= (a.get(0).copied().unwrap_or(1.0) + (n - 1) as f64)
            * (a.get(1).copied().unwrap_or(1.0) + (n - 1) as f64)
            / ((b.get(0).copied().unwrap_or(1.0) + (n - 1) as f64) * n as f64)
            * z;
        sum += term;
    }
    sum
}

/// Lerch transcendent.
/// Maple: `LerchPhi(z, s, a)`
pub fn lerch_phi(z: f64, s: f64, a: f64) -> f64 {
    let mut sum = 0.0;
    for k in 0..=50 {
        sum += z.powi(k as i32) / ((k as f64 + a).powf(s));
    }
    sum
}

/// Appell hypergeometric function F1 approximation.
/// Maple: `AppellF1(a, b1, b2, c, x, y)`
pub fn appell_f1(a: f64, b1: f64, b2: f64, c: f64, x: f64, y: f64) -> f64 {
    hypergeom(&[a, b1], &[c], x) * hypergeom(&[a, b2], &[c], y)
}

/// Dirac delta approximation (point mass at 0).
/// Maple: `Dirac(x)`
pub fn dirac(x: f64) -> f64 {
    if x.abs() < 1e-10 { f64::INFINITY } else { 0.0 }
}

/// Heaviside step function.
/// Maple: `Heaviside(x)`
pub fn heaviside(x: f64) -> f64 {
    if x < 0.0 {
        0.0
    } else if x == 0.0 {
        0.5
    } else {
        1.0
    }
}

/// Jacobi elliptic function sn.
/// Maple: `JacobiSN(u, k)`
pub fn jacobi_sn(u: f64, k: f64) -> f64 {
    // Approximation using tan
    (k * u.tan()).tanh()
}

/// Jacobi elliptic function cn.
/// Maple: `JacobiCN(u, k)`
pub fn jacobi_cn(u: f64, k: f64) -> f64 {
    1.0 / (1.0 + (jacobi_sn(u, k)).powi(2)).sqrt()
}

/// Jacobi amplitude.
/// Maple: `JacobiAM(u, k)`
/// Jacobi amplitude.
/// Maple: `JacobiAM(u, k)`
pub fn jacobi_am(u: f64, _k: f64) -> f64 {
    u // Simplified approximation
}

/// Jacobi theta function 1.
/// Maple: `JacobiTheta1(z, q)`
pub fn jacobi_theta1(z: f64, q: f64) -> f64 {
    2.0 * q.powf(0.25) * z.sin() * (1.0 + 2.0 * q * z.cos() * z.cos())
}

/// Jacobi theta function 2.
/// Maple: `JacobiTheta2(z, q)`
pub fn jacobi_theta2(z: f64, q: f64) -> f64 {
    2.0 * q.powf(0.25) * z.cos() * (1.0 - 2.0 * q * z.sin() * z.sin())
}

/// Jacobi theta function 3.
/// Maple: `JacobiTheta3(z, q)`
pub fn jacobi_theta3(z: f64, q: f64) -> f64 {
    1.0 + 2.0 * q * z.cos() * z.cos()
}

/// Jacobi theta function 4.
/// Maple: `JacobiTheta4(z, q)`
pub fn jacobi_theta4(z: f64, q: f64) -> f64 {
    1.0 - 2.0 * q * z.sin() * z.sin()
}

/// Lambert W function (principal branch).
/// Maple: `LambertW(x)`
pub fn lambert_w(x: f64) -> f64 {
    // Approximation using Newton-Raphson
    let mut w = if x > 0.0 { x.ln() } else { -1.0 };
    for _ in 0..20 {
        w = w
            - (w * w.exp() - x)
                / (w.exp() * (w + 1.0) - (w + 2.0) * (w * w.exp() - x) / (2.0 * w + 2.0));
    }
    w
}

/// Fresnel C integral.
/// Maple: `FresnelC(x)`
pub fn fresnel_c(x: f64) -> f64 {
    // Approximation using Taylor series
    let mut sum = 0.0;
    let mut term = x;
    for n in 0..=30 {
        sum += term;
        term *= -std::f64::consts::PI * std::f64::consts::PI * x * x * x * x
            / ((4.0 * n as f64 + 3.0) * (4.0 * n as f64 + 4.0));
    }
    sum
}

/// Fresnel S integral.
/// Maple: `FresnelS(x)`
pub fn fresnel_s(x: f64) -> f64 {
    let mut sum = 0.0;
    let mut term = x * x * x / 3.0;
    for n in 0..=30 {
        sum += term;
        term *= -std::f64::consts::PI * std::f64::consts::PI * x * x * x * x
            / ((4.0 * n as f64 + 5.0) * (4.0 * n as f64 + 6.0));
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ln_gamma() {
        assert!((ln_gamma(5.0) - 3.1780538303479456).abs() < 1e-6);
    }

    #[test]
    fn test_pochhammer() {
        assert!((pochhammer(2.0, 3) - 24.0).abs() < 1e-10);
    }

    #[test]
    fn test_erfi() {
        assert!((erfi(1.0) - 1.6504257587975428).abs() < 1e-6);
    }

    #[test]
    fn test_legendre_p() {
        assert!((legendre_p(0, 0.5) - 1.0).abs() < 1e-10);
        assert!((legendre_p(1, 0.5) - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_hermite_h() {
        assert!((hermite_h(0, 1.0) - 1.0).abs() < 1e-10);
        assert!((hermite_h(1, 1.0) - 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_laguerre_l() {
        assert!((laguerre_l(0, 2.0) - 1.0).abs() < 1e-10);
        assert!((laguerre_l(1, 2.0) - (-1.0)).abs() < 1e-10);
    }

    #[test]
    fn test_chebyshev_t() {
        assert!((chebyshev_t(0, 0.5) - 1.0).abs() < 1e-10);
        assert!((chebyshev_t(1, 0.5) - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_chebyshev_u() {
        assert!((chebyshev_u(0, 0.5) - 1.0).abs() < 1e-10);
        assert!((chebyshev_u(1, 0.5) - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_elliptic_k() {
        assert!(elliptic_k(0.0) > 1.5);
    }

    #[test]
    fn test_dirac_heaviside() {
        assert_eq!(dirac(0.0), f64::INFINITY);
        assert_eq!(dirac(1.0), 0.0);
        assert_eq!(heaviside(-1.0), 0.0);
        assert_eq!(heaviside(1.0), 1.0);
        assert_eq!(heaviside(0.0), 0.5);
    }

    #[test]
    fn test_lambert_w() {
        assert!((lambert_w(1.0) - 0.56714329).abs() < 1e-5);
    }

    #[test]
    fn test_fresnel() {
        assert!(fresnel_c(1.0) > 0.0);
        assert!(fresnel_s(1.0) > 0.0);
    }
}
