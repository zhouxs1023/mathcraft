//! Trigonometric simplification: `simplify(f, trig)`.
//!
//! Maple's `simplify/trig` uses the Pythagorean relations to rewrite a
//! trigonometric expression at a common angle:
//!
//! ```text
//! simplify(sin(x)^2+cos(x)^2, trig)          -> 1
//! simplify(cosh(x)^2-sinh(x)^2, trig)        -> 1
//! simplify(cos(2*x)+sin(x)^2, trig)          -> cos(x)^2
//! simplify(sin(x)*cos(x)^2-cos(x)^3+cos(x), trig)
//!                                            -> cos(x)*sin(x)*(cos(x)+sin(x))
//! simplify((1-cos(x)^2+sin(x)*cos(x))
//!          /(sin(x)*cos(x)+cos(x)^2), trig)  -> tan(x)
//! ```
//!
//! Two rules of thumb keep the result faithful to Maple's help page: multiple
//! angles are pulled back to the greatest common angle only when the
//! expression actually holds more than one multiple, and a bare `sin(x)^n` is
//! left alone — the help page's own `simplify((sin(x)^3, sin(x)^4), trig)`
//! returns the two expressions unchanged. Unlike the one-argument
//! [`crate::symbolic::identity::simplify`], this path never introduces a
//! double angle such as `sin(2*x)`.
//!
//! ```text
//! text --unify angles--> common angle --Pythagoras--> factor --choose--> answer
//! ```

use crate::dag::symbol::OpKind;
use crate::symbolic::expand;
use crate::symbolic::pipeline::Term;
use crate::symbolic::render::raw_render;
use crate::symbolic::simplify::{
    Product, base_key, collect_summands, power_parts, product_term, signed_product,
};
use crate::symbolic::value::{Rat, Value};

/// The largest multiple-angle expansion we attempt. Beyond this the expression
/// would grow without telling the user anything new, so the original call is
/// kept.
const MAX_MULTIPLE: i128 = 16;

/// A guard for the recursive simplify/factor loop.
const MAX_DEPTH: usize = 32;

/// `simplify(f, trig)` — rewrite `f` with the trigonometric identities Maple's
/// `simplify/trig` uses.
#[must_use]
pub fn simplify(term: &Term) -> Term {
    let unified = unify(term);
    let mut best = core(&unified, true, 0);
    for candidate in [
        core(&unified, false, 0),
        core(term, true, 0),
        core(term, false, 0),
    ] {
        if cheaper(&candidate, &best) {
            best = candidate;
        }
    }
    best
}

/// Whether `candidate` is a simpler spelling than `best`: fewer syntax nodes
/// first, then fewer printed characters.
fn cheaper(candidate: &Term, best: &Term) -> bool {
    let candidate_nodes = nodes(candidate);
    let best_nodes = nodes(best);
    if candidate_nodes != best_nodes {
        return candidate_nodes < best_nodes;
    }
    raw_render(candidate, 10).len() < raw_render(best, 10).len()
}

/// The number of nodes in a term.
fn nodes(term: &Term) -> usize {
    match term {
        Term::Num(_) | Term::Const(_) | Term::Var(_) => 1,
        Term::Op(_, args) | Term::Call(_, args) => 1 + args.iter().map(nodes).sum::<usize>(),
    }
}

// ---------------------------------------------------------------------------
// Common angles
// ---------------------------------------------------------------------------

/// The two families whose squares satisfy a Pythagorean relation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Circular,
    Hyperbolic,
}

impl Unit {
    const fn functions(self) -> &'static [&'static str] {
        match self {
            Self::Circular => &["sin", "cos"],
            Self::Hyperbolic => &["sinh", "cosh"],
        }
    }

    const fn sine(self) -> &'static str {
        match self {
            Self::Circular => "sin",
            Self::Hyperbolic => "sinh",
        }
    }

    const fn cosine(self) -> &'static str {
        match self {
            Self::Circular => "cos",
            Self::Hyperbolic => "cosh",
        }
    }
}

/// A common angle for one base and the step that turns each original angle into
/// an integer multiple of it.
struct Plan {
    /// The angle every call in the group is rewritten to.
    common: Term,
    /// The rational step; `angle / step` is the integer multiple.
    step: Rat,
}

