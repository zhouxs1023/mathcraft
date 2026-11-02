//! Rubi's runtime helpers, evaluated on a rule's right-hand side.
//!
//! Rubi writes its answers in terms of helper functions: `RemoveContent[...]`
//! around a logarithm's argument, `Coefficient[...]` to split a linear
//! argument, `Subst[...]` to back-substitute, `Expand[...]` before comparing
//! degrees. A rule whose answer still contains one of those calls cannot be
//! turned into a calculator term, so the engine evaluates them here.
//!
//! Two rules keep this safe:
//!
//! * a helper reports `None` when it cannot decide — the rule is then dropped,
//!   exactly as if the call had never been implemented;
//! * a helper never guesses. `RemoveContent` moves a content it can compute
//!   (exact rational coefficients) and leaves anything else alone; the
//!   value-preserving helpers (`Together`, `Cancel`, `Simplify`) return their
//!   input unchanged when nothing applies, which is still a correct answer.
//!
//! Everything is exact: coefficients stay [`Value::Exact`] rationals, so a
//! mis-typed polynomial is rejected rather than approximated.
//!
//! | helper | meaning |
//! |--------|---------|
//! | `Expand[u]` | distribute products over sums, expand integer powers |
//! | `Together[u]` | put a sum of fractions over one denominator |
//! | `Cancel[u]` | combine fractions, structural and univariate-gcd cancellation |
//! | `Simplify[u]` | `Cancel`; never fails, since `u` is a valid answer |
//! | `Simp[u]` | `Simplify` plus integer-power distribution over products |
//! | `Denest[u]` | radical denesting is not implemented; returns `Simp[u]` |
//! | `Subst[u, x, v]`, `Subst[u, Rule[x, v]]` | replace the symbol `x` with `v` |
//! | `Coefficient[u, x, n]` | coefficient of `x^n` (`n` defaults to 1) |
//! | `Exponent[u, x]` | degree of `u` in `x` |
//! | `RemoveContent[u, x]` | `u` divided by its rational content in `x` |
//! | `Numerator[u]`, `Denominator[u]` | split a fraction, combining a sum first |
//! | `FreeFactors[u, x]`, `NonfreeFactors[u, x]` | split a product at `x` |
//! | `NumericFactor[u]`, `NonnumericFactors[u]` | split off the numeric part |

use crate::symbolic::value::{Rat, Value};

use super::expr::Expr;

/// Terms an expansion may produce before it gives up.
const EXPAND_TERM_LIMIT: usize = 256;

/// Largest integer power `Expand` multiplies out.
const EXPAND_POWER_LIMIT: i128 = 16;

/// Distinct denominator factors `Together` will combine before giving up.
const FACTOR_LIMIT: usize = 16;

/// Largest degree `Cancel` will run Euclid's algorithm on.
const GCD_DEGREE_LIMIT: usize = 16;

/// Evaluates the helper calls in `expression`, innermost first.
///
/// `None` means a helper could not decide, so the rule that produced the
/// expression must not fire. Calls this module does not know are left in place;
/// the verifier drops them later if they cannot be differentiated.
pub fn eval(expression: &Expr) -> Option<Expr> {
    let Expr::Call(head, arguments) = expression else {
        return Some(expression.clone());
    };
    let arguments: Vec<Expr> = arguments.iter().map(eval).collect::<Option<Vec<_>>>()?;
    match head.as_str() {
        "Expand" => {
            let [subject] = arguments.as_slice() else {
                return None;
            };
            Some(expand(subject))
        }
        "Subst" => subst_call(&arguments),
        "Coefficient" => {
            let (subject, symbol, degree) = match arguments.as_slice() {
                [subject, symbol] => (subject, symbol, 1),
                [subject, symbol, degree] => (subject, symbol, degree_of(degree)?),
                _ => return None,
            };
            let Expr::Sym(name) = symbol else {
                return None;
            };
            coefficient(subject, name, degree)
        }
        "Exponent" => {
            let [subject, symbol] = arguments.as_slice() else {
                return None;
            };
            let Expr::Sym(name) = symbol else {
                return None;
            };
            exponent(subject, name)
        }
        "RemoveContent" => {
            let [subject, symbol] = arguments.as_slice() else {
                return None;
            };
            let Expr::Sym(name) = symbol else {
                return None;
            };
            remove_content(subject, name)
        }
        "Together" => unary(&arguments, together),
        "Cancel" => unary(&arguments, cancel),
        // `Simplify[u, assumptions]` also exists upstream; the assumptions can
        // only make simplification stronger, so `u` itself is still a valid
        // answer when they are present and ignored.
        "Simplify" => match arguments.as_slice() {
            [subject] | [subject, _] => Some(simplify(subject)),
            _ => None,
        },
        "Simp" => match arguments.as_slice() {
            [subject] | [subject, _] => Some(simp(subject)),
            _ => None,
        },
        "Denest" => unary(&arguments, denest),
        "Numerator" => unary(&arguments, numerator),
        "Denominator" => unary(&arguments, denominator),
        "NumericFactor" => unary(&arguments, numeric_factor),
        "NonnumericFactors" => unary(&arguments, nonnumeric_factors),
        "FreeFactors" => with_symbol(&arguments, free_factors),
        "NonfreeFactors" => with_symbol(&arguments, nonfree_factors),
        // Mathematica heads are re-normalised because their arguments may have
        // evaluated into shapes the fold did not see (`1/2` from `Coefficient`).
        _ => Some(Expr::Call(head.clone(), arguments).normalize()),
    }
}

