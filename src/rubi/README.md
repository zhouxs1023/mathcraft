# Rubi integration

This folder is the home of mathcraft's [Rubi](https://rulebasedintegration.org/)
integration: the Rust rule engine in [`mod.rs`](mod.rs) together with its
license, provenance, and — from M3 on — the extracted rule text.

## Provenance

| field | value |
|-------|-------|
| project | Rubi — Rule-Based Integration |
| author | Albert D. Rich, maintained by the Rule-Based-Integration Organization |
| upstream | <https://github.com/RuleBasedIntegration/Rubi> |
| version | 4.17.3.0 (from `Rubi/PacletInfo.m`) |
| pinned commit | `61e9c18ea248061cd83c67882f7c91a73cef912d` |
| commit date | 2024-02-22 |
| license | MIT, see [`LICENSE`](LICENSE) |

The pin is deliberate: rule files change between releases, and a miscounted
rule is exactly the kind of bug that produces a wrong antiderivative. Every
rule added to the table has to name the file and line it came from.

## What is here

* [`mod.rs`](mod.rs) — the engine: expression layer, parser, matcher,
  conditions, verifier, and the orchestration behind `int`.
* [`runtime.rs`](runtime.rs) — Rubi's helper functions (`Expand`, `Together`,
  `Cancel`, `Simplify`, `Simp`, `Denest`, `Subst`, `Coefficient`, `Exponent`,
  `RemoveContent`, the factor splits), evaluated on rule answers.
* [`m3_translator.rs`](m3_translator.rs) — the data table of ported rules.
* [`LICENSE`](LICENSE) — verbatim Rubi MIT notice. It has to accompany any
  copied rule text, because the rules are Rubi's copyrighted work.
* [`../docs/RUBI.md`](../../docs/RUBI.md) — status, architecture and the
  acceptance policy.

The rule table is populated from [`m3_translator.rs`](m3_translator.rs);
`table.rs` is the access point the engine uses. The engine itself is still
tested against explicit rule sets, including the seed rules from Rubi file
`1.1.1.1`, so a change to the ported table does not hide a matcher or verifier
bug.

## Status

| milestone | scope | state |
|-----------|-------|-------|
| M0 | license review, upstream pin, architecture | done |
| M1 | expression layer, parser, matcher, conditions, verifier, orchestration | done |
| M2 | Rubi runtime primitives (`Subst`, `RemoveContent`, `Coefficient`, `LinearQ`, …) | in progress |
| M3 | rule porting, category by category, with corpus pass rates | in progress |
| M4 | replace the hand-written fast path where Rubi is strictly better | in progress |

The hand-written rules in [`src/symbolic/int.rs`](../symbolic/int.rs) stay
first in M1–M3. Rubi is only consulted when they decline, and a query that no
verified rule answers leaves the integral unevaluated.

## Why not a dependency

The two existing Rust options were rejected:

* `symbolica-integrate` is MIT, but it depends on `symbolica` 3.0.2, whose
  crates.io metadata says `non-standard` and whose GitHub license file says
  `NOASSERTION`. That is not compatible with mathcraft's Apache-2.0 terms.
* A Mathematica subprocess or a SymJa/SymPy bridge would add a non-Rust
  runtime to a self-contained crate.

Rubi's rule text is MIT and self-contained, so the runtime was rebuilt here.
