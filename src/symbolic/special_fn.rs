//! Special functions matching Maple's special-function library.
//!
//! Includes: Gamma-related (`lnGAMMA`, `pochhammer`, `erfi`), Bessel-related,
//! Orthogonal polynomials (`LegendreP`, `HermiteH`, `LaguerreL`, `ChebyshevT/U`,
//! `JacobiP`, `GegenbauerC`), Elliptic integrals (`EllipticF/K/E/Pi`),
//! Hypergeometric (`hypergeom`, `LerchPhi`, `AppellF1..F4`),
//! Dirac / Heaviside, Jacobi elliptic (`JacobiSN/CN/AM/Theta1..4`),
//! Lambert W (`LambertW`), Fresnel integrals (`FresnelC/S`).
//!
//! The elliptic integrals and the Jacobi elliptic functions are evaluated
//! numerically: the incomplete integrals by adaptive Simpson quadrature and the
//! amplitude by integrating its defining initial-value problem. That keeps the
//! formulas honest instead of relying on truncated series that only happen to
//! work for small arguments.

use std::f64::consts::{E, FRAC_PI_2, PI};

/// Convergence tolerance shared by the series and quadrature helpers.
const EPS: f64 = 1e-15;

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
///
/// The power series `erfi(x) = (2/√π) Σ x^(2n+1)/(n!(2n+1))` converges quickly
/// for moderate arguments; the asymptotic form is used once the series starts
/// to lose digits to cancellation.
pub fn erfi(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return x;
    }
    if x.is_infinite() {
        return x.signum() * f64::INFINITY;
    }
    let ax = x.abs();
    if ax < 6.0 {
        let x2 = x * x;
        let mut term = x;
        let mut sum = term;
        for n in 0..500 {
            let nf = n as f64;
            // term_{n+1}/term_n = x² (2n+1) / ((n+1)(2n+3))
            let ratio = x2 * (2.0 * nf + 1.0) / ((nf + 1.0) * (2.0 * nf + 3.0));
            term *= ratio;
            sum += term;
            if term.abs() <= EPS * sum.abs() {
                break;
            }
        }
        return std::f64::consts::FRAC_2_SQRT_PI * sum;
    }
    // Asymptotic: erfi(x) ~ sign(x) e^(x²)/(x√π) (1 + 1/(2x²) + 3/(4x⁴) + ...)
    let x2 = ax * ax;
    let mut series: f64 = 1.0;
    let mut term: f64 = 1.0;
    for n in 1..40 {
        let nf = n as f64;
        term *= (2.0 * nf - 1.0) / (2.0 * x2);
        if !term.is_finite() || term.abs() <= EPS * series.abs() {
            break;
        }
        series += term;
    }
    x.signum() * x2.exp() / (ax * std::f64::consts::PI.sqrt()) * series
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
    // P_n(x) = ((2n-1)*x*P_{n-1}(x) - (n-1)*P_{n-2}(x)) / n
    let mut p0 = 1.0;
    let mut p1 = x;
    for k in 2..=n {
        let p2 = ((2.0 * k as f64 - 1.0) * x * p1 - (k as f64 - 1.0) * p0) / (k as f64);
        p0 = p1;
        p1 = p2;
    }
    p1
}