/// `Expand[u]`: distribute `Times` over `Plus` and multiply out small integer
/// powers. Larger powers are left as they are rather than blowing up.
pub fn expand(expression: &Expr) -> Expr {
    let Expr::Call(head, arguments) = expression else {
        return expression.clone();
    };
    match head.as_str() {
        "Plus" => Expr::Call("Plus".into(), arguments.iter().map(expand).collect()).normalize(),
        "Times" => {
            let mut product = vec![Expr::from_int(1)];
            for argument in arguments {
                let factor = expand(argument);
                let terms = match factor {
                    Expr::Call(name, inner) if name == "Plus" => inner,
                    other => vec![other],
                };
                if product.len().saturating_mul(terms.len()) > EXPAND_TERM_LIMIT {
                    return expression.clone();
                }
                let mut next = Vec::with_capacity(product.len() * terms.len());
                for left in &product {
                    for right in &terms {
                        next.push(
                            Expr::Call("Times".into(), vec![left.clone(), right.clone()])
                                .normalize(),
                        );
                    }
                }
                product = next;
            }
            Expr::Call("Plus".into(), product).normalize()
        }
        "Power" => {
            let [base, exponent] = arguments.as_slice() else {
                return Expr::Call(head.clone(), arguments.iter().map(expand).collect())
                    .normalize();
            };
            let base = expand(base);
            let Expr::Num(Value::Exact(power)) = exponent else {
                return Expr::Call("Power".into(), vec![base, exponent.clone()]).normalize();
            };
            if power.den != 1 || power.num < 0 || power.num > EXPAND_POWER_LIMIT {
                return Expr::Call("Power".into(), vec![base, exponent.clone()]).normalize();
            }
            let mut product = Expr::from_int(1);
            for _ in 0..power.num {
                product = expand(&Expr::Call("Times".into(), vec![product, base.clone()]));
            }
            product
        }
        _ => Expr::Call(head.clone(), arguments.iter().map(expand).collect()).normalize(),
    }
}

/// `Subst[u, x, v]` and `Subst[u, Rule[x, v]]` (Mathematica's `x -> v`).
///
/// Rubi's `Subst` also rewrites constant terms to zero (`x - x` becomes `0`
/// when `x` is replaced by a variable-free value). That matters for rules that
/// substitute a trig identity; here the plain replacement is still a correct
/// answer, so the difference only shows up as a missed simplification.
fn subst_call(arguments: &[Expr]) -> Option<Expr> {
    match arguments {
        [subject, Expr::Sym(name), replacement] => Some(subst(subject, name, replacement)),
        [subject, target] => {
            let Expr::Call(head, pair) = target else {
                return None;
            };
            if head != "Rule" || pair.len() != 2 {
                return None;
            }
            let Expr::Sym(name) = &pair[0] else {
                return None;
            };
            Some(subst(subject, name, &pair[1]))
        }
        _ => None,
    }
}

