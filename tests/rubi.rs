//! Rubi engine tests: parser, matcher, conditions, verifier, and the seed
//! rules from Rubi file 1.1.1.1.
//!
//! The rule table shipped in `rubi::table` is empty on purpose, so
//! these tests always go through [`integrate_with`] with an explicit rule set.
//! Run with: `cargo test --no-default-features --test rubi`

use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;
use mathcraft::rubi::condition::{self, Tri};
use mathcraft::rubi::parse::{parse_definition, parse_expr};
use mathcraft::rubi::pattern::{matches, Bindings, Slot};
use mathcraft::rubi::verify::{self, Verdict};
use mathcraft::rubi::{integrate_with, Expr, Rule, RuleSet};

/// Parses an expression the way a rule file would spell it.
fn expr(source: &str) -> Expr {
    parse_expr(source).unwrap_or_else(|error| panic!("parses {source:?}: {error}"))
}

/// Parses text into a calculator term, keeping every unknown name a variable.
fn term(source: &str) -> Term {
    evaluate(source, |name| Term::Var(name.to_owned()))
        .unwrap_or_else(|error| panic!("parses {source:?}: {error:?}"))
}

/// The four real definitions of Rubi file 1.1.1.1 (`(a+b x)^m`).
///
/// Rule 3 is included even though its right-hand side uses `RemoveContent`,
/// which this engine does not implement: it must simply never fire.
fn seed_rules() -> RuleSet {
    let sources = [
        ("1.1.1.1-1", "Int[1/x_, x_Symbol] := Log[x]"),
        (
            "1.1.1.1-2",
            "Int[x_^m_., x_Symbol] := x^(m + 1)/(m + 1) /; FreeQ[m, x] && NeQ[m, -1]",
        ),
        (
            "1.1.1.1-3",
            "Int[1/(a_ + b_.*x_), x_Symbol] := Log[RemoveContent[a + b*x, x]]/b /; FreeQ[{a, b}, x]",
        ),
        (
            "1.1.1.1-4",
            "Int[(a_. + b_.*x_)^m_, x_Symbol] := (a + b*x)^(m + 1)/(b*(m + 1)) /; FreeQ[{a, b, m}, x] && NeQ[m, -1]",
        ),
    ];
    RuleSet::new(
        sources
            .iter()
            .map(|(id, source)| {
                Rule::parse(*id, source).unwrap_or_else(|error| panic!("parses {id}: {error}"))
            })
            .collect(),
    )
}

