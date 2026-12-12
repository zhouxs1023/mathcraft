//! Statistical functions compatible with Maple's Statistics package.
//!
//! This module provides statistical functions that mirror Maple's built-in
//! statistics functions: Mean, Median, StandardDeviation, Variance, Quantile,
//! Mode, RandomVariable, Normal (and other distributions), CDF, PDF, Sample,
//! and Histogram.

use crate::dag::symbol::OpKind;
use crate::symbolic::numerical::{as_list, evaluate_at, number};
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;
use rand::Rng;
use rand::SeedableRng;
use rand::distributions::{Distribution, Uniform};
use rand::rngs::StdRng;
use rand_distr::{Binomial as RandBinomial, Exp, Normal as RandNormal, Poisson as RandPoisson};

/// Compute the arithmetic mean of a dataset.
///
/// Maple: `Mean(data)` or `Statistics:-Mean(data)`
pub fn mean(data: &[Value]) -> Result<Value, String> {
    if data.is_empty() {
        return Err("Mean: data cannot be empty".to_string());
    }
    let mut sum = 0.0;
    let mut count = 0;
    for v in data {
        let x = v.to_f64();
        if x.is_nan() {
            return Err("Mean: data contains NaN".to_string());
        }
        sum += x;
        count += 1;
    }
    Ok(Value::from_f64(sum / count as f64))
}

/// Compute the median of a dataset.
///
/// Maple: `Median(data)` or `Statistics:-Median(data)`
pub fn median(data: &[Value]) -> Result<Value, String> {
    if data.is_empty() {
        return Err("Median: data cannot be empty".to_string());
    }
    let mut values: Vec<f64> = data.iter().map(|v| v.to_f64()).collect();
    for x in &values {
        if x.is_nan() {
            return Err("Median: data contains NaN".to_string());
        }
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = values.len();
    let result = if n % 2 == 0 {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    } else {
        values[n / 2]
    };
    Ok(Value::from_f64(result))
}

/// Compute the standard deviation of a dataset.
///
/// Maple: `StandardDeviation(data)` or `Statistics:-StandardDeviation(data)`
/// Uses sample standard deviation (n-1 denominator) by default, matching Maple.
pub fn standard_deviation(data: &[Value]) -> Result<Value, String> {
    if data.len() < 2 {
        return Err("StandardDeviation: need at least 2 data points".to_string());
    }
    let m = mean(data)?.to_f64();
    let mut sum_sq = 0.0;
    for v in data {
        let x = v.to_f64();
        if x.is_nan() {
            return Err("StandardDeviation: data contains NaN".to_string());
        }
        let diff = x - m;
        sum_sq += diff * diff;
    }
    // Sample standard deviation (n-1)
    let variance = sum_sq / (data.len() - 1) as f64;
    Ok(Value::from_f64(variance.sqrt()))
}

/// Compute the variance of a dataset.
///
/// Maple: `Variance(data)` or `Statistics:-Variance(data)`
/// Uses sample variance (n-1 denominator) by default, matching Maple.
pub fn variance(data: &[Value]) -> Result<Value, String> {
    if data.len() < 2 {
        return Err("Variance: need at least 2 data points".to_string());
    }
    let m = mean(data)?.to_f64();
    let mut sum_sq = 0.0;
    for v in data {
        let x = v.to_f64();
        if x.is_nan() {
            return Err("Variance: data contains NaN".to_string());
        }
        let diff = x - m;
        sum_sq += diff * diff;
    }
    // Sample variance (n-1)
    let var = sum_sq / (data.len() - 1) as f64;
    Ok(Value::from_f64(var))
}

/// Compute the q-th quantile of a dataset.
///
/// Maple: `Quantile(data, q)` or `Statistics:-Quantile(data, q)`
/// Uses linear interpolation (method 7, same as R/Maple default).
pub fn quantile(data: &[Value], q: f64) -> Result<Value, String> {
    if data.is_empty() {
        return Err("Quantile: data cannot be empty".to_string());
    }
    if !(0.0..=1.0).contains(&q) {
        return Err("Quantile: q must be in [0, 1]".to_string());
    }
    let mut values: Vec<f64> = data.iter().map(|v| v.to_f64()).collect();
    for x in &values {
        if x.is_nan() {
            return Err("Quantile: data contains NaN".to_string());
        }
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = values.len();
    if n == 1 {
        return Ok(Value::from_f64(values[0]));
    }
    // Method 7: linear interpolation
    let index = q * (n - 1) as f64;
    let i = index.floor() as usize;
    let frac = index - i as f64;
    if i >= n - 1 {
        Ok(Value::from_f64(values[n - 1]))
    } else {
        let result = values[i] + frac * (values[i + 1] - values[i]);
        Ok(Value::from_f64(result))
    }
}

/// Compute the mode(s) of a dataset.
///
/// Maple: `Mode(data)` or `Statistics:-Mode(data)`
/// Returns the most frequent value(s). If multiple values have the same
/// highest frequency, returns all of them.
pub fn mode(data: &[Value]) -> Result<Value, String> {
    if data.is_empty() {
        return Err("Mode: data cannot be empty".to_string());
    }
    use std::collections::HashMap;
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for v in data {
        // For simplicity, we use exact integer representation for counting
        // In practice, this would need more sophisticated handling for floats
        let key = v.to_f64().round() as i64;
        *counts.entry(key).or_insert(0) += 1;
    }
    let max_count = counts.values().max().copied().unwrap_or(0);
    let modes: Vec<f64> = counts
        .into_iter()
        .filter(|(_, c)| *c == max_count)
        .map(|(k, _)| k as f64)
        .collect();
    if modes.len() == 1 {
        Ok(Value::from_f64(modes[0]))
    } else {
        // Return as a list/sequence - for now return the first
        // A full implementation would return a sequence
        Ok(Value::from_f64(modes[0]))
    }
}

/// Probability distribution trait for random variables.
pub trait DistributionTrait {
    /// Probability density function (PDF) at x.
    fn pdf(&self, x: f64) -> f64;
    /// Cumulative distribution function (CDF) at x.
    fn cdf(&self, x: f64) -> f64;
    /// Generate a random sample of size n.
    fn sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64>;
    /// Mean of the distribution.
    fn mean(&self) -> f64;
    /// Variance of the distribution.
    fn variance(&self) -> f64;
}

/// Normal (Gaussian) distribution.
///
/// Maple: `Normal(mu, sigma)` or `Statistics:-RandomVariable(Normal(mu, sigma))`
#[derive(Debug, Clone, Copy)]
pub struct Normal {
    /// Mean (mu) parameter.
    pub mu: f64,
    /// Standard deviation (sigma) parameter.
    pub sigma: f64,
}

impl Normal {
    /// Create a new Normal distribution.
    pub fn new(mu: f64, sigma: f64) -> Result<Self, String> {
        if sigma <= 0.0 {
            return Err("Normal: sigma must be positive".to_string());
        }
        Ok(Self { mu, sigma })
    }
}

impl DistributionTrait for Normal {
    fn pdf(&self, x: f64) -> f64 {
        let diff = x - self.mu;
        let coeff = 1.0 / (self.sigma * (2.0 * std::f64::consts::PI).sqrt());
        coeff * (-0.5 * (diff / self.sigma).powi(2)).exp()
    }

    fn cdf(&self, x: f64) -> f64 {
        let z = (x - self.mu) / (self.sigma * 2.0_f64.sqrt());
        0.5 * (1.0 + libm::erf(z))
    }

    fn sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64> {
        let dist = RandNormal::new(self.mu, self.sigma).unwrap();
        (0..n).map(|_| dist.sample(rng)).collect()
    }

    fn mean(&self) -> f64 {
        self.mu
    }

    fn variance(&self) -> f64 {
        self.sigma * self.sigma
    }
}

/// Binomial distribution.
///
/// Maple: `Binomial(n, p)` or `Statistics:-RandomVariable(Binomial(n, p))`
#[derive(Debug, Clone, Copy)]
pub struct Binomial {
    /// Number of trials (n).
    pub n: u64,
    /// Success probability (p).
    pub p: f64,
}

impl Binomial {
    /// Create a new Binomial distribution.
    pub fn new(n: u64, p: f64) -> Result<Self, String> {
        if !(0.0..=1.0).contains(&p) {
            return Err("Binomial: p must be in [0, 1]".to_string());
        }
        Ok(Self { n, p })
    }
}

impl DistributionTrait for Binomial {
    fn pdf(&self, x: f64) -> f64 {
        let k = x.round() as u64;
        if k > self.n {
            return 0.0;
        }
        // Use log-gamma for numerical stability
        let log_comb = libm::lgamma(self.n as f64 + 1.0)
            - libm::lgamma(k as f64 + 1.0)
            - libm::lgamma((self.n - k) as f64 + 1.0);
        let log_prob =
            log_comb + k as f64 * self.p.ln() + (self.n - k) as f64 * (1.0 - self.p).ln();
        log_prob.exp()
    }

    fn cdf(&self, x: f64) -> f64 {
        let k = x.floor() as u64;
        if k >= self.n {
            return 1.0;
        }
        let mut sum = 0.0;
        for i in 0..=k {
            sum += self.pdf(i as f64);
        }
        sum
    }

    fn sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64> {
        let dist = RandBinomial::new(self.n, self.p).unwrap();
        (0..n).map(|_| dist.sample(rng) as f64).collect()
    }

    fn mean(&self) -> f64 {
        self.n as f64 * self.p
    }

    fn variance(&self) -> f64 {
        self.n as f64 * self.p * (1.0 - self.p)
    }
}

/// Poisson distribution.
///
/// Maple: `Poisson(lambda)` or `Statistics:-RandomVariable(Poisson(lambda))`
#[derive(Debug, Clone, Copy)]
pub struct Poisson {
    /// Rate parameter (lambda).
    pub lambda: f64,
}

impl Poisson {
    /// Create a new Poisson distribution.
    /// Create a new Exponential distribution.
    pub fn new(lambda: f64) -> Result<Self, String> {
        if lambda <= 0.0 {
            return Err("Poisson: lambda must be positive".to_string());
        }
        Ok(Self { lambda })
    }
}

impl DistributionTrait for Poisson {
    fn pdf(&self, x: f64) -> f64 {
        let k = x.round() as u64;
        if k == 0 {
            return (-self.lambda).exp();
        }
        // Use log-gamma for numerical stability
        let log_prob = k as f64 * self.lambda.ln() - self.lambda - libm::lgamma(k as f64 + 1.0);
        log_prob.exp()
    }

    fn cdf(&self, x: f64) -> f64 {
        let k = x.floor() as u64;
        let mut sum = 0.0;
        for i in 0..=k {
            sum += self.pdf(i as f64);
        }
        sum
    }

    fn sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64> {
        let dist = RandPoisson::new(self.lambda).unwrap();
        (0..n).map(|_| dist.sample(rng) as f64).collect()
    }

    fn mean(&self) -> f64 {
        self.lambda
    }

    fn variance(&self) -> f64 {
        self.lambda
    }
}

/// Exponential distribution.
///
/// Maple: `Exponential(lambda)` or `Statistics:-RandomVariable(Exponential(lambda))`
#[derive(Debug, Clone, Copy)]
pub struct Exponential {
    /// Rate parameter (lambda).
    pub lambda: f64,
}

impl Exponential {
    /// Create a new Poisson distribution.
    /// Create a new Exponential distribution.
    pub fn new(lambda: f64) -> Result<Self, String> {
        if lambda <= 0.0 {
            return Err("Exponential: lambda must be positive".to_string());
        }
        Ok(Self { lambda })
    }
}

impl DistributionTrait for Exponential {
    fn pdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            0.0
        } else {
            self.lambda * (-self.lambda * x).exp()
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            0.0
        } else {
            1.0 - (-self.lambda * x).exp()
        }
    }

    fn sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64> {
        let dist = Exp::new(self.lambda).unwrap();
        (0..n).map(|_| dist.sample(rng)).collect()
    }

    fn mean(&self) -> f64 {
        1.0 / self.lambda
    }

    fn variance(&self) -> f64 {
        1.0 / (self.lambda * self.lambda)
    }
}