/// Replaces the symbol `name` throughout `expression`.
fn subst(expression: &Expr, name: &str, replacement: &Expr) -> Expr {
    match expression {
        Expr::Sym(symbol) if symbol == name => replacement.clone(),
        Expr::Call(head, arguments) => Expr::Call(
            head.clone(),
            arguments
                .iter()
                .map(|argument| subst(argument, name, replacement))
                .collect(),
        )
        .normalize(),
        other => other.clone(),
    }
}

/// `Coefficient[u, x, n]`.
fn coefficient(subject: &Expr, name: &str, degree: u32) -> Option<Expr> {
    let coefficients = coefficients(subject, name)?;
    Some(
        coefficients
            .get(degree as usize)
            .cloned()
            .unwrap_or_else(|| Expr::from_int(0)),
    )
}

/// `Exponent[u, x]`, or `None` for the zero polynomial (`-Infinity`).
fn exponent(subject: &Expr, name: &str) -> Option<Expr> {
    let coefficients = coefficients(subject, name)?;
    let degree = coefficients.len().checked_sub(1)?;
    Some(Expr::from_int(degree as i128))
}

/// `RemoveContent[u, x]`: divide out the rational content of the coefficients.
///
/// Symbolic coefficients have no computable content, so they are returned
/// unchanged; the answer is still correct, just not simplified.
fn remove_content(subject: &Expr, name: &str) -> Option<Expr> {
    if !subject.mentions(name) {
        return Some(subject.clone());
    }
    let coefficients = coefficients(subject, name)?;
    let Some(content) = rational_content(&coefficients) else {
        return Some(subject.clone());
    };
    if content.num == 1 && content.den == 1 {
        return Some(subject.clone());
    }
    let divisor = Value::Exact(content);
    let scaled: Vec<Expr> = coefficients
        .iter()
        .map(|coefficient| match coefficient {
            Expr::Num(value) => Expr::Num(value.div(divisor)),
            other => other.clone(),
        })
        .collect();
    Some(build_polynomial(&scaled, name))
}

/// `Together[u]`: put a sum of fractions over one denominator.
///
/// Only a top-level `Plus` is combined; `(1/x + 1)*2` is left alone. A
/// denominator with more than [`FACTOR_LIMIT`] distinct factors is also left
/// alone, because the common product would be larger than it is worth.
pub fn together(subject: &Expr) -> Expr {
    let Expr::Call(head, terms) = subject else {
        return subject.clone();
    };
    if head != "Plus" {
        return subject.clone();
    }
    let parts: Vec<(Expr, Factors)> = terms.iter().map(fraction_parts).collect();
    let mut common = Factors::default();
    for (_, denominator) in &parts {
        common.merge_max(denominator);
    }
    if common.len() > FACTOR_LIMIT {
        return subject.clone();
    }
    let numerator = Expr::Call(
        "Plus".into(),
        parts
            .iter()
            .map(|(numerator, denominator)| {
                Expr::Call(
                    "Times".into(),
                    vec![numerator.clone(), common.difference(denominator).to_expr()],
                )
                .normalize()
            })
            .collect(),
    )
    .normalize();
    combine_fraction(numerator, &common)
}

/// `Cancel[u]`: combine fractions, drop structurally shared factors, and — for
/// a univariate polynomial fraction over the rationals — divide out the
/// polynomial gcd.
///
/// The gcd is deliberately narrow: one symbol, exact rational coefficients,
/// degree bounded by [`GCD_DEGREE_LIMIT`]. Everything else falls back to the
/// structural cancellation. The result is always equivalent to the input.
pub fn cancel(subject: &Expr) -> Expr {
    reduce_fraction(subject).unwrap_or_else(|| cancel_structural(subject))
}

/// Structural half of [`cancel`], also used inside the gcd pass.
fn cancel_structural(subject: &Expr) -> Expr {
    cancel_combined(&together(subject))
}

/// `Simplify[u]`: [`cancel`], which is the simplification the rules actually
/// need. The input is returned unchanged when nothing applies, and that is
/// still a correct answer, so this helper never fails a rule.
pub fn simplify(subject: &Expr) -> Expr {
    cancel(subject)
}

