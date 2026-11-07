//! The options Maple's `simplify` accepts beside the expression itself:
//! `power`, `radical`, `ln`, `sqrt`, `trig`, `symbolic` and `assume=...`.
//!
//! Each option turns on a family of rewrites that the plain `simplify(f)` does
//! not apply, either because they need an assumption (`sqrt(x^2)` is only `x`
//! once `x` is known to be nonnegative) or because they would undo the shape
//! the user asked for (`(a^b)^c` is only flattened under `power, symbolic`).
//!
//! ```text
//! simplify(24^(1/3), radical)          -> 2*3^(1/3)
//! simplify(sqrt(x^2), sqrt)            -> csgn(x)*x
//! simplify(sqrt(x^2), assume=real)     -> x
//! simplify(x^a*x^b, power)             -> x^(a+b)
//! ```
//!
//! The option path deliberately ends with [`keep_exact`]: an exact answer such
//! as `2*3^(1/3)` must not be folded to a float just because the engine cannot
//! write it as a rational.

use crate::dag::symbol::OpKind;
use crate::symbolic::factor;
use crate::symbolic::identity;
use crate::symbolic::normal;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::simplify::term_key;
use crate::symbolic::trig;
use crate::symbolic::value::{Algebraic, Rat, Value};

/// The marker that keeps an exact answer from being folded to a float by the
/// numeric display layer. `simplify(24^(1/3), radical)` must print
/// `2*3^(1/3)`, not `2.884499141`.
pub const HOLD: &str = "__hold";

/// The content of a [`HOLD`] marker.
pub fn held(term: &Term) -> Option<&Term> {
    match term {
        Term::Call(name, args) if name == HOLD && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn hold(term: Term) -> Term {
    Term::Call(HOLD.to_owned(), vec![term])
}

/// Whether every number in the tree is exact, so a non-exact `collapse` is
/// the engine's floating-point fallback rather than something the user asked
/// for with a decimal literal.
fn is_exact_expression(term: &Term) -> bool {
    match term {
        Term::Num(value) => value.is_exact(),
        Term::Op(_, args) | Term::Call(_, args) => args.iter().all(is_exact_expression),
        Term::Const(_) | Term::Var(_) => true,
    }
}

/// The hypotheses `simplify(..., assume=...)` understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assumption {
    /// A real number, of unknown sign.
    Real,
    /// Strictly greater than zero.
    Positive,
    /// Strictly less than zero.
    Negative,
    /// Zero or greater.
    Nonnegative,
    /// Zero or less.
    Nonpositive,
    /// An integer.
    Integer,
    /// A rational number.
    Rational,
    /// An arbitrary complex number.
    Complex,
}

impl Assumption {
    fn parse(term: &Term) -> Option<Self> {
        let Term::Var(name) = term else {
            return None;
        };
        match name.as_str() {
            "real" => Some(Self::Real),
            "positive" => Some(Self::Positive),
            "negative" => Some(Self::Negative),
            "nonnegative" => Some(Self::Nonnegative),
            "nonpositive" => Some(Self::Nonpositive),
            "integer" => Some(Self::Integer),
            "rational" => Some(Self::Rational),
            "complex" => Some(Self::Complex),
            _ => None,
        }
    }

    /// The sign a real quantity under this assumption has, as far as the
    /// square-root rules are concerned. `real` follows Maple's help page,
    /// which simplifies `sqrt(x^2)` to `x` under `assume=real`.
    const fn sign(self) -> Sign {
        match self {
            Self::Real | Self::Positive | Self::Nonnegative => Sign::Positive,
            Self::Negative | Self::Nonpositive => Sign::Negative,
            Self::Integer | Self::Rational | Self::Complex => Sign::Unknown,
        }
    }
}

/// What the square-root rules know about a base's sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Positive,
    Negative,
    Unknown,
}

/// The options `simplify` was called with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Combine powers and split exponentials: `x^a*x^b = x^(a+b)`.
    pub power: bool,
    /// Pull perfect roots out of a radicand: `24^(1/3) = 2*3^(1/3)`.
    pub radical: bool,
    /// Expand logarithms whose arguments are products, powers or integers.
    pub ln: bool,
    /// Move square factors out of a square root and handle `sqrt(u^2)`.
    pub sqrt: bool,
    /// Take the trigonometric simplification path.
    pub trig: bool,
    /// Ignore branch assumptions and apply the formal identities.
    pub symbolic: bool,
    /// The hypothesis supplied through `assume=...`.
    pub assumption: Option<Assumption>,
}

impl Options {
    /// Reads every option argument. `None` means at least one argument is not
    /// an option this engine knows, so the caller hands the call back as read.
    pub fn parse(args: &[Term]) -> Option<Self> {
        let mut options = Self::default();
        for arg in args {
            options.absorb(arg)?;
        }
        Some(options)
    }

    /// Adds one option argument, accepting both the separate form
    /// `simplify(f, power, symbolic)` and a set/list of options.
    fn absorb(&mut self, term: &Term) -> Option<()> {
        match term {
            Term::Var(name) => {
                match name.as_str() {
                    "power" => self.power = true,
                    "radical" => self.radical = true,
                    "ln" => self.ln = true,
                    "sqrt" => self.sqrt = true,
                    "trig" => self.trig = true,
                    "symbolic" => self.symbolic = true,
                    _ => return None,
                }
                Some(())
            }
            // A parser that folded the options into a set/list still asks for
            // the same simplification.
            Term::Call(name, items) if name == "set" || name == "list" => {
                for item in items {
                    self.absorb(item)?;
                }
                Some(())
            }
            Term::Call(name, args) if name == "eq" && args.len() == 2 => {
                let Term::Var(key) = &args[0] else {
                    return None;
                };
                if key != "assume" {
                    return None;
                }
                self.assumption = Some(Assumption::parse(&args[1])?);
                Some(())
            }
            _ => None,
        }
    }