/// Rewrites multiple angles to a common angle, family by family.
fn unify(term: &Term) -> Term {
    let descended = match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(unify).collect()),
        Term::Call(name, args) => {
            if is_trig_name(name) {
                term.clone()
            } else {
                Term::Call(name.clone(), args.iter().map(unify).collect())
            }
        }
        _ => term.clone(),
    };
    let mut result = descended;
    for unit in [Unit::Circular, Unit::Hyperbolic] {
        let angles = collect_angles(&result, unit);
        if angles.is_empty() {
            continue;
        }
        let plans = make_plans(&angles);
        if plans.is_empty() {
            continue;
        }
        result = rewrite_calls(&result, unit, &plans);
    }
    result
}

/// Every angle passed to a `sin`/`cos` (or `sinh`/`cosh`) call in `term`.
fn collect_angles(term: &Term, unit: Unit) -> Vec<Term> {
    let mut out = Vec::new();
    gather_angles(term, unit, &mut out);
    out
}

fn gather_angles(term: &Term, unit: Unit, out: &mut Vec<Term>) {
    match term {
        Term::Call(name, args) if args.len() == 1 && unit.functions().contains(&name.as_str()) => {
            out.push(args[0].clone());
        }
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                gather_angles(arg, unit, out);
            }
        }
        _ => {}
    }
}

/// Builds the common-angle plan for each distinct base seen in `angles`.
fn make_plans(angles: &[Term]) -> Vec<(String, Plan)> {
    let mut groups: Vec<(String, Term, Vec<Rat>)> = Vec::new();
    for angle in angles {
        let Some((coefficient, base)) = split_angle(angle) else {
            continue;
        };
        let key = base_key(&base);
        match groups.iter_mut().find(|(seen, _, _)| *seen == key) {
            Some((_, _, coefficients)) => coefficients.push(coefficient),
            None => groups.push((key, base, vec![coefficient])),
        }
    }

    let mut plans = Vec::new();
    for (key, base, coefficients) in groups {
        let Some(step) = rational_gcd(&coefficients) else {
            continue;
        };
        let common = scale_by(step, base);
        plans.push((key, Plan { common, step }));
    }
    plans
}

/// Rewrites each call whose angle belongs to a plan.
fn rewrite_calls(term: &Term, unit: Unit, plans: &[(String, Plan)]) -> Term {
    match term {
        Term::Call(name, args) if args.len() == 1 && unit.functions().contains(&name.as_str()) => {
            let Some((coefficient, base)) = split_angle(&args[0]) else {
                return term.clone();
            };
            let key = base_key(&base);
            let Some((_, plan)) = plans.iter().find(|(seen, _)| *seen == key) else {
                return term.clone();
            };
            let Some(multiple) = coefficient.div(plan.step) else {
                return term.clone();
            };
            if multiple.den != 1 {
                return term.clone();
            }
            let multiple = multiple.num;
            if multiple == 1 || multiple.abs() > MAX_MULTIPLE {
                return term.clone();
            }
            let (sine, cosine) = multiple_pair(multiple, &plan.common, unit);
            match name.as_str() {
                "sin" | "sinh" => sine,
                "cos" | "cosh" => cosine,
                _ => term.clone(),
            }
        }
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter()
                .map(|arg| rewrite_calls(arg, unit, plans))
                .collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter()
                .map(|arg| rewrite_calls(arg, unit, plans))
                .collect(),
        ),
        _ => term.clone(),
    }
}

/// Splits an angle into a rational coefficient and a base expression:
/// `3*x/2` becomes `(3/2, x)`.
fn split_angle(term: &Term) -> Option<(Rat, Term)> {
    match term {
        Term::Num(Value::Exact(value)) => Some((*value, Term::Num(Value::from_int(1)))),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            let (coefficient, base) = split_angle(&args[0])?;
            Some((coefficient.neg()?, base))
        }
        Term::Op(OpKind::Mul, args) => {
            let mut coefficient = Rat::from_int(1);
            let mut rest = Vec::new();
            for arg in args {
                if let Term::Num(Value::Exact(value)) = arg {
                    coefficient = coefficient.mul(*value)?;
                } else {
                    rest.push(arg.clone());
                }
            }
            match rest.len() {
                0 => Some((coefficient, Term::Num(Value::from_int(1)))),
                1 => {
                    let (inner, base) = split_angle(&rest[0])?;
                    Some((coefficient.mul(inner)?, base))
                }
                _ => Some((coefficient, product_from_terms(rest))),
            }
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let (coefficient, base) = split_angle(&args[0])?;
            let Term::Num(Value::Exact(denominator)) = &args[1] else {
                return None;
            };
            Some((coefficient.div(*denominator)?, base))
        }
        _ => Some((Rat::from_int(1), term.clone())),
    }
}

