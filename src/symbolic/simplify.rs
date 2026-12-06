//! Symbolic simplification.
//!
//! Every summand is first turned into a [`Product`] — a numeric coefficient
//! plus a sorted, de-duplicated factor list — and a sum is then handled in
//! three steps:
//!
//! 1. the outermost `+` chain is split with each operand kept whole, so a
//!    shared factor such as `(a+b)` is still visible on both sides;
//! 2. factors common to every term are extracted, and if only coefficients are
//!    left they are added (`(a+b)+2*(a+b)` -> `3*(a+b)`); otherwise what is
//!    left stays an expression (`a*(a+b)+a` -> `a*(a+b+1)`);
//! 3. when nothing is shared, sums inside products are distributed and like
//!    terms are grouped by a canonical key, cancelling zero coefficients.
//!
//! Repeated factors are folded into powers on the way through [`Product::finish`]
//! (`a*a*a` -> `a^3`), and factors are ordered canonically (`a*pi`, `a*b^2`).
//!
//! ```text
//! a+2a          -> 3*a
//! a*b+a*c       -> a*(b+c)
//! sqrt(a)+1+2   -> sqrt(a)+3
//! ```

use std::cmp::Ordering;

use crate::dag::symbol::OpKind;

use crate::symbolic::expand;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::render::{
    PREC_ATOM, factor_text, format_value, positive_power_text, raw_render, reciprocal_power,
    render_at,
};
use crate::symbolic::value::Value;

/// A multiplicative term: a numeric coefficient times a sorted list of factors.
///
/// `2*a*b` is `coeff 2, factors [a, b]`. `a/3` is `coeff 1/3, factors [a]`,
/// while `a/b` keeps its division whole because `b` is not a number.
#[derive(Clone)]
pub struct Product {
    coeff: Value,
    factors: Vec<Term>,
}

impl Product {
    /// The product `1`, the neutral start.
    pub const fn one() -> Self {
        Self {
            coeff: Value::from_int(1),
            factors: Vec::new(),
        }
    }

    /// The numeric coefficient the product carries.
    pub const fn coefficient(&self) -> Value {
        self.coeff
    }

    /// The sorted factors of the product, without its numeric coefficient.
    pub fn factors(&self) -> &[Term] {
        &self.factors
    }

    /// Decomposes a term; anything that is not plain multiplication stays whole.
    pub fn of(term: &Term) -> Self {
        match term {
            Term::Num(value) => Self {
                coeff: *value,
                factors: Vec::new(),
            },
            Term::Op(OpKind::Mul, args) => {
                let mut product = Self::one();
                for arg in args {
                    product.absorb(arg);
                }
                product.finish();
                product
            }
            Term::Op(OpKind::Neg, args) => {
                let mut product = args.first().map_or_else(Self::one, Self::of);
                product.coeff = product.coeff.neg();
                product
            }
            Term::Op(OpKind::Div, args) if args.len() == 2 => {
                // `x/3` moves the 3 into the coefficient; `a/b` and `a/0` do
                // not divide.
                let (Some(top), Some(bottom)) = (args.first(), args.get(1)) else {
                    unreachable!("arity checked by the guard");
                };
                let numerator = Self::of(top);
                let denominator = Self::of(bottom);
                // `x/x` cancels to `1`, the way Maple simplifies it.
                if numerator.coeff == denominator.coeff
                    && product_key(&numerator) == product_key(&denominator)
                {
                    return Self::one();
                }
                if !numerator.factors.is_empty()
                    && denominator.factors.is_empty()
                    && denominator.coeff != Value::from_int(0)
                {
                    let mut product = numerator;
                    product.coeff = product.coeff.div(denominator.coeff);
                    product.finish();
                    product
                } else {
                    Self::atomic(term)
                }
            }
            Term::Op(OpKind::Pow, _) => {
                let reduced = reduce_power(term);
                if matches!(reduced, Term::Op(OpKind::Pow, _)) {
                    Self::atomic(&reduced)
                } else {
                    Self::of(&reduced)
                }
            }
            _ => Self::atomic(term),
        }
    }