/// Uniform distribution.
///
/// Maple: `Uniform(a, b)` or `Statistics:-RandomVariable(Uniform(a, b))`
#[derive(Debug, Clone, Copy)]
pub struct UniformDist {
    /// Lower bound (a).
    pub a: f64,
    /// Upper bound (b).
    pub b: f64,
}

impl UniformDist {
    /// Create a new Uniform distribution.
    pub fn new(a: f64, b: f64) -> Result<Self, String> {
        if a >= b {
            return Err("Uniform: a must be < b".to_string());
        }
        Ok(Self { a, b })
    }
}

impl DistributionTrait for UniformDist {
    fn pdf(&self, x: f64) -> f64 {
        if x < self.a || x > self.b {
            0.0
        } else {
            1.0 / (self.b - self.a)
        }
    }

    fn cdf(&self, x: f64) -> f64 {
        if x <= self.a {
            0.0
        } else if x >= self.b {
            1.0
        } else {
            (x - self.a) / (self.b - self.a)
        }
    }

    fn sample(&self, n: usize, rng: &mut StdRng) -> Vec<f64> {
        let dist = Uniform::new(self.a, self.b);
        (0..n).map(|_| dist.sample(rng)).collect()
    }

    fn mean(&self) -> f64 {
        (self.a + self.b) / 2.0
    }

    fn variance(&self) -> f64 {
        (self.b - self.a).powi(2) / 12.0
    }
}

/// Random variable wrapper that holds a distribution.
///
/// Maple: `RandomVariable(distribution)`
/// Random variable wrapper that holds a distribution.
pub struct RandomVariable {
    /// The underlying probability distribution.
    dist: Box<dyn DistributionTrait>,
}

impl RandomVariable {
    /// Create a new RandomVariable with a distribution.
    pub fn new(dist: Box<dyn DistributionTrait>) -> Self {
        Self { dist }
    }

    /// Create a Normal random variable.
    pub fn normal(mu: f64, sigma: f64) -> Result<Self, String> {
        Ok(Self::new(Box::new(Normal::new(mu, sigma)?)))
    }

    /// Create a Binomial random variable.
    pub fn binomial(n: u64, p: f64) -> Result<Self, String> {
        Ok(Self::new(Box::new(Binomial::new(n, p)?)))
    }

    /// Create a Poisson random variable.
    pub fn poisson(lambda: f64) -> Result<Self, String> {
        Ok(Self::new(Box::new(Poisson::new(lambda)?)))
    }

    /// Create an Exponential random variable.
    pub fn exponential(lambda: f64) -> Result<Self, String> {
        Ok(Self::new(Box::new(Exponential::new(lambda)?)))
    }

    /// Create a Uniform random variable.
    pub fn uniform(a: f64, b: f64) -> Result<Self, String> {
        Ok(Self::new(Box::new(UniformDist::new(a, b)?)))
    }

    /// Probability density function.
    pub fn pdf(&self, x: f64) -> f64 {
        self.dist.pdf(x)
    }

    /// Cumulative distribution function.
    pub fn cdf(&self, x: f64) -> f64 {
        self.dist.cdf(x)
    }

    /// Generate a random sample.
    pub fn sample(&self, n: usize, seed: Option<u64>) -> Vec<Value> {
        let mut rng = seed
            .map(StdRng::seed_from_u64)
            .unwrap_or_else(|| StdRng::from_entropy());
        self.dist
            .sample(n, &mut rng)
            .into_iter()
            .map(Value::from_f64)
            .collect()
    }

    /// Mean of the distribution.
    pub fn mean(&self) -> f64 {
        self.dist.mean()
    }

    /// Variance of the distribution.
    pub fn variance(&self) -> f64 {
        self.dist.variance()
    }

    /// Standard deviation of the distribution.
    pub fn standard_deviation(&self) -> f64 {
        self.dist.variance().sqrt()
    }
}

/// Compute the CDF of a random variable at x.
///
/// Maple: `CDF(X, x)` or `Statistics:-CDF(X, x)`
pub fn cdf(rv: &RandomVariable, x: f64) -> f64 {
    rv.cdf(x)
}

/// Compute the PDF of a random variable at x.
///
/// Maple: `PDF(X, x)` or `Statistics:-PDF(X, x)`
pub fn pdf(rv: &RandomVariable, x: f64) -> f64 {
    rv.pdf(x)
}

/// Generate a random sample from a random variable.
///
/// Maple: `Sample(X, n)` or `Statistics:-Sample(X, n)`
pub fn sample(rv: &RandomVariable, n: usize, seed: Option<u64>) -> Vec<Value> {
    rv.sample(n, seed)
}

/// Compute a histogram of data.
///
/// Maple: `Histogram(data)` or `Statistics:-Histogram(data)`
/// Returns (bins, counts) where bins are the bin edges and counts are frequencies.
pub fn histogram(data: &[Value], bins: usize) -> Result<(Vec<f64>, Vec<usize>), String> {
    if data.is_empty() {
        return Err("Histogram: data cannot be empty".to_string());
    }
    if bins == 0 {
        return Err("Histogram: bins must be positive".to_string());
    }
    let values: Vec<f64> = data.iter().map(|v| v.to_f64()).collect();
    for x in &values {
        if x.is_nan() {
            return Err("Histogram: data contains NaN".to_string());
        }
    }
    let min_val = values.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    let max_val = values.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));

    if min_val == max_val {
        // All values are the same
        let mut bin_edges = vec![min_val; bins + 1];
        bin_edges[bins] = min_val + 1.0; // Avoid zero-width bins
        let mut counts = vec![0; bins];
        counts[0] = values.len();
        return Ok((bin_edges, counts));
    }

    let bin_width = (max_val - min_val) / bins as f64;
    let mut bin_edges = Vec::with_capacity(bins + 1);
    let mut counts = vec![0; bins];

    for i in 0..=bins {
        bin_edges.push(min_val + i as f64 * bin_width);
    }
    // Ensure the last edge is exactly max_val to avoid floating point issues
    bin_edges[bins] = max_val;

    for &x in &values {
        if x == max_val {
            counts[bins - 1] += 1;
        } else {
            let idx = ((x - min_val) / bin_width).floor() as usize;
            if idx < bins {
                counts[idx] += 1;
            }
        }
    }

    Ok((bin_edges, counts))
}

/// Convenience function to create a RandomVariable from a distribution name and parameters.
///
/// Maple-like interface: `RandomVariable("Normal", [mu, sigma])`
pub fn random_variable(dist_name: &str, params: &[f64]) -> Result<RandomVariable, String> {
    match dist_name.to_lowercase().as_str() {
        "normal" | "gaussian" => {
            if params.len() != 2 {
                return Err("Normal distribution requires 2 parameters: mu, sigma".to_string());
            }
            RandomVariable::normal(params[0], params[1])
        }
        "binomial" => {
            if params.len() != 2 {
                return Err("Binomial distribution requires 2 parameters: n, p".to_string());
            }
            RandomVariable::binomial(params[0] as u64, params[1])
        }
        "poisson" => {
            if params.len() != 1 {
                return Err("Poisson distribution requires 1 parameter: lambda".to_string());
            }
            RandomVariable::poisson(params[0])
        }
        "exponential" => {
            if params.len() != 1 {
                return Err("Exponential distribution requires 1 parameter: lambda".to_string());
            }
            RandomVariable::exponential(params[0])
        }
        "uniform" => {
            if params.len() != 2 {
                return Err("Uniform distribution requires 2 parameters: a, b".to_string());
            }
            RandomVariable::uniform(params[0], params[1])
        }
        _ => Err(format!("Unknown distribution: {}", dist_name)),
    }
}

// ===========================================================================
// Calculator command layer (Maple `Statistics` package)
// ===========================================================================

/// A probability distribution understood by the `Statistics` command layer.
#[derive(Debug, Clone, Copy)]
enum Dist {
    Normal { mu: f64, sigma: f64 },
    Uniform { a: f64, b: f64 },
    Binomial { n: f64, p: f64 },
    Poisson { lambda: f64 },
    /// Maple `Exponential(b)` uses scale parameter `b` (mean = b).
    Exponential { b: f64 },
    Beta { a: f64, b: f64 },
    Gamma { shape: f64, scale: f64 },
    ChiSquare { df: f64 },
    StudentT { df: f64 },
    Bernoulli { p: f64 },
    DiscreteUniform { a: f64, b: f64 },
    Geometric { p: f64 },
    LogNormal { mu: f64, sigma: f64 },
    Weibull { shape: f64, scale: f64 },
}