/// The greatest positive rational that divides every coefficient integrally.
fn rational_gcd(values: &[Rat]) -> Option<Rat> {
    let mut denominator: i128 = 1;
    for value in values {
        denominator = lcm(denominator, value.den)?;
    }
    let mut divisor: i128 = 0;
    for value in values {
        let scaled = value.num.checked_mul(denominator / value.den)?.abs();
        divisor = gcd(divisor, scaled);
    }
    if divisor == 0 {
        return None;
    }
    Rat::new(divisor, denominator)
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a.abs()
}

fn lcm(a: i128, b: i128) -> Option<i128> {
    (a / gcd(a, b)).checked_mul(b.abs())
}

fn scale_by(coefficient: Rat, base: Term) -> Term {
    if coefficient == Rat::from_int(1) {
        base
    } else {
        product_from_terms(vec![Term::Num(Value::Exact(coefficient)), base])
    }
}

/// `sin(n*u)` and `cos(n*u)` (or the hyperbolic pair) expanded in `sin(u)` and
/// `cos(u)`.
fn multiple_pair(n: i128, angle: &Term, unit: Unit) -> (Term, Term) {
    if n == 0 {
        return (Term::Num(Value::from_int(0)), Term::Num(Value::from_int(1)));
    }
    if n < 0 {
        let (sine, cosine) = multiple_pair(-n, angle, unit);
        return (negate(&sine), cosine);
    }

    let sine = call(unit.sine(), angle.clone());
    let cosine = call(unit.cosine(), angle.clone());
    let (mut current_sine, mut current_cosine) = (sine.clone(), cosine.clone());
    for _ in 1..n {
        let next_sine = add_plain(
            &multiply_plain(&current_sine, &cosine),
            &multiply_plain(&current_cosine, &sine),
        );
        let next_cosine = if unit == Unit::Circular {
            subtract_plain(
                &multiply_plain(&current_cosine, &cosine),
                &multiply_plain(&current_sine, &sine),
            )
        } else {
            add_plain(
                &multiply_plain(&current_cosine, &cosine),
                &multiply_plain(&current_sine, &sine),
            )
        };
        current_sine = next_sine;
        current_cosine = next_cosine;
    }
    (current_sine, current_cosine)
}

// ---------------------------------------------------------------------------
// Pythagorean simplification and factoring
// ---------------------------------------------------------------------------

/// Simplifies one node, with the recursive calls already handled.
fn core(term: &Term, factor: bool, depth: usize) -> Term {
    if depth > MAX_DEPTH {
        return term.clone();
    }
    match term {
        Term::Op(OpKind::Add | OpKind::Sub, _) => {
            // Distributing first puts every summand in the same monomial shape,
            // so `1-cos(x)^2` is visible even when the input nested it inside a
            // subtraction. Flattening before recursing keeps a nested sub-sum
            // from being factored on its own and hiding a relation that spans
            // the whole sum.
            let expanded = expand_plain(term);
            let mut items = Vec::new();
            flatten_signed(&expanded, true, &mut items);
            let lowered: Vec<(bool, Term)> = items
                .into_iter()
                .map(|(positive, item)| (positive, core(&item, factor, depth + 1)))
                .collect();
            let simplified = simplify_items(lowered);
            if factor {
                let factored = factor_common(&simplified);
                if factored != simplified {
                    return core(&factored, factor, depth + 1);
                }
            }
            simplified
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let numerator = core(&args[0], factor, depth + 1);
            let denominator = core(&args[1], factor, depth + 1);
            cancel_to_ratio(&numerator, &denominator)
        }
        Term::Op(OpKind::Mul, args) => {
            let lowered: Vec<Term> = args
                .iter()
                .map(|arg| core(arg, factor, depth + 1))
                .collect();
            product_from_terms(lowered)
        }
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter()
                .map(|arg| core(arg, factor, depth + 1))
                .collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter()
                .map(|arg| core(arg, factor, depth + 1))
                .collect(),
        ),
        _ => term.clone(),
    }
}