    /// Keeps a term whole, as a single factor.
    pub fn atomic(term: &Term) -> Self {
        Self {
            coeff: Value::from_int(1),
            factors: vec![term.clone()],
        }
    }

    /// Merges one operand of a product into this one.
    pub fn absorb(&mut self, term: &Term) {
        match term {
            Term::Num(value) => self.coeff = self.coeff.mul(*value),
            Term::Op(OpKind::Mul, args) => {
                for arg in args {
                    self.absorb(arg);
                }
            }
            Term::Op(OpKind::Neg, args) => {
                self.coeff = self.coeff.neg();
                if let Some(arg) = args.first() {
                    self.absorb(arg);
                }
            }
            other => self.push_factor(other),
        }
    }

    /// Adds a factor, folding anything that turns out to be a plain number into
    /// the coefficient (`sqrt(4)*a` is `2*a`).
    pub fn push_factor(&mut self, term: &Term) {
        // Trivial powers disappear before they become factors: `a^1` is `a`
        // and `a^0` is `1`.
        let term = &reduce_power(term);
        // `pi` and friends stay symbolic: `pi*a` is `pi*a`, not `3.14…*a`.
        if matches!(term, Term::Const(_)) {
            self.factors.push(term.clone());
            return;
        }
        // `sqrt(4)*a` is `2*a`, but `ln(2)*a` stays as written: an exact
        // argument with no exact value is what Maple leaves unevaluated.
        match collapse(term) {
            Ok(Some(value)) if value.is_exact() || has_decimal(term) => {
                self.coeff = self.coeff.mul(value);
            }
            _ => self.factors.push(term.clone()),
        }
    }

    /// Canonical factor order, then repeated factors become powers
    /// (`a*a*a` is `a^3`).
    pub fn finish(&mut self) {
        self.factors.sort_by_key(|a| (factor_order(a), term_key(a)));
        let mut merged: Vec<Term> = Vec::with_capacity(self.factors.len());
        for factor in std::mem::take(&mut self.factors) {
            let (factor_base, factor_exponent) = integer_power_parts(&factor);
            let existing = merged
                .iter_mut()
                .find(|last| integer_power_parts(last).0 == factor_base);
            match existing {
                Some(slot) => {
                    let (base, exponent) = integer_power_parts(slot);
                    let sum = Term::Op(
                        OpKind::Pow,
                        vec![base, Term::Num(Value::from_int(exponent + factor_exponent))],
                    );
                    *slot = reduce_power(&sum);
                }
                None => merged.push(factor),
            }
        }
        // A pair like `x*x^(-1)` merges to `x^0`, which is not a factor at all.
        self.factors = merged
            .into_iter()
            .filter(|factor| !is_one(factor))
            .collect();
    }

    /// Removes the factor at `position` from this product.
    #[must_use]
    pub fn without(&self, position: usize) -> Self {
        let mut factors = self.factors.clone();
        factors.remove(position);
        let mut product = Self {
            coeff: self.coeff,
            factors,
        };
        product.finish();
        product
    }