impl Dist {
    fn name(self) -> &'static str {
        match self {
            Self::Normal { .. } => "Normal",
            Self::Uniform { .. } => "Uniform",
            Self::Binomial { .. } => "Binomial",
            Self::Poisson { .. } => "Poisson",
            Self::Exponential { .. } => "Exponential",
            Self::Beta { .. } => "Beta",
            Self::Gamma { .. } => "Gamma",
            Self::ChiSquare { .. } => "ChiSquare",
            Self::StudentT { .. } => "StudentT",
            Self::Bernoulli { .. } => "Bernoulli",
            Self::DiscreteUniform { .. } => "DiscreteUniform",
            Self::Geometric { .. } => "Geometric",
            Self::LogNormal { .. } => "LogNormal",
            Self::Weibull { .. } => "Weibull",
        }
    }

    fn parameters(self) -> Vec<f64> {
        match self {
            Self::Normal { mu, sigma } | Self::LogNormal { mu, sigma } => vec![mu, sigma],
            Self::Uniform { a, b } | Self::DiscreteUniform { a, b } => vec![a, b],
            Self::Binomial { n, p } => vec![n, p],
            Self::Bernoulli { p } => vec![p],
            Self::Poisson { lambda } => vec![lambda],
            Self::Exponential { b } => vec![b],
            Self::Beta { a, b } => vec![a, b],
            Self::Gamma { shape, scale } | Self::Weibull { shape, scale } => vec![shape, scale],
            Self::ChiSquare { df } | Self::StudentT { df } => vec![df],
            Self::Geometric { p } => vec![p],
        }
    }

    fn to_term(self) -> Term {
        let mut arguments = vec![Term::Var(self.name().to_owned())];
        arguments.extend(
            self.parameters()
                .into_iter()
                .map(|value| Term::Num(Value::from_f64(value))),
        );
        Term::Call("__distribution".to_owned(), arguments)
    }

    fn is_discrete(self) -> bool {
        matches!(
            self,
            Self::Binomial { .. }
                | Self::Poisson { .. }
                | Self::Bernoulli { .. }
                | Self::DiscreteUniform { .. }
                | Self::Geometric { .. }
        )
    }

    fn support(self) -> (f64, f64) {
        match self {
            Self::Normal { .. } | Self::StudentT { .. } => (f64::NEG_INFINITY, f64::INFINITY),
            Self::Uniform { a, b } => (a, b),
            Self::Binomial { n, .. } => (0.0, n),
            Self::Poisson { .. } | Self::Exponential { .. } => (0.0, f64::INFINITY),
            Self::Beta { .. } => (0.0, 1.0),
            Self::Gamma { .. } | Self::ChiSquare { .. } => (0.0, f64::INFINITY),
            Self::Bernoulli { .. } => (0.0, 1.0),
            Self::DiscreteUniform { a, b } => (a, b),
            Self::Geometric { .. } => (1.0, f64::INFINITY),
            Self::LogNormal { .. } => (0.0, f64::INFINITY),
            Self::Weibull { .. } => (0.0, f64::INFINITY),
        }
    }

    fn pdf(self, x: f64) -> f64 {
        if !x.is_finite() {
            return 0.0;
        }
        match self {
            Self::Normal { mu, sigma } => {
                let z = (x - mu) / sigma;
                (-0.5 * z * z).exp() / (sigma * (2.0 * std::f64::consts::PI).sqrt())
            }
            Self::Uniform { a, b } => {
                if x < a || x > b {
                    0.0
                } else {
                    1.0 / (b - a)
                }
            }
            Self::Binomial { n, p } => {
                let k = x.round();
                if (x - k).abs() > 1e-12 || k < 0.0 || k > n {
                    return 0.0;
                }
                if p <= 0.0 {
                    return if k == 0.0 { 1.0 } else { 0.0 };
                }
                if p >= 1.0 {
                    return if k == n { 1.0 } else { 0.0 };
                }
                let log_combination =
                    libm::lgamma(n + 1.0) - libm::lgamma(k + 1.0) - libm::lgamma(n - k + 1.0);
                (log_combination + k * p.ln() + (n - k) * (1.0 - p).ln()).exp()
            }
            Self::Poisson { lambda } => {
                let k = x.round();
                if (x - k).abs() > 1e-12 || k < 0.0 {
                    return 0.0;
                }
                (-lambda + k * lambda.ln() - libm::lgamma(k + 1.0)).exp()
            }
            Self::Exponential { b } => {
                if x < 0.0 {
                    0.0
                } else {
                    (-x / b).exp() / b
                }
            }
            Self::Beta { a, b } => {
                if x <= 0.0 || x >= 1.0 {
                    return 0.0;
                }
                let log_beta = libm::lgamma(a) + libm::lgamma(b) - libm::lgamma(a + b);
                ((a - 1.0) * x.ln() + (b - 1.0) * (1.0 - x).ln() - log_beta).exp()
            }
            Self::Gamma { shape, scale } => {
                if x <= 0.0 {
                    return 0.0;
                }
                let z = x / scale;
                ((shape - 1.0) * z.ln() - z - libm::lgamma(shape) - scale.ln()).exp()
            }
            Self::ChiSquare { df } => {
                Self::Gamma {
                    shape: df / 2.0,
                    scale: 2.0,
                }
                .pdf(x)
            }
            Self::StudentT { df } => {
                let coefficient =
                    (libm::lgamma((df + 1.0) / 2.0) - libm::lgamma(df / 2.0)).exp()
                        / (df * std::f64::consts::PI).sqrt();
                coefficient * (1.0 + x * x / df).powf(-(df + 1.0) / 2.0)
            }
            Self::Bernoulli { p } => {
                let k = x.round();
                if (x - k).abs() > 1e-12 {
                    0.0
                } else if k == 0.0 {
                    1.0 - p
                } else if k == 1.0 {
                    p
                } else {
                    0.0
                }
            }
            Self::DiscreteUniform { a, b } => {
                if (x - x.round()).abs() > 1e-12 || x < a || x > b {
                    0.0
                } else {
                    1.0 / (b - a + 1.0)
                }
            }
            Self::Geometric { p } => {
                let k = x.round();
                if (x - k).abs() > 1e-12 || k < 1.0 {
                    0.0
                } else {
                    p * (1.0 - p).powf(k - 1.0)
                }
            }
            Self::LogNormal { mu, sigma } => {
                if x <= 0.0 {
                    return 0.0;
                }
                let z = (x.ln() - mu) / sigma;
                (-0.5 * z * z).exp() / (x * sigma * (2.0 * std::f64::consts::PI).sqrt())
            }
            Self::Weibull { shape, scale } => {
                if x < 0.0 {
                    return 0.0;
                }
                let z = x / scale;
                (shape / scale) * z.powf(shape - 1.0) * (-z.powf(shape)).exp()
            }
        }
    }

    fn cdf(self, x: f64) -> f64 {
        if x.is_nan() {
            return f64::NAN;
        }
        match self {
            Self::Normal { mu, sigma } => {
                let z = (x - mu) / (sigma * 2.0_f64.sqrt());
                0.5 * (1.0 + libm::erf(z))
            }
            Self::Uniform { a, b } => {
                if x <= a {
                    0.0
                } else if x >= b {
                    1.0
                } else {
                    (x - a) / (b - a)
                }
            }
            Self::Binomial { n, p } => {
                if x < 0.0 {
                    return 0.0;
                }
                if x >= n {
                    return 1.0;
                }
                let k = x.floor();
                if p <= 0.0 {
                    return 1.0;
                }
                if p >= 1.0 {
                    return 0.0;
                }
                regularized_beta(1.0 - p, n - k, k + 1.0)
            }
            Self::Poisson { lambda } => {
                if x < 0.0 {
                    0.0
                } else {
                    let k = x.floor();
                    1.0 - regularized_gamma_p(k + 1.0, lambda)
                }
            }
            Self::Exponential { b } => {
                if x < 0.0 {
                    0.0
                } else {
                    1.0 - (-x / b).exp()
                }
            }
            Self::Beta { a, b } => regularized_beta(x, a, b),
            Self::Gamma { shape, scale } => {
                if x <= 0.0 {
                    0.0
                } else {
                    regularized_gamma_p(shape, x / scale)
                }
            }
            Self::ChiSquare { df } => {
                if x <= 0.0 {
                    0.0
                } else {
                    regularized_gamma_p(df / 2.0, x / 2.0)
                }
            }
            Self::StudentT { df } => {
                let ratio = df / (df + x * x);
                let tail = 0.5 * regularized_beta(ratio, df / 2.0, 0.5);
                if x >= 0.0 { 1.0 - tail } else { tail }
            }
            Self::Bernoulli { p } => {
                if x < 0.0 {
                    0.0
                } else if x < 1.0 {
                    1.0 - p
                } else {
                    1.0
                }
            }
            Self::DiscreteUniform { a, b } => {
                if x < a {
                    0.0
                } else if x >= b {
                    1.0
                } else {
                    (x.floor() - a + 1.0) / (b - a + 1.0)
                }
            }
            Self::Geometric { p } => {
                if x < 1.0 {
                    0.0
                } else {
                    1.0 - (1.0 - p).powf(x.floor())
                }
            }
            Self::LogNormal { mu, sigma } => {
                if x <= 0.0 {
                    0.0
                } else {
                    0.5 * libm::erfc(-((x.ln() - mu) / (sigma * 2.0_f64.sqrt())))
                }
            }
            Self::Weibull { shape, scale } => {
                if x < 0.0 {
                    0.0
                } else {
                    1.0 - (-((x / scale).powf(shape))).exp()
                }
            }
        }
    }

    fn mean(self) -> Option<f64> {
        Some(match self {
            Self::Normal { mu, .. } => mu,
            Self::Uniform { a, b } => (a + b) / 2.0,
            Self::Binomial { n, p } => n * p,
            Self::Poisson { lambda } => lambda,
            Self::Exponential { b } => b,
            Self::Beta { a, b } => a / (a + b),
            Self::Gamma { shape, scale } => shape * scale,
            Self::ChiSquare { df } => df,
            Self::StudentT { df } => {
                if df > 1.0 {
                    0.0
                } else {
                    return None;
                }
            }
            Self::Bernoulli { p } => p,
            Self::DiscreteUniform { a, b } => (a + b) / 2.0,
            Self::Geometric { p } => 1.0 / p,
            Self::LogNormal { mu, sigma } => (mu + sigma * sigma / 2.0).exp(),
            Self::Weibull { shape, scale } => scale * libm::tgamma(1.0 + 1.0 / shape),
        })
    }

    fn variance(self) -> Option<f64> {
        Some(match self {
            Self::Normal { sigma, .. } => sigma * sigma,
            Self::Uniform { a, b } => (b - a) * (b - a) / 12.0,
            Self::Binomial { n, p } => n * p * (1.0 - p),
            Self::Poisson { lambda } => lambda,
            Self::Exponential { b } => b * b,
            Self::Beta { a, b } => {
                a * b / ((a + b) * (a + b) * (a + b + 1.0))
            }
            Self::Gamma { shape, scale } => shape * scale * scale,
            Self::ChiSquare { df } => 2.0 * df,
            Self::StudentT { df } => {
                if df > 2.0 {
                    df / (df - 2.0)
                } else {
                    return None;
                }
            }
            Self::Bernoulli { p } => p * (1.0 - p),
            Self::DiscreteUniform { a, b } => {
                let n = b - a + 1.0;
                (n * n - 1.0) / 12.0
            }
            Self::Geometric { p } => (1.0 - p) / (p * p),
            Self::LogNormal { mu, sigma } => {
                let s = sigma * sigma;
                (s.exp() - 1.0) * (2.0 * mu + s).exp()
            }
            Self::Weibull { shape, scale } => {
                let g1 = libm::tgamma(1.0 + 1.0 / shape);
                let g2 = libm::tgamma(1.0 + 2.0 / shape);
                scale * scale * (g2 - g1 * g1)
            }
        })
    }

    fn skewness(self) -> Option<f64> {
        Some(match self {
            Self::Normal { .. } | Self::StudentT { .. } | Self::DiscreteUniform { .. } => {
                if matches!(self, Self::StudentT { df } if df <= 3.0) {
                    return None;
                }
                0.0
            }
            Self::Uniform { .. } => 0.0,
            Self::Binomial { n, p } => {
                let q = 1.0 - p;
                let denominator = n * p * q;
                if denominator <= 0.0 {
                    return None;
                }
                (1.0 - 2.0 * p) / denominator.sqrt()
            }
            Self::Poisson { lambda } => 1.0 / lambda.sqrt(),
            Self::Exponential { .. } => 2.0,
            Self::Beta { a, b } => {
                2.0 * (b - a) * (a + b + 1.0).sqrt()
                    / ((a + b + 2.0) * (a * b).sqrt())
            }
            Self::Gamma { shape, .. } => 2.0 / shape.sqrt(),
            Self::ChiSquare { df } => (8.0 / df).sqrt(),
            Self::Bernoulli { p } => {
                let q = 1.0 - p;
                let denominator = p * q;
                if denominator <= 0.0 {
                    return None;
                }
                (1.0 - 2.0 * p) / denominator.sqrt()
            }
            Self::Geometric { p } => {
                if p >= 1.0 {
                    0.0
                } else {
                    (2.0 - p) / (1.0 - p).sqrt()
                }
            }
            Self::LogNormal { sigma, .. } => {
                let s = sigma * sigma;
                (s.exp() + 2.0) * (s.exp() - 1.0).sqrt()
            }
            Self::Weibull { shape, .. } => {
                let g1 = libm::tgamma(1.0 + 1.0 / shape);
                let g2 = libm::tgamma(1.0 + 2.0 / shape);
                let g3 = libm::tgamma(1.0 + 3.0 / shape);
                let variance = g2 - g1 * g1;
                (g3 - 3.0 * g1 * g2 + 2.0 * g1 * g1 * g1) / variance.powf(1.5)
            }
        })
    }

    fn kurtosis(self) -> Option<f64> {
        Some(match self {
            Self::Normal { .. } => 0.0,
            Self::Uniform { .. } => -1.2,
            Self::Binomial { n, p } => {
                let q = 1.0 - p;
                let denominator = n * p * q;
                if denominator <= 0.0 {
                    return None;
                }
                (1.0 - 6.0 * p * q) / denominator
            }
            Self::Poisson { lambda } => 1.0 / lambda,
            Self::Exponential { .. } => 6.0,
            Self::Beta { a, b } => {
                6.0 * ((a - b) * (a - b) * (a + b + 1.0) - a * b * (a + b + 2.0))
                    / (a * b * (a + b + 2.0) * (a + b + 3.0))
            }
            Self::Gamma { shape, .. } => 6.0 / shape,
            Self::ChiSquare { df } => 12.0 / df,
            Self::StudentT { df } => {
                if df > 4.0 {
                    6.0 / (df - 4.0)
                } else {
                    return None;
                }
            }
            Self::Bernoulli { p } => {
                let q = 1.0 - p;
                let denominator = p * q;
                if denominator <= 0.0 {
                    return None;
                }
                (1.0 - 6.0 * p * q) / denominator
            }
            Self::DiscreteUniform { a, b } => {
                let n = b - a + 1.0;
                if n <= 1.0 {
                    return None;
                }
                -6.0 * (n * n + 1.0) / (5.0 * (n * n - 1.0))
            }
            Self::Geometric { p } => {
                if p >= 1.0 {
                    0.0
                } else {
                    6.0 + p * p / (1.0 - p)
                }
            }
            Self::LogNormal { sigma, .. } => {
                let s = sigma * sigma;
                (4.0 * s).exp() + 2.0 * (3.0 * s).exp() + 3.0 * (2.0 * s).exp() - 6.0
            }
            Self::Weibull { shape, .. } => {
                let g1 = libm::tgamma(1.0 + 1.0 / shape);
                let g2 = libm::tgamma(1.0 + 2.0 / shape);
                let g3 = libm::tgamma(1.0 + 3.0 / shape);
                let g4 = libm::tgamma(1.0 + 4.0 / shape);
                let variance = g2 - g1 * g1;
                (g4 - 4.0 * g1 * g3 + 6.0 * g1 * g1 * g2 - 3.0 * g1.powi(4))
                    / (variance * variance)
                    - 3.0
            }
        } + 3.0)
    }

    fn mode(self) -> Option<f64> {
        match self {
            Self::Normal { mu, .. } => Some(mu),
            Self::StudentT { .. } => Some(0.0),
            Self::Uniform { a, b } => Some((a + b) / 2.0),
            Self::Binomial { n, p } => Some(((n + 1.0) * p).floor().min(n).max(0.0)),
            Self::Poisson { lambda } => Some(lambda.floor()),
            Self::Exponential { .. } => Some(0.0),
            Self::Beta { a, b } => {
                if a > 1.0 && b > 1.0 {
                    Some((a - 1.0) / (a + b - 2.0))
                } else if a < 1.0 {
                    Some(0.0)
                } else if b < 1.0 {
                    Some(1.0)
                } else {
                    None
                }
            }
            Self::Gamma { shape, scale } => Some(if shape >= 1.0 {
                (shape - 1.0) * scale
            } else {
                0.0
            }),
            Self::ChiSquare { df } => Some(if df >= 2.0 { df - 2.0 } else { 0.0 }),
            Self::Bernoulli { p } => Some(if p < 0.5 {
                0.0
            } else if p > 0.5 {
                1.0
            } else {
                0.0
            }),
            Self::DiscreteUniform { a, .. } => Some(a),
            Self::Geometric { .. } => Some(1.0),
            Self::LogNormal { mu, sigma } => Some((mu - sigma * sigma).exp()),
            Self::Weibull { shape, scale } => Some(if shape > 1.0 {
                scale * ((shape - 1.0) / shape).powf(1.0 / shape)
            } else {
                0.0
            }),
        }
    }

    fn quantile(self, q: f64) -> Option<f64> {
        if !(0.0..=1.0).contains(&q) {
            return None;
        }
        if self.is_discrete() {
            return self.discrete_quantile(q);
        }
        let (low, high) = self.support();
        if q == 0.0 {
            return Some(low);
        }
        if q == 1.0 {
            return Some(high);
        }
        let center = self.mean().filter(|value| value.is_finite()).unwrap_or(0.0);
        let mut low = center - 1.0;
        let mut high = center + 1.0;
        let mut step = 1.0;
        for _ in 0..64 {
            if self.cdf(low) <= q {
                break;
            }
            step *= 2.0;
            low -= step;
        }
        step = 1.0;
        for _ in 0..64 {
            if self.cdf(high) >= q {
                break;
            }
            step *= 2.0;
            high += step;
        }
        if !low.is_finite() || !high.is_finite() {
            return None;
        }
        for _ in 0..200 {
            let middle = 0.5 * (low + high);
            if self.cdf(middle) < q {
                low = middle;
            } else {
                high = middle;
            }
            if (high - low).abs() <= 1e-13 * (1.0 + high.abs()) {
                break;
            }
        }
        Some(0.5 * (low + high))
    }

    fn discrete_quantile(self, q: f64) -> Option<f64> {
        let (low, high) = self.support();
        if q <= 0.0 {
            return Some(low);
        }
        if high.is_finite() && q >= 1.0 {
            return Some(high);
        }
        #[allow(clippy::cast_possible_truncation)]
        let mut low = low as i64;
        let mut high = low.saturating_add(1);
        let mut step = 1_i64;
        let mut guard = 0;
        while self.cdf(high as f64) < q {
            step = step.saturating_mul(2);
            high = high.saturating_add(step);
            guard += 1;
            if guard > 64 {
                return None;
            }
        }
        while low < high {
            let middle = low + (high - low) / 2;
            if self.cdf(middle as f64) >= q {
                high = middle;
            } else {
                low = middle.saturating_add(1);
            }
        }
        Some(low as f64)
    }

    fn sample(self, count: usize, rng: &mut StdRng) -> Vec<f64> {
        (0..count)
            .map(|_| match self {
                Self::Normal { mu, sigma } => mu + sigma * standard_normal(rng),
                Self::Uniform { a, b } => a + (b - a) * uniform_value(rng),
                Self::Binomial { n, p } => {
                    let trials = n.max(0.0).round() as u64;
                    let successes = (0..trials).filter(|_| uniform_value(rng) < p).count();
                    successes as f64
                }
                Self::Poisson { lambda } => sample_poisson(lambda, rng),
                Self::Exponential { b } => -b * (1.0 - uniform_value(rng)).ln(),
                Self::Beta { a, b } => {
                    let x = sample_gamma(a, 1.0, rng);
                    let y = sample_gamma(b, 1.0, rng);
                    let total = x + y;
                    if total > 0.0 { x / total } else { 0.5 }
                }
                Self::Gamma { shape, scale } => sample_gamma(shape, scale, rng),
                Self::ChiSquare { df } => sample_gamma(df / 2.0, 2.0, rng),
                Self::StudentT { df } => {
                    let numerator = standard_normal(rng);
                    let chi_square = sample_gamma(df / 2.0, 2.0, rng);
                    numerator / (chi_square / df).sqrt()
                }
                Self::Bernoulli { p } => {
                    if uniform_value(rng) < p { 1.0 } else { 0.0 }
                }
                Self::DiscreteUniform { a, b } => {
                    let span = (b - a + 1.0).max(1.0);
                    a + (uniform_value(rng) * span).floor().min(span - 1.0)
                }
                Self::Geometric { p } => {
                    if p >= 1.0 {
                        1.0
                    } else {
                        (uniform_value(rng).ln() / (1.0 - p).ln()).ceil().max(1.0)
                    }
                }
                Self::LogNormal { mu, sigma } => (mu + sigma * standard_normal(rng)).exp(),
                Self::Weibull { shape, scale } => {
                    scale * (-(1.0 - uniform_value(rng)).ln()).powf(1.0 / shape)
                }
            })
            .collect()
    }
}