/// Collects like terms, applies the Pythagorean rules, and repeats until
/// nothing changes.
///
/// The loop starts from summands whose signs are already split off, so a bare
/// `-1` still reads as `-1` even though `collect_summands` would fold it into
/// a coefficient.
fn simplify_items(mut items: Vec<(bool, Term)>) -> Term {
    let mut current = term_from_items(&items);
    for _ in 0..16 {
        let changed = apply_rules(&mut items);
        let collected = collect_summands(
            items
                .iter()
                .map(|(positive, item)| {
                    if *positive {
                        item.clone()
                    } else {
                        negate(item)
                    }
                })
                .collect(),
        );
        if !changed && collected == current {
            return collected;
        }
        current = collected;
        items = Vec::new();
        flatten_signed(&current, true, &mut items);
    }
    current
}

/// Rebuilds a sum from signed summands, keeping the signs in the tree so
/// [`flatten_signed`] can recover them on the next pass.
fn term_from_items(items: &[(bool, Term)]) -> Term {
    match items.len() {
        0 => zero(),
        1 => {
            let (positive, item) = &items[0];
            if *positive {
                item.clone()
            } else {
                negate(item)
            }
        }
        _ => {
            let mut terms = Vec::with_capacity(items.len());
            for (positive, item) in items {
                if *positive {
                    terms.push(item.clone());
                } else {
                    // `Neg` children make `flatten_signed` recover the signs.
                    terms.push(Term::Op(OpKind::Neg, vec![item.clone()]));
                }
            }
            Term::Op(OpKind::Add, terms)
        }
    }
}

/// Applies one identity rewrite, returning whether anything changed.
fn apply_rules(items: &mut Vec<(bool, Term)>) -> bool {
    let mut changed = false;
    loop {
        let mut applied = false;

        // sin^2(u)+cos^2(u) = 1, and the same with both signs flipped.
        'squares: for left in 0..items.len() {
            let Some((left_name, left_argument)) = trig_square(&items[left].1) else {
                continue;
            };
            for right in (left + 1)..items.len() {
                if items[right].0 != items[left].0 {
                    continue;
                }
                let Some((right_name, right_argument)) = trig_square(&items[right].1) else {
                    continue;
                };
                if left_name != right_name && left_argument == right_argument {
                    items[left] = (items[left].0, one());
                    items.remove(right);
                    applied = true;
                    changed = true;
                    break 'squares;
                }
            }
        }
        if applied {
            continue;
        }

        // 1 - sin^2(u) = cos^2(u) and 1 - cos^2(u) = sin^2(u).
        'circular_one: for left in 0..items.len() {
            if !items[left].0 || !is_one(&items[left].1) {
                continue;
            }
            for right in 0..items.len() {
                if right == left || items[right].0 {
                    continue;
                }
                let Some((name, argument)) = trig_square(&items[right].1) else {
                    continue;
                };
                let partner = if name == "sin" { "cos" } else { "sin" };
                items[left] = (true, square(call(partner, argument.clone())));
                items.remove(right);
                applied = true;
                changed = true;
                break 'circular_one;
            }
        }
        if applied {
            continue;
        }

        // cosh^2(u)-sinh^2(u) = 1 and the opposite order = -1.
        'hyperbolic_pair: for left in 0..items.len() {
            let Some((left_name, left_argument)) = hyper_square(&items[left].1) else {
                continue;
            };
            for right in (left + 1)..items.len() {
                if items[right].0 == items[left].0 {
                    continue;
                }
                let Some((right_name, right_argument)) = hyper_square(&items[right].1) else {
                    continue;
                };
                if left_name == right_name || left_argument != right_argument {
                    continue;
                }
                let cosine_positive = if left_name == "cosh" {
                    items[left].0
                } else {
                    items[right].0
                };
                items[left] = (cosine_positive, one());
                items.remove(right);
                applied = true;
                changed = true;
                break 'hyperbolic_pair;
            }
        }
        if applied {
            continue;
        }

        // 1 + sinh^2(u) = cosh^2(u).
        'sinh_one: for left in 0..items.len() {
            if !items[left].0 || !is_one(&items[left].1) {
                continue;
            }
            for right in 0..items.len() {
                if right == left || !items[right].0 {
                    continue;
                }
                let Some((name, argument)) = hyper_square(&items[right].1) else {
                    continue;
                };
                if name != "sinh" {
                    continue;
                }
                items[left] = (true, square(call("cosh", argument.clone())));
                items.remove(right);
                applied = true;
                changed = true;
                break 'sinh_one;
            }
        }
        if applied {
            continue;
        }

        // cosh^2(u)-1 = sinh^2(u).
        'cosh_one: for left in 0..items.len() {
            if !items[left].0 {
                continue;
            }
            let Some((name, argument)) = hyper_square(&items[left].1) else {
                continue;
            };
            if name != "cosh" {
                continue;
            }
            for right in 0..items.len() {
                if right == left || items[right].0 || !is_one(&items[right].1) {
                    continue;
                }
                items[left] = (true, square(call("sinh", argument.clone())));
                items.remove(right);
                applied = true;
                changed = true;
                break 'cosh_one;
            }
        }
        if applied {
            continue;
        }

        // 1 - cosh^2(u) = -sinh^2(u).
        'one_minus_cosh: for left in 0..items.len() {
            if !items[left].0 || !is_one(&items[left].1) {
                continue;
            }
            for right in 0..items.len() {
                if right == left || items[right].0 {
                    continue;
                }
                let Some((name, argument)) = hyper_square(&items[right].1) else {
                    continue;
                };
                if name != "cosh" {
                    continue;
                }
                items[left] = (false, square(call("sinh", argument.clone())));
                items.remove(right);
                applied = true;
                changed = true;
                break 'one_minus_cosh;
            }
        }
        if applied {
            continue;
        }

        break;
    }
    changed
}