/// `Simp[u]` (and `Simp[u,x]`): Rubi's simplification helper.
///
/// Its specific rules move common factors through fractional powers. The
/// approximation here only performs rewrites that hold for every integer
/// exponent, then falls back to [`simplify`]; an unchanged expression is a
/// correct answer, so the helper never fails a rule.
pub fn simp(subject: &Expr) -> Expr {
    distribute_integer_powers(&simplify(subject))
}

/// `Denest[u]`: Rubi's radical denester.
///
/// Denesting rewrites an expression to an equivalent one, so returning `u`
/// unchanged is correct; this runtime leaves the work to [`simp`]. Rules that
/// need a genuinely denested form simply do not verify here.
pub fn denest(subject: &Expr) -> Expr {
    simp(subject)
}

/// `(u*v)^n` with an integer `n` becomes `u^n*v^n`, recursively.
fn distribute_integer_powers(expression: &Expr) -> Expr {
    let Expr::Call(head, arguments) = expression else {
        return expression.clone();
    };
    if head == "Power"
        && let [base, Expr::Num(Value::Exact(power))] = arguments.as_slice()
        && power.den == 1
    {
        let base = distribute_integer_powers(base);
        let factors = product_factors(&base);
        if factors.len() > 1 {
            return Expr::Call(
                "Times".into(),
                factors
                    .iter()
                    .map(|factor| power_value(factor, Value::Exact(*power)))
                    .collect(),
            )
            .normalize();
        }
        return power_value(&base, Value::Exact(*power));
    }
    Expr::Call(
        head.clone(),
        arguments.iter().map(distribute_integer_powers).collect(),
    )
    .normalize()
}

/// `Numerator[u]`: the numerator after putting a sum of fractions together,
/// matching what Mathematica returns for `Numerator[1/x + 1]`.
pub fn numerator(subject: &Expr) -> Expr {
    fraction_parts(&together(subject)).0
}

/// `Denominator[u]`: the denominator that [`numerator`] pairs with.
pub fn denominator(subject: &Expr) -> Expr {
    fraction_parts(&together(subject)).1.to_expr()
}

/// Reduces a univariate rational function over the exact rationals by its
/// polynomial gcd. `None` means "not simple enough", and the caller falls back
/// to structural cancellation.
fn reduce_fraction(subject: &Expr) -> Option<Expr> {
    let combined = together(subject);
    let (numerator, denominator) = fraction_parts(&combined);
    let denominator = denominator.to_expr();
    if is_one(&denominator) {
        return None;
    }
    let symbols = common_symbols(&numerator, &denominator);
    let [name] = symbols.as_slice() else {
        return None;
    };
    let top = coefficients(&numerator, name)?;
    let bottom = coefficients(&denominator, name)?;
    let top = rational_coefficients(&top)?;
    let bottom = rational_coefficients(&bottom)?;
    if top.len().max(bottom.len()).saturating_sub(1) > GCD_DEGREE_LIMIT {
        return None;
    }
    let gcd = polynomial_gcd(&top, &bottom)?;
    if gcd.len() <= 1 {
        return None;
    }
    let top = polynomial_div(&top, &gcd)?;
    let bottom = polynomial_div(&bottom, &gcd)?;
    let top = build_polynomial(&expression_coefficients(&top), name);
    let bottom = build_polynomial(&expression_coefficients(&bottom), name);
    let bottom = cancel_structural(&bottom);
    if is_zero(&bottom) {
        return None;
    }
    Some(combine_fraction(top, &Factors::from_product(&bottom)))
}

/// The distinct symbols mentioned by two expressions.
fn common_symbols(left: &Expr, right: &Expr) -> Vec<String> {
    let mut names = Vec::new();
    collect_symbols(left, &mut names);
    collect_symbols(right, &mut names);
    names.sort_unstable();
    names.dedup();
    names
}

fn collect_symbols(expression: &Expr, names: &mut Vec<String>) {
    match expression {
        Expr::Sym(name) => names.push(name.clone()),
        Expr::Call(_, arguments) => {
            for argument in arguments {
                collect_symbols(argument, names);
            }
        }
        Expr::Num(_) | Expr::Pattern(_) => {}
    }
}

fn rational_coefficients(coefficients: &[Expr]) -> Option<Vec<Rat>> {
    coefficients
        .iter()
        .map(|coefficient| match coefficient {
            Expr::Num(Value::Exact(value)) => Some(*value),
            _ => None,
        })
        .collect()
}

