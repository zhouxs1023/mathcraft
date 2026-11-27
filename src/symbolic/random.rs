//! Maple-style random number generators.
//!
//! `rand()` draws directly from the session's one shared stream and returns an
//! integer in Maple's default range `0..10^12-1`. `rand(a..b)` instead returns
//! a procedure marker; assigning it to a name makes later calls such as
//! `roll()` draw from that range. Integer and floating-point ranges share the
//! same underlying stream, as they do in Maple.
//!
//! The stream is a deterministic xorshift64* generator, seeded by
//! [`randomize`]. That keeps a seed reproducible between sessions without
//! pulling in the platform's entropy source in every test.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dag::symbol::OpKind;
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

/// The expression marker for a generator returned by `rand(a..b)`.
pub const GENERATOR: &str = "__rand_generator";

/// Maple's default upper bound for `rand()` is exclusive.
const DEFAULT_LIMIT: i128 = 1_000_000_000_000;

thread_local! {
    /// The shared random stream. Zero is replaced by a fixed non-zero seed on
    /// the first draw so xorshift never gets stuck.
    static STATE: Cell<u64> = const { Cell::new(0x9e37_79b9_7f4a_7c15) };

    /// Names assigned a generator procedure, with their inclusive bounds.
    #[allow(clippy::missing_const_for_thread_local)]
    static GENERATORS: RefCell<HashMap<String, Generator>> = RefCell::new(HashMap::new());
}

#[derive(Clone, Copy, Debug)]
enum Bound {
    Integer(i128),
    Float(f64),
}

impl Bound {
    fn as_f64(self) -> f64 {
        match self {
            Self::Integer(value) => value as f64,
            Self::Float(value) => value,
        }
    }

    fn is_float(self) -> bool {
        matches!(self, Self::Float(_))
    }
}

#[derive(Clone, Copy, Debug)]
struct Generator {
    lower: Bound,
    upper: Bound,
}

/// Runs the `rand`, `randomize` and assigned-procedure forms.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "rand" => rand_command(children),
        "randomize" => randomize_command(children),
        _ => generator_sample(name, children),
    }
}

/// Records an assignment so a name bound to `rand(a..b)` becomes callable.
/// Assigning anything else removes a previous procedure binding, just as Maple
/// replaces the value of a name.
pub fn bind_assignment(name: &str, term: &Term) {
    let generator = generator_from_marker(term);
    GENERATORS.with(|generators| {
        let mut generators = generators.borrow_mut();
        if let Some(generator) = generator {
            generators.insert(name.to_owned(), generator);
        } else {
            generators.remove(name);
        }
    });
}

fn rand_command(children: &[Term]) -> Option<Term> {
    match children {
        [] => Some(Term::Num(Value::from_int(random_integer(
            0,
            DEFAULT_LIMIT - 1,
        )))),
        [range] => generator_from_term(range).map(generator_marker),
        _ => None,
    }
}

fn randomize_command(children: &[Term]) -> Option<Term> {
    let seed = match children {
        [] => clock_seed() as i128,
        [term] => match read_bound(term)? {
            Bound::Integer(seed) if seed > 0 => seed,
            _ => return None,
        },
        _ => return None,
    };
    set_state(seed);
    Some(Term::Num(Value::from_int(seed)))
}

fn generator_sample(name: &str, children: &[Term]) -> Option<Term> {
    if !children.is_empty() {
        return None;
    }
    let generator = GENERATORS.with(|generators| generators.borrow().get(name).copied())?;
    if generator.lower.is_float() || generator.upper.is_float() {
        let low = generator.lower.as_f64();
        let high = generator.upper.as_f64();
        Some(Term::Num(Value::from_f64(
            low + random_unit() * (high - low),
        )))
    } else {
        let (Bound::Integer(low), Bound::Integer(high)) = (generator.lower, generator.upper) else {
            return None;
        };
        Some(Term::Num(Value::from_int(random_integer(low, high))))
    }
}

/// Stores the inclusive bounds in the marker as terms so the generator still
/// prints as `rand(a..b)`.
fn generator_marker(generator: Generator) -> Term {
    Term::Call(
        GENERATOR.to_owned(),
        vec![
            bound_term(generator.lower),
            bound_term(generator.upper),
        ],
    )
}

fn bound_term(bound: Bound) -> Term {
    match bound {
        Bound::Integer(value) => Term::Num(Value::from_int(value)),
        Bound::Float(value) => Term::Num(Value::from_f64(value)),
    }
}

fn generator_from_marker(term: &Term) -> Option<Generator> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != GENERATOR || args.len() != 2 {
        return None;
    }
    Some(Generator {
        lower: read_bound(&args[0])?,
        upper: read_bound(&args[1])?,
    })
}

fn generator_from_term(term: &Term) -> Option<Generator> {
    if let Some(generator) = generator_from_marker(term) {
        return Some(generator);
    }
    match term {
        // `rand(a..b)` is inclusive at both ends.
        Term::Call(name, args) if name == ".." && args.len() == 2 => {
            let lower = read_bound(&args[0])?;
            let upper = read_bound(&args[1])?;
            (lower.as_f64() <= upper.as_f64()).then_some(Generator { lower, upper })
        }
        // `rand(n)` abbreviates `rand(0..n-1)`.
        _ => match read_bound(term)? {
            Bound::Integer(limit) if limit > 0 => Some(Generator {
                lower: Bound::Integer(0),
                upper: Bound::Integer(limit - 1),
            }),
            _ => None,
        },
    }
}

fn read_bound(term: &Term) -> Option<Bound> {
    match term {
        Term::Num(Value::Exact(value)) if value.den == 1 => Some(Bound::Integer(value.num)),
        Term::Num(Value::Float(value)) => Some(Bound::Float(*value)),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => match read_bound(&args[0])? {
            Bound::Integer(value) => Some(Bound::Integer(value.checked_neg()?)),
            Bound::Float(value) => Some(Bound::Float(-value)),
        },
        _ => None,
    }
}

fn random_integer(lower: i128, upper: i128) -> i128 {
    let span = (upper - lower + 1) as u128;
    if span <= u64::MAX as u128 {
        return lower + (next_u64() as u128 % span) as i128;
    }
    // Very large ranges combine two draws into one 128-bit value.
    let value = ((next_u64() as u128) << 64) | next_u64() as u128;
    lower + (value % span) as i128
}

fn random_unit() -> f64 {
    // Keep 53 bits, the precision of a double's significand, so the result is
    // a well-distributed value in [0, 1).
    (next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

fn next_u64() -> u64 {
    let mut state = STATE.with(Cell::get);
    if state == 0 {
        state = clock_seed();
    }
    state ^= state >> 12;
    state ^= state << 25;
    state ^= state >> 27;
    STATE.with(|cell| cell.set(state));
    state.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

fn set_state(seed: i128) {
    let state = u64::try_from(seed).unwrap_or(0x9e37_79b9_7f4a_7c15);
    STATE.with(|cell| cell.set(if state == 0 { 1 } else { state }));
}

fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0x9e37_79b9_7f4a_7c15, |duration| {
            let nanos = duration.as_nanos() as u64;
            if nanos == 0 { 0x9e37_79b9_7f4a_7c15 } else { nanos }
        })
}
