# Rubi integration engine

mathcraft's symbolic integration has two layers:

```text
int(f, x)
  -> symbolic::int          hand-written fast path (unchanged, first)
  -> rubi                   rule engine, only if the fast path returns None
  -> int(f, x)              left unevaluated
```

The hand-written rules stay first because they are fast, they produce the
shapes Maple produces, and they are covered by regression tests. Rubi is a
fallback, never an override.

The engine and its rule data live together in `src/rubi/`: the code starts at
[`src/rubi/mod.rs`](../src/rubi/mod.rs), while provenance and the upstream pin
are in [`src/rubi/README.md`](../src/rubi/README.md) and the license in
[`src/rubi/LICENSE`](../src/rubi/LICENSE).

## Status

| milestone | scope | state |
|-----------|-------|-------|
| M0 | license review, upstream pin, architecture | done |
| M1 | expression layer, parser, matcher, conditions, verifier, orchestration | done |
| M2 | Rubi runtime primitives (`Subst`, `RemoveContent`, `Coefficient`, `LinearQ`, …) | in progress: `Expand`, `Together`, `Cancel` (structural and univariate gcd), `Simplify`, `Simp`, `Denest`, `Numerator`, `Denominator`, `FreeFactors`, `NonfreeFactors`, `NumericFactor`, `NonnumericFactors`, `Subst` (symbol and `Rule` form), `Coefficient`, `Exponent`, `RemoveContent`, `PolynomialQ`, `LinearQ`, `SumQ`, `ProductQ`, `PowerQ`, `LogQ`, `TrigQ`, `InverseTrigQ`, `HyperbolicQ`, `InverseHyperbolicQ` |
| M3 | rule porting, category by category, with corpus pass rates | in progress: `m3_translator` loads the first categories |
| M4 | replace fast-path categories where Rubi is strictly better | in progress: extended table entries added |

The production table is wired through `table.rs` and `m3_translator`; it is no
longer the empty M1 table. `tests/rubi.rs` still exercises the original seed
rules from Rubi file `1.1.1.1` through an explicit `RuleSet`, so the engine can
be tested without depending on the ported table.

## Layers

| module | role |
|--------|------|
| `expr` | `Expr`, a Mathematica-shaped tree, and the `Term` conversions |
| `parse` | lexer/parser for the Mathematica subset rules are written in |
| `pattern` | matching: bindings, orderless `Plus`/`Times`, `x_.`, `x__`, `_Head` |
| `condition` | `/;` conditions, three-valued (`Tri`) |
| `rule` | `Rule`, `RuleSet`, and the integrand-head index |
| `runtime` | Rubi's helper functions (`Expand`, `Subst`, `Coefficient`, `RemoveContent`, …) |
| `verify` | differentiation-based acceptance test |
| `table` | the rules actually switched on |

`Expr` is separate from `Term` on purpose: `Term` has no pattern or condition
nodes, and leaking them into the calculator would mean rewriting the parser,
the simplifier and the renderer.

## Runtime helpers

Rule right-hand sides are written in Rubi's helper vocabulary, for example
`Log[RemoveContent[a + b*x, x]]/b`. `runtime` evaluates those calls before a
candidate leaves the engine:

| helper | meaning |
|--------|---------|
| `Expand[u]` | distribute products over sums, multiply out small integer powers |
| `Together[u]` | put a sum of fractions over one denominator |
| `Cancel[u]` | combine fractions; structural and univariate rational gcd cancellation |
| `Simplify[u]` | `Cancel`; never fails, since `u` is a valid answer |
| `Simp[u]` | `Simplify` plus integer-power distribution over products |
| `Denest[u]` | radical denesting is not implemented; returns `Simp[u]` |
| `Subst[u, x, v]`, `Subst[u, Rule[x, v]]` | replace the symbol `x` with `v` |
| `Coefficient[u, x, n]` | coefficient of `x^n` (`n` defaults to 1) |
| `Exponent[u, x]` | degree of `u` in `x` |
| `RemoveContent[u, x]` | `u` divided by its exact rational content in `x` |
| `Numerator[u]`, `Denominator[u]` | split a fraction, combining a sum first |
| `FreeFactors[u, x]`, `NonfreeFactors[u, x]` | split a product at `x` |
| `NumericFactor[u]`, `NonnumericFactors[u]` | split off the numeric part |

Two properties keep this conservative. A helper returns `None` when it cannot
decide — malformed arity, a non-symbol variable, a non-polynomial such as
`Sin[x]*x`, the zero polynomial's `-Infinity` degree — and the rule is dropped,
exactly as if the helper were still unimplemented. A helper also never guesses:
`RemoveContent` leaves symbolic coefficients alone, which is correct for the
`Log` arguments the rules use it on, if not maximally simplified. The
value-preserving helpers (`Together`, `Cancel`, `Simplify`, `Simp`, `Denest`,
the factor splits) likewise return an equivalent expression when nothing
applies, and an equivalent answer is still a correct answer.