fn expression_coefficients(coefficients: &[Rat]) -> Vec<Expr> {
    coefficients
        .iter()
        .map(|coefficient| Expr::Num(Value::Exact(*coefficient)))
        .collect()
}

/// Euclid's algorithm on rational polynomials, returned monic.
fn polynomial_gcd(left: &[Rat], right: &[Rat]) -> Option<Vec<Rat>> {
    let mut a = trim_polynomial(left);
    let mut b = trim_polynomial(right);
    while !b.is_empty() {
        let remainder = polynomial_remainder(&a, &b)?;
        a = b;
        b = remainder;
    }
    monic(&a)
}

fn trim_polynomial(polynomial: &[Rat]) -> Vec<Rat> {
    let mut trimmed = polynomial.to_vec();
    while trimmed
        .last()
        .is_some_and(|coefficient| coefficient.num == 0)
    {
        trimmed.pop();
    }
    trimmed
}

fn monic(polynomial: &[Rat]) -> Option<Vec<Rat>> {
    let polynomial = trim_polynomial(polynomial);
    let leading = *polynomial.last()?;
    polynomial
        .iter()
        .map(|coefficient| coefficient.div(leading))
        .collect()
}

/// `dividend mod divisor`, polynomial long division.
fn polynomial_remainder(dividend: &[Rat], divisor: &[Rat]) -> Option<Vec<Rat>> {
    let mut remainder = trim_polynomial(dividend);
    let degree = divisor.len().checked_sub(1)?;
    let leading = *divisor.last()?;
    while remainder.len() > degree {
        let shift = remainder.len() - 1 - degree;
        let factor = remainder.last()?.div(leading)?;
        for (index, coefficient) in divisor.iter().enumerate() {
            let position = index + shift;
            let product = coefficient.mul(factor)?;
            remainder[position] = remainder[position].sub(product)?;
        }
        remainder = trim_polynomial(&remainder);
    }
    Some(remainder)
}

/// Exact polynomial division, or `None` when the division does not come out
/// even (which cannot happen for a gcd, but the arithmetic is checked).
fn polynomial_div(dividend: &[Rat], divisor: &[Rat]) -> Option<Vec<Rat>> {
    let mut remainder = trim_polynomial(dividend);
    let degree = divisor.len().checked_sub(1)?;
    let leading = *divisor.last()?;
    let mut quotient = vec![Rat::from_int(0); remainder.len().saturating_sub(degree)];
    while remainder.len() > degree {
        let shift = remainder.len() - 1 - degree;
        let factor = remainder.last()?.div(leading)?;
        quotient[shift] = factor;
        for (index, coefficient) in divisor.iter().enumerate() {
            let position = index + shift;
            let product = coefficient.mul(factor)?;
            remainder[position] = remainder[position].sub(product)?;
        }
        remainder = trim_polynomial(&remainder);
    }
    if remainder.iter().any(|coefficient| coefficient.num != 0) {
        return None;
    }
    Some(trim_polynomial(&quotient))
}

/// `FreeFactors[u, x]`: the product of the factors of `u` that do not mention
/// `x` (`1` when every factor does, or when `u` itself mentions `x`).
pub fn free_factors(subject: &Expr, name: &str) -> Expr {
    if !subject.mentions(name) {
        return subject.clone();
    }
    let factors = product_factors(subject);
    Expr::Call(
        "Times".into(),
        factors
            .into_iter()
            .filter(|factor| !factor.mentions(name))
            .collect(),
    )
    .normalize()
}

/// `NonfreeFactors[u, x]`: the complement of [`free_factors`]; their product
/// is always `u`.
pub fn nonfree_factors(subject: &Expr, name: &str) -> Expr {
    if !subject.mentions(name) {
        return Expr::from_int(1);
    }
    let factors = product_factors(subject);
    Expr::Call(
        "Times".into(),
        factors
            .into_iter()
            .filter(|factor| factor.mentions(name))
            .collect(),
    )
    .normalize()
}

/// `NumericFactor[u]`: the product of the numeric factors of `u`.
pub fn numeric_factor(subject: &Expr) -> Expr {
    Expr::Call(
        "Times".into(),
        product_factors(subject)
            .into_iter()
            .filter(|factor| matches!(factor, Expr::Num(_)))
            .collect(),
    )
    .normalize()
}