    /// `simplify(f, trig)` keeps the historical trigonometric result exactly,
    /// without the extra identity pass the option path adds.
    const fn trig_only(&self) -> bool {
        self.trig
            && !self.power
            && !self.radical
            && !self.ln
            && !self.sqrt
            && !self.symbolic
            && self.assumption.is_none()
    }
}

/// Runs `simplify(expression, options...)`.
pub fn simplify(expression: &Term, options: &Options) -> Term {
    if options.trig_only() {
        return keep(crate::symbolic::trig::simplify(expression));
    }

    let mut term = baseline(expression);
    if options.trig {
        term = trig::simplify(&term);
    }
    if options.power {
        term = power_option(&term, options);
    }
    if options.radical {
        term = radical_option(&term, options);
    }
    if options.sqrt || options.symbolic || options.assumption.is_some() {
        term = sqrt_option(&term, options);
    }
    if options.ln || ln_assumption(options) {
        term = ln_option(&term, options);
    }
    keep_exact(term)
}

/// Whether the assumption is strong enough to expand a logarithm.
const fn ln_assumption(options: &Options) -> bool {
    matches!(
        options.assumption,
        Some(
            Assumption::Positive
                | Assumption::Nonnegative
                | Assumption::Negative
                | Assumption::Nonpositive
                | Assumption::Real
        )
    )
}

/// The one-argument `simplify`: identities, rational cancellation, identities
/// again. Unlike the historical entry point it does not collapse the answer to
/// a float, so an option still gets to see the exact structure.
fn baseline(term: &Term) -> Term {
    let simplified = identity::simplify(term);
    let rational = normal::simplify_rational(&simplified);
    identity::simplify(&rational)
}

/// Collapses an answer only when it is exact. `2*3^(1/3)` has no exact
/// `Value`, so it stays as written instead of becoming a decimal.
fn keep_exact(term: Term) -> Term {
    match collapse(&term) {
        Ok(Some(value)) if value.is_exact() => Term::Num(value),
        // An exact expression the engine can only approximate (`3^(1/3)`)
        // keeps its written form.
        Ok(Some(_)) if is_exact_expression(&term) => hold(term),
        _ => term,
    }
}

fn keep(term: Term) -> Term {
    match collapse(&term) {
        Ok(Some(value)) => Term::Num(value),
        _ => term,
    }
}

// ---------------------------------------------------------------------------
// sqrt
// ---------------------------------------------------------------------------

/// `simplify(f, sqrt)`: pull square factors out of every radicand and handle
/// `sqrt(u^2)`, using `csgn(u)` unless an assumption settles the sign.
fn sqrt_option(term: &Term, options: &Options) -> Term {
    match term {
        Term::Op(op, args) => {
            let args: Vec<Term> = args.iter().map(|arg| sqrt_option(arg, options)).collect();
            rewrite_sqrt(Term::Op(*op, args), options)
        }
        Term::Call(name, args) => {
            let args: Vec<Term> = args.iter().map(|arg| sqrt_option(arg, options)).collect();
            if name == "sqrt" && args.len() == 1 {
                sqrt_of(&args[0], options)
            } else {
                Term::Call(name.clone(), args)
            }
        }
        _ => term.clone(),
    }
}

/// Rewrites a node that is a square root, whether written `sqrt(u)` or
/// `u^(1/2)`.
fn rewrite_sqrt(term: Term, options: &Options) -> Term {
    match &term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if let Some(root) = exact_rational(&args[1])
                && root.num == 1
                && root.den == 2
            {
                return sqrt_of(&args[0], options);
            }
            term
        }
        _ => term,
    }
}

/// The square root of `arg`, with every square factor moved outside.
fn sqrt_of(arg: &Term, options: &Options) -> Term {
    // `sqrt(u^(2k))` is a signed power of `u`.
    if let Term::Op(OpKind::Pow, args) = arg
        && args.len() == 2
        && let (Some(base), Some(exponent)) = (args.first(), exact_rational(&args[1]))
        && exponent.den == 1
        && exponent.num > 0
    {
        if exponent.num % 2 == 0 {
            return signed_power(base, exponent.num / 2, options);
        }
        // An odd exponent leaves one factor under the root:
        // `sqrt(u^3) = u*sqrt(u)`.
        let outside = exponent.num / 2;
        let rest = sqrt_node(base);
        return if outside == 0 {
            rest
        } else {
            mul(vec![power(base, outside), rest])
        };
    }

    if let Term::Op(OpKind::Mul, args) = arg {
        return sqrt_product(args, options);
    }
    // `-u` is `(-1)*u`: the numeric sign can still produce a complex factor,
    // but the square factors of `u` come out as usual.
    if let Term::Op(OpKind::Neg, args) = arg
        && let Some(inner) = args.first()
    {
        return sqrt_product(&[Term::Num(Value::from_int(-1)), inner.clone()], options);
    }

    // Factoring a sum often exposes a square: `10*x^2+60*x+90` is
    // `10*(x+3)^2`.
    if matches!(arg, Term::Op(OpKind::Add | OpKind::Sub, _)) {
        let factored = factor::factor(arg);
        if factored != *arg {
            return sqrt_of(&factored, options);
        }
    }

    if let Some(value) = exact_rational(arg) {
        return sqrt_rational_term(value);
    }

    sqrt_node(arg)
}