`Cancel` reduces structurally equal factors and, when the fraction is a
polynomial fraction in one symbol with exact rational coefficients and degree at
most 16, divides out the polynomial gcd. Multi-symbol or symbolic-coefficient
fractions are only cancelled structurally, so `(a*x^2 - a)/(x - 1)` stays as
written. `Simplify` is `Cancel`; `Simp` adds only rewrites that hold for every
integer exponent; `Denest` is currently `Simp` because this runtime does not
port radical denesting.

Helpers this milestone does not know (`SimpHelp`, `SmartSimplify`, …) survive
into the candidate as inert calls; `to_term` then produces a `Term::Call` that
the verifier cannot confirm, so the rule does not fire.

## The acceptance rule

A candidate answer is returned only when it is **numerically verified**:

1. differentiate the candidate with respect to the integration variable,
2. substitute several sample points (and concrete values for free parameters),
3. compare derivative and integrand within a relative tolerance.

Only `Verdict::Verified` is accepted. `Refuted` and `Inconclusive` both drop the
candidate, and the next rule is tried. If nothing survives, the integral stays
unevaluated.

This is the safety net for the riskiest part of a port: Rubi's conditions are
written for Mathematica's `Unequal`, which reports `True` for expressions it
cannot prove equal. A condition read too loosely, or a rule whose right-hand
side uses an unimplemented helper, cannot turn into a confidently wrong answer
— it can only fail to fire.

The verifier is a filter, not a proof. It samples finite points, so a wrong
answer that happens to agree at every sample would still get through; M3's
corpus runs are the second line of defence.

## Conditions

Conditions are three-valued:

* `True` — the only state that lets a rule fire;
* `False` — the rule is skipped;
* `Unknown` — a predicate this engine does not implement yet.

Implemented: `FreeQ`, `NeQ`/`Unequal`, `EqQ`, `SameQ`/`UnsameQ`, `Equal`,
`AtomQ`, `ListQ`, `MatchQ`, `TrueQ`/`FalseQ`, `IntegerQ`, `RationalQ`, `RealQ`,
`NumberQ`, `PosQ`, `NegQ`, `GtQ`, `LtQ`, `GeQ`, `LeQ`, `SumQ`, `ProductQ`,
`PowerQ`, `LogQ`, `TrigQ`, `InverseTrigQ`, `HyperbolicQ`,
`InverseHyperbolicQ`, `PolynomialQ`, `LinearQ`, `And`, `Or`, `Not`.

Everything else — `HyperQ` (from older Rubi versions, unused by the pinned
corpus), `SumSimplerQ`, `SimplerQ`, the rest of the simplification helpers — is
`Unknown`, so the rule cannot fire. `GtQ`/`LtQ` answer `False` when a comparison
is undecidable (Mathematica's behaviour without assumptions), and `NeQ` answers
`True` unless the two sides are provably identical.

## Adding rules (M3)

1. Pick one rule file from the pinned upstream commit.
2. Copy its `Int[...] := rhs /; condition` definitions verbatim; do not
   paraphrase or reorder them.
3. Record `id` as `<file>-<ordinal>` (for example `1.1.1.1-2`).
4. Add the rule to `table::RULES`.
5. Run `cargo test --no-default-features --test rubi`.
6. Measure the category against Rubi's own corpus before switching it on, and
   keep the table entry only if the pass rate is at or above the fast path.

A rule whose right-hand side needs an unimplemented helper is still safe to
add: the verifier refuses its output until M2 provides the helper.

## Known divergences

* `e` is Euler's number (`Term::Const("e")`), so a Rubi parameter named `e`
  cannot be an independent symbol — the same restriction Maple has.
* `I` is represented as a numeric value, not the symbol `I`, so rules that
  pattern-match on `I` will not fire yet.
* `Sqrt[u]` and `Exp[u]` are normalised to `Power` before matching, as
  Mathematica does internally. `to_term` turns them back into `sqrt`/`pow`.
* There are no assumptions and no `Piecewise` representation. Rules whose
  conditions need either stay `Unknown`.
* Sequence patterns inside an orderless head (`Plus`/`Times`) are refused: their
  placement is ambiguous, and a wrong guess would be worse than a missing rule.
* Rule selection is source order plus verification, not Mathematica's
  downvalue specificity ordering. A less specific rule can be tried first; the
  verifier drops it if its answer is wrong.