/// `NonnumericFactors[u]`: the complement of [`numeric_factor`].
pub fn nonnumeric_factors(subject: &Expr) -> Expr {
    Expr::Call(
        "Times".into(),
        product_factors(subject)
            .into_iter()
            .filter(|factor| !matches!(factor, Expr::Num(_)))
            .collect(),
    )
    .normalize()
}

/// The factors of a product, or the expression itself as a single factor.
fn product_factors(subject: &Expr) -> Vec<Expr> {
    match subject {
        Expr::Call(head, arguments) if head == "Times" => arguments.clone(),
        other => vec![other.clone()],
    }
}

/// One argument in, one transformation out.
fn unary(arguments: &[Expr], transform: impl Fn(&Expr) -> Expr) -> Option<Expr> {
    let [subject] = arguments else {
        return None;
    };
    Some(transform(subject))
}

/// A transformation whose second argument has to be a symbol.
fn with_symbol(arguments: &[Expr], transform: impl Fn(&Expr, &str) -> Expr) -> Option<Expr> {
    let [subject, symbol] = arguments else {
        return None;
    };
    let Expr::Sym(name) = symbol else {
        return None;
    };
    Some(transform(subject, name))
}

/// Splits a term into its numerator and its denominator factors.
///
/// Negative powers move to the denominator, so `2/x` is `(2, [x])`. Anything
/// that is not a negative `Power` stays in the numerator.
fn fraction_parts(term: &Expr) -> (Expr, Factors) {
    let factors = product_factors(term);
    let mut numerator = Vec::with_capacity(factors.len());
    let mut denominator = Factors::default();
    for factor in factors {
        if let Expr::Call(head, arguments) = &factor
            && head == "Power"
            && let [base, Expr::Num(Value::Exact(power))] = arguments.as_slice()
            && power.num < 0
            && let Some(positive) = power.neg()
        {
            denominator.push_factor(&power_value(base, Value::Exact(positive)));
            continue;
        }
        numerator.push(factor);
    }
    (
        Expr::Call("Times".into(), numerator).normalize(),
        denominator,
    )
}

/// Cancels structurally equal factors between numerator and denominator.
fn cancel_combined(subject: &Expr) -> Expr {
    let (numerator, mut denominator) = fraction_parts(subject);
    let mut numerator = Factors::from_product(&numerator);
    cancel_common(&mut numerator, &mut denominator);
    combine_fraction(numerator.to_expr(), &denominator)
}

/// Puts `numerator` over the denominator factors.
fn combine_fraction(numerator: Expr, denominator: &Factors) -> Expr {
    if denominator.is_empty() {
        return numerator;
    }
    Expr::Call(
        "Times".into(),
        vec![
            numerator,
            power_value(&denominator.to_expr(), Value::from_int(-1)),
        ],
    )
    .normalize()
}

/// Removes the factors both sides share, by base and by exponent.
fn cancel_common(numerator: &mut Factors, denominator: &mut Factors) {
    for (base, exponent) in &mut numerator.0 {
        if *exponent <= 0 {
            continue;
        }
        let Some(index) = denominator.0.iter().position(|(other, _)| other == base) else {
            continue;
        };
        let shared = (*exponent).min(denominator.0[index].1);
        if shared > 0 {
            *exponent -= shared;
            denominator.0[index].1 -= shared;
        }
    }
    numerator.0.retain(|(_, exponent)| *exponent != 0);
    denominator.0.retain(|(_, exponent)| *exponent != 0);
}

/// A product of `base^exponent` factors, with exponents kept apart when they
/// are not integers (`sqrt(x)` stays one factor rather than `x^(1/2)`).
#[derive(Clone, Debug, Default)]
struct Factors(Vec<(Expr, i128)>);

impl Factors {
    /// Splits a product into factors.
    fn from_product(subject: &Expr) -> Self {
        let mut factors = Self::default();
        for factor in product_factors(subject) {
            factors.push_factor(&factor);
        }
        factors
    }

    /// Adds one factor.
    fn push_factor(&mut self, factor: &Expr) {
        if is_one(factor) {
            return;
        }
        if let Expr::Call(head, arguments) = factor
            && head == "Power"
            && let [base, Expr::Num(Value::Exact(power))] = arguments.as_slice()
            && power.den == 1
        {
            self.push(base.clone(), power.num);
            return;
        }
        self.push(factor.clone(), 1);
    }