    /// Renders the product, placing a fractional coefficient where it reads
    /// best: `a/3` rather than `1/3*a`.
    ///
    /// Negative integer powers move into the denominator, the way Maple writes
    /// them: `2*x^(-1)` is `2/x` and `x^(-1)*y^(-2)` is `1/(x*y^2)`.
    pub fn display(&self, digits: usize) -> String {
        let mut numerator = Vec::new();
        let mut denominator = Vec::new();
        for factor in &self.factors {
            if let Some((base, exponent)) = reciprocal_power(factor) {
                denominator.push(positive_power_text(base, exponent, digits));
            } else {
                numerator.push(factor_text(factor, digits));
            }
        }

        let number = format_value(&self.coeff, digits);
        if self.factors.is_empty() || number == "0" {
            return number;
        }

        let body = numerator.join("*");
        if denominator.is_empty() {
            if let Value::Exact(r) = &self.coeff
                && r.den != 1
                && r.num.abs() == 1
            {
                let sign = if r.num < 0 { "-" } else { "" };
                return format!("{sign}{body}/{}", r.den);
            }
            return if number == "1" {
                body
            } else if number == "-1" {
                format!("-{body}")
            } else {
                format!("{number}*{body}")
            };
        }

        // Keep the coefficient in the numerator and any fractional part in the
        // denominator: `2/(3*x)` rather than `(2/3)/x` or `2*1/(3*x)`.
        let (head, coeff_den) = match &self.coeff {
            Value::Exact(r) => {
                let sign = if r.num < 0 { "-" } else { "" };
                let magnitude = r.num.unsigned_abs();
                let head = if magnitude == 1 {
                    sign.to_owned()
                } else {
                    format!("{sign}{magnitude}")
                };
                let den = if r.den == 1 {
                    String::new()
                } else {
                    r.den.to_string()
                };
                (head, den)
            }
            _ => (number, String::new()),
        };

        let mut top = head;
        if !body.is_empty() {
            if !top.is_empty() && top != "-" {
                top.push('*');
            }
            top.push_str(&body);
        }
        if top.is_empty() {
            top.push('1');
        } else if top == "-" {
            top.push('1');
        }

        let mut parts = Vec::with_capacity(denominator.len() + 1);
        if !coeff_den.is_empty() {
            parts.push(coeff_den);
        }
        parts.extend(denominator);
        let bottom = if parts.len() == 1 {
            parts.remove(0)
        } else {
            format!("({})", parts.join("*"))
        };
        format!("{top}/{bottom}")
    }
}

/// Whether a term carries a decimal literal — the user asked for an inexact
/// value, so `sin(0.5)*a` folds while `sin(1)*a` keeps the call.
fn has_decimal(term: &Term) -> bool {
    match term {
        Term::Num(value) => !value.is_exact(),
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(has_decimal),
        Term::Const(_) | Term::Var(_) => false,
    }
}

/// Splits a sum into signed products: `a-b+c` yields `a`, `-b`, `c`.
///
/// With `expand_sums` off, only the outermost `+` chain is split and each of
/// its operands stays whole, so `(a+b)+2*(a+b)` still exposes `(a+b)` as a
/// factor on both sides. When nothing turns out to be shared,
/// [`distribute`] expands those sums in a second pass.
pub fn collect_sum(term: &Term, positive: bool, expand_sums: bool, out: &mut Vec<Product>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                if expand_sums {
                    collect_sum(arg, positive, expand_sums, out);
                } else {
                    out.push(signed_product(arg, positive));
                }
            }
        }
        Term::Op(OpKind::Sub, args) => {
            if let (Some(first), Some(second)) = (args.first(), args.get(1)) {
                collect_sum(first, positive, expand_sums, out);
                collect_sum(second, !positive, expand_sums, out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            if let Some(arg) = args.first() {
                collect_sum(arg, !positive, expand_sums, out);
            }
        }
        leaf => out.push(signed_product(leaf, positive)),
    }
}

/// `term` as a product, with its coefficient negated when it is subtracted.
pub fn signed_product(term: &Term, positive: bool) -> Product {
    let mut product = Product::of(term);
    if !positive {
        product.coeff = product.coeff.neg();
    }
    product
}

/// Multiplies a sum factor out: `2*(a+b)` becomes the terms `2*a` and `2*b`.
pub fn distribute(product: &Product) -> Vec<Product> {
    let position = product
        .factors
        .iter()
        .position(|factor| matches!(factor, Term::Op(OpKind::Add | OpKind::Sub | OpKind::Neg, _)));
    let Some(position) = position else {
        return vec![product.clone()];
    };

    let mut terms = Vec::new();
    collect_sum(&product.factors[position], true, true, &mut terms);
    terms
        .into_iter()
        .map(|term| {
            let mut merged = product.without(position);
            merged.coeff = merged.coeff.mul(term.coeff);
            merged.factors.extend(term.factors);
            merged.finish();
            merged
        })
        .collect()
}