fn uniform_value(rng: &mut StdRng) -> f64 {
    let value: f64 = rng.r#gen();
    value.clamp(f64::MIN_POSITIVE, 1.0 - f64::EPSILON)
}

fn standard_normal(rng: &mut StdRng) -> f64 {
    let u1 = uniform_value(rng);
    let u2 = uniform_value(rng);
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

fn sample_gamma(shape: f64, scale: f64, rng: &mut StdRng) -> f64 {
    if shape < 1.0 {
        let u = uniform_value(rng);
        return sample_gamma(shape + 1.0, scale, rng) * u.powf(1.0 / shape);
    }
    let d = shape - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    loop {
        let z = standard_normal(rng);
        let v = (1.0 + c * z).powi(3);
        if v <= 0.0 {
            continue;
        }
        let u = uniform_value(rng);
        if u.ln() < 0.5 * z * z + d - d * v + d * v.ln() {
            return d * v * scale;
        }
    }
}

fn sample_poisson(lambda: f64, rng: &mut StdRng) -> f64 {
    if lambda < 30.0 {
        let limit = (-lambda).exp();
        let mut product = 1.0;
        let mut count = 0.0;
        loop {
            product *= uniform_value(rng);
            if product <= limit {
                return count;
            }
            count += 1.0;
        }
    }
    (lambda + lambda.sqrt() * standard_normal(rng)).round().max(0.0)
}

/// Regularized lower incomplete gamma function `P(a, x)`.
fn regularized_gamma_p(a: f64, x: f64) -> f64 {
    if a <= 0.0 || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        let mut ap = a;
        let mut sum = 1.0 / a;
        let mut del = sum;
        for _ in 0..1000 {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            if del.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        return sum * (-x + a * x.ln() - libm::lgamma(a)).exp();
    }
    1.0 - gamma_q_continued_fraction(a, x)
}

fn gamma_q_continued_fraction(a: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / tiny;
    let mut d = 1.0 / b;
    let mut h = d;
    for index in 1..1000 {
        let index_f = f64::from(index);
        let an = -index_f * (index_f - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < tiny {
            d = tiny;
        }
        c = b + an / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h * (-x + a * x.ln() - libm::lgamma(a)).exp()
}

/// Regularized incomplete beta function `I_x(a, b)`.
fn regularized_beta(x: f64, a: f64, b: f64) -> f64 {
    if a <= 0.0 || b <= 0.0 {
        return f64::NAN;
    }
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let factor = (libm::lgamma(a + b) - libm::lgamma(a) - libm::lgamma(b)
        + a * x.ln()
        + b * (1.0 - x).ln())
    .exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        factor * beta_continued_fraction(a, b, x) / a
    } else {
        1.0 - factor * beta_continued_fraction(b, a, 1.0 - x) / b
    }
}

fn beta_continued_fraction(a: f64, b: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < tiny {
        d = tiny;
    }
    d = 1.0 / d;
    let mut h = d;
    for index in 1..1000 {
        let m = f64::from(index);
        let m2 = 2.0 * m;
        let mut aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        h *= d * c;
        aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

fn f_cdf(x: f64, d1: f64, d2: f64) -> f64 {
    if x <= 0.0 {
        0.0
    } else {
        regularized_beta(d1 * x / (d1 * x + d2), d1 / 2.0, d2 / 2.0)
    }
}

fn dist_from_name(name: &str, args: &[f64]) -> Option<Dist> {
    match name {
        "Normal" if args.len() == 2 && args[1] > 0.0 => Some(Dist::Normal {
            mu: args[0],
            sigma: args[1],
        }),
        "Uniform" if args.len() == 2 && args[0] < args[1] => Some(Dist::Uniform {
            a: args[0],
            b: args[1],
        }),
        "Binomial"
            if args.len() == 2
                && args[0] >= 0.0
                && (args[0] - args[0].round()).abs() < 1e-12
                && (0.0..=1.0).contains(&args[1]) =>
        {
            Some(Dist::Binomial {
                n: args[0].round(),
                p: args[1],
            })
        }
        "Poisson" if args.len() == 1 && args[0] > 0.0 => Some(Dist::Poisson { lambda: args[0] }),
        "Exponential" if args.len() == 1 && args[0] > 0.0 => {
            // Maple: Exponential(b) uses scale parameter b.
            Some(Dist::Exponential { b: args[0] })
        }
        "Beta" if args.len() == 2 && args[0] > 0.0 && args[1] > 0.0 => Some(Dist::Beta {
            a: args[0],
            b: args[1],
        }),
        "Gamma" if args.len() == 2 && args[0] > 0.0 && args[1] > 0.0 => Some(Dist::Gamma {
            shape: args[0],
            scale: args[1],
        }),
        "ChiSquare" if args.len() == 1 && args[0] > 0.0 => Some(Dist::ChiSquare { df: args[0] }),
        "StudentT" if args.len() == 1 && args[0] > 0.0 => Some(Dist::StudentT { df: args[0] }),
        "Bernoulli" if args.len() == 1 && (0.0..=1.0).contains(&args[0]) => {
            Some(Dist::Bernoulli { p: args[0] })
        }
        "DiscreteUniform"
            if args.len() == 2
                && (args[0] - args[0].round()).abs() < 1e-12
                && (args[1] - args[1].round()).abs() < 1e-12
                && args[0] <= args[1] =>
        {
            Some(Dist::DiscreteUniform {
                a: args[0].round(),
                b: args[1].round(),
            })
        }
        "Geometric" if args.len() == 1 && args[0] > 0.0 && args[0] <= 1.0 => {
            Some(Dist::Geometric { p: args[0] })
        }
        "LogNormal" if args.len() == 2 && args[1] > 0.0 => Some(Dist::LogNormal {
            mu: args[0],
            sigma: args[1],
        }),
        "Weibull" if args.len() == 2 && args[0] > 0.0 && args[1] > 0.0 => Some(Dist::Weibull {
            shape: args[0],
            scale: args[1],
        }),
        _ => None,
    }
}

fn dist_from_term(term: &Term) -> Option<Dist> {
    match term {
        Term::Call(name, args) if name == "__distribution" && !args.is_empty() => {
            let Term::Var(kind) = &args[0] else {
                return None;
            };
            let values: Option<Vec<f64>> = args[1..].iter().map(number).collect();
            dist_from_name(kind, &values?)
        }
        Term::Call(name, args) if name == "RandomVariable" && args.len() == 1 => {
            dist_from_term(&args[0])
        }
        // A bare `Beta(a, b)` is the Beta function, so it is only treated as a
        // distribution when it arrives through `Statistics[Beta](a, b)` above.
        Term::Call(name, args) if name != "Beta" => {
            let values: Option<Vec<f64>> = args.iter().map(number).collect();
            dist_from_name(name, &values?)
        }
        _ => None,
    }
}

fn constructor(name: &str, children: &[Term]) -> Option<Term> {
    let values: Option<Vec<f64>> = children.iter().map(number).collect();
    dist_from_name(name, &values?).map(Dist::to_term)
}

fn data_values(term: &Term) -> Option<Vec<f64>> {
    match term {
        Term::Call(name, args) if name == "DataSeries" && args.len() == 1 => {
            data_values(&args[0])
        }
        _ => as_list(term)?.iter().map(number).collect(),
    }
}

fn matrix_columns(term: &Term) -> Option<Vec<Vec<f64>>> {
    let Term::Call(name, rows) = term else {
        return None;
    };
    if name != "Matrix" || rows.is_empty() {
        return None;
    }
    let mut matrix: Vec<Vec<f64>> = Vec::with_capacity(rows.len());
    for row in rows {
        let Term::Call(row_name, elems) = row else {
            return None;
        };
        if row_name != "Vector" {
            return None;
        }
        matrix.push(elems.iter().map(number).collect::<Option<_>>()?);
    }
    let cols = matrix[0].len();
    if cols == 0 || matrix.iter().any(|row| row.len() != cols) {
        return None;
    }
    let mut out = vec![Vec::with_capacity(matrix.len()); cols];
    for row in &matrix {
        for (index, value) in row.iter().copied().enumerate() {
            out[index].push(value);
        }
    }
    Some(out)
}

fn sorted_values(term: &Term) -> Option<Vec<f64>> {
    let mut values = data_values(term)?;
    if values.is_empty() {
        return None;
    }
    values.sort_by(|left, right| left.total_cmp(right));
    Some(values)
}

fn median_values(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let middle = values.len() / 2;
    if values.len() % 2 == 0 {
        Some(0.5 * (values[middle - 1] + values[middle]))
    } else {
        Some(values[middle])
    }
}

fn quantile_values(values: &[f64], p: f64) -> Option<f64> {
    if values.is_empty() || !(0.0..=1.0).contains(&p) {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.total_cmp(right));
    if sorted.len() == 1 {
        return Some(sorted[0]);
    }
    // Maple default method 7: q = 1/3 + (n + 1/3) * p (linear interpolation).
    let n = sorted.len() as f64;
    let q = 1.0 / 3.0 + (n + 1.0 / 3.0) * p;
    let j = q.floor() as isize;
    let r = q - q.floor();
    let at = |index: isize| -> f64 {
        if index <= 1 {
            sorted[0]
        } else if index as usize >= sorted.len() {
            *sorted.last().expect("non-empty")
        } else {
            sorted[(index as usize) - 1]
        }
    };
    Some(at(j) + (at(j + 1) - at(j)) * r)
}

fn sample_moments(term: &Term) -> Option<(usize, f64, f64)> {
    let values = data_values(term)?;
    if values.is_empty() {
        return None;
    }
    let count = values.len();
    let mean = values.iter().sum::<f64>() / count as f64;
    let sum_squares = values
        .iter()
        .map(|value| (value - mean) * (value - mean))
        .sum::<f64>();
    Some((count, mean, sum_squares))
}

fn float_term(value: f64) -> Term {
    Term::Num(Value::from_f64(value))
}

fn list_term(items: Vec<Term>) -> Term {
    Term::Call("list".to_owned(), items)
}

fn equation_term(name: &str, value: Term) -> Term {
    Term::Call("eq".to_owned(), vec![Term::Var(name.to_owned()), value])
}

fn record_term(entries: Vec<Term>) -> Term {
    Term::Call("record".to_owned(), entries)
}

fn test_record(statistic: f64, pvalue: f64, name: &str, degrees: f64) -> Term {
    record_term(vec![
        equation_term(name, float_term(statistic)),
        equation_term("pvalue", float_term(pvalue)),
        equation_term("degreesoffreedom", float_term(degrees)),
    ])
}

fn probability_event(term: &Term) -> Option<f64> {
    match term {
        Term::Call(name, args) if name == "and" && args.len() == 2 => {
            let (operator1, dist, value1) = comparison(&args[0])?;
            let (operator2, dist2, value2) = comparison(&args[1])?;
            if !same_distribution(&dist, &dist2) {
                return None;
            }
            interval_probability(dist, &operator1, value1, &operator2, value2)
        }
        Term::Call(name, args) if name == "not" && args.len() == 1 => {
            Some(1.0 - probability_event(&args[0])?)
        }
        _ => {
            let (operator, dist, value) = comparison(term)?;
            comparison_probability(dist, &operator, value)
        }
    }
}

fn same_distribution(left: &Dist, right: &Dist) -> bool {
    left.name() == right.name()
        && left
            .parameters()
            .iter()
            .zip(right.parameters())
            .all(|(a, b)| (a - b).abs() < 1e-12)
}

fn comparison(term: &Term) -> Option<(String, Dist, f64)> {
    let Term::Call(operator, args) = term else {
        return None;
    };
    if args.len() != 2 {
        return None;
    }
    if let Some(dist) = dist_from_term(&args[0]) {
        return Some((operator.clone(), dist, number(&args[1])?));
    }
    let dist = dist_from_term(&args[1])?;
    let flipped = match operator.as_str() {
        "lt" => "gt",
        "le" => "ge",
        "gt" => "lt",
        "ge" => "le",
        other => other,
    };
    Some((flipped.to_owned(), dist, number(&args[0])?))
}

fn strict_cdf(dist: Dist, x: f64) -> f64 {
    if dist.is_discrete() {
        dist.cdf((x.ceil() - 1.0).max(dist.support().0 - 1.0))
    } else {
        dist.cdf(x)
    }
}

fn comparison_probability(dist: Dist, operator: &str, value: f64) -> Option<f64> {
    Some(match operator {
        "le" => dist.cdf(value),
        "lt" => strict_cdf(dist, value),
        "ge" => 1.0 - strict_cdf(dist, value),
        "gt" => 1.0 - dist.cdf(value),
        // A continuous random variable has probability zero of hitting any
        // single point; for a discrete one the point probability is its mass.
        "eq" => {
            if dist.is_discrete() {
                dist.pdf(value)
            } else {
                0.0
            }
        }
        "ne" => {
            if dist.is_discrete() {
                1.0 - dist.pdf(value)
            } else {
                1.0
            }
        }
        _ => return None,
    })
}

fn interval_probability(
    dist: Dist,
    operator1: &str,
    value1: f64,
    operator2: &str,
    value2: f64,
) -> Option<f64> {
    let upper_first = matches!(operator1, "le" | "lt");
    let (upper_operator, upper, lower_operator, lower) = if upper_first {
        (operator1, value1, operator2, value2)
    } else {
        (operator2, value2, operator1, value1)
    };
    if !matches!(upper_operator, "le" | "lt") || !matches!(lower_operator, "ge" | "gt") {
        return None;
    }
    let upper_probability = if upper_operator == "le" {
        dist.cdf(upper)
    } else {
        strict_cdf(dist, upper)
    };
    let lower_probability = if lower_operator == "ge" {
        strict_cdf(dist, lower)
    } else {
        dist.cdf(lower)
    };
    Some((upper_probability - lower_probability).clamp(0.0, 1.0))
}

/// Dispatches the Maple `Statistics` package commands.
///
/// Accepts unqualified calls (`Mean([...])`, `Normal(0, 1)`) and the
/// package-qualified bracket form (`Statistics[Mean]([...])`).  Returns `None`
/// whenever the arguments are not numeric or the requested form is unsupported,
/// so the call stays unevaluated instead of guessing.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "RandomVariable" => {
            let [distribution] = children else {
                return None;
            };
            dist_from_term(distribution).map(Dist::to_term)
        }
        "Normal" | "Uniform" | "Binomial" | "Poisson" | "Exponential" | "Beta" | "Gamma"
        | "ChiSquare" | "StudentT" | "Bernoulli" | "DiscreteUniform" | "Geometric"
        | "LogNormal" | "Weibull" => constructor(name, children),
        "PDF" => {
            let [distribution, point] = children else {
                return None;
            };
            let dist = dist_from_term(distribution)?;
            Some(float_term(dist.pdf(number(point)?)))
        }
        "CDF" => {
            let [distribution, point] = children else {
                return None;
            };
            let dist = dist_from_term(distribution)?;
            Some(float_term(dist.cdf(number(point)?)))
        }
        "Quantile" => {
            let [argument, probability] = children else {
                return None;
            };
            let q = number(probability)?;
            if let Some(dist) = dist_from_term(argument) {
                return Some(float_term(dist.quantile(q)?));
            }
            if let Some(cols) = matrix_columns(argument) {
                let mut quantiles = Vec::with_capacity(cols.len());
                for col in cols {
                    quantiles.push(float_term(quantile_values(&col, q)?));
                }
                return Some(Term::Call("Vector".to_owned(), quantiles));
            }
            quantile_values(&data_values(argument)?, q).map(float_term)
        }
        "Probability" => match children {
            [distribution, point] if dist_from_term(distribution).is_some() => {
                let dist = dist_from_term(distribution)?;
                Some(float_term(dist.cdf(number(point)?)))
            }
            [distribution, low, high] if dist_from_term(distribution).is_some() => {
                let dist = dist_from_term(distribution)?;
                let low = number(low)?;
                let high = number(high)?;
                Some(float_term((dist.cdf(high) - strict_cdf(dist, low)).clamp(0.0, 1.0)))
            }
            [event] => probability_event(event).map(float_term),
            _ => None,
        },
        "Mean" => {
            let [argument] = children else {
                return None;
            };
            if let Some(dist) = dist_from_term(argument) {
                return dist.mean().map(float_term);
            }
            if let Some(cols) = matrix_columns(argument) {
                let mut means = Vec::with_capacity(cols.len());
                for col in cols {
                    if col.is_empty() {
                        return None;
                    }
                    means.push(float_term(col.iter().sum::<f64>() / col.len() as f64));
                }
                return Some(Term::Call("Vector".to_owned(), means));
            }
            let (_, mean, _) = sample_moments(argument)?;
            Some(float_term(mean))
        }
        "Median" => {
            let [argument] = children else {
                return None;
            };
            if let Some(dist) = dist_from_term(argument) {
                return dist.quantile(0.5).map(float_term);
            }
            if let Some(cols) = matrix_columns(argument) {
                let mut medians = Vec::with_capacity(cols.len());
                for mut col in cols {
                    if col.is_empty() {
                        return None;
                    }
                    col.sort_by(|left, right| left.total_cmp(right));
                    medians.push(float_term(median_values(&col)?));
                }
                return Some(Term::Call("Vector".to_owned(), medians));
            }
            median_values(&sorted_values(argument)?).map(float_term)
        }
        "Mode" => {
            let [argument] = children else {
                return None;
            };
            if let Some(dist) = dist_from_term(argument) {
                return dist.mode().map(float_term);
            }
            let values = data_values(argument)?;
            if values.is_empty() {
                return None;
            }
            let mut counts: Vec<(f64, usize)> = Vec::new();
            for value in values {
                if let Some(entry) = counts.iter_mut().find(|(key, _)| *key == value) {
                    entry.1 += 1;
                } else {
                    counts.push((value, 1));
                }
            }
            let maximum = counts.iter().map(|(_, count)| *count).max()?;
            let modes: Vec<Term> = counts
                .into_iter()
                .filter(|(_, count)| *count == maximum)
                .map(|(value, _)| float_term(value))
                .collect();
            if modes.len() == 1 {
                modes.into_iter().next()
            } else {
                Some(list_term(modes))
            }
        }
        "Variance" => {
            let [argument] = children else {
                return None;
            };
            if let Some(dist) = dist_from_term(argument) {
                return dist.variance().map(float_term);
            }
            if let Some(cols) = matrix_columns(argument) {
                let mut variances = Vec::with_capacity(cols.len());
                for col in cols {
                    let count = col.len();
                    if count < 2 {
                        return None;
                    }
                    let mean = col.iter().sum::<f64>() / count as f64;
                    let sum_squares = col
                        .iter()
                        .map(|value| {
                            let delta = value - mean;
                            delta * delta
                        })
                        .sum::<f64>();
                    variances.push(float_term(sum_squares / (count - 1) as f64));
                }
                return Some(Term::Call("Vector".to_owned(), variances));
            }
            let (count, _, sum_squares) = sample_moments(argument)?;
            if count < 2 {
                return None;
            }
            Some(float_term(sum_squares / (count - 1) as f64))
        }
        "StandardDeviation" => {
            let [argument] = children else {
                return None;
            };
            if let Some(dist) = dist_from_term(argument) {
                return dist.variance().map(|value| float_term(value.sqrt()));
            }
            if let Some(cols) = matrix_columns(argument) {
                let mut deviations = Vec::with_capacity(cols.len());
                for col in cols {
                    let count = col.len();
                    if count < 2 {
                        return None;
                    }
                    let mean = col.iter().sum::<f64>() / count as f64;
                    let sum_squares = col
                        .iter()
                        .map(|value| {
                            let delta = value - mean;
                            delta * delta
                        })
                        .sum::<f64>();
                    deviations.push(float_term((sum_squares / (count - 1) as f64).sqrt()));
                }
                return Some(Term::Call("Vector".to_owned(), deviations));
            }
            let (count, _, sum_squares) = sample_moments(argument)?;
            if count < 2 {
                return None;
            }
            Some(float_term((sum_squares / (count - 1) as f64).sqrt()))
        }
        "Skewness" => {
            let [argument] = children else {
                return None;
            };
            if let Some(dist) = dist_from_term(argument) {
                return dist.skewness().map(float_term);
            }
            let (count, mean, sum_squares) = sample_moments(argument)?;
            if count < 3 {
                return None;
            }
            let variance = sum_squares / (count - 1) as f64;
            let deviation = variance.sqrt();
            if deviation == 0.0 {
                return None;
            }
            let values = data_values(argument)?;
            let third = values
                .iter()
                .map(|value| ((value - mean) / deviation).powi(3))
                .sum::<f64>();
            let count_f = count as f64;
            // Maple: N*CentralMoment(A, 3) / ((N-1)*StandardDeviation(A)^3),
            // with the standardized third moment summed here.
            Some(float_term(third / (count_f - 1.0)))
        }
        "Kurtosis" => {
            let [argument] = children else {
                return None;
            };
            if let Some(dist) = dist_from_term(argument) {
                return dist.kurtosis().map(float_term);
            }
            let (count, mean, sum_squares) = sample_moments(argument)?;
            if count < 4 {
                return None;
            }
            let variance = sum_squares / (count - 1) as f64;
            if variance == 0.0 {
                return None;
            }
            let values = data_values(argument)?;
            let fourth = values
                .iter()
                .map(|value| (value - mean).powi(4))
                .sum::<f64>();
            // Maple's coefficient of kurtosis (not the excess form):
            // N*CentralMoment(A, 4) / ((N-1)*Variance(A)^2).
            Some(float_term(
                fourth / ((count - 1) as f64 * variance * variance),
            ))
        }
        "Covariance" => {
            let [left, right] = children else {
                return None;
            };
            let (x, y) = paired_values(left, right)?;
            Some(float_term(covariance(&x, &y)?))
        }
        "Correlation" => {
            let [left, right] = children else {
                return None;
            };
            let (x, y) = paired_values(left, right)?;
            let covariance = covariance(&x, &y)?;
            let x_std = variance_values(&x)?.sqrt();
            let y_std = variance_values(&y)?.sqrt();
            if x_std == 0.0 || y_std == 0.0 {
                return None;
            }
            Some(float_term(covariance / (x_std * y_std)))
        }
        "Describe" => {
            let [argument] = children else {
                return None;
            };
            let values = sorted_values(argument)?;
            let count = values.len();
            let mean = values.iter().sum::<f64>() / count as f64;
            let variance = if count >= 2 {
                values
                    .iter()
                    .map(|value| (value - mean) * (value - mean))
                    .sum::<f64>()
                    / (count - 1) as f64
            } else {
                0.0
            };
            let mut entries = vec![
                equation_term("count", float_term(count as f64)),
                equation_term("mean", float_term(mean)),
                equation_term(
                    "median",
                    float_term(median_values(&values).unwrap_or(mean)),
                ),
                equation_term("variance", float_term(variance)),
                equation_term("standarddeviation", float_term(variance.sqrt())),
                equation_term(
                    "minimum",
                    float_term(values.first().copied().unwrap_or(mean)),
                ),
                equation_term(
                    "maximum",
                    float_term(values.last().copied().unwrap_or(mean)),
                ),
                equation_term(
                    "firstquartile",
                    float_term(quantile_values(&values, 0.25).unwrap_or(mean)),
                ),
                equation_term(
                    "thirdquartile",
                    float_term(quantile_values(&values, 0.75).unwrap_or(mean)),
                ),
            ];
            if count >= 3 && variance > 0.0 {
                let deviation = variance.sqrt();
                let third = values
                    .iter()
                    .map(|value| ((value - mean) / deviation).powi(3))
                    .sum::<f64>();
                let count_f = count as f64;
                entries.push(equation_term(
                    "skewness",
                    float_term(third / (count_f - 1.0)),
                ));
            }
            Some(record_term(entries))
        }
        "Sample" => {
            let [distribution, count_or_dims, rest @ ..] = children else {
                return None;
            };
            let dist = dist_from_term(distribution)?;
            let mut seed = None;
            for arg in rest {
                if let Some(value) = number(arg) {
                    if seed.is_some() {
                        return None;
                    }
                    seed = Some(value.round() as u64);
                    continue;
                }
                // Maple accepts method options; only the default path is supported.
                let Term::Call(name, pair) = arg else {
                    return None;
                };
                if name != "eq" || pair.len() != 2 {
                    return None;
                }
                let Term::Var(key) = &pair[0] else {
                    return None;
                };
                if key != "method" {
                    return None;
                }
                let is_default = match &pair[1] {
                    Term::Var(v) => v == "default",
                    Term::Call(kind, args) if kind == "list" && args.len() == 1 => {
                        matches!(&args[0], Term::Var(v) if v == "default")
                    }
                    _ => false,
                };
                if !is_default {
                    return None;
                }
            }
            let mut rng = seed
                .map(StdRng::seed_from_u64)
                .unwrap_or_else(StdRng::from_entropy);

            // Maple: Sample(X, [m,n]) returns an m-by-n Matrix sample.
            if let Some(dims) = as_list(count_or_dims) {
                if dims.len() != 2 {
                    return None;
                }
                let rows = number(&dims[0])?;
                let cols = number(&dims[1])?;
                if rows < 0.0
                    || cols < 0.0
                    || (rows - rows.round()).abs() > 1e-12
                    || (cols - cols.round()).abs() > 1e-12
                {
                    return None;
                }
                let rows = rows.round() as usize;
                let cols = cols.round() as usize;
                let mut matrix_rows = Vec::with_capacity(rows);
                for _ in 0..rows {
                    let row = dist
                        .sample(cols, &mut rng)
                        .into_iter()
                        .map(float_term)
                        .collect();
                    matrix_rows.push(list_term(row));
                }
                return Some(list_term(matrix_rows));
            }

            let count = number(count_or_dims)?;
            if count < 0.0 || (count - count.round()).abs() > 1e-12 {
                return None;
            }
            let count = count.round().max(0.0) as usize;
            let samples = dist.sample(count, &mut rng);
            Some(list_term(samples.into_iter().map(float_term).collect()))
        }
        "Regression" => regression_command(children),
        "LinearFit" => linear_fit_command(children),
        "Fit" => crate::symbolic::curve_fitting::command("Fit", children),
        "OneTTest" | "OneSampleTTest" => one_t_test(children),
        "TwoTTest" | "TwoSampleTTest" => two_t_test(children),
        "OneSampleChiSquareTest" => one_sample_chi_square_test(children),
        "OneWayANOVA" => one_way_anova(children),
        "Histogram" => histogram_command(children),
        "ScatterPlot" => scatter_plot_command(children),
        "BoxPlot" => box_plot_command(children),
        "DataSeries" => {
            let [data] = children else {
                return None;
            };
            data_values(data)?;
            Some(Term::Call("DataSeries".to_owned(), vec![data.clone()]))
        }
        _ => None,
    }
}

fn paired_values(left: &Term, right: &Term) -> Option<(Vec<f64>, Vec<f64>)> {
    let x = data_values(left)?;
    let y = data_values(right)?;
    if x.len() != y.len() || x.len() < 2 {
        return None;
    }
    Some((x, y))
}

fn variance_values(values: &[f64]) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    Some(
        values
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum::<f64>()
            / (values.len() - 1) as f64,
    )
}