    /// Adds `base^exponent`, merging with an existing entry for the same base.
    fn push(&mut self, base: Expr, exponent: i128) {
        if exponent == 0 {
            return;
        }
        if let Some(index) = self.0.iter().position(|(existing, _)| *existing == base) {
            if let Some(sum) = self.0[index].1.checked_add(exponent) {
                if sum == 0 {
                    self.0.remove(index);
                } else {
                    self.0[index].1 = sum;
                }
                return;
            }
        }
        self.0.push((base, exponent));
    }

    /// Merges another set of factors, keeping the larger exponent per base.
    fn merge_max(&mut self, other: &Self) {
        for (base, exponent) in &other.0 {
            if let Some(index) = self.0.iter().position(|(existing, _)| existing == base) {
                self.0[index].1 = self.0[index].1.max(*exponent);
            } else {
                self.0.push((base.clone(), *exponent));
            }
        }
    }

    /// `self / other`, as factor sets.
    fn difference(&self, other: &Self) -> Self {
        let mut result = self.clone();
        for (base, exponent) in &other.0 {
            if let Some(negated) = exponent.checked_neg() {
                result.push(base.clone(), negated);
            }
        }
        result
    }

    /// The product these factors stand for.
    fn to_expr(&self) -> Expr {
        Expr::Call(
            "Times".into(),
            self.0
                .iter()
                .map(|(base, exponent)| power_expr(base, *exponent))
                .collect(),
        )
        .normalize()
    }

