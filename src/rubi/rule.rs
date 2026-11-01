//! Rubi rules and the index that keeps matching cheap.
//!
//! A rule is one `Int[...] := rhs /; condition` definition. Rubi orders its
//! rules by specificity within each file, and the order is part of the
//! algorithm: the first rule whose pattern and condition match is the one that
//! applies. [`RuleSet::candidates`] therefore keeps the source order intact
//! while narrowing the search to the rules whose integrand head can possibly
//! match.

use std::collections::HashMap;

use super::expr::Expr;
use super::parse::{ParseError, parse_definition};
use super::pattern;

/// The index key for a rule that matches any integrand head.
const ANY_HEAD: &str = "*";

/// One Rubi rule.
#[derive(Clone, Debug)]
pub struct Rule {
    /// The rule's source id, e.g. `1.1.1.1-2`, for tracing a step back to
    /// Rubi's rule file.
    pub id: String,
    /// The left-hand side: always `Int[integrand, x]`.
    pub lhs: Expr,
    /// The right-hand side, substituted with the matched bindings.
    pub rhs: Expr,
    /// The `/;` condition, when the rule has one.
    pub condition: Option<Expr>,
}

impl Rule {
    /// Parses one `Int[...] := rhs /; condition` definition.
    pub fn parse(id: impl Into<String>, source: &str) -> Result<Self, ParseError> {
        let (lhs, rhs, condition) = parse_definition(source)?;
        Ok(Self {
            id: id.into(),
            lhs,
            rhs,
            condition,
        })
    }

    /// The `Int[integrand, x]` halves, when the rule has that shape.
    pub fn subject(&self) -> Option<(&Expr, &Expr)> {
        match &self.lhs {
            Expr::Call(head, arguments) if head == "Int" => {
                let [integrand, variable] = arguments.as_slice() else {
                    return None;
                };
                Some((integrand, variable))
            }
            _ => None,
        }
    }

    /// The index keys this rule's integrand can match.
    ///
    /// Normally that is the integrand's head. A pattern with a top-level `x_.`
    /// can also match a bare symbol or number, though, so it also has to be
    /// filed under [`ANY_HEAD`] or the index would hide it from those
    /// subjects.
    fn subject_keys(&self) -> Vec<&str> {
        let Some((integrand, _)) = self.subject() else {
            return vec![ANY_HEAD];
        };
        let mut keys = vec![integrand.head()];
        if pattern::matches_atoms(integrand) && keys[0] != ANY_HEAD {
            keys.push(ANY_HEAD);
        }
        keys
    }
}

/// A parsed, head-indexed rule table.
#[derive(Clone, Debug, Default)]
pub struct RuleSet {
    /// The rules, in source order.
    rules: Vec<Rule>,
    /// Integrand head to rule positions.
    index: HashMap<String, Vec<usize>>,
    /// Ids of rules dropped because they are not `Int[...] := ...`.
    skipped: Vec<String>,
}

impl RuleSet {
    /// Indexes `rules`, dropping definitions that can never match an `Int`.
    pub fn new(rules: Vec<Rule>) -> Self {
        let mut index: HashMap<String, Vec<usize>> = HashMap::new();
        let mut kept = Vec::with_capacity(rules.len());
        let mut skipped = Vec::new();
        for rule in rules {
            if rule.subject().is_none() {
                skipped.push(rule.id.clone());
                continue;
            }
            let keys = rule.subject_keys();
            for key in keys {
                index.entry(key.to_owned()).or_default().push(kept.len());
            }
            kept.push(rule);
        }
        Self {
            rules: kept,
            index,
            skipped,
        }
    }

    /// How many rules the table holds.
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Whether the table is empty.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The rules, in source order.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Ids of definitions that were not `Int[...] := ...`.
    pub fn skipped(&self) -> &[String] {
        &self.skipped
    }

    /// The rules that could match an integrand with this head, in source
    /// order. A `"*"` rule matches every head and is merged in.
    pub fn candidates(&self, head: &str) -> Vec<&Rule> {
        let mut positions: Vec<usize> = Vec::new();
        if let Some(specific) = self.index.get(head) {
            positions.extend(specific);
        }
        if let Some(any) = self.index.get(ANY_HEAD) {
            positions.extend(any);
        }
        positions.sort_unstable();
        positions.dedup();
        positions
            .into_iter()
            .filter_map(|position| self.rules.get(position))
            .collect()
    }
}