fn covariance(x: &[f64], y: &[f64]) -> Option<f64> {
    if x.len() != y.len() || x.len() < 2 {
        return None;
    }
    let x_mean = x.iter().sum::<f64>() / x.len() as f64;
    let y_mean = y.iter().sum::<f64>() / y.len() as f64;
    Some(
        x.iter()
            .zip(y)
            .map(|(left, right)| (left - x_mean) * (right - y_mean))
            .sum::<f64>()
            / (x.len() - 1) as f64,
    )
}

fn points_of(term: &Term) -> Option<(Vec<f64>, Vec<f64>)> {
    let items = as_list(term)?;
    if items.is_empty() {
        return None;
    }
    let mut x = Vec::with_capacity(items.len());
    let mut y = Vec::with_capacity(items.len());
    for item in items {
        let pair = as_list(item)?;
        if pair.len() != 2 {
            return None;
        }
        x.push(number(&pair[0])?);
        y.push(number(&pair[1])?);
    }
    Some((x, y))
}

fn data_columns(term: &Term) -> Option<(Vec<f64>, Vec<f64>)> {
    if let Some(points) = points_of(term) {
        return Some(points);
    }
    None
}

fn regression_model(basis: &[Term], coefficients: &[f64]) -> Term {
    let mut terms = Vec::new();
    for (component, coefficient) in basis.iter().zip(coefficients) {
        if coefficient.abs() < 1e-14 {
            continue;
        }
        if matches!(component, Term::Num(value) if (value.to_f64() - 1.0).abs() < 1e-14) {
            terms.push(float_term(*coefficient));
        } else if (coefficient - 1.0).abs() < 1e-14 {
            terms.push(component.clone());
        } else {
            terms.push(Term::Op(
                OpKind::Mul,
                vec![float_term(*coefficient), component.clone()],
            ));
        }
    }
    match terms.len() {
        0 => float_term(0.0),
        1 => terms.remove(0),
        _ => Term::Op(OpKind::Add, terms),
    }
}

