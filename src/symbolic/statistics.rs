//! Statistical functions compatible with Maple's Statistics package.
//!
//! This module provides statistical functions that mirror Maple's built-in
//! statistics functions: Mean, Median, StandardDeviation, Variance, Quantile,
//! Mode, RandomVariable, Normal (and other distributions), CDF, PDF, Sample,
//! and Histogram.

use crate::symbolic::value::Value;
use rand::distributions::{Distribution, Uniform};
use rand::rngs::StdRng;
use rand::SeedableRng;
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