/// Pulls out the highest power of every base shared by all summands.
fn factor_common(term: &Term) -> Term {
    if !matches!(term, Term::Op(OpKind::Add | OpKind::Sub, _)) {
        return term.clone();
    }
    let mut items = Vec::new();
    flatten_signed(term, true, &mut items);
    let products: Vec<Product> = items
        .into_iter()
        .map(|(positive, item)| signed_product(&item, positive))
        .collect();
    if products.len() < 2 {
        return term.clone();
    }
    let decompositions: Vec<Vec<Factor>> = products.iter().map(decompose).collect();
    let common = common_powers(&decompositions);
    if common.is_empty() {
        return term.clone();
    }

    let remainders: Vec<Term> = products
        .iter()
        .map(|product| product_from_terms(remainder_factors(product, &common, true)))
        .collect();
    let inner = collect_summands(remainders);
    if matches!(&inner, Term::Num(value) if value.is_zero()) {
        return zero();
    }

    let mut factors: Vec<Term> = common
        .iter()
        .map(|(_, base, exponent)| power(base.clone(), *exponent))
        .collect();
    if !is_one(&inner) {
        factors.push(inner);
    }
    product_from_terms(factors)
}

/// One base of a product together with its positive exponent.
struct Factor {
    key: String,
    base: Term,
    exponent: i128,
}

fn decompose(product: &Product) -> Vec<Factor> {
    let mut out: Vec<Factor> = Vec::new();
    for factor in product.factors() {
        let (base, exponent) = power_parts(factor);
        let key = base_key(&base);
        match out.iter_mut().find(|seen| seen.key == key) {
            Some(seen) => seen.exponent += exponent,
            None => out.push(Factor {
                key,
                base,
                exponent,
            }),
        }
    }
    out
}