/// Extracts the square part of a product. The remaining radicands are gathered
/// under one root, which is what keeps `sqrt(8)` as `2*sqrt(2)`.
fn sqrt_product(factors: &[Term], options: &Options) -> Term {
    let mut outside: Vec<Term> = Vec::new();
    let mut inside: Vec<Term> = Vec::new();

    for factor in factors {
        match factor {
            Term::Num(Value::Exact(value)) => {
                if let Some(root) = Algebraic::sqrt_rational(*value) {
                    push_sqrt_parts(Value::algebraic(root), &mut outside, &mut inside);
                } else {
                    inside.push(factor.clone());
                }
            }
            Term::Op(OpKind::Pow, args) if args.len() == 2 => {
                let Some(base) = args.first() else {
                    inside.push(factor.clone());
                    continue;
                };
                let Some(exponent) = exact_rational(&args[1]) else {
                    inside.push(factor.clone());
                    continue;
                };
                if exponent.den != 1 || exponent.num <= 0 {
                    inside.push(factor.clone());
                    continue;
                }
                if exponent.num % 2 == 0 {
                    outside.push(signed_power(base, exponent.num / 2, options));
                } else if exponent.num >= 3 {
                    outside.push(power(base, exponent.num / 2));
                    inside.push(base.clone());
                } else {
                    inside.push(factor.clone());
                }
            }
            _ => inside.push(factor.clone()),
        }
    }

    assemble_root(outside, inside)
}

/// Puts a numeric square root's coefficient outside and its surd inside.
fn push_sqrt_parts(value: Value, outside: &mut Vec<Term>, inside: &mut Vec<Term>) {
    match value {
        Value::Exact(r) => outside.push(Term::Num(Value::Exact(r))),
        Value::Radical(algebraic) => {
            let coefficient = algebraic.surd_coefficient();
            if coefficient != Rat::from_int(0) {
                outside.push(Term::Num(Value::Exact(coefficient)));
            }
            let radicand = algebraic.radicand();
            if radicand > 1 {
                inside.push(Term::Num(Value::from_int(i128::from(radicand))));
            }
        }
        other => outside.push(Term::Num(other)),
    }
}

/// Multiplies the extracted factors and wraps what is left under a root.
fn assemble_root(outside: Vec<Term>, inside: Vec<Term>) -> Term {
    let radicand = product(inside);
    let outside = product(outside);
    if is_one(&radicand) {
        return outside;
    }
    let root = sqrt_node(&radicand);
    if is_one(&outside) {
        root
    } else {
        mul(vec![outside, root])
    }
}

/// `sqrt(value)` for an exact rational, written with `sqrt(...)` so the answer
/// reads the way Maple prints it.
fn sqrt_rational_term(value: Rat) -> Term {
    if value.num < 0 {
        return sqrt_node(&Term::Num(Value::Exact(value)));
    }
    match Algebraic::sqrt_rational(value) {
        Some(algebraic) if algebraic.is_rational() => {
            Term::Num(Value::Exact(algebraic.rational_part()))
        }
        Some(algebraic) => {
            let coefficient = algebraic.surd_coefficient();
            let radicand = algebraic.radicand();
            let root = if radicand > 1 {
                Some(sqrt_node(&Term::Num(Value::from_int(i128::from(radicand)))))
            } else {
                None
            };
            match (coefficient == Rat::from_int(1), root) {
                (true, None) => Term::Num(Value::from_int(1)),
                (true, Some(root)) => root,
                (false, None) => Term::Num(Value::Exact(coefficient)),
                (false, Some(root)) => mul(vec![Term::Num(Value::Exact(coefficient)), root]),
            }
        }
        None => sqrt_node(&Term::Num(Value::Exact(value))),
    }
}

/// `base^k`, with the sign of `base` supplied by `csgn` (or by the assumption)
/// when `k` is odd.
fn signed_power(base: &Term, exponent: i128, options: &Options) -> Term {
    let magnitude = power(base, exponent);
    if exponent % 2 == 0 {
        return magnitude;
    }
    match sign_of(options) {
        Sign::Positive => magnitude,
        Sign::Negative => negate(magnitude),
        Sign::Unknown => mul(vec![csgn(base), magnitude]),
    }
}

const fn sign_of(options: &Options) -> Sign {
    if options.symbolic {
        return Sign::Positive;
    }
    match options.assumption {
        Some(assumption) => assumption.sign(),
        None => Sign::Unknown,
    }
}

fn sqrt_node(arg: &Term) -> Term {
    Term::Call("sqrt".to_owned(), vec![arg.clone()])
}

fn csgn(arg: &Term) -> Term {
    Term::Call("csgn".to_owned(), vec![arg.clone()])
}

// ---------------------------------------------------------------------------
// radical
// ---------------------------------------------------------------------------