fn solve_system(matrix: &mut [Vec<f64>], rhs: &mut [f64]) -> Option<Vec<f64>> {
    let size = rhs.len();
    if matrix.len() != size {
        return None;
    }
    for column in 0..size {
        let pivot = (column..size).max_by(|left, right| {
            matrix[*left][column]
                .abs()
                .total_cmp(&matrix[*right][column].abs())
        })?;
        if matrix[pivot][column].abs() < 1e-14 {
            return None;
        }
        if pivot != column {
            matrix.swap(pivot, column);
            rhs.swap(pivot, column);
        }
        let divisor = matrix[column][column];
        for entry in column..size {
            matrix[column][entry] /= divisor;
        }
        rhs[column] /= divisor;
        for row in 0..size {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            if factor == 0.0 {
                continue;
            }
            for entry in column..size {
                matrix[row][entry] -= factor * matrix[column][entry];
            }
            rhs[row] -= factor * rhs[column];
        }
    }
    Some(rhs.to_vec())
}

fn least_squares(basis: &[Term], variable: &str, x: &[f64], y: &[f64]) -> Option<Vec<f64>> {
    let width = basis.len();
    if width == 0 || x.len() != y.len() || x.len() < width {
        return None;
    }
    let mut design = vec![vec![0.0; width]; x.len()];
    for (row, point) in x.iter().enumerate() {
        for (column, component) in basis.iter().enumerate() {
            design[row][column] = evaluate_at(component, variable, *point)?;
        }
    }
    let mut normal = vec![vec![0.0; width]; width];
    let mut rhs = vec![0.0; width];
    for left in 0..width {
        for right in 0..width {
            normal[left][right] = design
                .iter()
                .map(|row| row[left] * row[right])
                .sum::<f64>();
        }
        rhs[left] = design
            .iter()
            .zip(y)
            .map(|(row, value)| row[left] * value)
            .sum::<f64>();
    }
    solve_system(&mut normal, &mut rhs)
}