/// Factor keys every product has in common.
///
/// Factors are normalised (one entry per base), so every key occurs at most
/// once per product.
pub fn common_factors(products: &[Product]) -> Vec<String> {
    if products.len() < 2 {
        return Vec::new();
    }
    let mut shared: Vec<String> = products[0]
        .factors
        .iter()
        .map(term_key)
        .collect::<Vec<String>>();
    for product in &products[1..] {
        shared.retain(|key| product.factors.iter().any(|f| term_key(f) == *key));
    }
    shared
}

/// Peels a shared factor off every product: `(a+b) + 2*(a+b)` leaves `1` and `2`.
pub fn split_common(products: &[Product], shared: &[String]) -> (Vec<Term>, Vec<Product>) {
    let mut common: Vec<Term> = Vec::new();
    for key in shared {
        if let Some(position) = products[0].factors.iter().position(|f| term_key(f) == *key) {
            common.push(products[0].factors[position].clone());
        }
    }

    let mut remainders = Vec::with_capacity(products.len());
    for product in products {
        let mut remainder = product.clone();
        for key in shared {
            if let Some(position) = remainder
                .factors
                .iter()
                .position(|factor| term_key(factor) == *key)
            {
                remainder = remainder.without(position);
            }
        }
        remainders.push(remainder);
    }
    (common, remainders)
}

/// Builds the term `p1 + p2 + …` for a list of products.
pub fn sum_term(products: &[Product]) -> Term {
    let mut iter = products.iter().map(product_term);
    let Some(first) = iter.next() else {
        return Term::Num(Value::from_int(0));
    };
    iter.fold(first, |acc, next| Term::Op(OpKind::Add, vec![acc, next]))
}

/// Rebuilds the term a product came from.
/// Rebuilds the term a product came from.
pub fn product_term(product: &Product) -> Term {
    let mut factors = product.factors.clone();
    if product.coeff != Value::from_int(1) {
        factors.insert(0, Term::Num(product.coeff));
    }
    match factors.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => factors.remove(0),
        _ => Term::Op(OpKind::Mul, factors),
    }
}

/// Whether a value is negative, without materialising `-value`.
pub fn is_negative(value: &Value) -> bool {
    match value {
        Value::Exact(r) => r.num < 0,
        Value::Radical(a) => {
            a.rational_part().num < 0
                || (a.rational_part().num == 0 && a.surd_coefficient().num < 0)
        }
        Value::Float(f) => *f < 0.0,
        Value::Complex(re, _) => re.rational_part().num < 0,
        Value::FloatComplex(re, _) => *re < 0.0,
    }
}

/// Adds two coefficients, or `None` when they live in different radical fields
/// (`sqrt(2)` and `sqrt(3)`): such terms then stay apart rather than collapsing
/// to a decimal, the way Maple keeps `sqrt(2)+sqrt(3)` symbolic.
fn add_coeff(a: Value, b: Value) -> Option<Value> {
    if a.is_exact() && b.is_exact() && (a.has_surd() || b.has_surd()) {
        a.add_exact(b)
    } else {
        Some(a.add(b))
    }
}

/// Groups summands into like terms, cancelling any whose coefficient drops to
/// zero, and keeps the order they arrived in.
///
/// Unlike [`simplify_sum`] this neither distributes nor extracts common
/// factors: an already expanded sum must stay expanded.
fn group_summands(summands: Vec<Term>) -> Vec<Product> {
    let mut groups: Vec<Product> = Vec::new();
    for term in summands {
        let product = Product::of(&term);
        let key = product_key(&product);
        match groups.iter().position(|group| product_key(group) == key) {
            Some(index) => match add_coeff(groups[index].coeff, product.coeff) {
                Some(coeff) => groups[index].coeff = coeff,
                // `sqrt(2)*I + sqrt(3)*I`: the coefficients have no common
                // field, so the terms stay apart instead of going inexact.
                None => groups.push(product),
            },
            None => groups.push(product),
        }
    }
    groups.retain(|group| !group.coeff.is_zero());
    groups
}