/// `simplify(f, radical)`: pull perfect `q`-th powers out of every
/// `base^(p/q)`, combine the remaining radicands into the smallest form, and
/// rationalise a negative exponent so `24^(-1/3)` reads `3^(2/3)/6`.
fn radical_option(term: &Term, options: &Options) -> Term {
    match term {
        Term::Op(op, args) => {
            let args: Vec<Term> = args
                .iter()
                .map(|arg| radical_option(arg, options))
                .collect();
            let node = Term::Op(*op, args);
            if let Term::Op(OpKind::Pow, pow) = &node
                && pow.len() == 2
                && let Some(exponent) = exact_rational(&pow[1])
                && exponent.den > 1
            {
                return radical_factor(&pow[0], exponent);
            }
            node
        }
        Term::Call(name, args) => {
            let args: Vec<Term> = args
                .iter()
                .map(|arg| radical_option(arg, options))
                .collect();
            Term::Call(name.clone(), args)
        }
        _ => term.clone(),
    }
}

/// Rewrites `factor^exponent` with `exponent = p/q`.
fn radical_factor(factor: &Term, exponent: Rat) -> Term {
    match factor {
        Term::Num(Value::Exact(value)) => {
            radical_numeric(*value, exponent).unwrap_or_else(|| power_rat(factor, exponent))
        }
        // `(u^k)^(p/q) = u^(k*p/q)`.
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if let Some(inner) = integer_exponent(&args[1])
                && let Some(scaled) = exponent.mul(Rat::from_int(inner))
            {
                return radical_factor(&args[0], scaled);
            }
            power_rat(factor, exponent)
        }
        Term::Op(OpKind::Mul, args) => {
            let terms = args
                .iter()
                .map(|arg| radical_factor(arg, exponent))
                .collect();
            mul(terms)
        }
        // A sum is factored first so a perfect power becomes a product.
        Term::Op(OpKind::Add | OpKind::Sub, _) => {
            let factored = factor::factor(factor);
            if factored != *factor {
                return radical_factor(&factored, exponent);
            }
            power_rat(factor, exponent)
        }
        // `(-u)^(1/q)` is real for odd `q`.
        Term::Op(OpKind::Neg, args) if args.len() == 1 && exponent.den % 2 == 1 => {
            match args.first() {
                Some(inner) => negate(radical_factor(inner, exponent)),
                None => power_rat(factor, exponent),
            }
        }
        _ => power_rat(factor, exponent),
    }
}

/// The exact `q`-th-root extraction for a rational base.
fn radical_numeric(value: Rat, exponent: Rat) -> Option<Term> {
    let power = i64::try_from(exponent.num).ok()?;
    if power.unsigned_abs() > 4096 {
        return None;
    }
    let q = u32::try_from(exponent.den).ok()?;
    let powered = value.pow_int(power)?;
    let negative = powered.num < 0;
    if negative && q % 2 == 0 {
        return None;
    }
    let magnitude = if negative { powered.neg()? } else { powered };

    let (numerator, question_numerator) = root_parts(magnitude.num.unsigned_abs(), q)?;
    let (denominator, question_denominator) = root_parts(magnitude.den.unsigned_abs(), q)?;

    // Rationalise the denominator: `1/(c*R^(1/q))` is `R^((q-1)/q)/(c*R)`.
    let mut coefficient = Rat::new(
        i128::try_from(numerator).ok()?,
        i128::try_from(denominator).ok()?,
    )?;
    if question_denominator > 1 {
        coefficient = coefficient.div(Rat::from_int(i128::try_from(question_denominator).ok()?))?;
    }
    let coefficient = if negative {
        coefficient.neg()?
    } else {
        coefficient
    };
    if coefficient.num == 0 {
        return Some(Term::Num(Value::from_int(0)));
    }

    let mut terms = Vec::new();
    if coefficient != Rat::from_int(1) || (question_numerator == 1 && question_denominator == 1) {
        terms.push(Term::Num(Value::Exact(coefficient)));
    }
    if question_numerator > 1 {
        terms.push(radicand_term(question_numerator, 1, q)?);
    }
    if question_denominator > 1 {
        terms.push(radicand_term(question_denominator, q - 1, q)?);
    }
    Some(mul(terms))
}

/// Splits `n` into `(outside^q, inside)`, where every prime factor that occurs
/// at least `q` times is moved outside.
fn root_parts(n: u128, q: u32) -> Option<(u128, u128)> {
    let mut outside = 1u128;
    let mut inside = 1u128;
    for (prime, exponent) in prime_factors(n) {
        let whole = exponent / q;
        let rest = exponent % q;
        outside = outside.checked_mul(pow_u128(prime, whole)?)?;
        inside = inside.checked_mul(pow_u128(prime, rest)?)?;
    }
    Some((outside, inside))
}

fn prime_factors(mut n: u128) -> Vec<(u128, u32)> {
    let mut factors = Vec::new();
    if n < 2 {
        return factors;
    }
    let mut twos = 0;
    while n.is_multiple_of(2) {
        n /= 2;
        twos += 1;
    }
    if twos > 0 {
        factors.push((2, twos));
    }
    let mut prime = 3u128;
    while prime <= n / prime {
        let mut exponent = 0;
        while n.is_multiple_of(prime) {
            n /= prime;
            exponent += 1;
        }
        if exponent > 0 {
            factors.push((prime, exponent));
        }
        prime += 2;
    }
    if n > 1 {
        factors.push((n, 1));
    }
    factors
}