fn fit_columns(
    basis: &[Term],
    variable: &str,
    x: &[f64],
    y: &[f64],
) -> Option<Term> {
    let coefficients = least_squares(basis, variable, x, y)?;
    Some(regression_model(basis, &coefficients))
}

fn variable_term(term: &Term) -> Option<String> {
    match term {
        Term::Var(name) => Some(name.clone()),
        _ => None,
    }
}

fn linear_fit_command(children: &[Term]) -> Option<Term> {
    match children {
        [points, variable] => {
            let variable = variable_term(variable)?;
            let (x, y) = points_of(points)?;
            let basis = vec![
                Term::Num(Value::from_f64(1.0)),
                Term::Var(variable.clone()),
            ];
            fit_columns(&basis, &variable, &x, &y)
        }
        [first, second, variable] => {
            let variable = variable_term(variable)?;
            if let Some((x, y)) = points_of(second) {
                let basis = as_list(first)?;
                if basis.is_empty() {
                    return None;
                }
                return fit_columns(basis, &variable, &x, &y);
            }
            let x = data_values(first)?;
            let y = data_values(second)?;
            let basis = vec![
                Term::Num(Value::from_f64(1.0)),
                Term::Var(variable.clone()),
            ];
            fit_columns(&basis, &variable, &x, &y)
        }
        [model, x, y, variable] => {
            let variable = variable_term(variable)?;
            let basis = as_list(model)?;
            if basis.is_empty() {
                return None;
            }
            let (x, y) = if let Some(points) = data_columns(x) {
                points
            } else {
                (data_values(x)?, data_values(y)?)
            };
            fit_columns(basis, &variable, &x, &y)
        }
        _ => None,
    }
}

fn regression_command(children: &[Term]) -> Option<Term> {
    match children {
        [x, y] => {
            let (x, y) = if let Some(points) = data_columns(x) {
                points
            } else {
                (data_values(x)?, data_values(y)?)
            };
            let slope = covariance(&x, &y)? / variance_values(&x)?;
            let intercept =
                y.iter().sum::<f64>() / y.len() as f64 - slope * x.iter().sum::<f64>() / x.len() as f64;
            Some(list_term(vec![float_term(intercept), float_term(slope)]))
        }
        [x, y, variable] => {
            let variable = variable_term(variable)?;
            let (x, y) = if let Some(points) = data_columns(x) {
                points
            } else {
                (data_values(x)?, data_values(y)?)
            };
            let basis = vec![
                Term::Num(Value::from_f64(1.0)),
                Term::Var(variable.clone()),
            ];
            fit_columns(&basis, &variable, &x, &y)
        }
        _ => None,
    }
}