/// The summands of a product that has already been distributed, grouped into
/// like terms but not reordered — [`expand`] multiplies sums together step by
/// step and keeps the intermediate order.
///
/// [`expand`]: crate::symbolic::expand::expand
pub fn merge_summands(summands: Vec<Term>) -> Vec<Term> {
    group_summands(summands).iter().map(product_term).collect()
}

/// The sum `p1+p2+…` of the given summands, like terms merged and trailing
/// constants last: `x^2+2*x+1`, the way Maple orders an expansion.
pub fn collect_summands(summands: Vec<Term>) -> Term {
    let mut groups = group_summands(summands);
    groups.sort_by(|a, b| {
        (a.factors.is_empty(), product_key(a)).cmp(&(b.factors.is_empty(), product_key(b)))
    });
    sum_term(&groups)
}

/// Sums products: shared factors first, then like terms after expansion.
pub fn simplify_sum(products: Vec<Product>, digits: usize) -> String {
    if products.len() > 1 {
        let shared = common_factors(&products);
        if !shared.is_empty() {
            let (common, remainders) = split_common(&products, &shared);
            if remainders.iter().all(|r| r.factors.is_empty()) {
                // `a + 2*a` — only coefficients are left, so they add up:
                // `3*a`. Coefficients in different radical fields cannot meet
                // (`sqrt(2)*I + sqrt(3)*I`); then the sum stays un-factored and
                // the loop below keeps the terms apart.
                if let Some(coeff) = remainders
                    .iter()
                    .try_fold(Value::from_int(0), |acc, r| add_coeff(acc, r.coeff))
                {
                    let mut factored = Product {
                        coeff,
                        factors: common,
                    };
                    factored.finish();
                    return factored.display(digits);
                }
            } else {
                // `a*(a+b) + a` — the rest is still an expression: `a*((a+b)+1)`.
                let mut factored = Product {
                    coeff: Value::from_int(1),
                    factors: common,
                };
                factored.finish();
                let rest = if remainders.len() == 1 {
                    render_at(&product_term(&remainders[0]), PREC_ATOM, digits)
                } else {
                    format!("({})", simplify(&sum_term(&remainders), digits))
                };
                if factored.factors.is_empty() {
                    return rest;
                }
                return format!("{}*{rest}", factored.display(digits));
            }
        }
    }

    // No shared factor: expand sums so like terms can meet, then group.
    group_sum(products, digits, false)
}