fn pow_u128(base: u128, exponent: u32) -> Option<u128> {
    let mut result = 1u128;
    for _ in 0..exponent {
        result = result.checked_mul(base)?;
    }
    Some(result)
}

/// `radicand^(numerator/q)`, preferring `sqrt(...)` for a square root and a
/// smaller base when the radicand is a perfect power (`25^(1/3)` is `5^(2/3)`).
fn radicand_term(radicand: u128, numerator: u32, q: u32) -> Option<Term> {
    if radicand <= 1 || numerator == 0 {
        return Some(Term::Num(Value::from_int(1)));
    }
    if let Some((base, power)) = perfect_power(radicand) {
        let exponent = Rat::new(i128::from(power) * i128::from(numerator), i128::from(q))?;
        return Some(power_rat(
            &Term::Num(Value::from_int(base as i128)),
            exponent,
        ));
    }
    let exponent = Rat::new(i128::from(numerator), i128::from(q))?;
    let base = Term::Num(Value::from_int(i128::try_from(radicand).ok()?));
    if exponent.den == 2 {
        return Some(sqrt_node(&base));
    }
    Some(power_rat(&base, exponent))
}

/// `n = base^power` when `n` is a perfect power, with the largest `power`.
fn perfect_power(n: u128) -> Option<(u128, u32)> {
    if n < 2 {
        return None;
    }
    let factors = prime_factors(n);
    let mut power = 0u32;
    for (_, exponent) in &factors {
        power = gcd_u32(power, *exponent);
    }
    if power < 2 {
        return None;
    }
    let mut base = 1u128;
    for (prime, exponent) in factors {
        base = base.checked_mul(pow_u128(prime, exponent / power)?)?;
    }
    Some((base, power))
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let rest = a % b;
        a = b;
        b = rest;
    }
    a
}

fn integer_exponent(term: &Term) -> Option<i128> {
    let value = exact_rational(term)?;
    (value.den == 1).then_some(value.num)
}

fn power_rat(base: &Term, exponent: Rat) -> Term {
    if exponent.num == 0 {
        return Term::Num(Value::from_int(1));
    }
    if exponent == Rat::from_int(1) {
        return base.clone();
    }
    if exponent.den == 1 {
        return power(base, exponent.num);
    }
    Term::Op(
        OpKind::Pow,
        vec![base.clone(), Term::Num(Value::Exact(exponent))],
    )
}

// ---------------------------------------------------------------------------
// power
// ---------------------------------------------------------------------------

/// `simplify(f, power)`: combine powers with the same base, flatten a power of
/// a power under `symbolic`, pull `exp(c*ln(u))` down to `u^c`, and (with
/// `symbolic`) split logarithms of products and powers.
fn power_option(term: &Term, options: &Options) -> Term {
    match term {
        Term::Op(op, args) => {
            let args: Vec<Term> = args.iter().map(|arg| power_option(arg, options)).collect();
            power_node(Term::Op(*op, args), options)
        }
        Term::Call(name, args) => {
            let args: Vec<Term> = args.iter().map(|arg| power_option(arg, options)).collect();
            match (name.as_str(), args.as_slice()) {
                ("exp", [argument]) => power_exp(argument),
                ("ln", [argument]) if options.symbolic => power_ln(argument),
                _ => Term::Call(name.clone(), args),
            }
        }
        _ => term.clone(),
    }
}

/// Rewrites a power or product node.
fn power_node(term: Term, options: &Options) -> Term {
    if let Term::Op(OpKind::Pow, args) = &term
        && args.len() == 2
    {
        // `(a^b)^c = a^(b*c)` needs the symbolic option unless the outer
        // exponent is an integer, where the identity holds on every branch.
        if (options.symbolic || integer_exponent(&args[1]).is_some())
            && let Term::Op(OpKind::Pow, inner) = &args[0]
            && inner.len() == 2
        {
            let exponent = multiply_exponents(&inner[1], &args[1]);
            return power_term_raw(inner[0].clone(), exponent);
        }
        return term;
    }
    if let Term::Op(OpKind::Mul, args) = &term {
        return combine_powers(args);
    }
    term
}

/// Collects factors that share a base, so `x^a*x^b*x` becomes `x^(a+b+1)`.
fn combine_powers(args: &[Term]) -> Term {
    let mut factors: Vec<Term> = Vec::new();
    for arg in args {
        flatten_mul(arg, &mut factors);
    }

    let mut result: Vec<Term> = Vec::new();
    let mut consumed = vec![false; factors.len()];
    let mut changed = false;
    for index in 0..factors.len() {
        if consumed[index] {
            continue;
        }
        // `exp(...)` factors are already merged by the identity pass, and
        // folding them again as a plain base would hide that.
        if matches!(&factors[index], Term::Call(name, _) if name == "exp") {
            result.push(factors[index].clone());
            continue;
        }
        let (base, first) = split_power(&factors[index]);
        let mut exponents = vec![first];
        let mut count = 1;
        for other in index + 1..factors.len() {
            if consumed[other] {
                continue;
            }
            if matches!(&factors[other], Term::Call(name, _) if name == "exp") {
                continue;
            }
            let (other_base, exponent) = split_power(&factors[other]);
            if term_key(other_base) == term_key(base) {
                exponents.push(exponent);
                consumed[other] = true;
                count += 1;
            }
        }
        if count == 1 {
            result.push(factors[index].clone());
            continue;
        }
        changed = true;
        result.push(power_term_raw(base.clone(), sum_terms(exponents)));
    }

    if !changed {
        return Term::Op(OpKind::Mul, args.to_vec());
    }
    mul(result)
}