/// Integrates through an explicit rule set and renders the answer.
fn integrate_text(rules: &RuleSet, source: &str) -> Option<String> {
    integrate_with(rules, &term(source), "x").map(|answer| render(&answer, 10))
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

#[test]
fn parser_reads_the_seed_definitions() {
    for (id, source) in [
        ("1.1.1.1-1", "Int[1/x_, x_Symbol] := Log[x]"),
        (
            "1.1.1.1-4",
            "Int[(a_. + b_.*x_)^m_, x_Symbol] := (a + b*x)^(m + 1)/(b*(m + 1)) /; FreeQ[{a, b, m}, x] && NeQ[m, -1]",
        ),
    ] {
        let (lhs, _rhs, _condition) =
            parse_definition(source).unwrap_or_else(|error| panic!("parses {id}: {error}"));
        assert_eq!(lhs.head(), "Int", "{id} must define an Int rule");
    }
}

#[test]
fn parser_normalises_the_shapes_mathematica_folds() {
    // `1/x` is `x^-1`, and `Sqrt[x]` is `x^(1/2)`.
    assert_eq!(expr("1/x"), expr("x^(-1)"));
    assert_eq!(expr("Sqrt[x]"), expr("x^(1/2)"));
    assert_eq!(expr("2 - x"), expr("2 + (-1)*x"));
    assert_eq!(expr("x + 0"), expr("x"));
    assert_eq!(expr("1*x"), expr("x"));
    assert_eq!(expr("Exp[x]"), expr("E^x"));
}

#[test]
fn parser_rejects_incomplete_input() {
    assert!(parse_expr("x +").is_err());
    assert!(parse_expr("Sin[x").is_err());
    assert!(parse_definition("Int[x_, x_Symbol]").is_err());
}

// ---------------------------------------------------------------------------
// Matcher
// ---------------------------------------------------------------------------

#[test]
fn matcher_binds_orderless_plus_and_times() {
    let pattern = expr("a_ + b_*x_");
    let subject = expr("3 + 2*x");
    let mut bindings = Bindings::new();
    assert!(matches(&pattern, &subject, &mut bindings));
    assert_eq!(bindings.get("a"), Some(&Slot::One(expr("3"))));
    assert_eq!(bindings.get("b"), Some(&Slot::One(expr("2"))));
    assert_eq!(bindings.get("x"), Some(&Slot::One(expr("x"))));
}

#[test]
fn matcher_backtracks_across_arguments() {
    // `a_.` first wants `0` and `b_.` wants `1`, which would leave `x` bound to
    // `3` and collide with the second argument. Only a retry with `a -> 3`,
    // `b -> 2` matches the whole rule.
    let pattern = expr("Int[(a_. + b_.*x_)^m_, x_Symbol]");
    let subject = expr("Int[(3 + 2*x)^5, x]");
    let mut bindings = Bindings::new();
    assert!(matches(&pattern, &subject, &mut bindings));
    assert_eq!(bindings.get("a"), Some(&Slot::One(expr("3"))));
    assert_eq!(bindings.get("b"), Some(&Slot::One(expr("2"))));
    assert_eq!(bindings.get("m"), Some(&Slot::One(expr("5"))));
    assert_eq!(bindings.get("x"), Some(&Slot::One(expr("x"))));
}

#[test]
fn optional_blank_defaults_to_the_heads_identity() {
    // `x_^m_.` has to cover the bare `x`, with `m -> 1`.
    let mut bindings = Bindings::new();
    assert!(matches(&expr("x_^m_."), &expr("x"), &mut bindings));
    assert_eq!(bindings.get("m"), Some(&Slot::One(expr("1"))));

    // In `Plus` the default is 0, in `Times` it is 1.
    assert!(matches(&expr("a_. + b_"), &expr("b"), &mut Bindings::new()));
    assert!(matches(&expr("Times[a_., b_]"), &expr("b"), &mut Bindings::new()));
}

#[test]
fn sequence_blanks_eat_runs_of_arguments() {
    let mut bindings = Bindings::new();
    assert!(matches(&expr("f[x__]"), &expr("f[a, b, c]"), &mut bindings));
    match bindings.get("x") {
        Some(Slot::Seq(items)) => assert_eq!(items.len(), 3),
        other => panic!("expected a sequence binding, got {other:?}"),
    }
    // `x___` may match nothing.
    assert!(matches(&expr("f[x___]"), &expr("f[]"), &mut Bindings::new()));
    // `x__` needs at least one argument.
    assert!(!matches(&expr("f[x__]"), &expr("f[]"), &mut Bindings::new()));
}

#[test]
fn repeated_names_must_bind_the_same_expression() {
    assert!(matches(&expr("f[x_, x_]"), &expr("f[a, a]"), &mut Bindings::new()));
    assert!(!matches(&expr("f[x_, x_]"), &expr("f[a, b]"), &mut Bindings::new()));
    // The same idea across both arguments of `Int`, which is the shape every
    // Rubi rule depends on.
    assert!(!matches(
        &expr("Int[x_^2, x_Symbol]"),
        &expr("Int[y^2, x]"),
        &mut Bindings::new()
    ));
}

#[test]
fn head_constraints_filter_candidates() {
    assert!(matches(&expr("x_Symbol"), &expr("a"), &mut Bindings::new()));
    assert!(!matches(&expr("x_Symbol"), &expr("a + 1"), &mut Bindings::new()));
    assert!(!matches(&expr("x_Integer"), &expr("1/2"), &mut Bindings::new()));
    assert!(!matches(&expr("x_Symbol"), &expr("a + 1"), &mut Bindings::new()));
}

// ---------------------------------------------------------------------------
// Conditions
// ---------------------------------------------------------------------------

/// Evaluates a condition under `(name, value)` bindings.
fn condition_holds(source: &str, bindings: &[(&str, &str)]) -> Tri {
    let mut bound = Bindings::new();
    for (name, value) in bindings {
        bound.insert((*name).to_owned(), Slot::One(expr(value)));
    }
    condition::eval(&expr(source), &bound)
}

#[test]
fn conditions_are_three_valued() {
    assert_eq!(condition_holds("FreeQ[m, x]", &[("m", "3")]), Tri::True);
    assert_eq!(condition_holds("FreeQ[m, x]", &[("m", "x")]), Tri::False);
    assert_eq!(condition_holds("NeQ[m, -1]", &[("m", "-1")]), Tri::False);
    assert_eq!(condition_holds("NeQ[m, -1]", &[("m", "2")]), Tri::True);
    // Mathematica's `Unequal` is True for anything it cannot prove equal.
    assert_eq!(condition_holds("NeQ[m, -1]", &[]), Tri::True);
    // `GtQ` is False, not Unknown, when the comparison is undecidable.
    assert_eq!(condition_holds("GtQ[m, 0]", &[]), Tri::False);
    // Predicates that are not implemented yet stay Unknown so a gap can be
    // measured instead of being silently approximated.
    assert_eq!(condition_holds("LinearQ[u, x]", &[]), Tri::Unknown);
    assert_eq!(condition_holds("And[True, LinearQ[u, x]]", &[]), Tri::Unknown);
    assert_eq!(condition_holds("Or[True, LinearQ[u, x]]", &[]), Tri::True);
}

#[test]
fn only_provably_true_conditions_fire() {
    assert!(condition_holds("True", &[]).is_true());
    assert!(!condition_holds("Unknown", &[]).is_true());
    assert!(!condition_holds("False", &[]).is_true());
}

// ---------------------------------------------------------------------------
// Verifier
// ---------------------------------------------------------------------------

#[test]
fn verifier_accepts_a_correct_antiderivative() {
    assert_eq!(
        verify::check(&expr("x^2"), &expr("x^3/3"), "x"),
        Verdict::Verified
    );
    assert_eq!(
        verify::check(&expr("1/x"), &expr("Log[x]"), "x"),
        Verdict::Verified
    );
}

#[test]
fn verifier_refutes_a_wrong_antiderivative() {
    assert_eq!(
        verify::check(&expr("x^2"), &expr("x^3"), "x"),
        Verdict::Refuted
    );
    assert_eq!(
        verify::check(&expr("Sin[x]"), &expr("Cos[x]"), "x"),
        Verdict::Refuted
    );
}

#[test]
fn verifier_is_inconclusive_without_a_term_form() {
    assert_eq!(
        verify::check(&expr("x_^2"), &expr("x^3/3"), "x"),
        Verdict::Inconclusive
    );
}

// ---------------------------------------------------------------------------
// End to end
// ---------------------------------------------------------------------------

#[test]
fn seed_rules_integrate_their_own_shapes() {
    let rules = seed_rules();
    assert_eq!(integrate_text(&rules, "1/x").as_deref(), Some("ln(x)"));
    assert_eq!(integrate_text(&rules, "x^2").as_deref(), Some("x^3/3"));
    assert_eq!(integrate_text(&rules, "x").as_deref(), Some("x^2/2"));
    assert_eq!(
        integrate_text(&rules, "(3 + 2*x)^5").as_deref(),
        Some("(2*x+3)^6/12")
    );
}

#[test]
fn a_wrong_rule_never_produces_an_answer() {
    // Deliberately off by one degree in the exponent: the verifier must refute
    // it, leaving the integral unevaluated instead of returning a wrong answer.
    let rules = RuleSet::new(vec![
        Rule::parse("wrong", "Int[x_^m_., x_Symbol] := x^(m + 2)/(m + 2)").unwrap(),
    ]);
    assert_eq!(integrate_text(&rules, "x^2"), None);
}

#[test]
fn unsupported_right_hand_sides_do_not_fire() {
    // Rule 1.1.1.1-3 needs `RemoveContent`; without it the answer stays
    // symbolic and the verifier cannot confirm it.
    let rules = RuleSet::new(vec![Rule::parse(
        "1.1.1.1-3",
        "Int[1/(a_ + b_.*x_), x_Symbol] := Log[RemoveContent[a + b*x, x]]/b /; FreeQ[{a, b}, x]",
    )
    .unwrap()]);
    assert_eq!(integrate_text(&rules, "1/(3 + 2*x)"), None);
}

#[test]
fn unmentioned_variable_integrates_trivially() {
    let rules = seed_rules();
    assert_eq!(integrate_text(&rules, "5"), Some("5*x".to_owned()));
}

#[test]
fn linearity_is_not_assumed() {
    // None of the seed rules splits a sum, so `x^2 + x` stays unevaluated
    // rather than being integrated term by term by accident.
    let rules = seed_rules();
    assert_eq!(integrate_text(&rules, "x^2 + x"), None);
}

#[test]
fn cyclic_rule_terminates() {
    // `Int[x_, x] -> Int[x + 1, x]` never reaches a base case; the depth limit
    // has to stop it.
    let rules =
        RuleSet::new(vec![Rule::parse("cycle", "Int[x_, x_Symbol] := Int[x + 1, x]").unwrap()]);
    assert_eq!(integrate_text(&rules, "x"), None);
}

#[test]
fn empty_table_leaves_the_calculator_untouched() {
    let empty = RuleSet::new(Vec::new());
    assert!(empty.is_empty());
    assert_eq!(integrate_text(&empty, "x^2"), None);
    // The production table ships empty in this milestone.
    assert!(mathcraft::rubi::table::rules().is_empty());
    assert_eq!(
        integrate_with(mathcraft::rubi::table::rules(), &term("x^2"), "x"),
        None
    );
}

#[test]
fn rule_index_narrows_and_widens_by_head() {
    let rules = RuleSet::new(vec![
        Rule::parse("power", "Int[x_^m_., x_Symbol] := x^(m + 1)/(m + 1)").unwrap(),
        Rule::parse("log", "Int[Log[x_], x_Symbol] := x*Log[x] - x").unwrap(),
    ]);
    let ids = |head: &str| -> Vec<String> {
        rules
            .candidates(head)
            .iter()
            .map(|rule| rule.id.clone())
            .collect()
    };
    // `x_^m_.` widens to bare symbols and numbers, so it is also filed under
    // the any-head bucket; `Int[Log[x_], x]` stays specific to `Log`.
    assert_eq!(ids("Log"), vec!["power".to_owned(), "log".to_owned()]);
    assert_eq!(ids("Plus"), vec!["power".to_owned()]);
    assert_eq!(ids("Sym"), vec!["power".to_owned()]);
}