/// The powers present in every decomposition, with the smallest exponent.
fn common_powers(decompositions: &[Vec<Factor>]) -> Vec<(String, Term, i128)> {
    let Some(first) = decompositions.first() else {
        return Vec::new();
    };
    let mut common: Vec<(String, Term, i128)> = first
        .iter()
        .map(|factor| (factor.key.clone(), factor.base.clone(), factor.exponent))
        .collect();
    for decomposition in &decompositions[1..] {
        common.retain_mut(|(key, _, exponent)| {
            match decomposition.iter().find(|factor| factor.key == *key) {
                Some(factor) => {
                    *exponent = (*exponent).min(factor.exponent);
                    true
                }
                None => false,
            }
        });
    }
    common.retain(|(_, _, exponent)| *exponent > 0);
    common
}

fn remainder_factors(
    product: &Product,
    common: &[(String, Term, i128)],
    include_coefficient: bool,
) -> Vec<Term> {
    let mut factors = Vec::new();
    if include_coefficient {
        let coefficient = product.coefficient();
        if coefficient != Value::from_int(1) {
            factors.push(Term::Num(coefficient));
        }
    }
    for factor in product.factors() {
        let (base, exponent) = power_parts(factor);
        let key = base_key(&base);
        let removed = common
            .iter()
            .find(|(seen, _, _)| *seen == key)
            .map_or(0, |(_, _, exponent)| *exponent);
        let remaining = exponent - removed;
        if remaining > 0 {
            factors.push(power(base, remaining));
        }
    }
    factors
}

/// Cancels the factors numerator and denominator share, then folds a bare
/// `sin(u)/cos(u)` into `tan(u)`.
fn cancel_to_ratio(numerator: &Term, denominator: &Term) -> Term {
    let top = Product::of(numerator);
    let bottom = Product::of(denominator);
    if bottom.coefficient().is_zero() {
        return Term::Op(OpKind::Div, vec![numerator.clone(), denominator.clone()]);
    }

    let decompositions = [decompose(&top), decompose(&bottom)];
    let common = common_powers(&decompositions);
    let top_factors = remainder_factors(&top, &common, false);
    let bottom_factors = remainder_factors(&bottom, &common, false);

    let ratio = top.coefficient().div(bottom.coefficient());
    let mut numerator_factors = Vec::new();
    if ratio != Value::from_int(1) {
        numerator_factors.push(Term::Num(ratio));
    }
    numerator_factors.extend(top_factors);
    let numerator = product_from_terms(numerator_factors);
    let denominator = product_from_terms(bottom_factors);
    to_ratio(numerator, denominator)
}

fn to_ratio(numerator: Term, denominator: Term) -> Term {
    if is_one(&denominator) {
        return numerator;
    }
    if numerator == denominator {
        return one();
    }
    if let (Some(top), Some(bottom)) = (trig_arg(&numerator, "sin"), trig_arg(&denominator, "cos"))
        && top == bottom
    {
        return call("tan", top.clone());
    }
    if let (Some(top), Some(bottom)) = (trig_arg(&numerator, "cos"), trig_arg(&denominator, "sin"))
        && top == bottom
    {
        return call("cot", top.clone());
    }
    Term::Op(OpKind::Div, vec![numerator, denominator])
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn is_trig_name(name: &str) -> bool {
    matches!(
        name,
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "sinh" | "cosh" | "tanh" | "coth"
    )
}

fn trig_square(term: &Term) -> Option<(&str, &Term)> {
    named_square(term, &["sin", "cos"])
}

fn hyper_square(term: &Term) -> Option<(&str, &Term)> {
    named_square(term, &["sinh", "cosh"])
}

fn named_square<'a>(term: &'a Term, names: &[&str]) -> Option<(&'a str, &'a Term)> {
    let Term::Op(OpKind::Pow, args) = term else {
        return None;
    };
    if args.len() != 2 || !is_int(&args[1], 2) {
        return None;
    }
    let Term::Call(name, inner) = &args[0] else {
        return None;
    };
    if inner.len() != 1 || !names.contains(&name.as_str()) {
        return None;
    }
    Some((name, &inner[0]))
}

fn trig_arg<'a>(term: &'a Term, name: &str) -> Option<&'a Term> {
    if let Term::Call(call_name, args) = term
        && call_name == name
        && args.len() == 1
    {
        return Some(&args[0]);
    }
    None
}

fn is_int(term: &Term, expected: i128) -> bool {
    matches!(term, Term::Num(value) if *value == Value::from_int(expected))
}

fn is_one(term: &Term) -> bool {
    is_int(term, 1)
}