/// Groups the distributed products into like terms and renders them, with
/// constants trailing the way Maple orders a sum.
///
/// With `maple` on, the terms come out in Maple's expansion order instead of
/// the engine's canonical one: descending total degree, then descending
/// lexicographic on the variables, so `a^2+2*a*b+b^2` rather than
/// `a^2+b^2+2*a*b`. Only [`simplify_expanded`] asks for it, so a sum the user
/// typed keeps the engine's own order.
fn group_sum(products: Vec<Product>, digits: usize, maple: bool) -> String {
    let mut expanded: Vec<Product> = Vec::new();
    for product in &products {
        expanded.extend(distribute(product));
    }

    let mut groups: Vec<Product> = Vec::new();
    for product in expanded {
        let key = product_key(&product);
        match groups.iter().position(|group| product_key(group) == key) {
            Some(index) => match add_coeff(groups[index].coeff, product.coeff) {
                Some(coeff) => groups[index].coeff = coeff,
                // `sqrt(2)*I + sqrt(3)*I`: the coefficients have no common
                // field, so the terms stay apart instead of going inexact.
                None => groups.push(product),
            },
            None => groups.push(product),
        }
    }
    groups.retain(|group| !group.coeff.is_zero());
    if groups.is_empty() {
        return "0".to_owned();
    }
    if groups.len() == 1 {
        return groups[0].display(digits);
    }

    // Constants trail a sum, the way Maple orders them: `2*a+1`, not `1+2*a`.
    if maple {
        groups.sort_by(maple_order);
        for group in &mut groups {
            group.factors.sort_by_key(factor_rank);
        }
    } else {
        groups.sort_by(|a, b| {
            (a.factors.is_empty(), product_key(a)).cmp(&(b.factors.is_empty(), product_key(b)))
        });
    }
    let mut out = String::new();
    for (index, group) in groups.iter().enumerate() {
        let factored = !group.factors.is_empty();
        let negative = is_negative(&group.coeff) && factored;
        let group = if negative {
            Product {
                coeff: group.coeff.neg(),
                factors: group.factors.clone(),
            }
        } else {
            group.clone()
        };
        let body = group.display(digits);
        // A factored term had its coefficient negated above, so the sign is
        // ours to place. A bare constant keeps its own sign in `body` — `x+(-1)`
        // is `x-1`, and it is never negated, which would corrupt a complex
        // constant like `-1+2*I`.
        let self_negative = !factored && body.starts_with('-');
        if index > 0 {
            if negative {
                out.push('-');
            } else if factored || !self_negative {
                out.push('+');
            }
        } else if negative {
            out.push('-');
        }
        out.push_str(&body);
    }
    out
}

/// Maple's order for an expanded sum: higher total degree first, ties broken by
/// the variable exponents read in name order, higher first.
///
/// `a^2` outranks `2*a*b`, which outranks `b^2`; a constant comes last. Factors
/// that are not powers of a variable (`sin(x)`, `1/c`, a bracketed sum) do not
/// count towards the degree, so such terms sort by the engine's key after the
/// polynomial ones.
fn maple_order(a: &Product, b: &Product) -> Ordering {
    let (degree_a, vars_a) = exponent_vector(a);
    let (degree_b, vars_b) = exponent_vector(b);
    degree_b
        .cmp(&degree_a)
        .then_with(|| compare_exponents(&vars_a, &vars_b))
        .then_with(|| a.factors.is_empty().cmp(&b.factors.is_empty()))
        .then_with(|| product_key(a).cmp(&product_key(b)))
}

/// Maple's factor order inside one term: powers of a variable come first, in
/// variable-name order, so the term reads `a^2*b` rather than `b*a^2`; anything
/// else follows in the engine's canonical order.
fn factor_rank(term: &Term) -> (u8, String) {
    let (base, _) = power_parts(term);
    if let Term::Var(name) = &base {
        (0, name.clone())
    } else {
        (1, base_key(term))
    }
}

/// The total degree of a product and its per-variable exponents, by name.
fn exponent_vector(product: &Product) -> (i128, Vec<(String, i128)>) {
    let mut vars: Vec<(String, i128)> = Vec::new();
    let mut degree = 0;
    for factor in &product.factors {
        let (base, exponent) = power_parts(factor);
        if let Term::Var(name) = &base {
            degree += exponent;
            match vars.iter_mut().find(|(seen, _)| seen == name) {
                Some((_, total)) => *total += exponent,
                None => vars.push((name.clone(), exponent)),
            }
        }
    }
    vars.sort_by(|a, b| a.0.cmp(&b.0));
    (degree, vars)
}