fn flatten_mul(term: &Term, factors: &mut Vec<Term>) {
    if let Term::Op(OpKind::Mul, args) = term {
        for arg in args {
            flatten_mul(arg, factors);
        }
    } else {
        factors.push(term.clone());
    }
}

/// The base and exponent of a factor: `u^e` splits, a bare `u` is `u^1`.
fn split_power(term: &Term) -> (&Term, Term) {
    if let Term::Op(OpKind::Pow, args) = term
        && args.len() == 2
    {
        return (&args[0], args[1].clone());
    }
    (term, Term::Num(Value::from_int(1)))
}

/// Sums exponents, folding two exact rationals and letting the identity pass
/// arrange the remaining sum however it likes.
fn sum_terms(terms: Vec<Term>) -> Term {
    let mut exact = Rat::from_int(0);
    let mut symbolic: Vec<Term> = Vec::new();
    for term in terms {
        match exact_rational(&term) {
            Some(value) => match exact.add(value) {
                Some(sum) => exact = sum,
                None => symbolic.push(term),
            },
            None => symbolic.push(term),
        }
    }
    if symbolic.is_empty() {
        return Term::Num(Value::Exact(exact));
    }
    let mut out: Vec<Term> = Vec::new();
    out.extend(symbolic);
    if exact != Rat::from_int(0) {
        out.push(Term::Num(Value::Exact(exact)));
    }
    add_sum(out)
}

/// Builds a left-associated binary sum, the shape the parser produces and the
/// structural printer understands.
fn add_sum(terms: Vec<Term>) -> Term {
    let mut accumulator: Option<Term> = None;
    for term in terms {
        accumulator = Some(match accumulator {
            None => term,
            Some(previous) => match term {
                Term::Op(OpKind::Neg, args) if args.len() == 1 => {
                    let inner = args
                        .into_iter()
                        .next()
                        .unwrap_or(Term::Num(Value::from_int(0)));
                    Term::Op(OpKind::Sub, vec![previous, inner])
                }
                _ => Term::Op(OpKind::Add, vec![previous, term]),
            },
        });
    }
    accumulator.unwrap_or(Term::Num(Value::from_int(0)))
}

/// `exp(argument)`: a summand `c*ln(u)` turns into the factor `u^c`.
fn power_exp(argument: &Term) -> Term {
    let summands = addends(argument);
    if summands.len() < 2 {
        // A lone `c*ln(u)` still comes down: `exp(5*ln(x)) = x^5`.
        if let Some((base, coefficient)) = log_term(argument) {
            return power_term_raw(base.clone(), coefficient);
        }
        return Term::Call("exp".to_owned(), vec![argument.clone()]);
    }

    let mut factors: Vec<Term> = Vec::new();
    let mut rest: Vec<Term> = Vec::new();
    for summand in summands {
        if let Some((base, coefficient)) = log_term(&summand) {
            factors.push(power_term_raw(base.clone(), coefficient));
        } else {
            rest.push(summand);
        }
    }
    if factors.is_empty() {
        return Term::Call("exp".to_owned(), vec![argument.clone()]);
    }
    if !rest.is_empty() {
        if rest.len() == 1 && is_one(&rest[0]) {
            factors.push(Term::Const("e"));
        } else {
            factors.push(Term::Call("exp".to_owned(), vec![sum_terms(rest)]));
        }
    }
    mul(factors)
}

/// The addends of a sum, or the expression itself when it is not a sum.
fn addends(term: &Term) -> Vec<Term> {
    let mut out = Vec::new();
    collect_addends(term, false, &mut out);
    out
}

fn collect_addends(term: &Term, negated: bool, out: &mut Vec<Term>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                collect_addends(arg, negated, out);
            }
        }
        Term::Op(OpKind::Sub, args) => {
            for (index, arg) in args.iter().enumerate() {
                collect_addends(arg, negated != (index > 0), out);
            }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            if let Some(inner) = args.first() {
                collect_addends(inner, !negated, out);
            }
        }
        _ => out.push(if negated {
            negate(term.clone())
        } else {
            term.clone()
        }),
    }
}

/// `c*ln(u)` read as `(u, c)`, where `c` defaults to one.
fn log_term(term: &Term) -> Option<(&Term, Term)> {
    if let Term::Call(name, args) = term
        && name == "ln"
        && args.len() == 1
    {
        return Some((&args[0], Term::Num(Value::from_int(1))));
    }
    let Term::Op(OpKind::Mul, _) = term else {
        return None;
    };
    let mut factors = Vec::new();
    product_factors(term, &mut factors);
    let mut logarithm = None;
    let mut coefficients: Vec<Term> = Vec::new();
    for arg in factors {
        if let Term::Call(name, inner) = arg
            && name == "ln"
            && inner.len() == 1
            && logarithm.is_none()
        {
            logarithm = Some(&inner[0]);
        } else {
            coefficients.push(arg.clone());
        }
    }
    logarithm.map(|base| (base, product(coefficients)))
}

/// Collects the factors of a product, seeing through nested binary `Mul` nodes.
fn product_factors<'a>(term: &'a Term, out: &mut Vec<&'a Term>) {
    if let Term::Op(OpKind::Mul, args) = term {
        for arg in args {
            product_factors(arg, out);
        }
    } else {
        out.push(term);
    }
}