fn one_t_test(children: &[Term]) -> Option<Term> {
    let [data, hypothesis, ..] = children else {
        return None;
    };
    let values = data_values(data)?;
    let hypothesis = number(hypothesis)?;
    if values.len() < 2 {
        return None;
    }
    let count = values.len() as f64;
    let mean = values.iter().sum::<f64>() / count;
    let variance = variance_values(&values)?;
    if variance <= 0.0 {
        return None;
    }
    let statistic = (mean - hypothesis) / (variance / count).sqrt();
    let degrees = count - 1.0;
    let pvalue = 2.0 * (1.0 - Dist::StudentT { df: degrees }.cdf(statistic.abs()));
    Some(test_record(statistic, pvalue.clamp(0.0, 1.0), "statistic", degrees))
}

fn two_t_test(children: &[Term]) -> Option<Term> {
    let [left, right, ..] = children else {
        return None;
    };
    let x = data_values(left)?;
    let y = data_values(right)?;
    if x.len() < 2 || y.len() < 2 {
        return None;
    }
    let x_variance = variance_values(&x)?;
    let y_variance = variance_values(&y)?;
    if x_variance <= 0.0 || y_variance <= 0.0 {
        return None;
    }
    let x_term = x_variance / x.len() as f64;
    let y_term = y_variance / y.len() as f64;
    let statistic = (x.iter().sum::<f64>() / x.len() as f64
        - y.iter().sum::<f64>() / y.len() as f64)
        / (x_term + y_term).sqrt();
    let degrees = (x_term + y_term).powi(2)
        / (x_term * x_term / (x.len() - 1) as f64 + y_term * y_term / (y.len() - 1) as f64);
    let pvalue = 2.0 * (1.0 - Dist::StudentT { df: degrees }.cdf(statistic.abs()));
    Some(test_record(statistic, pvalue.clamp(0.0, 1.0), "statistic", degrees))
}

fn one_sample_chi_square_test(children: &[Term]) -> Option<Term> {
    let [data, sigma, ..] = children else {
        return None;
    };
    let values = data_values(data)?;
    let sigma = number(sigma)?;
    if values.len() < 2 || sigma <= 0.0 {
        return None;
    }
    let degrees = values.len() as f64 - 1.0;
    let statistic = degrees * variance_values(&values)? / (sigma * sigma);
    let lower = Dist::ChiSquare { df: degrees }.cdf(statistic);
    let pvalue = 2.0 * lower.min(1.0 - lower);
    Some(test_record(statistic, pvalue.clamp(0.0, 1.0), "statistic", degrees))
}

fn one_way_anova(children: &[Term]) -> Option<Term> {
    let groups = match children {
        [single] => {
            let items = as_list(single)?;
            if items.iter().all(|item| as_list(item).is_some()) {
                items
                    .iter()
                    .map(data_values)
                    .collect::<Option<Vec<_>>>()?
            } else {
                vec![data_values(single)?]
            }
        }
        many => many
            .iter()
            .map(data_values)
            .collect::<Option<Vec<_>>>()?,
    };
    if groups.len() < 2 || groups.iter().any(Vec::is_empty) {
        return None;
    }
    let total: usize = groups.iter().map(Vec::len).sum();
    let group_count = groups.len();
    if total <= group_count {
        return None;
    }
    let grand = groups
        .iter()
        .flat_map(|group| group.iter())
        .sum::<f64>()
        / total as f64;
    let between = groups
        .iter()
        .map(|group| {
            let mean = group.iter().sum::<f64>() / group.len() as f64;
            group.len() as f64 * (mean - grand) * (mean - grand)
        })
        .sum::<f64>();
    let within = groups
        .iter()
        .map(|group| {
            let mean = group.iter().sum::<f64>() / group.len() as f64;
            group
                .iter()
                .map(|value| (value - mean) * (value - mean))
                .sum::<f64>()
        })
        .sum::<f64>();
    let degrees_between = group_count as f64 - 1.0;
    let degrees_within = total as f64 - group_count as f64;
    if within <= 0.0 || degrees_within <= 0.0 {
        return None;
    }
    let statistic = (between / degrees_between) / (within / degrees_within);
    let pvalue = 1.0 - f_cdf(statistic, degrees_between, degrees_within);
    Some(record_term(vec![
        equation_term("F", float_term(statistic)),
        equation_term("pvalue", float_term(pvalue.clamp(0.0, 1.0))),
        equation_term("degreesoffreedom1", float_term(degrees_between)),
        equation_term("degreesoffreedom2", float_term(degrees_within)),
    ]))
}

fn histogram_data(values: &[f64], bins: usize) -> (Vec<f64>, Vec<usize>) {
    let minimum = values.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut edges = Vec::with_capacity(bins + 1);
    let mut counts = vec![0_usize; bins];
    if minimum == maximum {
        for index in 0..=bins {
            edges.push(minimum + index as f64);
        }
        counts[0] = values.len();
        return (edges, counts);
    }
    let width = (maximum - minimum) / bins as f64;
    for index in 0..=bins {
        edges.push(minimum + index as f64 * width);
    }
    if let Some(last) = edges.last_mut() {
        *last = maximum;
    }
    for value in values {
        if *value == maximum {
            counts[bins - 1] += 1;
        } else {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let index = ((value - minimum) / width).floor() as usize;
            if index < bins {
                counts[index] += 1;
            }
        }
    }
    (edges, counts)
}

fn histogram_command(children: &[Term]) -> Option<Term> {
    let [data, rest @ ..] = children else {
        return None;
    };
    let values = data_values(data)?;
    if values.is_empty() {
        return None;
    }
    let bins = match rest {
        [] => ((values.len() as f64).sqrt().ceil() as usize).max(1),
        [count] => {
            let count = number(count)?;
            if count < 1.0 || (count - count.round()).abs() > 1e-12 {
                return None;
            }
            count.round() as usize
        }
        _ => return None,
    };
    if bins > 10_000 {
        return None;
    }
    let (edges, counts) = histogram_data(&values, bins);
    Some(Term::Call(
        "Histogram".to_owned(),
        vec![
            list_term(edges.into_iter().map(float_term).collect()),
            list_term(counts.into_iter().map(|count| float_term(count as f64)).collect()),
        ],
    ))
}

fn scatter_plot_command(children: &[Term]) -> Option<Term> {
    let (x, y) = match children {
        [first, second] => {
            if let Some(points) = points_of(first) {
                variable_term(second)?;
                points
            } else {
                (data_values(first)?, data_values(second)?)
            }
        }
        _ => return None,
    };
    if x.len() != y.len() || x.is_empty() {
        return None;
    }
    let points = x
        .into_iter()
        .zip(y)
        .map(|(x, y)| list_term(vec![float_term(x), float_term(y)]))
        .collect();
    Some(Term::Call("ScatterPlot".to_owned(), vec![list_term(points)]))
}

fn box_plot_command(children: &[Term]) -> Option<Term> {
    let [data, ..] = children else {
        return None;
    };
    let values = sorted_values(data)?;
    let minimum = values.first().copied()?;
    let maximum = values.last().copied()?;
    let median = median_values(&values)?;
    let first = quantile_values(&values, 0.25)?;
    let third = quantile_values(&values, 0.75)?;
    Some(Term::Call(
        "BoxPlot".to_owned(),
        vec![list_term(vec![
            float_term(minimum),
            float_term(first),
            float_term(median),
            float_term(third),
            float_term(maximum),
        ])],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mean() {
        let data = vec![
            Value::from_f64(1.0),
            Value::from_f64(2.0),
            Value::from_f64(3.0),
        ];
        assert_eq!(mean(&data).unwrap().to_f64(), 2.0);
    }

    #[test]
    fn test_median() {
        let data = vec![
            Value::from_f64(1.0),
            Value::from_f64(2.0),
            Value::from_f64(3.0),
        ];
        assert_eq!(median(&data).unwrap().to_f64(), 2.0);
        let data = vec![
            Value::from_f64(1.0),
            Value::from_f64(2.0),
            Value::from_f64(3.0),
            Value::from_f64(4.0),
        ];
        assert_eq!(median(&data).unwrap().to_f64(), 2.5);
    }

    #[test]
    fn test_variance() {
        let data = vec![
            Value::from_f64(1.0),
            Value::from_f64(2.0),
            Value::from_f64(3.0),
        ];
        // Sample variance: ((1-2)^2 + (2-2)^2 + (3-2)^2) / 2 = 1.0
        assert!((variance(&data).unwrap().to_f64() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_standard_deviation() {
        let data = vec![
            Value::from_f64(1.0),
            Value::from_f64(2.0),
            Value::from_f64(3.0),
        ];
        // Sample std dev: sqrt(1.0) = 1.0
        assert!((standard_deviation(&data).unwrap().to_f64() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_quantile() {
        let data = vec![
            Value::from_f64(1.0),
            Value::from_f64(2.0),
            Value::from_f64(3.0),
            Value::from_f64(4.0),
        ];
        assert!((quantile(&data, 0.5).unwrap().to_f64() - 2.5).abs() < 1e-10);
        assert!((quantile(&data, 0.0).unwrap().to_f64() - 1.0).abs() < 1e-10);
        assert!((quantile(&data, 1.0).unwrap().to_f64() - 4.0).abs() < 1e-10);
    }

    #[test]
    fn test_normal_distribution() {
        let norm = Normal::new(0.0, 1.0).unwrap();
        assert!((norm.pdf(0.0) - 0.39894228).abs() < 1e-6);
        assert!((norm.cdf(0.0) - 0.5).abs() < 1e-6);
        assert_eq!(norm.mean(), 0.0);
        assert_eq!(norm.variance(), 1.0);
    }

    #[test]
    fn test_random_variable() {
        let rv = RandomVariable::normal(0.0, 1.0).unwrap();
        assert!((rv.pdf(0.0) - 0.39894228).abs() < 1e-6);
        assert!((rv.cdf(0.0) - 0.5).abs() < 1e-6);
        let samples = rv.sample(100, Some(42));
        assert_eq!(samples.len(), 100);
    }

    #[test]
    fn test_histogram() {
        let data = vec![
            Value::from_f64(1.0),
            Value::from_f64(2.0),
            Value::from_f64(3.0),
            Value::from_f64(4.0),
            Value::from_f64(5.0),
        ];
        let (bins, counts) = histogram(&data, 5).unwrap();
        assert_eq!(bins.len(), 6);
        assert_eq!(counts.len(), 5);
        assert_eq!(counts.iter().sum::<usize>(), 5);
    }
}