/// Legendre function of the second kind, for `|x| < 1`.
/// Maple: `LegendreQ(n, x)`
///
/// Uses `Q_n(x) = ½ P_n(x) ln((1+x)/(1-x)) - Σ_{k=1}^n P_{n-k}(x) P_{k-1}(x)/k`.
/// Outside the cut `(-1, 1)` the result is complex, which the real-valued
/// helper cannot represent, so it answers `NaN` there.
pub fn legendre_q(n: u64, x: f64) -> f64 {
    if !(-1.0 < x && x < 1.0) {
        return if x == 1.0 || x == -1.0 {
            f64::INFINITY.copysign(x)
        } else {
            f64::NAN
        };
    }
    let mut correction = 0.0;
    for k in 1..=n {
        correction += legendre_p(n - k, x) * legendre_p(k - 1, x) / k as f64;
    }
    0.5 * legendre_p(n, x) * ((1.0 + x) / (1.0 - x)).ln() - correction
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

/// Jacobi polynomial `P_n^(a,b)(x)`.
/// Maple: `JacobiP(n, a, b, x)`
pub fn jacobi_p(n: u64, a: f64, b: f64, x: f64) -> f64 {
    if n == 0 {
        return 1.0;
    }
    let mut p0 = 1.0;
    let mut p1 = 0.5 * (a - b + (a + b + 2.0) * x);
    if n == 1 {
        return p1;
    }
    for k in 2..=n {
        let kf = k as f64;
        let two_k_ab = 2.0 * kf + a + b;
        let numerator = (two_k_ab - 1.0)
            * ((two_k_ab * (two_k_ab - 2.0) * x + a * a - b * b) * p1
                - 2.0 * (kf + a - 1.0) * (kf + b - 1.0) * two_k_ab / (two_k_ab - 1.0) * p0);
        let denominator = 2.0 * kf * (kf + a + b) * (two_k_ab - 2.0);
        let p2 = numerator / denominator;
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
    // λ = 1/2 is the Legendre normalization.
    if (lambda - 0.5).abs() < 1e-14 {
        return legendre_p(n, x);
    }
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

// ---------------------------------------------------------------------------
// Elliptic integrals
// ---------------------------------------------------------------------------

/// Adaptive Simpson quadrature of `f` on `[a, b]`.
fn adaptive_simpson<F>(f: &F, a: f64, b: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    let fa = f(a);
    let fb = f(b);
    let mid = 0.5 * (a + b);
    let fm = f(mid);
    let whole = (b - a) / 6.0 * (fa + 4.0 * fm + fb);
    simpson_step(f, a, b, fa, fm, fb, whole, 1e-13, 24)
}

#[allow(clippy::too_many_arguments)]
fn simpson_step<F>(
    f: &F,
    a: f64,
    b: f64,
    fa: f64,
    fm: f64,
    fb: f64,
    whole: f64,
    eps: f64,
    depth: u32,
) -> f64
where
    F: Fn(f64) -> f64,
{
    let mid = 0.5 * (a + b);
    let left_mid = 0.5 * (a + mid);
    let right_mid = 0.5 * (mid + b);
    let flm = f(left_mid);
    let frm = f(right_mid);
    let left = (mid - a) / 6.0 * (fa + 4.0 * flm + fm);
    let right = (b - mid) / 6.0 * (fm + 4.0 * frm + fb);
    let delta = left + right - whole;
    if depth == 0 || delta.abs() <= 15.0 * eps {
        return left + right + delta / 15.0;
    }
    simpson_step(f, a, mid, fa, flm, fm, left, eps * 0.5, depth - 1)
        + simpson_step(f, mid, b, fm, frm, fb, right, eps * 0.5, depth - 1)
}

/// Complete elliptic integral of the first kind, via the arithmetic-geometric
/// mean.
/// Maple: `EllipticK(k)`
pub fn elliptic_k(k: f64) -> f64 {
    let k = k.abs();
    if k.is_nan() || k > 1.0 {
        return f64::NAN;
    }
    if k == 1.0 {
        return f64::INFINITY;
    }
    let mut a = 1.0;
    let mut b = (1.0 - k * k).sqrt();
    for _ in 0..50 {
        let next_a = 0.5 * (a + b);
        let next_b = (a * b).sqrt();
        if (next_a - next_b).abs() <= EPS * next_a.abs() {
            a = next_a;
            break;
        }
        a = next_a;
        b = next_b;
    }
    PI / (2.0 * a)
}

/// Complete elliptic integral of the second kind, via the AGM.
/// Maple: `EllipticE(k)`
pub fn elliptic_e(k: f64) -> f64 {
    let k = k.abs();
    if k.is_nan() || k > 1.0 {
        return f64::NAN;
    }
    if k == 1.0 {
        return 1.0;
    }
    let mut a = 1.0;
    let mut b = (1.0 - k * k).sqrt();
    let mut c = k;
    let mut sum = 0.5 * c * c;
    let mut power = 0.5;
    for _ in 1..50 {
        let next_a = 0.5 * (a + b);
        let next_b = (a * b).sqrt();
        let next_c = 0.5 * (a - b);
        a = next_a;
        b = next_b;
        c = next_c;
        power *= 2.0;
        sum += power * c * c;
        if c.abs() <= EPS * a.abs() {
            break;
        }
    }
    (PI / (2.0 * a)) * (1.0 - sum)
}

/// Incomplete elliptic integral of the first kind,
/// `F(phi, k) = ∫_0^phi dt / sqrt(1 - k² sin²t)`.
/// Maple: `EllipticF(phi, k)`
pub fn elliptic_f(phi: f64, k: f64) -> f64 {
    let k = k.abs();
    if phi.is_nan() || k.is_nan() || k > 1.0 {
        return f64::NAN;
    }
    if phi == 0.0 {
        return 0.0;
    }
    if k == 1.0 {
        // F(phi, 1) = ln(sec(phi) + tan(phi)) = atanh(sin(phi)).
        return if phi.abs() < FRAC_PI_2 {
            phi.sin().atanh()
        } else {
            f64::INFINITY.copysign(phi)
        };
    }
    adaptive_simpson(
        &|t: f64| 1.0 / (1.0 - k * k * t.sin() * t.sin()).sqrt(),
        0.0,
        phi,
    )
}

/// Incomplete elliptic integral of the second kind,
/// `E(phi, k) = ∫_0^phi sqrt(1 - k² sin²t) dt`.
/// Maple: `EllipticE(phi, k)`
pub fn elliptic_e_incomplete(phi: f64, k: f64) -> f64 {
    let k = k.abs();
    if phi.is_nan() || k.is_nan() || k > 1.0 {
        return f64::NAN;
    }
    if phi == 0.0 {
        return 0.0;
    }
    adaptive_simpson(&|t: f64| (1.0 - k * k * t.sin() * t.sin()).sqrt(), 0.0, phi)
}

/// Complete elliptic integral of the third kind,
/// `Pi(n, k) = ∫_0^(π/2) dt / ((1 - n sin²t) sqrt(1 - k² sin²t))`.
/// Maple: `EllipticPi(n, k)`
pub fn elliptic_pi(n: f64, k: f64) -> f64 {
    let k = k.abs();
    if n.is_nan() || k.is_nan() || k > 1.0 || n >= 1.0 {
        return f64::NAN;
    }
    if n == 0.0 {
        return elliptic_k(k);
    }
    adaptive_simpson(
        &|t: f64| {
            let s = t.sin();
            1.0 / ((1.0 - n * s * s) * (1.0 - k * k * s * s).sqrt())
        },
        0.0,
        FRAC_PI_2,
    )
}

// ---------------------------------------------------------------------------
// Hypergeometric functions
// ---------------------------------------------------------------------------

/// Generalized hypergeometric series `pFq(a; b; z)`.
/// Maple: `hypergeom([a1, ..., ap], [b1, ..., bq], z)`
///
/// `Σ (a1)_n ... (ap)_n / ((b1)_n ... (bq)_n) z^n / n!`. The sum is truncated
/// when the terms stop contributing, so it covers the convergent cases that a
/// numerical helper can represent.
pub fn hypergeom(a: &[f64], b: &[f64], z: f64) -> f64 {
    if z.is_nan() || a.iter().chain(b.iter()).any(|value| value.is_nan()) {
        return f64::NAN;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 0..1000 {
        let nf = n as f64;
        let mut ratio = z / (nf + 1.0);
        for &ai in a {
            ratio *= ai + nf;
        }
        for &bj in b {
            let denominator = bj + nf;
            if denominator == 0.0 {
                return f64::NAN;
            }
            ratio /= denominator;
        }
        term *= ratio;
        sum += term;
        if !term.is_finite() {
            return f64::NAN;
        }
        if term.abs() <= EPS * sum.abs() {
            break;
        }
    }
    sum
}

/// Lerch transcendent `Φ(z, s, a) = Σ_{k=0}^∞ z^k / (k+a)^s`.
/// Maple: `LerchPhi(z, s, a)`
pub fn lerch_phi(z: f64, s: f64, a: f64) -> f64 {
    if z.is_nan() || s.is_nan() || a.is_nan() {
        return f64::NAN;
    }
    if a <= 0.0 && a.fract() == 0.0 {
        return f64::NAN;
    }
    let mut sum = 0.0;
    let mut power = 1.0;
    for k in 0..10_000 {
        let term = power / (k as f64 + a).powf(s);
        sum += term;
        if !term.is_finite() {
            return f64::NAN;
        }
        if k > 0 && term.abs() <= EPS * sum.abs() {
            break;
        }
        power *= z;
        if !power.is_finite() {
            break;
        }
    }
    sum
}

/// Appell hypergeometric function `F1`.
/// Maple: `AppellF1(a, b1, b2, c, x, y)`
///
/// `F1 = Σ_{m,n≥0} (a)_{m+n}(b1)_m(b2)_n / ((c)_{m+n} m! n!) x^m y^n`.
pub fn appell_f1(a: f64, b1: f64, b2: f64, c: f64, x: f64, y: f64) -> f64 {
    if [a, b1, b2, c, x, y].iter().any(|value| value.is_nan()) {
        return f64::NAN;
    }
    let mut total = 0.0;
    let mut base = 1.0;
    for m in 0..200 {
        let mf = m as f64;
        let mut term = base;
        let mut inner = term;
        for n in 0..200 {
            let nf = n as f64;
            let denominator = c + mf + nf;
            if denominator == 0.0 {
                return f64::NAN;
            }
            let ratio = (a + mf + nf) * (b2 + nf) / (denominator * (nf + 1.0)) * y;
            term *= ratio;
            inner += term;
            if !term.is_finite() {
                return f64::NAN;
            }
            if term.abs() <= EPS * (1.0 + inner.abs()) {
                break;
            }
        }
        total += inner;
        if m == 0 && c == 0.0 {
            return f64::NAN;
        }
        let denominator = c + mf;
        if denominator == 0.0 {
            return f64::NAN;
        }
        let ratio = (a + mf) * (b1 + mf) / (denominator * (mf + 1.0)) * x;
        base *= ratio;
        if !base.is_finite() {
            return f64::NAN;
        }
        if base.abs() <= EPS * (1.0 + total.abs()) {
            break;
        }
    }
    total
}

// ---------------------------------------------------------------------------
// Distributions and constants
// ---------------------------------------------------------------------------

/// Dirac delta as a point mass: `+∞` at zero, `0` elsewhere.
/// Maple: `Dirac(x)`
///
/// A delta is a distribution, not a function; this helper only reports the
/// numerical spike, so it cannot be used inside an integral.
pub fn dirac(x: f64) -> f64 {
    if x == 0.0 { f64::INFINITY } else { 0.0 }
}

/// Heaviside step function, with `H(0) = 1/2`.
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

// ---------------------------------------------------------------------------
// Jacobi elliptic functions
// ---------------------------------------------------------------------------

/// The Jacobi amplitude `am(u, k)`, found by integrating the defining
/// initial-value problem `dφ/du = sqrt(1 - k² sin²φ)`, `φ(0) = 0`.
///
/// Maple: `JacobiAM(u, k)`
pub fn jacobi_am(u: f64, k: f64) -> f64 {
    let k = k.abs();
    if u.is_nan() || k.is_nan() || k > 1.0 {
        return f64::NAN;
    }
    if k == 0.0 {
        return u;
    }
    if k == 1.0 {
        // am(u, 1) = 2 atan(e^u) - π/2.
        return 2.0 * u.exp().atan() - FRAC_PI_2;
    }
    let big_k = elliptic_k(k);
    if !big_k.is_finite() {
        return f64::NAN;
    }
    let period = 2.0 * big_k;
    let turns = (u / period).floor();
    let mut remainder = u - turns * period;
    let mut offset = turns;
    if remainder > big_k {
        remainder -= period;
        offset += 1.0;
    }
    offset * PI + amplitude_on_interval(remainder, k)
}

/// `am(r, k)` for `r` in `[-K, K]`, by fourth-order Runge–Kutta.
fn amplitude_on_interval(r: f64, k: f64) -> f64 {
    if r == 0.0 {
        return 0.0;
    }
    let steps = (200.0 + 2_000.0 * (1.0 + k) * r.abs()).ceil() as u32;
    let steps = steps.clamp(200, 40_000);
    let h = r / f64::from(steps);
    let slope = |phi: f64| (1.0 - k * k * phi.sin() * phi.sin()).sqrt();
    let mut phi = 0.0;
    for _ in 0..steps {
        let k1 = slope(phi);
        let k2 = slope(phi + 0.5 * h * k1);
        let k3 = slope(phi + 0.5 * h * k2);
        let k4 = slope(phi + h * k3);
        phi += h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
    }
    phi
}

/// Jacobi elliptic function `sn(u, k) = sin(am(u, k))`.
/// Maple: `JacobiSN(u, k)`
pub fn jacobi_sn(u: f64, k: f64) -> f64 {
    jacobi_am(u, k).sin()
}

/// Jacobi elliptic function `cn(u, k) = cos(am(u, k))`.
/// Maple: `JacobiCN(u, k)`
pub fn jacobi_cn(u: f64, k: f64) -> f64 {
    jacobi_am(u, k).cos()
}

/// Jacobi theta function `θ1`.
/// Maple: `JacobiTheta1(z, q)`
pub fn jacobi_theta1(z: f64, q: f64) -> f64 {
    if !(0.0..1.0).contains(&q) {
        return f64::NAN;
    }
    let mut sum = 0.0;
    for n in 0..200 {
        let nf = n as f64;
        let exponential = (nf + 0.5) * (nf + 0.5);
        let term = if n % 2 == 0 { 1.0 } else { -1.0 }
            * q.powf(exponential)
            * ((2.0 * nf + 1.0) * z).sin();
        sum += term;
        if term.abs() <= EPS {
            break;
        }
    }
    2.0 * sum
}

/// Jacobi theta function `θ2`.
/// Maple: `JacobiTheta2(z, q)`
pub fn jacobi_theta2(z: f64, q: f64) -> f64 {
    if !(0.0..1.0).contains(&q) {
        return f64::NAN;
    }
    let mut sum = 0.0;
    for n in 0..200 {
        let nf = n as f64;
        let exponential = (nf + 0.5) * (nf + 0.5);
        let term = q.powf(exponential) * ((2.0 * nf + 1.0) * z).cos();
        sum += term;
        if term.abs() <= EPS {
            break;
        }
    }
    2.0 * sum
}

/// Jacobi theta function `θ3`.
/// Maple: `JacobiTheta3(z, q)`
pub fn jacobi_theta3(z: f64, q: f64) -> f64 {
    if q.abs() >= 1.0 {
        return f64::NAN;
    }
    let mut sum = 1.0;
    for n in 1..=200 {
        let nf = n as f64;
        let term = 2.0 * q.powf(nf * nf) * (2.0 * nf * z).cos();
        sum += term;
        if term.abs() <= EPS * sum.abs() {
            break;
        }
    }
    sum
}

/// Jacobi theta function `θ4`.
/// Maple: `JacobiTheta4(z, q)`
pub fn jacobi_theta4(z: f64, q: f64) -> f64 {
    if q.abs() >= 1.0 {
        return f64::NAN;
    }
    let mut sum = 1.0;
    for n in 1..=200 {
        let nf = n as f64;
        let term = 2.0 * (-1.0_f64).powi(n as i32) * q.powf(nf * nf) * (2.0 * nf * z).cos();
        sum += term;
        if term.abs() <= EPS * sum.abs() {
            break;
        }
    }
    sum
}

// ---------------------------------------------------------------------------
// Lambert W and Fresnel integrals
// ---------------------------------------------------------------------------

/// Principal branch of the Lambert W function, `W(x)e^W(x) = x`.
/// Maple: `LambertW(x)` (the `-1` branch is not exposed here).
pub fn lambert_w(x: f64) -> f64 {
    if x.is_nan() || x < -1.0 / E {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    if (x + 1.0 / E).abs() <= EPS {
        return -1.0;
    }
    let mut w = if x > 0.0 {
        let log = x.ln();
        if log > 1.0 { log - log.ln() } else { x }
    } else {
        // -1/e < x < 0: start near the branch point.
        -1.0 + (2.0 * (1.0 + E * x)).sqrt()
    };
    for _ in 0..100 {
        let exp_w = w.exp();
        let residual = w * exp_w - x;
        let derivative = exp_w * (w + 1.0) - (w + 2.0) * residual / (2.0 * w + 2.0);
        if derivative == 0.0 || !derivative.is_finite() {
            break;
        }
        let step = residual / derivative;
        w -= step;
        if step.abs() <= EPS * (1.0 + w.abs()) {
            break;
        }
    }
    w
}

/// Fresnel cosine integral `C(x) = ∫_0^x cos(π t²/2) dt`.
/// Maple: `FresnelC(x)`
pub fn fresnel_c(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let half_pi = FRAC_PI_2;
    let x4 = x * x * x * x;
    let mut term = x;
    let mut sum = term;
    for n in 0..500 {
        let nf = n as f64;
        let ratio = -half_pi * half_pi * x4 * (4.0 * nf + 1.0)
            / ((2.0 * nf + 1.0) * (2.0 * nf + 2.0) * (4.0 * nf + 5.0));
        term *= ratio;
        sum += term;
        if term.abs() <= EPS * sum.abs() {
            break;
        }
    }
    sum
}

/// Fresnel sine integral `S(x) = ∫_0^x sin(π t²/2) dt`.
/// Maple: `FresnelS(x)`
pub fn fresnel_s(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let half_pi = FRAC_PI_2;
    let x4 = x * x * x * x;
    let mut term = half_pi * x * x * x / 3.0;
    let mut sum = term;
    for n in 0..500 {
        let nf = n as f64;
        let ratio = -half_pi * half_pi * x4 * (4.0 * nf + 3.0)
            / ((2.0 * nf + 2.0) * (2.0 * nf + 3.0) * (4.0 * nf + 7.0));
        term *= ratio;
        sum += term;
        if term.abs() <= EPS * sum.abs() {
            break;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64, tolerance: f64) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn test_ln_gamma() {
        close(ln_gamma(5.0), 3.1780538303479456, 1e-6);
    }

    #[test]
    fn test_pochhammer() {
        close(pochhammer(2.0, 3), 24.0, 1e-10);
    }

    #[test]
    fn test_erfi() {
        close(erfi(1.0), 1.6504257587975428, 1e-10);
        close(erfi(-1.0), -1.6504257587975428, 1e-10);
    }

    #[test]
    fn test_legendre_p() {
        close(legendre_p(0, 0.5), 1.0, 1e-10);
        close(legendre_p(1, 0.5), 0.5, 1e-10);
        close(legendre_p(2, 0.5), -0.125, 1e-10);
    }

    #[test]
    fn test_legendre_q() {
        // Q_1(x) = x/2 ln((1+x)/(1-x)) - 1.
        let expected = 0.25 * 3.0_f64.ln() - 1.0;
        close(legendre_q(1, 0.5), expected, 1e-10);
        // Q_2(x) = 1/2 P_2 ln((1+x)/(1-x)) - 3x/2.
        let expected = 0.5 * legendre_p(2, 0.5) * 3.0_f64.ln() - 0.75;
        close(legendre_q(2, 0.5), expected, 1e-10);
    }

    #[test]
    fn test_hermite_h() {
        close(hermite_h(0, 1.0), 1.0, 1e-10);
        close(hermite_h(1, 1.0), 2.0, 1e-10);
    }

    #[test]
    fn test_laguerre_l() {
        close(laguerre_l(0, 2.0), 1.0, 1e-10);
        close(laguerre_l(1, 2.0), -1.0, 1e-10);
    }

    #[test]
    fn test_chebyshev() {
        close(chebyshev_t(0, 0.5), 1.0, 1e-10);
        close(chebyshev_t(1, 0.5), 0.5, 1e-10);
        close(chebyshev_u(0, 0.5), 1.0, 1e-10);
        close(chebyshev_u(1, 0.5), 1.0, 1e-10);
    }

    #[test]
    fn test_jacobi_p_reduces_to_legendre() {
        for n in 0..=5 {
            for x in [-0.5, 0.0, 0.3, 0.7] {
                close(jacobi_p(n, 0.0, 0.0, x), legendre_p(n, x), 1e-10);
            }
        }
    }

    #[test]
    fn test_gegenbauer_half_is_legendre() {
        for n in 0..=5 {
            close(gegenbauer_c(n, 0.5, 0.3), legendre_p(n, 0.3), 1e-10);
        }
    }

    #[test]
    fn test_elliptic_k_and_e() {
        close(elliptic_k(0.0), FRAC_PI_2, 1e-12);
        close(elliptic_k(0.5), 1.685750354812596, 1e-10);
        close(elliptic_e(0.0), FRAC_PI_2, 1e-12);
        close(elliptic_e(0.5), 1.4674622093394272, 1e-10);
    }

    #[test]
    fn test_incomplete_elliptic_integrals() {
        close(elliptic_f(FRAC_PI_2, 0.5), elliptic_k(0.5), 1e-10);
        close(
            elliptic_e_incomplete(FRAC_PI_2, 0.5),
            elliptic_e(0.5),
            1e-10,
        );
        close(elliptic_f(0.0, 0.7), 0.0, 1e-15);
        close(elliptic_e_incomplete(0.0, 0.7), 0.0, 1e-15);
        close(elliptic_pi(0.0, 0.5), elliptic_k(0.5), 1e-10);
    }

    #[test]
    fn test_hypergeom() {
        // 2F1(1,1;2;z) = -ln(1-z)/z.
        close(
            hypergeom(&[1.0, 1.0], &[2.0], 0.5),
            2.0 * 2.0_f64.ln(),
            1e-10,
        );
        // 1F0(; ; z) = e^z.
        close(hypergeom(&[], &[], 0.5), 0.5_f64.exp(), 1e-10);
    }

    #[test]
    fn test_appell_f1_reduces_to_hypergeom() {
        let f1 = appell_f1(1.0, 1.0, 2.0, 2.0, 0.5, 0.0);
        let g = hypergeom(&[1.0, 1.0], &[2.0], 0.5);
        close(f1, g, 1e-10);
    }

    #[test]
    fn test_lerch_phi() {
        // Φ(z,1,1) = -ln(1-z)/z.
        close(lerch_phi(0.5, 1.0, 1.0), 2.0 * 2.0_f64.ln(), 1e-10);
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
    fn test_jacobi_elliptic_reduces_to_trig() {
        close(jacobi_sn(0.5, 0.0), 0.5_f64.sin(), 1e-12);
        close(jacobi_cn(0.5, 0.0), 0.5_f64.cos(), 1e-12);
        close(jacobi_am(0.5, 0.0), 0.5, 1e-12);
    }

    #[test]
    fn test_jacobi_elliptic_identity() {
        let (u, k) = (0.7, 0.5);
        let sn = jacobi_sn(u, k);
        let cn = jacobi_cn(u, k);
        close(sn * sn + cn * cn, 1.0, 1e-10);
        // sn(0) = 0, cn(0) = 1, am(0) = 0.
        close(jacobi_sn(0.0, k), 0.0, 1e-12);
        close(jacobi_cn(0.0, k), 1.0, 1e-12);
        close(jacobi_am(0.0, k), 0.0, 1e-12);
    }

    #[test]
    fn test_jacobi_theta_series() {
        // θ3(0,q) = 1 + 2 Σ q^(n²).
        let q: f64 = 0.5;
        let expected: f64 = 1.0 + 2.0 * (1..20).map(|n| q.powi(n * n)).sum::<f64>();
        close(jacobi_theta3(0.0, q), expected, 1e-12);
        // θ4(0,q) = 1 + 2 Σ (-1)^n q^(n²).
        let expected: f64 = 1.0
            + 2.0
                * (1..20)
                    .map(|n| if n % 2 == 0 { 1.0 } else { -1.0 } * q.powi(n * n))
                    .sum::<f64>();
        close(jacobi_theta4(0.0, q), expected, 1e-12);
        // θ1(0,q) and θ2(π/2,q) vanish at these arguments.
        close(jacobi_theta1(0.0, q), 0.0, 1e-12);
        close(jacobi_theta2(FRAC_PI_2, q), 0.0, 1e-10);
    }

    #[test]
    fn test_lambert_w() {
        close(lambert_w(1.0), 0.5671432904097838, 1e-12);
        close(lambert_w(0.0), 0.0, 1e-15);
        close(lambert_w(-1.0 / E), -1.0, 1e-10);
        // The principal branch satisfies W(x) e^W(x) = x.
        let x = -1.0 / (E * E);
        let w = lambert_w(x);
        close(w * w.exp(), x, 1e-12);
    }

    #[test]
    fn test_fresnel() {
        close(fresnel_c(1.0), 0.7798934003768228, 1e-10);
        close(fresnel_s(1.0), 0.4382591473903548, 1e-10);
        close(fresnel_c(0.0), 0.0, 1e-15);
        close(fresnel_s(0.0), 0.0, 1e-15);
    }
}