/// `ln(argument)` under `power, symbolic`: split products and powers.
fn power_ln(argument: &Term) -> Term {
    match argument {
        Term::Op(OpKind::Mul, _) => {
            let mut factors = Vec::new();
            product_factors(argument, &mut factors);
            let terms = factors.into_iter().map(power_ln).collect();
            add_sum(terms)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            Term::Op(OpKind::Sub, vec![power_ln(&args[0]), power_ln(&args[1])])
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            product(vec![args[1].clone(), power_ln(&args[0])])
        }
        _ => Term::Call("ln".to_owned(), vec![argument.clone()]),
    }
}

/// Multiplies two exponents, folding an exact product and printing a constant
/// coefficient in front (`(x^a)^2` is `x^(2*a)`).
fn multiply_exponents(left: &Term, right: &Term) -> Term {
    if let (Some(first), Some(second)) = (exact_rational(left), exact_rational(right))
        && let Some(product) = first.mul(second)
    {
        return Term::Num(Value::Exact(product));
    }
    if exact_rational(right).is_some() && exact_rational(left).is_none() {
        return identity::simplify(&product(vec![right.clone(), left.clone()]));
    }
    identity::simplify(&product(vec![left.clone(), right.clone()]))
}

fn power_term_raw(base: Term, exponent: Term) -> Term {
    if is_zero(&exponent) {
        return Term::Num(Value::from_int(1));
    }
    if is_one(&exponent) {
        return base;
    }
    Term::Op(OpKind::Pow, vec![base, exponent])
}

fn is_zero(term: &Term) -> bool {
    matches!(term, Term::Num(value) if value.is_zero())
}

// ---------------------------------------------------------------------------
// ln
// ---------------------------------------------------------------------------

/// `simplify(f, ln)`: factor an integer argument into a sum of logarithms,
/// pull the integer content out of a sum, and use the assumptions to expand
/// products, powers and `ln(exp(x))`.
fn ln_option(term: &Term, options: &Options) -> Term {
    match term {
        Term::Op(op, args) => {
            let args: Vec<Term> = args.iter().map(|arg| ln_option(arg, options)).collect();
            Term::Op(*op, args)
        }
        Term::Call(name, args) => {
            let args: Vec<Term> = args.iter().map(|arg| ln_option(arg, options)).collect();
            if name == "ln" && args.len() == 1 {
                ln_rewrite(&args[0], options)
            } else {
                Term::Call(name.clone(), args)
            }
        }
        _ => term.clone(),
    }
}

fn ln_rewrite(argument: &Term, options: &Options) -> Term {
    // `ln(e) = 1`.
    if matches!(argument, Term::Const("e")) {
        return Term::Num(Value::from_int(1));
    }
    // `ln(exp(x)) = x` once x is known to be real.
    if let Term::Call(name, inner) = argument
        && name == "exp"
        && inner.len() == 1
        && real_assumption(options)
    {
        return inner[0].clone();
    }
    // An integer is factored: `ln(12) = ln(2)+ln(3)+ln(2)`.
    if let Term::Num(Value::Exact(value)) = argument
        && value.den == 1
        && value.num > 1
        && let Ok(n) = u128::try_from(value.num)
    {
        return ln_integer(n);
    }
    // The integer content of a sum moves outside: `ln(-40*a+15*b)` keeps the
    // `ln(5)` apart from `ln(-8*a+3*b)`.
    if matches!(argument, Term::Op(OpKind::Add | OpKind::Sub, _)) {
        let content = integer_content(argument);
        if content > 1
            && let Ok(divisor) = i128::try_from(content)
        {
            let rest = divide_content(argument, divisor);
            return add_sum(vec![ln_integer(content), ln_call(&rest)]);
        }
    }
    if positive_like(options) {
        return ln_split(argument);
    }
    ln_call(argument)
}

/// The assumptions that let a logarithm split without branch corrections.
fn positive_like(options: &Options) -> bool {
    options.symbolic
        || matches!(
            options.assumption,
            Some(Assumption::Positive | Assumption::Nonnegative)
        )
}

/// The assumptions that say the expression is real, so `ln(exp(x)) = x`.
fn real_assumption(options: &Options) -> bool {
    options.symbolic
        || matches!(
            options.assumption,
            Some(
                Assumption::Real
                    | Assumption::Positive
                    | Assumption::Negative
                    | Assumption::Nonnegative
                    | Assumption::Nonpositive
                    | Assumption::Integer
                    | Assumption::Rational
            )
        )
}

/// Splits `ln(u)` over products, quotients and powers.
fn ln_split(argument: &Term) -> Term {
    match argument {
        Term::Op(OpKind::Mul, _) => {
            let mut factors = Vec::new();
            product_factors(argument, &mut factors);
            let terms = factors.into_iter().map(ln_split).collect();
            add_sum(terms)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            Term::Op(OpKind::Sub, vec![ln_split(&args[0]), ln_split(&args[1])])
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            product(vec![args[1].clone(), ln_split(&args[0])])
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            // `ln(-u) = ln(u) + I*pi` for positive `u`.
            add_sum(vec![
                ln_split(&args[0]),
                product(vec![Term::Num(Value::I), Term::Const("pi")]),
            ])
        }
        Term::Num(Value::Exact(value)) if value.num < 0 => {
            let magnitude = value.neg().unwrap_or(*value);
            add_sum(vec![
                ln_call(&Term::Num(Value::Exact(magnitude))),
                product(vec![Term::Num(Value::I), Term::Const("pi")]),
            ])
        }
        _ => ln_call(argument),
    }
}