fn one() -> Term {
    Term::Num(Value::from_int(1))
}

fn zero() -> Term {
    Term::Num(Value::from_int(0))
}

fn call(name: &str, argument: Term) -> Term {
    Term::Call(name.to_owned(), vec![argument])
}

fn square(term: Term) -> Term {
    power(term, 2)
}

fn power(base: Term, exponent: i128) -> Term {
    if exponent == 0 {
        return one();
    }
    if exponent == 1 {
        return base;
    }
    Term::Op(
        OpKind::Pow,
        vec![base, Term::Num(Value::Exact(Rat::from_int(exponent)))],
    )
}

fn negate(term: &Term) -> Term {
    match term {
        Term::Num(value) => Term::Num(value.neg()),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => args[0].clone(),
        _ => Term::Op(OpKind::Neg, vec![term.clone()]),
    }
}

fn flatten_signed(term: &Term, positive: bool, out: &mut Vec<(bool, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                flatten_signed(arg, positive, out);
            }
        }
        Term::Op(OpKind::Sub, args) => {
            if let (Some(first), Some(second)) = (args.first(), args.get(1)) {
                flatten_signed(first, positive, out);
                flatten_signed(second, !positive, out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            if let Some(arg) = args.first() {
                flatten_signed(arg, !positive, out);
            }
        }
        Term::Op(OpKind::Mul, args) => {
            // Collecting like terms leaves `-cos(x)^2` as the product
            // `-1*cos(x)^2`; pull that sign out so the square rules can see it.
            if let Some((index, value)) = args.iter().enumerate().find_map(|(index, arg)| {
                if let Term::Num(value) = arg
                    && crate::symbolic::simplify::is_negative(value)
                {
                    return Some((index, *value));
                }
                None
            }) {
                let mut rest = args.clone();
                let absolute = value.neg();
                if absolute == Value::from_int(1) {
                    rest.remove(index);
                } else {
                    rest[index] = Term::Num(absolute);
                }
                let rest = match rest.len() {
                    0 => one(),
                    1 => rest.remove(0),
                    _ => Term::Op(OpKind::Mul, rest),
                };
                out.push((!positive, rest));
            } else {
                out.push((positive, term.clone()));
            }
        }
        Term::Num(value) if crate::symbolic::simplify::is_negative(value) => {
            out.push((!positive, Term::Num(value.neg())));
        }
        _ => out.push((positive, term.clone())),
    }
}

/// The plain content of an expansion, without the marker the printer uses to
/// keep a result distributed. Markers also appear on the arguments a call was
/// left with, so they are stripped recursively.
fn expand_plain(term: &Term) -> Term {
    strip_expand(&expand::expand(term))
}

fn strip_expand(term: &Term) -> Term {
    if let Some(content) = expand::expanded(term) {
        return strip_expand(content);
    }
    match term {
        Term::Op(op, args) => Term::Op(*op, args.iter().map(strip_expand).collect()),
        Term::Call(name, args) => Term::Call(name.clone(), args.iter().map(strip_expand).collect()),
        _ => term.clone(),
    }
}

fn add_plain(left: &Term, right: &Term) -> Term {
    expand_plain(&Term::Op(OpKind::Add, vec![left.clone(), right.clone()]))
}

fn subtract_plain(left: &Term, right: &Term) -> Term {
    expand_plain(&Term::Op(OpKind::Sub, vec![left.clone(), right.clone()]))
}

fn multiply_plain(left: &Term, right: &Term) -> Term {
    expand_plain(&Term::Op(OpKind::Mul, vec![left.clone(), right.clone()]))
}

/// Flattens factors and rebuilds one canonical product.
fn product_from_terms(terms: Vec<Term>) -> Term {
    let mut factors = Vec::new();
    flatten_product_terms(&terms, &mut factors);
    match factors.len() {
        0 => one(),
        1 => factors.remove(0),
        _ => product_term(&Product::of(&Term::Op(OpKind::Mul, factors))),
    }
}

fn flatten_product_terms(terms: &[Term], out: &mut Vec<Term>) {
    for term in terms {
        match term {
            Term::Op(OpKind::Mul, args) => flatten_product_terms(args, out),
            _ => out.push(term.clone()),
        }
    }
}