/// Compares two exponent vectors as Maple reads them: walk the variables in
/// name order and let the first one that differs decide, higher exponent first.
/// A variable missing on one side counts as exponent zero.
fn compare_exponents(a: &[(String, i128)], b: &[(String, i128)]) -> Ordering {
    let (mut i, mut j) = (0, 0);
    loop {
        match (a.get(i), b.get(j)) {
            (Some((name_a, exp_a)), Some((name_b, exp_b))) => match name_a.cmp(name_b) {
                Ordering::Less => return Ordering::Less,
                Ordering::Greater => return Ordering::Greater,
                Ordering::Equal => {
                    if exp_a != exp_b {
                        return exp_b.cmp(exp_a);
                    }
                    i += 1;
                    j += 1;
                }
            },
            (Some(_), None) => return Ordering::Less,
            (None, Some(_)) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

/// Renders a term that is already expanded: the sum is grouped and printed
/// with no common factors pulled out, so `x*y+x` stays `x*y+x`.
pub fn simplify_expanded(term: &Term, digits: usize) -> String {
    let mut products = Vec::new();
    collect_sum(term, true, false, &mut products);
    group_sum(products, digits, true)
}

/// A canonical string; two products with the same key are like terms.
pub fn product_key(product: &Product) -> String {
    product
        .factors
        .iter()
        .map(term_key)
        .collect::<Vec<String>>()
        .join("|")
}

/// A factor of a product: simplified when it is a sum, parenthesised when it
/// binds looser than `*`. Never re-simplifies the whole product, so printing
/// cannot recurse into itself.

pub fn simplify(term: &Term, digits: usize) -> String {
    // An expanded sum prints as a sum of products with nothing factored out.
    if let Some(content) = expand::expanded(term) {
        return simplify_expanded(content, digits);
    }
    // A collected sum prints structurally, so its coefficients stay factored.
    if let Some(content) = crate::symbolic::collect::collected(term) {
        return raw_render(content, digits);
    }
    // An absolute factorization keeps the factor order `evala` chose.
    if let Some(content) = crate::symbolic::absolute_factor::inert(term) {
        return crate::symbolic::absolute_factor::render_marked(content, digits);
    }
    // A held exact answer prints as the expression it protects.
    if let Some(content) = crate::symbolic::simplify_options::held(term) {
        return raw_render(content, digits);
    }
    // A `rand(a..b)` procedure prints as its definition, not as a function call.
    if let Term::Call(name, _) = term
        && name == "__rand_generator"
    {
        return raw_render(term, digits);
    }
    // A bivariate polynomial returned from `modp2` keeps its printed term order.
    if let Term::Call(name, _) = term
        && name == "__modp2_plain"
    {
        return raw_render(term, digits);
    }
    if let Term::Op(OpKind::Add | OpKind::Sub, _) = term {
        let mut products = Vec::new();
        collect_sum(term, true, false, &mut products);
        return simplify_sum(products, digits);
    }
    // `a mod b` is a call node that reads as an infix word operator.
    if let Term::Call(name, args) = term
        && name == "mod"
        && args.len() == 2
    {
        return raw_render(term, digits);
    }
    // `x=2` is a call node that reads as an infix equation, and `a..b` reads as
    // an infix range; neither should be taken for a parenthesised factor.
    if let Term::Call(name, args) = term
        && (name == "eq" || name == "..")
        && args.len() == 2
    {
        return raw_render(term, digits);
    }
    // Relations, type assertions and `assuming` are infix too; without this
    // they would be taken for factors and wrapped in parentheses.
    if let Term::Call(name, args) = term
        && args.len() == 2
        && matches!(
            name.as_str(),
            "lt" | "gt" | "le" | "ge" | "ne" | "::" | "and" | "or" | "assuming"
        )
    {
        return raw_render(term, digits);
    }
    // An expression sequence displays each operand, simplified on its own.
    if let Term::Call(name, args) = term
        && name == "exprseq"
    {
        return args
            .iter()
            .map(|argument| simplify(argument, digits))
            .collect::<Vec<_>>()
            .join(", ");
    }
    Product::of(term).display(digits)
}

/// The identity of a factor for merging purposes: `a^3` merges with `a^4`
/// because both are powers of `a`.
/// The identity of a factor for merging purposes: `a^3` merges with `a^4`
/// because both are powers of `a`.
pub fn base_key(term: &Term) -> String {
    term_key(&power_parts(term).0)
}

/// The trivial powers, matching Maple: `a^0` is `1` and `a^1` is `a`.
///
/// Only an exact integer exponent is rewritten, so `a^(1/2)` and `a^b` keep
/// their shape.
fn reduce_power(term: &Term) -> Term {
    let Term::Op(OpKind::Pow, args) = term else {
        return term.clone();
    };
    let (Some(base), Some(Term::Num(Value::Exact(exponent)))) = (args.first(), args.get(1)) else {
        return term.clone();
    };
    if exponent.den != 1 {
        return term.clone();
    }
    match exponent.num {
        0 => Term::Num(Value::from_int(1)),
        1 => base.clone(),
        _ => term.clone(),
    }
}

/// Whether a term is the exact number `1`.
fn is_one(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(r)) if r.num == 1 && r.den == 1)
}

/// The base and exact integer exponent of a power, including negative
/// exponents: `x^(-2)` is `(x, -2)`.
///
/// Fractional and symbolic exponents leave the term whole, so `x^(1/2)` is not
/// mistaken for a plain power of `x`.
fn integer_power_parts(term: &Term) -> (Term, i128) {
    if let Term::Op(OpKind::Pow, args) = term
        && let (Some(base), Some(exponent)) = (args.first(), args.get(1))
        && let Ok(Some(Value::Exact(r))) = collapse(exponent)
        && r.den == 1
    {
        return (base.clone(), r.num);
    }
    (term.clone(), 1)
}

/// The base and exponent of a power term, or the term itself with exponent 1.
///
/// Only small positive integer exponents are unwrapped; anything else keeps
/// the `a^b` shape so `a^(1/2)` is never mistaken for a plain square.
pub fn power_parts(term: &Term) -> (Term, i128) {
    if let Term::Op(OpKind::Pow, args) = term
        && let (Some(base), Some(exponent)) = (args.first(), args.get(1))
        && let Term::Num(Value::Exact(r)) = exponent
        && r.den == 1
        && (1_i128..=64).contains(&r.num)
    {
        return (base.clone(), r.num);
    }
    (term.clone(), 1)
}

/// A canonical string for a term; two terms with the same key are identical.
pub fn term_key(term: &Term) -> String {
    match term {
        Term::Num(value) => format!("n{}", format_value(value, 17)),
        Term::Const(name) => format!("c{name}"),
        Term::Var(name) => format!("v{name}"),
        Term::Op(op, args) => {
            let mut key = format!("o{}(", symbol_of(*op));
            for arg in args {
                key.push_str(&term_key(arg));
                key.push(',');
            }
            key.push(')');
            key
        }
        Term::Call(name, args) => {
            let mut key = format!("f{name}(");
            for arg in args {
                key.push_str(&term_key(arg));
                key.push(',');
            }
            key.push(')');
            key
        }
    }
}

/// The character a structural key uses for an operator.
pub const fn symbol_of(op: OpKind) -> char {
    match op {
        OpKind::Add => '+',
        OpKind::Sub => '-',
        OpKind::Mul => '*',
        OpKind::Div => '/',
        OpKind::Pow => '^',
        OpKind::Mod => '%',
        OpKind::Neg => '~',
    }
}

/// Print order for a product factor. `csgn` reads best in front of the factor
/// it qualifies (`csgn(x)*x`, the way Maple writes `sqrt(x^2)`), so it ties
/// with a plain symbol and its name breaks the tie.
fn factor_order(term: &Term) -> u8 {
    if matches!(term, Term::Call(name, _) if name == "csgn") {
        return 0;
    }
    rank_of(term)
}

/// Print order: symbols first, then constants, powers, calls, and the rest.
pub const fn rank_of(term: &Term) -> u8 {
    match term {
        Term::Var(_) => 0,
        Term::Const(_) => 1,
        Term::Op(OpKind::Pow, _) => 2,
        Term::Call(_, _) => 3,
        _ => 4,
    }
}