/// A sum of `ln(prime)` terms, one per prime factor with multiplicity.
fn ln_integer(n: u128) -> Term {
    // Trial division is fine for the sizes a simplification would factor, but
    // do not stall on an enormous integer.
    if n > 1_000_000_000_000_000 {
        return ln_call(&Term::Num(Value::from_int(i128::try_from(n).unwrap_or(0))));
    }
    let mut terms = Vec::new();
    for (prime, exponent) in prime_factors(n) {
        let logarithm = ln_call(&Term::Num(Value::from_int(
            i128::try_from(prime).unwrap_or(0),
        )));
        if exponent == 1 {
            terms.push(logarithm);
        } else {
            terms.push(mul(vec![
                Term::Num(Value::from_int(i128::from(exponent))),
                logarithm,
            ]));
        }
    }
    add_sum(terms)
}

fn ln_call(argument: &Term) -> Term {
    Term::Call("ln".to_owned(), vec![argument.clone()])
}

/// The gcd of the integer coefficients of a polynomial expression.
fn integer_content(term: &Term) -> u128 {
    match term {
        Term::Num(Value::Exact(value)) if value.den == 1 => value.num.unsigned_abs(),
        Term::Num(_) => 1,
        Term::Op(OpKind::Neg, args) => args.first().map_or(1, integer_content),
        Term::Op(OpKind::Mul, args) => args
            .iter()
            .map(integer_content)
            .fold(1, u128::saturating_mul),
        Term::Op(OpKind::Add | OpKind::Sub, args) => {
            args.iter().map(integer_content).fold(0, gcd_content)
        }
        _ => 1,
    }
}

const fn gcd_content(a: u128, b: u128) -> u128 {
    if b == 0 {
        return a;
    }
    gcd_content(b, a % b)
}

/// The magnitude and sign of an integer factor, seeing through `-10` written
/// as `Neg(Num(10))`.
fn integer_factor(term: &Term) -> Option<(i128, bool)> {
    match term {
        Term::Num(Value::Exact(value)) if value.den == 1 => {
            Some((value.num.unsigned_abs() as i128, value.num < 0))
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let (magnitude, negative) = integer_factor(args.first()?)?;
            Some((magnitude, !negative))
        }
        _ => None,
    }
}

/// Divides every integer coefficient by `divisor`.
fn divide_content(term: &Term, divisor: i128) -> Term {
    match term {
        Term::Num(Value::Exact(value)) if value.den == 1 && value.num % divisor == 0 => {
            Term::Num(Value::Exact(Rat {
                num: value.num / divisor,
                den: 1,
            }))
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => negate(divide_content(&args[0], divisor)),
        Term::Op(OpKind::Mul, args) => {
            let mut divided = false;
            let mut factors = Vec::with_capacity(args.len());
            for arg in args {
                if !divided
                    && let Some((magnitude, negative)) = integer_factor(arg)
                    && magnitude % divisor == 0
                {
                    divided = true;
                    let quotient = magnitude / divisor;
                    factors.push(Term::Num(Value::Exact(Rat {
                        num: if negative { -quotient } else { quotient },
                        den: 1,
                    })));
                } else {
                    factors.push(arg.clone());
                }
            }
            mul(factors)
        }
        Term::Op(op @ (OpKind::Add | OpKind::Sub), args) => {
            let terms = args
                .iter()
                .map(|arg| divide_content(arg, divisor))
                .collect();
            Term::Op(*op, terms)
        }
        _ => Term::Op(
            OpKind::Div,
            vec![term.clone(), Term::Num(Value::from_int(divisor))],
        ),
    }
}

// ---------------------------------------------------------------------------
// Small term helpers
// ---------------------------------------------------------------------------

/// The exact rational a term denotes, reducing a parsed `Div(1, 2)` as well as
/// an already-evaluated `Num(1/2)`.
fn exact_rational(term: &Term) -> Option<Rat> {
    match term {
        Term::Num(Value::Exact(value)) => Some(*value),
        _ => match collapse(term) {
            Ok(Some(Value::Exact(value))) => Some(value),
            _ => None,
        },
    }
}

fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if *value == Rat::from_int(1))
}

fn power(base: &Term, exponent: i128) -> Term {
    if exponent == 1 {
        return base.clone();
    }
    Term::Op(
        OpKind::Pow,
        vec![base.clone(), Term::Num(Value::from_int(exponent))],
    )
}

fn mul(factors: Vec<Term>) -> Term {
    let mut kept = factors.into_iter().filter(|factor| !is_one(factor));
    let Some(first) = kept.next() else {
        return Term::Num(Value::from_int(1));
    };
    kept.fold(first, |accumulator, factor| {
        Term::Op(OpKind::Mul, vec![accumulator, factor])
    })
}

fn product(factors: Vec<Term>) -> Term {
    mul(factors)
}

fn negate(term: Term) -> Term {
    Term::Op(OpKind::Neg, vec![term])
}

/// Kept for the option implementations below; the canonical key lets two
/// factors with the same base meet.
#[allow(dead_code)]
fn same_base(left: &Term, right: &Term) -> bool {
    term_key(left) == term_key(right)
}