    /// How many distinct bases are held.
    fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether no factors are held.
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// `base^exponent` for an integer exponent.
fn power_expr(base: &Expr, exponent: i128) -> Expr {
    power_value(base, Value::from_int(exponent))
}

/// `base^exponent`, folding the two exponents every Mathematica user expects.
fn power_value(base: &Expr, exponent: Value) -> Expr {
    if let Value::Exact(rational) = exponent
        && rational.den == 1
    {
        if rational.num == 0 {
            return Expr::from_int(1);
        }
        if rational.num == 1 {
            return base.clone();
        }
    }
    Expr::Call("Power".into(), vec![base.clone(), Expr::Num(exponent)]).normalize()
}

/// Whether an expression is the exact number one.
fn is_one(expression: &Expr) -> bool {
    matches!(expression, Expr::Num(Value::Exact(value)) if value.num == value.den)
}

/// Whether `subject` is a polynomial in the symbol `name`.
pub(crate) fn polynomial_q(subject: &Expr, name: &str) -> Option<bool> {
    Some(coefficients(subject, name).is_some())
}

/// Whether `subject` is a polynomial of degree exactly one in `name`.
pub(crate) fn linear_q(subject: &Expr, name: &str) -> Option<bool> {
    Some(coefficients(subject, name)?.len() == 2)
}

/// The coefficients of `subject` as a polynomial in `name`, lowest power
/// first, with the zero polynomial represented by an empty vector.
///
/// `None` means the expression is not a polynomial in that symbol, or that
/// expansion hit a limit; either way the caller must not guess.
fn coefficients(subject: &Expr, name: &str) -> Option<Vec<Expr>> {
    let expanded = expand(subject);
    let terms: Vec<Expr> = match expanded {
        Expr::Call(head, arguments) if head == "Plus" => arguments,
        other => vec![other],
    };
    let mut coefficients: Vec<Expr> = Vec::new();
    for term in terms {
        let (coefficient, power) = term_coefficient(&term, name)?;
        let position = usize::try_from(power).ok()?;
        if coefficients.len() <= position {
            coefficients.resize(position + 1, Expr::from_int(0));
        }
        let sum = Expr::Call(
            "Plus".into(),
            vec![coefficients[position].clone(), coefficient],
        )
        .normalize();
        coefficients[position] = sum;
    }
    while coefficients.last().is_some_and(is_zero) {
        coefficients.pop();
    }
    Some(coefficients)
}

/// Splits one expanded term into `(coefficient, power)`.
///
/// The `x`-dependent part must be a plain non-negative integer power of the
/// symbol. `Sin[x]*x` and `x^(1/2)` are not polynomials, and they say so here
/// instead of being treated as degree one and half.
fn term_coefficient(term: &Expr, name: &str) -> Option<(Expr, u32)> {
    if !term.mentions(name) {
        return Some((term.clone(), 0));
    }
    match term {
        Expr::Sym(symbol) if symbol == name => Some((Expr::from_int(1), 1)),
        Expr::Call(head, arguments) if head == "Power" => {
            let [base, exponent] = arguments.as_slice() else {
                return None;
            };
            if !matches!(base, Expr::Sym(symbol) if symbol == name) {
                return None;
            }
            Some((Expr::from_int(1), power_of(exponent)?))
        }
        Expr::Call(head, arguments) if head == "Times" => {
            let mut coefficient = Vec::with_capacity(arguments.len());
            let mut power = 0u32;
            for factor in arguments {
                if !factor.mentions(name) {
                    coefficient.push(factor.clone());
                    continue;
                }
                let factor_power = match factor {
                    Expr::Sym(symbol) if symbol == name => 1,
                    Expr::Call(inner, parts) if inner == "Power" => {
                        let [base, exponent] = parts.as_slice() else {
                            return None;
                        };
                        if !matches!(base, Expr::Sym(symbol) if symbol == name) {
                            return None;
                        }
                        power_of(exponent)?
                    }
                    _ => return None,
                };
                power = power.checked_add(factor_power)?;
            }
            let coefficient = Expr::Call("Times".into(), coefficient).normalize();
            Some((coefficient, power))
        }
        _ => None,
    }
}

/// The non-negative integer an exponent expression stands for.
fn power_of(exponent: &Expr) -> Option<u32> {
    match exponent {
        Expr::Num(Value::Exact(power)) if power.den == 1 && power.num >= 0 => {
            u32::try_from(power.num).ok()
        }
        _ => None,
    }
}

/// The degree argument of `Coefficient[u, x, n]`.
fn degree_of(exponent: &Expr) -> Option<u32> {
    power_of(exponent)
}

/// The content of exact rational coefficients, or `None` when any coefficient
/// is not an exact rational.
fn rational_content(coefficients: &[Expr]) -> Option<Rat> {
    let mut numerator: i128 = 0;
    let mut denominator: i128 = 1;
    for coefficient in coefficients {
        let Expr::Num(Value::Exact(value)) = coefficient else {
            return None;
        };
        numerator = i128::try_from(Rat::gcd(
            u128::try_from(numerator).ok()?,
            u128::try_from(value.num.checked_abs()?).ok()?,
        ))
        .ok()?;
        denominator = lcm(denominator, value.den)?;
    }
    Rat::new(numerator, denominator)
}

/// The least common multiple of two positive integers, `None` on overflow.
fn lcm(left: i128, right: i128) -> Option<i128> {
    let gcd = i128::try_from(Rat::gcd(
        u128::try_from(left).ok()?,
        u128::try_from(right).ok()?,
    ))
    .ok()?;
    (left / gcd).checked_mul(right)
}

/// Rebuilds `c0 + c1*x + ...` from its coefficients.
fn build_polynomial(coefficients: &[Expr], name: &str) -> Expr {
    let mut terms = Vec::with_capacity(coefficients.len());
    for (power, coefficient) in coefficients.iter().enumerate() {
        if is_zero(coefficient) {
            continue;
        }
        let Ok(power) = u32::try_from(power) else {
            return Expr::from_int(0);
        };
        terms.push(
            Expr::Call(
                "Times".into(),
                vec![coefficient.clone(), power_of_symbol(name, power)],
            )
            .normalize(),
        );
    }
    Expr::Call("Plus".into(), terms).normalize()
}

/// `x^k` for a non-negative integer `k`.
fn power_of_symbol(name: &str, power: u32) -> Expr {
    match power {
        0 => Expr::from_int(1),
        1 => Expr::sym(name),
        _ => Expr::Call(
            "Power".into(),
            vec![Expr::sym(name), Expr::from_int(i128::from(power))],
        )
        .normalize(),
    }
}

/// Whether an expression is the exact number zero.
fn is_zero(expression: &Expr) -> bool {
    matches!(expression, Expr::Num(Value::Exact(value)) if value.num == 0)
}
