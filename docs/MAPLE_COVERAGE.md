# Maple Coverage Audit — mathcraft

Audited commit: `cde6d91`, with the Track B corrections applied in the working tree.  
Scope: the user-facing calculator surface plus the Maple-style modules exported from `src/symbolic/mod.rs`. Internal `dag`, `egraph`, `jit`, `gpu`, storage, and parser helpers are out of scope unless they directly determine whether a Maple command works.

## Status legend

| Status | Meaning |
|---|---|
| ✅ | Wired into the calculator and correct for the scope it claims |
| ⚠️ | Wired, but limited, approximate, or semantically different from Maple |
| 🟡 | Implemented as a Rust API, but **not reachable** from the calculator or normal evaluation pipeline |
| ❌ | Stub, placeholder, unimplemented, or known-incorrect |

The calculator dispatches through:

- `src/symbolic/calculus.rs:25` — `calculus::command`
- `src/symbolic/builtins.rs:71` — `call_builtin`
- `src/symbolic/linear_algebra.rs:83` — `linear_algebra_command`
- `src/packages/mod.rs` — package dispatch (`packages::command`) for `CurveFitting`, `RootFinding`, `Statistics`, and the other registered packages
- `src/symbolic/pipeline.rs:223` — `collapse`, which is the gate that makes a function callable

Anything exported only from `src/symbolic/mod.rs` and not referenced by those dispatch points is marked 🟡.

## Executive summary

- **61 top-level command names are wired**: 43 general commands plus 18 linear-algebra commands.
- **Roughly 100 built-in spellings are wired**, including aliases such as `sine`, `lg`, `pow`, `J`, and `Y`.
- **A conservative assumption system is wired**: `assume`, `forget`, `is`, `coulditbe` and the `assuming` operator, with the properties feeding `simplify` (§1.8).
- **Set/list literals and relational syntax parse**: `{a,b}`, `[a,b]`, `<`, `<=`, `>`, `>=`, `<>`, `::` and `assuming` (§1.8).
- **One substantial module remains library-only**: `control_flow`; `special_fn` is reachable through its built-in spellings, `statistics` is wired through the `Statistics` package (§2.2), and the plotting surface is wired through the `plots`/`plottools` packages as inert descriptors (§2.3).
- The wired core is strongest for: exact rational arithmetic, elementary functions, basic differentiation, basic polynomial rewriting, univariate polynomial `rem`/`quo`/`divide`/`realroot`/`roots`, multivariate/algebraic polynomial `gcd`/`lcm`/`psqrt`/`proot`, integer number theory, small exact matrices, and first/second-order constant-coefficient recurrences.
- The largest gaps are: assumptions, general equation solving, general recurrence solving, integration techniques, ODE/PDE solving, asymptotic/series/transforms, arbitrary-precision/complex `evalf`, rendered graphics, and Maple package breadth.
- Several wired names are **not Maple names** or have **different Maple semantics**; the most important remaining ones are `MatrixMultiply`, `MatrixRank`, and the `J/Y/I/K` Bessel aliases.
- **Track B corrections are in place**: polynomial `rem`/`quo`/`divide`/`realroot`/`roots`, `gcd`/`lcm`, `psqrt`/`proot`, `erfc`, limited `rsolve`, exact `Eigenvalues`/`Eigenvectors`/`NullSpace` for supported shapes, and corrected `special_fn` formulas with regression tests.

---

## 1. Wired general commands

### 1.1 Core algebra and rewriting

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `eval` | ✅ | Multiple substitutions: `eval(f, x=a, y=b)` | No assumptions, no `eval` of inert forms beyond substitution |
| `float` | ✅ | Standalone `float(expr[, digits])` uses the same arbitrary-precision software-float conversion as `convert(expr, float[, digits])`, including trailing zeros and symbolic leftovers | No `Float(M, E)` mantissa/exponent constructor or hardware-float `HFloat` |
| `simplify` | ⚠️ | Like terms, common factors, rational cancellation and common denominators, combined fractional and negative integer powers, repeated square roots and reciprocal powers, standard trig/log/exp identities; negative powers print as Maple reciprocals (`1/x^2`); `simplify(f, trig)` uses a common angle and the Pythagorean relations; `sqrt`, `radical`, `power`, `ln`, `factorial`, `GAMMA`, `binomial`, `exp` and `log` options plus `symbolic` and `assume=real/positive/negative/nonnegative/nonpositive/nonzero/zero/integer/rational/complex/even/odd/prime/posint/negint/nonnegint/nonposint`; the assumption pass rewrites `abs`, `conjugate`, `signum`, `csgn`, `sin`/`cos`/`tan` at integer multiples of `pi`, and `exp(n*I*pi)`. `simplify(f, size)` is accepted but currently returns the collected input unchanged; session assumptions from `assume` merge into every `simplify` call | Fixed identity list; no Maple's minimal-total-degree rational algorithm; `size` has no separate ordering strategy; `ln` branch table and `radnormal`/`rationalize`/`evalc` are not implemented; the assumption model is one property per variable, not Maple's interval/property lattice |
| `expand` | ⚠️ | Distributes products, integer powers, `a^(b+c)` | No full Maple `expand` options (`trig`, `ln`, `power`, `mod`, etc.) |
| `factor` | ⚠️ | Common factors, rational roots, `x^2-y^2`, `x^3-1`-style identities | No extension fields, no multivariate factorization beyond simple cases |
| `AFactor` / `evala` | ⚠️ | `AFactor(p)` is inert; `evala(AFactor(p))` factors constants, linears, rational products, univariate quadratics and homogeneous bivariate quadratics over the complex numbers, printing roots as `RootOf(_Z^2-d)` | Other polynomials, powers and higher-degree shapes stay unevaluated; not a general algebraic-closure factorizer |
| `Factors` | ⚠️ | `Factors(a[, K])` is inert; `mod(Factors(a), p)` answers `[unit, [[factor, exponent], ...]]` over `GF(p)`, `mod(Factors(a, K), p)` uses a single `RootOf` extension, `modp1(Factors(a), p)` keeps its flat sequence, and `evala(Factors(a, RootOf(t^2+c, t)))` factors the documented quadratics over algebraic/function fields. Univariate inputs use Berlekamp with multiplicities; bivariate inputs use Kronecker substitution | Prime modulus required; at most two variables; `evala` handles a single quadratic `RootOf`; factor ordering is deterministic rather than Maple's; general multivariate and arbitrary algebraic-field factorization stay unevaluated |
| `Berlekamp` | ⚠️ | `mod(Berlekamp(a, x), p)` factors a monic square-free univariate polynomial into irreducibles over `GF(p)`; `Berlekamp(a, x, RootOf(f, t))` uses a single extension `GF(p^d)` and answers a `set` of factors | Inert outside `mod`; requires a prime modulus, a monic square-free input and one irreducible `RootOf` extension; factors are ordered deterministically rather than in Maple's order |
| `Divide` | ⚠️ | `Divide(a, b, 'q')` is inert; `mod(..., p)` divides exact multivariate polynomials over `GF(p)` or a `RootOf` extension, `modp1(Divide(...), p)` binds a `modp1` quotient, and `evala(Divide(...))` divides over `RootOf` algebraic fields or radical divisors with a rational leading coefficient, such as `sqrt(z)` or `2*x-2*sqrt(z)` | `mod` requires a prime modulus; `evala` confirms radical quotients conservatively and leaves a nonzero remainder unevaluated instead of answering `false`; `q` keeps its previous value when the division fails |
| `Gcd` | ⚠️ | `Gcd(a, b[, 's', 't'])` is inert; `mod`/`modp1` compute a finite-field GCD over `GF(p)` or a single `RootOf` extension (univariate Euclid, bivariate common factors), and `evala` computes univariate GCDs over a quadratic `RootOf`/radical extension. The cofactors `s = a/g` and `t = b/g` are assigned only when the GCD succeeds | Prime modulus required for `mod`; at most two variables in the `mod` path; `evala` handles one quadratic extension; other shapes stay unevaluated |
| `Lcm` | ⚠️ | Top-level `Lcm(a, b)` is inert; `mod(Lcm(a, b), p)` computes the monic least common multiple over `GF(p)` (or a single `RootOf` extension), including `mod(Lcm(x^2+1, x^2+x), 2) -> x^3+x` | Two arguments and a prime modulus; constant polynomials are units, so their LCM is `1`; at most two variables; `evala` is not wired for `Lcm` |
| `normal` | ⚠️ | Common denominator, simple cancellation, numeric content in lowest terms | Rational-function normalization only; no algebraic extensions |
| `collect` | ⚠️ | Collects coefficients of like powers of one or more indeterminates (names or unevaluated function calls), supports `recursive`/`distributed` forms, set indeterminates with `distributed`, rational/fractional powers, coefficient function application (`normal`/`simplify`/`factor`/`expand`), and `collect(expr, f)` shorthand for functions named `f` | Order is deterministic and may differ from Maple's internal ordering in some cases; set+recursive is rejected per Maple semantics |
| `combine` | ⚠️ | Log sums, exp products, simple trig products | No full `combine` option set |
| `convert` | ⚠️ | `exp`, `trig`, `tan`, `parfrac`, `horner`, `rational`, `base`, `binary`, `decimal`, `float`/`sfloat`, `hex`/`hexadecimal`, `octal`, `polar`, `units`, `surd`, `power` | `surd` keeps numeric fractional exponents and writes symbolic ones as `root`; `power` is its inverse; many other Maple forms remain, and unknown forms are returned unchanged |
| `numer` | ✅ | Numerator of a rational expression | Does not normalize arbitrary expressions first |
| `denom` | ✅ | Denominator of a rational expression | Same |
| `coeff` | ⚠️ | `coeff(p, x)`, `coeff(p, x, n)`, and `coeff(p, x^n)`, with unexpanded products and non-negative integer powers multiplied out | Non-polynomial first arguments, a number or product as the second argument, and fractional exponents stay unevaluated |
| `coeffs` | ⚠️ | All coefficients in one or more indeterminates; omitting the indeterminates uses every free variable; a third argument binds the matching monomials | Deterministic descending total-degree then lexicographic order (Maple follows its internal polynomial storage); input that is not polynomial in the chosen indeterminates stays unevaluated |
| `content` | ⚠️ | `content(p)` is the positive gcd of the numeric coefficients of an expanded polynomial; `content(p, x)` takes the gcd of the coefficients in `x` and can leave other variables in the content; an optional third name binds the primitive part | The variable-list form folds the variables in order, so its normalization can differ from Maple's recursive choice; non-polynomial coefficients stay unevaluated |
| `maxnorm` | ⚠️ | Infinity norm of an expanded polynomial: for real coefficients the maximum absolute coefficient, for complex coefficients the maximum of `|Re(c)|` and `|Im(c)|` over all coefficients | The argument must expand to a polynomial whose coefficients evaluate to numbers; otherwise the call stays unevaluated |
| `max` | ⚠️ | Keeps the winning expression exact, applies Maple's `undefined`/infinity/Boolean rules, accepts `[defined]` and `[nodefault]`, flattens lists/sets, and reduces symbolic arguments that are provably dominated | `convert(max(a,b), piecewise)` handles only univariate polynomial pairs; `max[index]` is not implemented |
| `min` | ⚠️ | Same Maple extrema rules as `max`, including `min[defined]`, empty calls, infinities, Booleans, containers, and dominated symbolic arguments | `convert(min(a,b), piecewise)` handles only univariate polynomial pairs; `min[index]` is not implemented |
| `lcoeff` / `tcoeff` | ⚠️ | Leading/trailing coefficient with no argument (all free variables), a single indeterminate, a list or set (lexicographic order), `order=plex/grlex/tdeg(...)`, and an unevaluated name bound to the selected monomial | With no indeterminate or order the variables come from `free_variables` in sorted order and use graded lexicographic order (Maple's `indets` order may differ); unknown orders and non-polynomial input stay unevaluated |
| `degree` / `ldegree` | ⚠️ | Highest/lowest degree in one indeterminate (including negative integer powers), total degree with no argument or a set, lexicographic selection for a list (so `[x, y]` and `[y, x]` can differ), and an empty selector answering `0`; the zero polynomial answers `-infinity`/`infinity`; `expand`/`collect` markers are transparent | Products and like terms are combined before measuring, so an uncollected expression can answer a different degree than Maple; non-polynomial input answers `FAIL`; malformed calls stay unevaluated |
| `subs` | ✅ | `subs(x=a, expr)` and simultaneous substitutions | No `subs` options, no substitution into special forms |
| `algsubs` | ⚠️ | Algebraic substitution of one equation; polynomial patterns are reduced modulo `pattern-replacement`, so `x^2=y` turns `x^4` into `y^2`, with structural and power fallback for non-polynomial patterns | One equation at a time; the reduced answer can differ when parameter-dependent leading coefficients vanish |
| `sort` | ⚠️ | `sort(list)` orders a list and `sort(p, x)` orders polynomial terms by descending powers of `x`; a list/set of variables and the `descending` keyword are accepted | Ordering is deterministic but not guaranteed to match Maple's internal `plex`/`tdeg` choice, and custom comparison procedures are not supported |
| `indets` | ⚠️ | `indets(expr)` returns the set of names, and `indets(expr, name)`/`indets(expr, function)` filter by surface type | No algebraic-field or assumption-aware indeterminate classification |
| `has` | ⚠️ | `has(expr, target)` tests for a structurally equal subexpression, including the whole expression; a list or set of targets asks whether any member occurs | No `has` options or algebraic-equivalence matching |
| `subsop` | ⚠️ | Replaces an operand by position, including list/set entries; `NULL` deletes a list or set entry, and `subsop(0=head, expr)` changes a function head | Operand positions follow the internal term tree, and rebuilding an additive or multiplicative node does not reorder or flatten it exactly like Maple |
| `evalindets` | ⚠️ | `evalindets(expr, type, f)` rewrites every matching subexpression bottom-up; `f` can be a built-in command name or a user procedure name | Only surface types from `type` are recognized, and an unknown function name stays as an unevaluated call |

### 1.2 Calculus

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `diff` | ⚠️ | Elementary functions, products, quotients, powers, `log[b]`, `atan2`, higher order via `x$n` | No implicit differentiation, no derivatives of most special functions, no `diff` options |
| `implicitdiff` | ⚠️ | `implicitdiff(F, y, x)` returns the first implicit derivative `-F_x/F_y` for an expression or equation `F(x, y)` | Only first derivatives and two variables; higher derivatives, multiple dependent variables, and symbolic assumptions are not supported |
| `residue` | ⚠️ | `residue(f, x=a)` evaluates the residue at a simple pole by normalizing `(x-a) f` and substituting `a` | Only simple poles with an exactly evaluable result; repeated poles and symbolic residues stay unevaluated |
| `D` | ⚠️ | `D(sin) -> cos`, `D(exp) -> exp` and similar named unary functions; applying the result symbolically such as `D(sin)(x) -> cos(x)` and `D[1](sin)(x) -> cos(x)`; indexed `D[1,1,2,2](F)(a,b,c)` differentiates numerically at arbitrary precision | Not a general symbolic differential operator; limited function table; applying an indexed unknown function stays in an inert `fdiff` form |
| `fdiff` | ⚠️ | Numerical derivatives in `fdiff(f(x), x=a)`, `fdiff(f(x), x, x=a)`, list/variable-list forms, repeated derivatives, and positional form `fdiff(F, [1,2], [a,b])` for built-in operators such as `BesselJ`; `workprec = n` raises the working precision; `evalf(eval(diff(...), ...))` and `evalf(Eval(Diff(...), ...))` use the same path | Uses a fixed symmetric stencil and can be inaccurate for rapidly changing functions; `workprec` must be a numeric constant > 1; Maple `proc` bodies are not parsed, so a user-defined recursive procedure stays unevaluated |
| `int` | ⚠️ | Polynomials, simple products, simple substitutions, linear/quadratic rational fractions, a small function table, definite integrals when an antiderivative is found | No integration by parts, trig substitution, partial fractions beyond simple cases, special-function integrals, symbolic definite bounds |
| `Limit` / `Diff` / `Int` | ✅ | Inert forms are preserved | `value` only knows these three inert forms plus `Eval` |
| `Eval` | ⚠️ | `Eval(a, x=n)` and `Eval(a, [x=n, ...])` stay inert; `value` substitutes and evaluates; `mod(Eval(a, ...), p)` evaluates a polynomial over `GF(p)` | Printed in call form rather than Maple's bar notation; matrix/vector arguments under `mod` stay unevaluated |
| `value` | ⚠️ | Evaluates `Limit`, `Diff`, `Int`, `Eval` | Does not evaluate other inert Maple forms (`Sum`, `Product`, `RootOf`, etc.) |
| `limit` | ⚠️ | Direct substitution, numerical two-sided/one-sided probing, infinities | Numerical sampling, not series-based; can misclassify oscillatory or parameterized limits |
| `series` | ⚠️ | Taylor polynomial around a point via repeated differentiation | No order term, no Laurent/Puiseux series, no general `series` options |
| `asympt` | ⚠️ | `asympt(f, x, n)` expands at infinity by substituting `x = 1/t`, using the existing truncated series engine, and substituting back | Limited to rational expressions the series engine can differentiate repeatedly; no order term, no general asymptotic forms or options |
| `taylor` | ⚠️ | Same as `series` | Maple `taylor` returns an order-carrying series; this returns a truncated polynomial |
| `sum` | ⚠️ | `sum(i, i=a..b)`, `sum(i^2, ...)`, `sum(i^3, ...)`, constants; `evalf(sum(...))` and `evalf(Sum(...))` evaluate finite ranges, `1/x^p` tails on `infinity`, and sums over `RootOf` roots at the requested precision | No general symbolic summation, geometric sums, or other infinite series; inert `Sum` is preserved until `evalf` |
| `product` | ⚠️ | `product(k, k=1..n) -> n!`, constant products | No general products or `Product` inert form |

### 1.2b Vector calculus

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `Gradient` | ⚠️ | `Gradient(f, [x, y, ...])` differentiates a scalar field with respect to each listed variable and returns a `Vector` of the partial derivatives | Requires a list or `Vector` of plain variable names; fields that `diff` cannot differentiate stay unevaluated |
| `Divergence` | ⚠️ | `Divergence(F, [x, y, ...])` adds the partial derivative of each component with respect to its matching variable and returns the scalar divergence | The field and variable list must have the same nonzero length; unsupported derivatives stay unevaluated |
| `Curl` | ⚠️ | `Curl(F, [x, y, z])` returns the three-dimensional curl as a `Vector`; a two-dimensional field returns the scalar curl `dF2/dx - dF1/dy` | Only two or three variables are supported, and unsupported derivatives stay unevaluated |
| `Laplacian` | ⚠️ | `Laplacian(f, [x, y, ...])` adds the second partial derivative with respect to each listed variable | Requires a list or `Vector` of plain variable names; unsupported derivatives stay unevaluated |
| `DirectionalDiff` | ⚠️ | `DirectionalDiff(f, v, [x, y, ...])` computes the gradient dotted with the direction and normalizes the direction for scalar fields | Requires a list or `Vector` of plain variable names matching the direction length; vector fields and non-scalar normalization cases are not covered |
| `evalVF` | ⚠️ | `evalVF(F, [x=a, y=b, ...])` and `evalVF(F, [a, b, ...], [x, y, ...])` substitute a point into every component | Requires an explicit binding list or a point plus variable list; no `VectorField` coordinate metadata |
| `CrossProduct` | ⚠️ | `CrossProduct(u, v)` returns the three-dimensional cross product of two `Vector`/list arguments | Only three-component vectors are supported |
| `PathInt` | ⚠️ | `PathInt(f, [x(t), y(t), ...], [x, y, ...], t=a..b)` integrates a scalar field over an explicitly parameterized curve using `∫ f ds` | Only explicit coordinate parameterizations with a numeric range are supported; no `Path`/`Arc`/`Circle` objects |
| `LineIntegral` | ⚠️ | `LineIntegral(F, [x(t), y(t), ...], [x, y, ...], t=a..b)` integrates the tangential component `∫ F · dr` | Only explicit coordinate parameterizations with a numeric range are supported; no `Path`/`Arc`/`Circle` objects |
| `SurfaceIntegral` | ⚠️ | `SurfaceIntegral(f, [x(u,v), y(u,v), z(u,v)], [u, v], u=a..b, v=c..d)` integrates a scalar field over a parameterized surface using `|r_u × r_v|` | Only explicit three-component parameterizations and numeric ranges are supported; no `Surface` objects, graphs, or symbolic bounds |
| `Flux` | ⚠️ | `Flux(F, [x(u,v), y(u,v), z(u,v)], [u, v], u=a..b, v=c..d)` integrates `F · (r_u × r_v)` over a surface; `Flux(F, [x(t), y(t)], [x, y], t=a..b)` computes planar flux `F1 y' - F2 x'` along a curve | Only explicit parameterizations with numeric ranges are supported; no `Surface`/`Path` objects, closed-surface orientation options, or symbolic bounds |

### 1.3 Solvers

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `solve` | ⚠️ | Single polynomial equations whose factors are rational-linear or quadratic, so degree-3+ cases such as `x^3-1` and `x^4-1` are answered in exact radicals, plus degree-2 equations and square linear systems with exact rational coefficients | No radical solutions for irreducible cubics/quartics, no `RootOf` solutions, no inequalities, no symbolic-coefficient systems, no assumptions |
| `isolate` | ⚠️ | Isolates a variable in a linear or quadratic equation and returns an equation with that variable on the left; the minus branch is selected for a quadratic, matching Maple's default | Higher-degree equations, inequalities, expressions other than a plain variable, and equations whose coefficients do not form a polynomial stay unevaluated |
| `roots` | ⚠️ | Exact `[[root, multiplicity], ...]` for a univariate polynomial: rational roots by the rational-root theorem, every quadratic factor solved in radicals (including irrational and complex roots such as `roots(x^2-2)` → `[[-sqrt(2), 1], [sqrt(2), 1]]`), and an explicit `sqrt`/`I`/quadratic `RootOf` extension (a single generator, or a list/set of them) restricting the answer to that field; constant roots of symbolic-coefficient polynomials; the answer is sorted by numeric value | No roots of irreducible cubics or higher, no general algebraic number fields, and roots that depend on a parameter are ignored |
| `fsolve` | ⚠️ | All real roots of a univariate polynomial, `maxsols`, non-bracketed transcendental roots, starting values, `avoid`, complex polynomial roots, complex rectangular intervals, real systems and lists of procedures, and `complex` option; intervals accept either documented call shape and user procedures are expanded | Newton iteration uses `f64` sampling, so only about ten digits are generally reliable; branch selection for transcendental systems is heuristic and some Maple hardware-float spellings are reproduced explicitly |
| `dsolve` | ⚠️ | `y'=f(x)`, separable `y'=f(x)y`, first-order linear `y'+P(x)y=Q(x)`; direct higher-order quadrature `y^(n)=f(x)` with `_C1…_Cn`; second-order linear homogeneous constant-coefficient equations (distinct, repeated, and complex characteristic roots) in exponential form; simple first-order initial conditions | No numeric solving, no variable-coefficient second-order equations beyond the supported first-order families, no forcing, systems, or PDEs; initial conditions for order > 1 stay unevaluated |
| `rsolve` | ⚠️ | First- and second-order constant-coefficient recurrences, repeated roots, constant forcing, initial conditions; Binet's formula keeps its quadratic surd exact | No variable coefficients, order > 2, nonconstant forcing, or general systems; unsupported calls stay unevaluated |
| `isolve` | ⚠️ | Linear Diophantine families, unique linear systems, and finitely bounded linear inequalities; uses `_Z1`, `_Z2` or supplied parameter names; `NULL` for no integer solutions | Nonlinear and unbounded families, homogeneous parametrizations, and general systems stay unevaluated |
| `msolve` | ⚠️ | Linear congruences | No general modular systems or polynomial modular solving |
| `RootOf` | ⚠️ | Symbolic container in `collapse`; `evalf(RootOf(p, x))` returns the numeric default root (largest real part, then largest imaginary part) through the high-precision Durand–Kerner solver, and `evalf(sum(f, x=RootOf(p)))` finds every complex root of `p` and sums `f` over them | No general algebraic-number representation or arithmetic outside `evalf` |
| `initialcondition` | ⚠️ | Collects the given equations (including set/list arguments) into a set and appends `f(0)=a0` when the named function is not differentiated, or the inert first-derivative condition `fdiff(f(x),x=0)=0` when derivatives appear | Only one generated equation, as documented; no coupled systems of generated conditions, no derivative-order selection beyond the first derivative, and initial points other than 0 are not supported |
| `separability` | ⚠️ | Checks sum separability, and product separability with the backtick option `` `*` `` (as in Maple), by rewriting `F` and its derivatives in terms of single-variable components; returns `0` when every resulting additive term involves at most one independent variable, otherwise the offending term(s) | Single polynomial-in-derivatives PDEs only; no PDE systems, no degenerate-case diagnostics, and unsupported forms stay unevaluated rather than guessed |
| `dchange` | ⚠️ | Simultaneous change of variables in algebraic expressions using a set/list of equations `old = new`; substitutions are applied in one pass so chained renames behave correctly | Derivative-containing expressions (including PDEs) stay unevaluated because the chain rule for transformed derivatives is not implemented; inverse transformations, `known`/`unknown`/`params` options, and procedure arguments are unsupported |
| `pdetest` | ⚠️ | Substitutes explicit solutions `f(x,y,…)=expr` (including sets/lists of them) into PDEs and systems, differentiating the substituted expression for each partial derivative; returns `0` for a valid solution or the residual otherwise (a list for systems) | Solutions must be explicit for the dependent function; implicit solutions, `DESol`, and residuals that require reduction modulo another PDE are not simplified |
| `odetest` | ⚠️ | Substitutes an explicit ODE solution into an ODE (or system) and returns `0` when the residual simplifies to zero, otherwise returns the residual; extra arguments such as the dependent variable are accepted | Same limitations as `pdetest`: explicit solutions only, no `DESol`/implicit-solution verification, and no reduction modulo differential consequences |
| `pdsolve` | ⚠️ | Exact solutions for a single partial derivative, including repeated differentiation in one variable (`diff(f,x,x)=g` or higher) with arbitrary functions of the remaining variables, and constant-coefficient transport equations `a*f_x + b*f_y + … = 0` via characteristics | General PDEs, variable-coefficient transport, separated-variable solutions, systems, boundary/initial conditions, `HINT`, and numeric PDE solving stay unevaluated |
| `odeadvisor` | ⚠️ | Classifies a single ODE into supported textbook families and returns a label list such as `[_1st_order, _separable, _linear]`; recognizes quadrature, separable, linear, exact, Riccati, Abel, second/higher-order linear, constant-coefficient, missing-variable, and direct-quadrature forms | No homogeneous/Bernoulli/Clairaut/dAlembert refinements, no ODE systems, and no type-filter, `help`, or non-default call shapes; unsupported ODEs stay unevaluated |
| `symgen` | ⚠️ | Returns a list of infinitesimal pairs `[xi, eta]` for supported ODE families: autonomous equations give `[1, 0]`, `y'=f(x)` gives `[0, 1]`, homogeneous first-order linear equations give `[0, y(x)]`, and homogeneous constant-coefficient linear equations give `[0, y(x)]` plus `[1, 0]` (and `[0, 1]` when the `y` term is absent) | No formal symmetry solver, no dynamical symmetries, no `way=`, `HINT=`, or `_Env_ODE_syms` options, and nonlinear higher-order equations may return an empty list; unsupported calls stay unevaluated |
| `intfactor` | ⚠️ | Integrating factor `exp(int(P,x))` for first-order linear `y' + P(x) y = Q(x)`, and `1/(g(y) D(x))` for separable `D(x) y' = g(y)` | Nonlinear non-separable equations, higher-order equations, and equations whose required integral is not elementary stay unevaluated; no `mu`-form or function-field search |
| `reduceOrder` | ⚠️ | Reduces a second-order linear homogeneous ODE by one order using a known solution `y(x)=u(x)`; with `y=u*v` and `_v=v'` it returns the first-order equation for `_v(x)` (`reduce_order` is accepted as an alias) | Returns the reduced equation directly rather than Maple's `ODESolStruc`; no symmetry-based reduction, no multiple known solutions or basis form, no options, and non-linear or higher-order equations stay unevaluated |
| `ODEInvariants` | ⚠️ | Third-order linear Wilczynski relative invariant, returned as a one-element list; for `y''' = c2*y'' + c1*y' + c0*y` it returns `[2*c0 + (2/3)*c1*c2 + (4/27)*c2^3 + c2''/3 - c1' - (2/3)*c2'*c2]` | Only third-order linear ODEs in normal form; nonlinear equations, fourth and higher orders, and the remaining relative invariants stay unevaluated |
| `ConservedCurrents` | ⚠️ | Returns a current `[[a1*f, ..., an*f]]` for constant-coefficient transport PDEs `a1*f_x1 + ... + an*f_xn = 0` | No general PDE systems, variable coefficients, higher-order conservation laws, arbitrary-function families, or `order`/`split` options; unsupported inputs stay unevaluated |
| `ConservedCurrentTest` | ⚠️ | Computes the divergence of a current and returns `0` when it vanishes or matches a PDE residual, otherwise returns the residual | No reduction modulo differential consequences, no arbitrary-function currents, and unsupported call shapes stay unevaluated |
| `DEplot` | ⚠️ | Validates a differential expression, dependent variable, and range and returns an inert `PLOT(DEplot_data(...))` descriptor; initial conditions and options are preserved as arguments | The text calculator does not render graphics; no numerical integration, direction fields, or Maple plot options are interpreted |
| `DEplot3d` | ⚠️ | Validates a 3D DE plotting call and returns an inert `PLOT3D(DEplot3d_data(...))` descriptor with the original arguments preserved | The text calculator does not render graphics; no numerical solution, scene selection, or Maple plot options are interpreted |
| `dfieldplot` | ⚠️ | Validates a direction-field call and returns an inert `PLOT(dfieldplot_data(...))` descriptor with the original arguments preserved | The text calculator does not render graphics; no numeric field sampling or arrows are produced |
| `phaseportrait` | ⚠️ | Validates a phase-portrait call and returns an inert `PLOT(phaseportrait_data(...))` descriptor with the original arguments preserved | The text calculator does not render graphics; no trajectory integration or plot styling is performed |
| `PDEplot` | ⚠️ | Validates a PDE plotting call and returns an inert `PLOT3D(PDEplot_data(...))` descriptor with the original arguments preserved | The text calculator does not render graphics; no PDE solution or surface sampling is performed |

### 1.4 Number theory

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `ifactor` | ✅ | Integer/rational factorization; method names and `easy`/`easyfunc` placeholders supported | Deterministic factorization range for full factorization; `easy` leaves large composites as `_c||m_n`/`_c_n(m)` |
| `isprime` | ✅ | `true`/`false` primality test using deterministic Miller–Rabin, including `isprime(2^30*3^30+7)` | Integers above the deterministic range stay unevaluated |
| `isqrfree` | ✅ | Square-free integer decomposition `[u, [[f1, e1], ...]]`; equal exponents are grouped, so `isqrfree(180)` returns `[1, [[5, 1], [6, 2]]]` | Integer arguments within the deterministic factorization range |
| `ithprime` | ✅ | nth prime | Limited by search cost |
| `nextprime` | ✅ | Next prime | Limited by search cost |
| `prevprime` | ✅ | Previous prime; `prevprime(n)` for `n >= 3` | Limited by search cost; `n < 3` stays unevaluated because no smaller prime exists |
| `isqrt` | ✅ | Square root rounded to the nearest integer (`isqrt(8) -> 3`); negative inputs return `0` | Exact integer arguments |
| `issqr` | ✅ | `true`/`false` perfect-square test for integers (`issqr(9) -> true`, `issqr(10) -> false`) | Exact integer arguments |
| `iroot` | ✅ | Nearest integer root, exact when possible, with optional `'exact'` assignment | Negative even roots return `0`; odd roots keep the sign |
| `igcd` | ✅ | Integer GCD; empty call returns `0` | Exact integer arguments; symbolic arguments stay unevaluated |
| `ilcm` | ✅ | Integer LCM; empty call returns `1` | Exact integer arguments; symbolic arguments stay unevaluated |
| `igcdex` | ✅ | Extended Euclidean algorithm with optional `'s'`, `'t'` assignments | Exact integer arguments; symbolic arguments stay unevaluated |
| `phi` / `Totient` | ✅ | Euler's totient, as `phi(n)`, `Totient(n)`, or `NumberTheory[phi](n)` (the qualified name still dispatches although `phi` is also the golden-ratio constant) | Positive integers only; symbolic and non-positive arguments stay unevaluated |
| `tau`, `sigma`, `SumOfDivisors` | ✅ | Divisor count and divisor-power sums, including `sigma[k](n)` and `SumOfDivisors(n, k)` | Nonnegative `k` only; an overflowing result stays unevaluated |
| `mobius` | ✅ | Möbius function | Positive integers only |
| `divisors` / `Divisors` | ✅ | Sorted set of positive divisors; `divisors(0)` is `{}` | Symbolic arguments stay unevaluated |
| `ifactors` | ✅ | `[sign, [[p, e], ...]]` factorization; accepts rationals, `ifactors(0)=[0,[]]` | Deterministic Miller–Rabin/Pollard-rho range only |
| `FactorInteger` | ✅ | Non-Maple spelling returning `[[p, e], ...]` prime-factor pairs, e.g. `FactorInteger(12) = [[2, 2], [3, 1]]` | Not a Maple `NumberTheory` command; Maple only offers `MmaTranslator[Mma][FactorInteger]`, which prints a flat `p, e` sequence. Positive integers only; zero, negatives, symbols, and out-of-range values stay unevaluated |
| `sq2factor` / `Sq2factor` | ✅ | Factorization in `Z[√2]` for integers and algebraic integers with integer coefficients, including `sq2factor(83424959) -> (9503+1855*sqrt(2))*(9503-1855*sqrt(2))`, `sq2factor(9232-932*sqrt(2))`, unit powers such as `sq2factor((1-sqrt(2))^(-4)) -> (1+sqrt(2))^4`, and the `numtheory[sq2factor]` spelling | Split primes up to `10^18` via a square root of two modulo `p`; rational coefficients outside `Z[√2]` stay unevaluated |
| `legendre`, `jacobi` | ✅ | Legendre and Jacobi quadratic symbols | `legendre` accepts `p = 2` via Maple's Kronecker extension (`0` for even `a`, `1` for `a = ±1 (mod 8)`, `-1` otherwise); odd prime moduli otherwise; `jacobi` requires an odd modulus |
| `LegendreP` / `LegendreQ` | ✅ | Legendre and associated Legendre functions of the first and second kinds, 2- and 3-argument forms | Exact rational coefficients; degree and order must be nonnegative integers (non-integers stay unevaluated, like Maple); higher associated orders of `LegendreQ` stay unevaluated when they cannot be differentiated |
| `order`, `primroot` | ✅ | Multiplicative order and smallest primitive root | `order` requires a unit; `primroot` only exists for moduli with a cyclic unit group |
| `lambda` | ✅ | Carmichael exponent | Deterministic factorization range only |
| `msqrt` | ✅ | A nonnegative square root modulo `n`, or `FAIL` | Maple permits any root; mathcraft returns the smallest nonnegative one. Large composite moduli stay unevaluated |
| `mroot` | ✅ | An `r`-th root modulo `p` for prime `r`, or `FAIL` | Large moduli with non-invertible exponents stay unevaluated; composite root orders stay unevaluated |
| `bernoulli` | ✅ | Bernoulli numbers and polynomials, `B_1 = -1/2` | Exact results that overflow `i128` stay unevaluated |
| `euler` | ✅ | Euler numbers `euler(n)` and Euler polynomials `euler(n, x)` | A bare `euler` is still the Euler–Mascheroni constant (Maple spells that `gamma`); exact results that overflow `i128` stay unevaluated |
| `fibonacci` | ✅ | Fibonacci numbers and polynomials, including negative indices via `F(-n) = (-1)^(n+1) F(n)` | Exact results that overflow `i128` stay unevaluated |
| `numbpart` | ✅ | Integer partition counts, with optional maximum part | Exact results that overflow `i128` stay unevaluated |
| `mipolys` | ✅ | Count of monic irreducible univariate polynomials of degree `n` over `GF(p^m)` via the Gauss/Möbius formula; `m` defaults to `1` | Exact numeric counts when arguments are in range; symbolic `p`/`m` simplify algebraically; results that overflow/are out of supported range stay unevaluated |
| `gcd` | ⚠️ | Multivariate polynomial GCD with Maple-style normalization: an integer-coefficient result is primitive and unit-normal times the GCD of the contents, a rational/algebraic result is monic, and `gcd(a, b, 's', 't')` assigns `s = a/g`, `t = b/g`. Coefficients may be rationals, radicals, `RootOf`, or symbolic radicals such as `sqrt(x)`; non-algebraic subterms such as `sin(x)` are frozen and treated as indeterminates. Exact rational/integer constants use `gcd(a/b, c/d) = gcd(a, c)/lcm(b, d)` | The chosen main variable drives the recursive tower-field computation, so a common factor that lives only in the other variables can be missed; the input must be a polynomial, otherwise the command raises an error |
| `lcm` | ⚠️ | Multivariate polynomial LCM with the same normalization and coefficient field as `gcd`, for arbitrary arity, with a positive leading coefficient and exact rational/integer constants via `lcm(a/b, c/d) = lcm(a, c)/gcd(b, d)` | Same main-variable limitation as `gcd`; a non-polynomial argument raises an error |
| `ChineseRemainder` | ✅ | `NumberTheory[ChineseRemainder](r, m)` generalizes `chrem` to positive moduli that need not be pairwise coprime. It returns the unique nonnegative solution modulo the lcm of the moduli, or `FAIL` when the system is inconsistent, as in `ChineseRemainder([11,5],[31,17]) = 73` and `ChineseRemainder([2,7],[4,6]) = FAIL` | Integer residues and moduli only; non-integer lists, unequal lengths, and arithmetic overflow stay unevaluated |
| `gcdex` | ⚠️ | `gcdex(a, b, x)` answers `[g, s, t]` with `g = s*a + t*b`; the five-argument form binds `s` and `t` to quoted names; two numeric arguments use integer extended Euclid | Symbolic leading coefficients are normalized only by sign, and non-polynomial inputs stay unevaluated |
| `resultant` | ⚠️ | Sylvester resultant for polynomials in `x`; the variable may be explicit or inferred when exactly one free variable occurs, and a constant argument uses `c^degree(other)` | Cofactor expansion limits the total degree to eight; coefficients may contain other symbols, but non-polynomial input stays unevaluated |
| `eliminate` | ⚠️ | Eliminates variables from a set or list of equations, returning `[equations-for-the-eliminated-variables, remaining-equations]`; linear equations in each requested variable drive the elimination | Only one linear elimination path is tried; nonlinear systems, branching solution families, and equations that are not linear in the requested variable stay unevaluated |
| `discrim` | ⚠️ | Polynomial discriminant via `(-1)^(n(n-1)/2) resultant(p, p') / lcoeff(p)`; explicit or inferred variable, with constant and linear inputs answering `1` | Inherits the resultant degree limit; rational functions that do not cancel in the coefficient field stay symbolic |
| `psqrt` | ✅ | Exact polynomial square root when the input is a perfect square, otherwise `_NOSQRT`, as in `psqrt(x^2+2*x*y+y^2) -> x+y` and `psqrt(x^2-y^2) -> _NOSQRT` | Rational-coefficient polynomials only; non-polynomial input also answers `_NOSQRT` |
| `proot` | ✅ | Exact `n`-th polynomial root when the input is an `n`-th power, otherwise `_NOROOT`, as in `proot(27, 3) -> 3` and `proot(x^3+y^3, 3) -> _NOROOT` | Rational-coefficient polynomials only; a non-polynomial input or an invalid exponent answers `_NOROOT` |
| `rem` / `quo` / `divide` | ✅ | Univariate polynomial remainder, quotient and exact-division test. `rem(a, b, x, 'q')` assigns the quotient, `quo(a, b, x, 'r')` assigns the remainder, and `divide(a, b, x)` answers `true`/`false`. Coefficients may still contain other variables, as in `rem(a*x^2+b*x+c, x-1, x) -> a+b+c` | One polynomial variable; the two-argument forms infer it from the inputs. `divide` binds its quoted name only when the division is exact, and a zero divisor is an error for `rem`/`quo` but `false` for `divide`. Numeric two-argument `rem`/`quo` keep the floating-point fallback |
| `prem` / `sprem` | ⚠️ | Univariate pseudo-remainder: returns `r` with `m*a = b*q + r` and `degree(r, x) < degree(b, x)`. `prem` uses `m = lcoeff(b, x)^(degree(a, x)-degree(b, x)+1)` (extra leading-coefficient multiplications if needed), while `sprem` uses the actual number of reduction steps (`m = lcoeff(b, x)^k`). The 4th/5th arguments, when an unevaluated name, are bound to `m` and `q` | One polynomial variable; coefficients may contain other parameters. Division by zero is an error |
| `realroot` | ⚠️ | Sorted isolating intervals for all real roots of a univariate polynomial with integer (or rational) coefficients, using Descartes' rule of signs. Exact rational roots are point intervals, other intervals are open with binary-rational endpoints. `realroot(p, w)` refines intervals to width at most `w` | The default width follows the degree and the power-of-two Cauchy bound; very high precision or very high degree can exhaust exact `i128` arithmetic before the isolation finishes |

The implementation lives in `src/packages/number_theory/`: `divisors.rs` holds the totient/divisor/Möbius commands, `primes.rs` holds the prime and integer-arithmetic commands, `residues.rs` holds the quadratic-symbol/order/primitive-root/Carmichael/modular-root commands, `combinatorics.rs` holds the Bernoulli/Euler/Fibonacci/partition commands, and `factorization.rs` holds the shared deterministic factorizer. Maple's `LegendreP` and `LegendreQ` live in `src/symbolic/legendre.rs`.

### 1.4b The `Magma` package

A magma is entered by its Cayley table. The calculator accepts the nested-list spelling (`[[1,2],[2,1]]`), the `Matrix`/`Vector` literals the parser builds, and a flat square list; every entry must be an integer in `1..n`. Both the unqualified command name (`IsAssociative(m)`) and Maple's package form (`Magma[IsAssociative](m)`) are dispatched.

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| Equational predicates | ✅ | `IsAssociative`/`IsSemigroup`, `IsCommutative`, `IsIdempotent`, `IsAntiCommutative`, `IsBand`, `IsGroup`, `IsLoop`, `IsMonoid`, `IsQuasigroup`, `IsLeftInvertible`, `IsRightInvertible`, `IsAlternative`, `IsLeftAlternative`, `IsRightAlternative`, `IsFlexible`, `IsJordan`, `IsExtra`, `IsDistributive`, `IsLeftDistributive`, `IsRightDistributive`, `IsMedial`, `IsParamedial`, `IsLeftSemimedial`, `IsRightSemimedial`, `IsLeftBol`, `IsRightBol`, `IsZeropotent`, `IsQuasitrivial`, `IsLeftInvolutary`, `IsRightInvolutary`, `IsRack`, `IsQuandle`, `IsKei`, `IsCrossedSet`, `IsSteiner`, `IsSquag` | Checked directly against the table; booleans print as `true`/`false` |
| `IsPowerAssociative`, `IsPower3Associative`, `IsDiassociative` | ✅ | Associativity on every one- or two-generated submagma (or the single `(xx)x = x(xx)` law) | Cost grows with the generated submagma, not with `n³` only |
| `IsSimple` | ✅ | Enumerates the non-trivial congruences for orders up to 10 | Orders above 10 stay unevaluated |
| `IsSzasz` | ✅ | True when exactly one ordered triple violates associativity | Brute-force over `n³` triples |
| `HasIdentity`, `HasLeftIdentity`, `HasRightIdentity`, `HasZero`, `HasLeftZero`, `HasRightZero` | ✅ | Existence tests | — |
| `IsIdentity`, `IsLeftIdentity`, `IsRightIdentity`, `IsZero`, `IsLeftZero`, `IsRightZero` | ✅ | Element-level tests, `IsZero(m,z)` style with the magma first | Out-of-range elements stay unevaluated |
| `Identity`, `LeftIdentity`, `RightIdentity`, `Zero` | ✅ | First matching element, 1-based | Stays unevaluated when the element does not exist, instead of raising |
| `Commutant`, `Nucleus`, `Center`/`Centre`, `Centralizer`/`Centraliser` | ✅ | Returned as sets; `Center` is `Nucleus ∩ Commutant`; `Centralizer(a,m)` takes the element first | — |
| `Squares`, `CountSquares`, `IdempotentElements`, `CountIdempotents` | ✅ | Squares and `x*x = x` elements | — |
| `IsSubMagma`, `SubMagmaClosure`, `SubMagmaCayleyTable` | ✅ | Closure of a generator set; submagma table renumbered to `1..k` | `SubMagmaCayleyTable` stays unevaluated when the set is not closed |
| `Rank`, `Unrank` | ✅ | Maple's lexicographic rank of the flat row-major table and its inverse | Rank values must fit `i128` |
| `RandomMagma` | ✅ | Fresh random table of the requested order | Orders above 64 stay unevaluated |
| `AreIsomorphic`, `GetIsomorphism`, `IsomorphicCopy`, `TransportStructure` | ✅ | Relabelling search with `m2(p(i),p(j)) = p(m1(i,j))` | Orders above 8 stay unevaluated |
| `IsomorphismClasses`, `IsomorphismClassRepresentatives` | ✅ | Groups a list of tables into isomorphism classes | Orders above 8 stay unevaluated |
| `Enumerate` | ⚠️ | Counts isomorphism classes of orders up to 3, with the full documented property options and `output=list` | `process=` and `test=` stay unevaluated; orders above 3 stay unevaluated |
| `Format` | ⚠️ | `text`, `latex`, `html`, `mathml`, `wiki`, plus `labels=` as a list or a string | Returned as a display-only value because the calculator has no string type; `CayleyColorTable` has no graphics representation |

The implementation lives in `src/packages/magma/`: `predicates.rs` holds the `Is*`/`Has*` names, `elements.rs` holds the element and submagma queries, `isomorphism.rs` holds the isomorphism and enumeration commands, and `construct.rs` holds `Rank`/`Unrank`/`RandomMagma`/`Format`; `mod.rs` parses and renders Cayley tables.

### 1.4c The `algcurves` package

The package works on an exact rational polynomial `f(x, y)` and dispatches both the unqualified name (`genus(f, x, y)`) and the package form (`algcurves[genus](f, x, y)`). The four answered commands are the ones whose results can be certified; everything else is registered so the call survives evaluation.

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `homogeneous` | ✅ | Homogenizes `f(x, y)` to the total degree in `x` and `y` using the third variable, e.g. `y^2-x^3` → `-x^3+z*y^2` | The three variable names must be distinct |
| `genus` | ⚠️ | Exact genus for `y^2 = g(x)` with squarefree `g`, for curves linear in `y` (genus 0), and for smooth plane curves up to degree 6 proved smooth by an exact resultant test | Singular or unproven plane curves stay unevaluated; degree above 6 stays unevaluated |
| `is_hyperelliptic` | ⚠️ | `genus 0/1` → `false`, `genus 2` → `true`, hyperelliptic normal forms answer from the degree of `g`, and smooth plane curves of higher genus are not hyperelliptic | A general high-genus curve that is not in hyperelliptic form and whose smoothness is unproven stays unevaluated |
| `j_invariant` | ⚠️ | Exact `j` for an elliptic curve `y^2 = cubic(x)`, after depressing the cubic: `1728*4p^3/(4p^3+27q^2)` | Quartic models and general cubic plane curves need a birational transformation and stay unevaluated |
| `AbelMap`, `algfun_series_sol`, `differentials`, `homology`, `implicitize`, `integral_basis`, `intersectcurves`, `monodromy`, `parametrization`, `periodmatrix`, `plot_knot`, `plot_real_curve`, `puiseux`, `Siegel`, `singularities`, `Weierstrassform` | 🚧 | Registered only: both call forms are preserved | They require Puiseux expansions, homology bases, period matrices, birational transformations, or plot objects that the calculator does not represent |

The implementation lives in `src/packages/algcurves/`: `curves.rs` holds the four commands and the hyperelliptic/genus/j-invariant logic, and `resultant.rs` holds the Sylvester resultant, the exact Bareiss determinant, and the polynomial GCD used by the smoothness test.

### 1.4d The `powseries` package

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `powpoly` | ⚠️ | `powpoly(poly, var)` and `powseries[powpoly](poly, var)` construct a formal power-series object equivalent to `poly`, with coefficient of `var^i` given by `coeff(poly, var, i)`; prints as `powpoly(poly, var)` | Only the `powpoly` constructor is implemented |
| `tpsform` | ⚠️ | `tpsform(p, s)` / `tpsform(p, s, order)` renders the truncated series of `p` in `s` up to `O(s^order)` (default order 6), e.g. `tpsform(powpoly(2*x^5+4*x^4-x+5,x), s, 5) -> 5-s+4*s^4+O(s^5)` and `tpsform(..., s, 4) -> 5-s+O(s^4)` | Truncation and rendering only; no general series arithmetic or `Order` environment |
| `with` | ⚠️ | `with(powseries)` returns `[powpoly, tpsform]`; `with(powseries, name, ...)` returns the listed exports when they belong to the package. Unqualified `powpoly`/`tpsform` calls are also accepted | Reports available short names; does not alter Maple-style session scoping |

### 1.4e The `IntegrationTools` package

The package manipulates inert `Int(...)` expressions and dispatches as `IntegrationTools[Command](...)`.

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `GetIntegrand`, `GetVariable`/`GetVariables`, `GetRange`/`GetBounds`, `GetOptions`, `StripOptions` | ⚠️ | Extracts integrand/variable/range/options from an inert `Int` call; definite ranges use the `x=a..b` binding form | Only recognizes `Int(...)` expressions in the expected shape |
| `Flip` | ⚠️ | Reverses a definite `Int` range and negates the integral | Definite `Int` with `x=a..b` binding only |
| `Expand` | ⚠️ | Splits an additive/subtractive integrand into a sum of `Int` terms with the same binding/options | Structural split only; no algebraic normalization |
| `Combine` | ⚠️ | Combines a sum of `Int` terms with identical binding/options into one `Int` | Conservative; mismatched bindings/options are left unchanged |
| `Split` | ⚠️ | Splits a definite `Int(f, x=a..b)` at a supplied point into two integrals | Definite range form only; no validity checks |
| `Change` | ⚠️ | Direct variable rename (`x = u`) for definite/indefinite `Int` bindings and integrands | Only safe renames; no Jacobian/substitution calculus |
| `Parts` | ⚠️ | Minimal identity case `Parts(Int(...), 1)` | No general integration-by-parts solver; other cases stay unevaluated |

### 1.5 Elementary and numeric built-ins

| Family | Status | Wired names | Notes |
|---|---|---|---|
| Trigonometric | ✅ | `sin`, `cos`, `tan`, `cot`, `sec`, `csc` and long aliases | Numeric; exact special angles handled in the pipeline |
| Inverse trigonometric | ✅ | `asin`/`arcsin`, `acos`/`arccos`, `atan`/`arctan`, `atan2`/`arctan2`, `arccot`, `arcsec`, `arccsc` | `asin`, `acos`, `atan` are aliases, not Maple-canonical spellings |
| Hyperbolic | ✅ | `sinh`, `cosh`, `tanh`, `coth`, `sech`, `csch` | Numeric |
| Inverse hyperbolic | ✅ | `asinh`/`arcsinh`, `acosh`/`arccosh`, `atanh`/`arctanh`, `arccoth`, `arcsech`, `arccsch` | Alias spellings |
| Exponential/logarithm | ✅ | `exp`, `expm1`, `ln`, `log`, `log10`/`lg`, `log2`, `ilog[b]`, `ilog2`, `ilog10` | Complex branch handling for logs and direct transcendentals; `ilog[b]` (including `ilog2`/`ilog10`) is Maple's integer logarithm |
| Roots/powers | ⚠️ | `sqrt`, `cbrt`, `pow`, `nroot`, `surd`/`root` | `surd`/`root` choose the branch whose argument is closest to the input's (signed-even / signed-odd for reals) and print unevaluated symbolic roots as `root(x, n)`; exact rational roots are reduced where possible; `pow`/`nroot` are non-Maple names |
| Absolute/sign | ⚠️ | `abs`, `sign`/`sgn`/`signum`, `csgn` and Maple's `f(n, x)` derivative forms | `sign` is Maple's polynomial leading-coefficient sign (`sign(0) = 1`, variable order selectable, optional name binds the leading term); `sgn`/`signum` keep their numeric signum rules including `signum(0) = 0`. Complex signum follows `z/|z|` |
| Rounding | ✅ | `floor`, `ceil`, `round`, `trunc`, `frac` and their `f(n, x)` derivative forms | Exact rational `frac` stays rational; `frac(pi)` prints `pi-3`; complex arguments follow Maple's component-wise rules, including the carry in complex `floor`/`ceil`; derivatives are zero away from discontinuities |
| Error/gamma | ⚠️ | `erf`, `erfc`, `GAMMA`/`gamma`, `Beta`/`beta` | Numeric only; no symbolic identities. `erfc` uses a stable series/continued-fraction split with reflection |
| Bessel | ⚠️ | `BesselJ`, `BesselY`, `BesselI`, `BesselK`, plus `J`, `Y`, `I`, `K` aliases | Real order, arbitrary precision; aliases are non-Maple and bare `I` is the imaginary unit |
| Combinatorial | ✅ | `fact`/`factorial`, `doublefactorial`, `binomial`, `combinat[choose]`, `combinat[permute]` | `fact` is non-Maple; integer answers stay exact while they fit in `i128` (larger ones fall back to float), non-integer/complex factorials and `doublefactorial` use the Gamma/Lanczos continuation; `n!!` is a repeated factorial, not the double factorial. `choose`/`permute` accept lists, sets and non-negative integer sizes, keep duplicate elements in the input, and de-duplicate identical answers; list input answers with lists and set input with sets. Answers larger than 200000 items stay unevaluated |
| Numeric aggregation | ✅ | `min`, `max`, `hypot` | Numeric argument lists, not general Maple sequences/lists |
| Random generators | ✅ | `rand`, `randomize` | `rand()` samples `0..10^12-1`; `rand(a..b)` returns a callable procedure, and `rand(n)` abbreviates `rand(0..n-1)`. `randomize(n)` reseeds the shared stream and returns `n`. The engine uses a seeded xorshift64* stream rather than Maple's Mersenne Twister, so only reproducibility and ranges match Maple, not the exact values |
| Integer arithmetic | ⚠️ | `mod`, `mods`, `modp`, `chrem`, `rem`, `prem`, `sprem`, `iquo`, `irem`, `iperfpow`, `iratrecon` | `mod`/`modp`/`mods` reduce integers and polynomial coefficients, honour Maple's low-left infix precedence (`a+b mod m` is `(a+b) mod m`), and consume inert `Power`, `Factor`, `Normal`, `Expand`, `Factors`, `Divide`, `Gcd` and `Eval`; `` `mod` := mods `` switches ordinary `mod` to the symmetric range. Top-level `chrem` handles integers, multivariate polynomials and lists over pairwise-coprime integer moduli. `rem`/`prem`/`sprem` are polynomial (pseudo-)remainders in one variable; the 2-argument numeric `rem` form keeps the float-remainder fallback. `iperfpow(n, 'p')` returns the largest perfect-power base and assigns the exponent; `irem(m,n,'q')`/`iquo(m,n,'r')` assign the other half of integer division. `iratrecon` reconstructs rationals in integers, polynomials, lists, vectors and matrices with Wang bounds, `maxquo`, `scaled`, and the numerator/denominator assignment form |
| Inert `Power` / `modp1` | ✅ | `Power(a, n)` placeholder, infix `&^`, `Power(a, n) mod m`, `modp1(Power(a, n), m)`, plus the `modp1` data-structure API (§1.7) | Exact multivariate rational coefficients; `RootOf(f, t)` acts as a finite-field coefficient when `m` is prime and `f` is irreducible mod `m` |
| Complex parts | ⚠️ | `re`/`Re`, `im`/`Im`, `arg`/`argument`, `conjugate` | Numeric/complex values; symbolic simplification limited. Lowercase `re`/`im`/`arg` are non-Maple |
| Evaluation | ⚠️ | `evalf`, `evalf[n]`, `Digits`, `kernelopts(maxdigits)`, numeric `Int`/`int`, numeric `Sum`/`sum`, premature-`evalf` warning, user-defined `evalf/constant/K` and `evalf/f` hooks | `evalf(expr[, n])` and `evalf[n](expr)` use the arbitrary-precision `bigfloat` path; `Digits := n` sets the session default, and `kernelopts(maxdigits)` reports the 100000-digit ceiling. Digit counts are validated on lowering. Nested `evalf` honours `Digits`, so `limit(n*(evalf(1/3)-1/(3+1/n)), n=infinity)` shows the premature-rounding failure (`-infinity`) instead of the exact `1/9`. `evalf(Int(...))` integrates with Gauss–Legendre nodes, switching to tanh–sinh quadrature for an endpoint singularity. `evalf(Sum(...))` sums finite ranges, `1/x^p` tails and `RootOf` roots; bounds, nodes and roots stay in arbitrary precision; numerical `fdiff` and non-integer-order `LegendreP(a,b,x)` for `x > 1` stay in arbitrary precision too. `` `evalf/constant/K` `` supplies a value for `K` anywhere inside an `evalf`; `` `evalf/f` `` is reached through `evalf('f'(x))` or a direct hook call, with `type(x, 'complex'('float'))` deciding whether the hook applies | Complex results and functions with no local series still fall back to `f64`; only the documented summation shapes are numeric. Procedure definitions are limited to straight-line assignments, `if` and `return`, not full Maple control flow |
| `identify` | ⚠️ | Recognizes decimals as small rationals, `sqrt(n)`, and small rational multiples of those roots; `pi`, `e`, `ln(2)`, and `ln(10)` are matched internally but print at float precision because the evaluator collapses those constants | Uses a tolerance-based candidate list, not Maple's full algebraic-number recognition; symbolic constants cannot be returned at top level, and ambiguous or high-precision inputs may stay as floats |
| `evalhf` / `evalhf/fcnlist` | ⚠️ | `evalhf(expr)` evaluates numeric expressions at hardware-float precision and prints 15 significant digits; the input is restricted to functions from `evalhf/fcnlist`. Typing `evalhf/fcnlist` (or `evalhf[fcnlist]`) prints that list | Uses the arbitrary-precision evaluator at 15 digits rather than the actual hardware path; symbolic input stays unevaluated |
| `fdiscont` | ⚠️ | Samples a real interval (21 bins by default) and reports ranges where the expression is non-finite or jumps sharply; accepts `res`, `bins`, `newton`, and `pts` | Coarse sampling heuristic, not Maple's divided-difference engine; point discontinuities/cusps can be missed or reported imprecisely, and `number`/`order` only validate |
| `fnormal` | ⚠️ | `fnormal(e)`, `fnormal(e, digits)` and `fnormal(e, digits, epsilon)` set floats smaller in magnitude than `epsilon` (default `10^(2-digits)`) to zero and round the rest to `digits` significant figures, recursing into lists, sets, ranges and equations | Exact subexpressions and symbolic constants are left alone, and a zeroed float prints as `0` rather than Maple's `0.` because the renderer has no typed-zero spelling |
| `numapprox` | ⚠️ | Package entry point for `chebyshev`, usable qualified (`numapprox[chebyshev](...)`) or unqualified; other package names stay unevaluated | Only `chebyshev` is implemented in this batch so far |
| `chebyshev` | ⚠️ | `chebyshev(f, x=a..b[, epsilon])` samples Gauss–Chebyshev nodes and returns an expanded polynomial approximation by truncating small coefficients | Numerical interpolation (fixed 64 nodes), not an adaptive symbolic Chebyshev series object |
| `pade` | ⚠️ | `pade(f, x=a, [m,n])` (or `pade(f, x=a, m, n)`) builds the `[m/n]` Padé approximant from `m+n` Taylor coefficients obtained by symbolic differentiation | Coefficients are evaluated in `f64`; functions whose derivatives the symbolic engine cannot take, and degrees above 48, stay unevaluated |
| `minimax` | ⚠️ | `minimax(f, x=a..b, [m,0])` returns the degree-`m` Chebyshev truncation as a near-minimax polynomial | A nonzero denominator degree, non-numeric ranges and degrees above 63 stay unevaluated; this is a Chebyshev interpolant, not a true Remez exchange |
| `rational` | ⚠️ | `rational(x[, maxden])` converts a float (or a single square root's float value) into the simplest exact fraction with denominator at most `maxden` (default one million) | Non-Maple convenience spelling in this codebase; complex values and inputs with no small faithful fraction stay unevaluated |
| `continued_fraction` | ⚠️ | `continued_fraction(x[, n])` returns the first `n` simple continued-fraction terms as a list; exact rationals use the Euclidean algorithm and floats use greedy floor/reciprocal steps | Non-Maple spelling; `n` is capped at 64 greedy steps for floats, and negative values use floor terms rather than Maple's `NumberTheory` conventions |
| `CurveFitting` | ⚠️ | Package entry point for curve-fitting commands (qualified and unqualified dispatch) | Only `PolynomialInterpolation` is implemented in this batch so far |
| `PolynomialInterpolation` | ⚠️ | `PolynomialInterpolation([[x1,y1],...], x)` or `PolynomialInterpolation([x1,...],[y1,...], x)` builds the Newton divided-difference interpolating polynomial | Numeric-coefficient interpolation only (no symbolic points), and duplicate x-values stay unevaluated |
| `Interpolation` | ⚠️ | `Interpolation(...)` is accepted as an alias for `PolynomialInterpolation` (same point forms) | Alias only: no separate Maple interpolation modes/options; duplicate x-values stay unevaluated |
| `Spline` | ⚠️ | `Spline([[x1,y1],...], x[, degree=3])` builds a natural cubic spline returned as a `piecewise` polynomial | Only numeric data and cubic degree 3 are supported; x-values must be strictly increasing and options beyond degree are not handled |
| `LeastSquares` | ⚠️ | `LeastSquares([[x1,y1],...], x)` fits a line by least squares; `curve=...` with linear parameters is also accepted for simple models | Numeric data only; non-linear/overconstrained symbolic models and options beyond `curve` are limited, and LinearAlgebra matrix `LeastSquares` still takes precedence when its argument form matches |
| `Fit` | ⚠️ | `Fit(curve, xdata, ydata, var)` and `Fit(curve, xy, var)` (list of `[x,y]` pairs or an n-by-2 `Matrix`) solve for the curve's free parameters by least squares over numeric data | Only curves linear in their free parameters are supported; non-numeric/symbolic data and nonlinear parameter models stay unevaluated |
| `RootFinding` | ⚠️ | Package entry point for simple root-finding commands | Only `Bisection` is implemented in this batch so far |
| `Bisection` | ⚠️ | `Bisection(expr, x=a..b)` finds a real root by bisection when the endpoints have opposite sign (equations are treated as `lhs-rhs=0`) | Numeric real root only; no complex roots, no automatic bracketing, and no convergence diagnostics beyond returning the midpoint |
| `Newton` | ⚠️ | `Newton(expr, x=a)` (or `x=a..b` midpoint start) applies Newton iteration using a symbolic derivative when available | Real numeric root only; fails/stays unevaluated on bad initial points, zero/unstable derivatives, or expressions the differentiator cannot handle |
| `Secant` | ⚠️ | `Secant(expr, x=a..b)` or `Secant(expr, x=a, x=b)` finds a real root by the secant method (equations treated as `lhs-rhs=0`) | Real numeric root only; requires two starting points, and can fail/diverge on poor brackets or near-zero secant slopes |
| `RegularChains` | ⚠️ | Package entry point for polynomial rings, triangular-chain descriptors and exact polynomial inspection/reduction | Only systems that are already triangular; no full triangular decomposition, regular-chain arithmetic, real solving, or subpackages |
| `PolynomialRing` | ⚠️ | `PolynomialRing([x,y,...])` returns an inert ring descriptor that fixes the variable order | No field/parameter options; duplicate or non-variable entries stay unevaluated |
| `Triangularize`, `Equations`, `Inequations` | ⚠️ | `Triangularize(F, R)` returns one `regular_chain` when `F` has distinct main variables; `Equations`/`Inequations` inspect that descriptor and return equations/nonconstant initials | Duplicate main variables, constants and non-triangular systems stay unevaluated; no splitting into multiple chains |
| `MainVariable`, `Initial`, `MainDegree`, `Rank`, `Tail`, `Separant` | ⚠️ | Inspect a polynomial against an explicit `PolynomialRing` (or inferred alphabetical order), using exact rational arithmetic | Equations are accepted as `lhs-rhs`; algebraic-number coefficients, nonconstant initials outside the ring and malformed arguments stay unevaluated |
| `NormalForm`, `SparsePseudoRemainder` | ⚠️ | Exact repeated division by chain equations, or a single exact polynomial remainder, returned as a simplified polynomial | Rational-field division is used instead of true pseudo-division; reduction is capped and unsupported shapes stay unevaluated |
| `Groebner` | ⚠️ | Qualified package entry point for `Basis` and `NormalForm`/`Reduce` on exact rational polynomials | Conservative partial implementation: univariate systems are reduced by polynomial GCD; multivariate cases are accepted only for empty/zero systems or a single polynomial (or trivial compatible cases). General multivariate Buchberger bases, non-`tdeg`/`grlex` multivariate orders, and unsupported inputs stay unevaluated |
| `Optimization` | ⚠️ | Package entry point for numeric optimization commands (`Minimize`, `Maximize`, `LPSolve`, `LSSolve`, `NLPSolve`, `QPSolve`, `Interactive`) | Small numeric problems only; no symbolic/convex certificates, no matrix/solver backends, and unsupported forms stay unevaluated |
| `Minimize` | ⚠️ | `Minimize(expr, constraints, vars/ranges)` finds a numeric local minimum via Nelder-Mead with a quadratic penalty for constraints | Numeric objective/constraints only; best-effort local result, no global optimality proof, and non-numeric/unsupported problems stay unevaluated |
| `Maximize` | ⚠️ | `Maximize(expr, constraints, vars/ranges)` finds a numeric local maximum (minimizes negated objective) | Same numeric/local limitations as `Minimize` |
| `LPSolve` | ⚠️ | `LPSolve(objective, constraints, ...)` solves small linear programs numerically; `maximize=true/false` is recognized | No simplex/tableau backend, no duals/sensitivity, and only small numeric linear problems are handled reliably |
| `LSSolve` | ⚠️ | `LSSolve([residuals], vars/ranges/constraints)` minimizes sum of squared residuals numerically | Linear/nonlinear least squares is handled as a generic numeric objective; no matrix factorization, no residual diagnostics |
| `NLPSolve` | ⚠️ | `NLPSolve(objective, constraints, ...)` solves small nonlinear programs numerically; `maximize=true/false` is recognized | Local numeric search only; no gradients/Jacobians/solver options beyond basic parsing |
| `QPSolve` | ⚠️ | `QPSolve(objective, constraints, ...)` solves small quadratic programs numerically via the same local solver | No dedicated QP solver/KKT certificates; quadratic structure is not exploited specially |
| `Interactive` | ⚠️ | Returns an inert `Interactive()` descriptor | No GUI/worksheet UI in the text calculator; arguments are not interpreted |
| `gc` | ⚠️ | Prints Maple's command-line memory report (`bytes used=0, alloc=0, time=0.000`) | Deterministic counters; the calculator has no Maple heap to collect |
| `help` / `example` | ⚠️ | Answer a short bundled synopsis or example for the implemented commands; quoted topics such as `example('sqrt')` work too | No real Maple help browser, topic search, or full help-page text |
| `interface` | ⚠️ | Queries `displayprecision`, `showassumed`, `quiet`, `screenwidth`, `ansi`, `echo` and `version`; `name=value` changes the first four and answers the previous value, while several names answer an expression sequence | Display options do not change computation, and the read-only options are fixed to the text CLI defaults |
| Angle conversion | ✅ | `radians`, `degrees` | Numeric |
| Constants | ✅ | `pi`, `e`, `tau`, `phi`, `catalan`, `gamma`, `euler`, `inf`, `nan`, `I` and aliases | Broad alias set |

### 1.6 Linear algebra

| Maple/calculator command | Status | What actually works | Main limitation |
|---|---|---|---|
| `Matrix` | ✅ | Matrix from `Vector(...)` rows, `list` of row-lists (`[[...], ...]`), explicit `Matrix(r,c)` / `Matrix(r,c,fill)`, or `Matrix(r,c,flat_list)` (row-major, pad with 0) | Numeric/exact explicit entries only; no symbolic entries, no scan/shape/storage/order/datatype/readonly/attributes options, no Maple `<...>` syntax |
| `Vector` | ✅ | Column vector | Numeric exact entries only |
| `IdentityMatrix` | ✅ | `n x n` identity | Integer size only |
| `ZeroMatrix` | ✅ | `m x n` zero matrix | Integer sizes only |
| `DiagonalMatrix` | ✅ | Diagonal matrix from a vector or list | Scalar entries only; no block-matrix form |
| `RandomMatrix` | ⚠️ | `r x c` matrix of integers in `-99..=99`; `c` defaults to `r` | No generator, density, or shape options |
| `Transpose` | ✅ | Matrix transpose | Numeric matrices |
| `HermitianTranspose` | ✅ | Conjugate transpose | Numeric matrices |
| `Dimension` | ✅ | Vector length; matrix `(rows, columns)` as an expression sequence | Numeric vectors and matrices |
| `Trace` | ✅ | Diagonal sum | Numeric matrices |
| `Determinant` | ✅ | Exact Gaussian elimination | Numeric exact matrices; no symbolic determinant |
| `MatrixInverse` | ✅ | Exact Gauss-Jordan inverse | Numeric exact matrices; singular returns unevaluated |
| `GaussianElimination` | ✅ | Upper echelon factor `U` via Gaussian elimination | Numeric exact matrices; no pivoting options |
| `GaussJordan` | ✅ | Reduced row echelon form | Numeric exact matrices |
| `ReducedRowEchelonForm` | ✅ | Alias of `GaussJordan` | Numeric exact matrices |
| `LUDecomposition` | ⚠️ | `P, L, U` with `A = P L U` and partial pivoting | Square numeric matrices; always returns all three factors (no `output` option) |
| `QRDecomposition` | ⚠️ | `Q, R` with `A = Q R` via Gram-Schmidt | Numeric full-column-rank matrices with rows ≥ columns; no conjugation or options |
| `SingularValues` | ⚠️ | Column vector of singular values, largest first | Numeric matrices with at most two rows or two columns, or diagonal matrices |
| `MatrixRank` | ⚠️ | Exact rank | **Maple uses `Rank`**, not `MatrixRank` |
| `Rank` | ✅ | Exact rank via Gaussian elimination | Numeric exact matrices |
| `CharacteristicPolynomial` | ✅ | Cofactor expansion, including symbolic variable | Small matrices only |
| `Eigenvalues` | ⚠️ | Exact eigenvalues for 1×1, 2×2, and triangular matrices | Larger non-triangular matrices stay unevaluated rather than returning a polynomial |
| `Eigenvectors` | ⚠️ | Maple-style default expression sequence `values, vectors` (`Vector` of eigenvalues, `Matrix` of eigenvector columns); accepts explicit `output=values|vectors`/list selection | Exact for 1×1, 2×2, and triangular matrices with a full eigenbasis; generalized problems, `output=list`, and unsupported/defective cases stay unevaluated |
| `JordanForm` | ⚠️ | `J` by default; `output=Q` gives the transition matrix | Same shapes as `Eigenvalues`; defective only supported for 2×2 |
| `SchurForm` | ⚠️ | `T` by default; `output=['T','Z']` gives both factors | Diagonal matrices and real-eigenvalue 2×2 matrices only |
| `LinearSolve` | ✅ | Exact Gaussian elimination | Square numeric systems only |
| `LeastSquares` | ⚠️ | Exact normal-equation minimizer | Numeric full-column-rank matrices; rank-deficient systems stay unevaluated |
| `NullSpace` | ✅ | Exact RREF null-space basis as a list of vectors | Numeric exact matrices; no symbolic entries or options |
| `GramSchmidt` | ✅ | Exact Gram-Schmidt | Numeric vectors only; no normalization option |
| `Basis` | ⚠️ | Basis of the span of a list/set of vectors, a matrix's rows, or a single vector | Numeric entries; no row/column-space distinction; no options |
| `DotProduct` | ✅ | Vector dot product; accepts `conjugate=true|false` option for Maple-call compatibility | Numeric real/rational vectors only (no complex conjugation semantics beyond real identity) |
| `OuterProduct` | ✅ | Matrix `u v^T` | Numeric vectors; no conjugation |
| `Angle` | ⚠️ | Angle `arccos((u·v)/|u||v|)` | Uses floating point except for parallel/orthogonal; no options |
| `Distance` | ✅ | Euclidean distance between two vectors | Numeric vectors of equal length |
| `Multiply` | ✅ | Scalar × vector/matrix, matrix × matrix, matrix × vector, vector × vector | Numeric exact entries; no options |
| `Norm` | ⚠️ | Vector/matrix 1/2/∞/-∞/0/Frobenius norms; defaults to infinity norm (Maple-style); accepts `conjugate=` for compatibility | Numeric values only (real/rational); general `p` norms are floating-point; matrix 2-norm only when singular values are available |
| `Normalize` | ✅ | Divide a vector or matrix by its infinity norm (or explicit `p`) | Numeric entries; zero vectors/matrices stay unevaluated |
| `MatrixMultiply` | ⚠️ | Matrix product | **Not a standard Maple top-level name**; Maple uses `.` or `MatrixMatrixMultiply` |

Missing linear-algebra surface includes `RowSpace`, `ColumnSpace`, `Adjoint`, `MatrixExponential`, `MatrixPower`, symbolic matrices, and indexing/slicing.

### 1.7 `modp1` data structure

A `modp1` object is a dense univariate polynomial over `Z_n`. The calculator
carries it through the expression tree as an internal marker, so it can be
assigned to a name and handed to later `modp1` calls. It prints as its reduced
polynomial (the existing output format, without an appended ` mod n`).

| Group | Implemented commands | Notes |
|---|---|---|
| Conversion | `ConvertIn`, `ConvertOut`, `Prime` | `ConvertIn` accepts a polynomial or a coefficient sequence (`ConvertIn(list(...), x)`, `ConvertIn([1,2,3],x)`, `ConvertIn(1,2,3,x)`) and tolerates a redundant trailing modulus (`ConvertIn(1,2,3,x,p)`); `ConvertOut` without an indeterminate answers the coefficients lowest degree first |
| Construction | `Zero`, `One`, `Constant`, `Monomial`, `Randpoly` | `Randpoly` uses a deterministic generator so output is reproducible |
| Queries | `Degree`, `Ldegree`, `Coeff`, `Lcoeff`, `Tcoeff`, `Indeterminate`, `Modulus`, `IsZero`, `IsOne`, `IsConstant` | `Degree(0) = 0`, `Ldegree(0) = 1` |
| Arithmetic | `Add`, `Subtract`, `Multiply`, `Power`, `Diff`, `Eval`, `Shift`, `Translate`, `UNormal` | `UNormal` fails when the leading coefficient is not a unit |
| Division and GCD | `Quo`, `Rem`, `Divide`, `Prem`, `Gcd`, `Gcdex`, `Lcm`, `Powmod`, `Resultant` | Requires a prime modulus; `Gcdex(...,s,t)` answers the sequence `g, s, t` (no assignment), while `Gcd(...,s,t)` binds the cofactors |
| Roots and factorization | `Roots`, `Factors`, `Sqrfree`, `Irreduc` | Trial enumeration / division; requires a prime modulus |
| Interpolation | `Interp` | Point lists can be written as `list(...)` or as a `[...]` literal; both build the same node |
| Matrices and CRT | `Det`, `Smith`, `Chrem` | Accepts angle-bracket matrices (`<a,b;c,d>`); `Det` uses fraction-free elimination, `Smith` answers a diagonal matrix whose entries divide the next, `Chrem` uses extended Euclid on `F_p[x]`. All require a prime modulus |

`evalb(zero = 0)` answers `false`: a `modp1` object is a data structure, not
the integer zero, even when its polynomial part is zero.

Still unevaluated: `Embed`. Its calling convention could not be confirmed from
the Maple help pages, so it is returned unchanged rather than guessed at.
`Det`, `Smith` and `Chrem` now consume angle-bracket matrix and `[...]` list
literals.

Limitations:

- The object is univariate. A multivariate argument falls back to the older
  coefficient-wise `mod` reduction and answers a plain expression, not a
  `modp1` object.
- `RootOf` coefficients cannot live in a `ModPoly`; those expressions keep the
  sparse-polynomial path and answer a plain reduced expression.
- Multi-value answers (`ConvertOut`, `Roots`, `Factors`, `Sqrfree`, `Gcdex` with
  `s, t`) are rendered as a comma-separated expression sequence. Set and list
  literals now parse, but these commands keep the historical sequence output.
- A composite modulus leaves the field-dependent commands (`Quo`, `Rem`,
  `Divide`, `Prem`, `Gcd`, `Gcdex`, `Lcm`, `Powmod`, `Resultant`, `Roots`,
  `Factors`, `Sqrfree`, `Irreduc`, `Det`, `Smith`, `Chrem`) unevaluated.
- `Smith` returns monic diagonal entries; `Chrem` requires pairwise-coprime
  polynomial moduli and answers the canonical remainder modulo their product.
- Root and factor searches give up above one million enumeration candidates.
- A `modp1` object answers a polynomial, not Maple's printed `... mod n` form;
  this matches the existing calculator tests.

### 1.7b `modp2` data structure

A `modp2` object is a dense bivariate polynomial over `Z_p`. It travels as a
`__modp2` marker and prints as its reduced polynomial followed by ` mod p`.

| Group | Implemented commands | Notes |
|---|---|---|
| Conversion | `ConvertIn`, `ConvertOut` | `ConvertIn(a, x, y)` is implicit for bare polynomials; `ConvertOut(a, x, y)` returns a plain bivariate expression |
| Construction | `Zero`, `One`, `Constant`, `Randpoly` | `Randpoly(3,4,x,y)` reproduces Maple's documented polynomial exactly |
| Queries | `Degree`, `TotalDegree`, `Coeff`, `Content`, `Primpart` | A variable is selected by name or by index (`1` is `x`, `2` is `y`) |
| Arithmetic | `Add`, `Subtract`, `Multiply`, `Power`, `Diff`, `Eval`, `RingMultiply`, `VarSwap` | `Diff(a, 2)` differentiates with respect to the second variable; `Power` and `&^` are synonyms |
| Division and GCD | `Prem`, `Pquo`, `Divide`, `Gcd`, `Lcm` | Pseudo-division uses the main variable `x`; all field commands require a prime modulus |

Still unevaluated: `Factors`, `Sqrfree`, `Unit`. Bivariate factorization has no
finite-field algorithm in this engine, so those names are handed back rather
than guessed at. Composite moduli leave every field-dependent command
unevaluated.

### 1.8 Containers, relations and the assumption system

**Syntax.** Set and list literals parse in atom position and print the way they
were typed: `{1,2,3}` is a `set` node printing `{1, 2, 3}`, `[1,2,3]` is a
`list` node printing `[1, 2, 3]`; both accept the empty form `{}` / `[]` and
nest. Relational punctuation is normalised in the parser to the conventional
function names (`<`→`lt`, `>`→`gt`, `<=`→`le`, `>=`→`ge`, `<>`→`ne`) and
prints back infix; `::` and `assuming` keep their names. Arithmetic binds
tighter than a relation, so `a < b+c` is a comparison of two sums. A comma at
the top level builds Maple's expression sequence (`1, 2, 3`), and each operand
is evaluated before printing. Angle-bracket literals build linear-algebra
objects: `<a,b>` is a column vector and `<a,b;c,d>` a matrix with
semicolon-separated rows. They lower to the same `Vector`/`Matrix` nodes as the
constructor commands, so `Determinant(<1,2;3,4>)` works. The word
connectives `and` and `or` also parse infix and print back unchanged; `and`
binds tighter than `or`, and both bind looser than equations, so
`(x=1) and (y=2)` keeps its two sides separate.

**Commands.**

| Maple command | Status | What actually works | Main limitation |
|---|---|---|---|
| `assume` | ⚠️ | Records one property per variable and echoes the call. Accepts `x>0`, `x<0`, `x>=0`, `x<=0`, `x=0`, `x<>0`, `x::integer`, a bare `assume(x)` (real), and multiple/`and`-joined conditions. The property feeds `simplify`, `is`, `coulditbe` and `about` for the rest of the session | One property per variable; a later `assume` on the same name replaces the earlier one; no intervals (`0<x<1`) or compound properties |
| `about` | ✅ | Reports the recorded property in Maple's two-line wording (`Originally x, renamed x~:` / `  is assumed to be: ...`), or `x: nothing known about this object` when no property is recorded | Only named variables from the one-property session model; no expression assumptions or property lattice |
| `forget` | ✅ | Drops the recorded property and echoes the call | Only named variables; no wildcard/`forget(all)` |
| `is` | ⚠️ | `is(x, property)` and `is(predicate)` (`x>0`, `x::integer`, `and(...)`, `or(...)`) return `true`, `false` or `FAIL` | Only local reasoning: exact numeric values, the recorded property, and simple arithmetic/`abs`/power propagation; no general property lattice, solve-based inference, or interval arithmetic |
| `coulditbe` | ⚠️ | The one- and two-argument forms; answers `false` only when `is` proves the predicate false, otherwise `true` | Same reasoning as `is`; `true` means "not refuted", not "a witness exists" |
| `type` | ⚠️ | Surface type tests such as `integer`, `posint`, `fraction`, `rational`, `float`, `numeric`, `symbol`, `string`, `list`, `set`, `equation`, `function`, and the structured `complex(float)`, `list(t)` and `set(t)` forms | Does not read assumptions; no general Maple type lattice or user-defined `type/T` procedures |
| `whattype` | ⚠️ | Reports the top-level object type, including `` `+` ``, `` `*` ``, `` `^` ``, `function`, `list`, `set`, `string` and numeric subtypes | No `whattype[kernel]`, extended numeric classes or object-specific names |
| `evalb` | ⚠️ | Decides `true`/`false`, `type(...)`, `::`, structural `=`/`<>`, numeric `<`/`<=`/`>`/`>=` and `and`/`or`/`not`, while preserving the `modp1` object rule | Keeps inequalities with free symbols unevaluated (`evalb(y<x)`); no assumption-based or boolean-package values |
| `ifelse` | ⚠️ | Selects a branch when `evalb` can decide the condition | Symbolic conditions stay unevaluated |
| `nops` / `op` | ⚠️ | Counts and extracts operands of lists, sets, function calls, sums and products; supports positive/negative indices, `i..j`, nested selector lists and `op(0, e)` heads | No float mantissa/exponent operands or series operands |
| `assuming` | ⚠️ | `expr assuming cond` installs `cond` only while `expr` is lowered, so `simplify`/`is` inside it see the local property; it never leaks into the session | One condition argument; the same one-property-per-variable model as `assume` |

**Properties.** `real`, `positive`, `negative`, `nonnegative`, `nonpositive`,
`nonzero`, `zero`, `integer`, `rational`, `complex`, `even`, `odd`, `prime`,
`posint`, `negint`, `nonnegint`, `nonposint`.

**Trigonometric quadrant rules.** Under a session or option assumption the
angle rules settle half-integer multiples of `pi`: for `cos(n*pi/2)`/`sin(n*pi/2)`
an odd `n` gives `0` and `(-1)^((n-1)/2)`, an even `n` gives `(-1)^(n/2)` and
`0`. Merely knowing `integer` leaves the quadrant open, so the call is kept
unevaluated. `cos(n*pi)`, `sin(n*pi)`, `tan(n*pi)` and `exp(n*I*pi)` follow the
same parity split. A negative literal power base prints bracketed (`(-1)^n`),
not `-1^n`.

---

## 2. Library and descriptor modules

These modules are exported from `src/symbolic/mod.rs` but are not called by `calculus::command`, `call_builtin`, or the calculator REPL. From a user's point of view, they do not exist yet.

### 2.1 `special_fn` — 31 functions, all 🟡 as user-facing features

The formulas were corrected in Track B and are covered by module tests, but the module is still not reachable from the calculator.

| Function | Code status | Notes |
|---|---|---|
| `ln_gamma` | ✅ | `libm::lgamma`; correct numerically |
| `pochhammer` | ✅ | Correct for nonnegative integer `n` |
| `erfi` | ✅ | Correct power series with an asymptotic fallback for large arguments |
| `legendre_p` | ✅ | Stable recurrence |
| `legendre_q` | ⚠️ | Correct closed form on the real cut `(-1, 1)`; returns `NaN` outside it |
| `hermite_h` | ✅ | Physicist's recurrence |
| `laguerre_l` | ✅ | Standard recurrence |
| `chebyshev_t` | ✅ | Standard recurrence |
| `chebyshev_u` | ✅ | Standard recurrence |
| `jacobi_p` | ✅ | Standard recurrence with the usual normalization |
| `gegenbauer_c` | ✅ | Standard recurrence for the usual normalization |
| `elliptic_k` | ✅ | AGM implementation |
| `elliptic_e` | ✅ | AGM implementation |
| `elliptic_f` | ⚠️ | Adaptive quadrature; real branch, limited by the integrable endpoint singularity |
| `elliptic_e_incomplete` | ⚠️ | Adaptive quadrature over the defining integral |
| `elliptic_pi` | ⚠️ | Adaptive quadrature; poles are not specially handled |
| `hypergeom` | ⚠️ | Convergent `pFq` series, truncated when terms stop contributing |
| `lerch_phi` | ⚠️ | Direct series in its convergence region; no analytic continuation |
| `appell_f1` | ⚠️ | Correct double series in its convergence region |
| `dirac` | ❌ | Numeric spike, not a distribution |
| `heaviside` | ✅ | Numeric step with `H(0)=1/2` |
| `jacobi_sn` | ⚠️ | `sin(am(u, k))` with RK integration; real branch only |
| `jacobi_cn` | ⚠️ | `cos(am(u, k))` with RK integration; real branch only |
| `jacobi_am` | ⚠️ | Fourth-order RK integration of the defining ODE; real branch only |
| `jacobi_theta1` | ⚠️ | Correct theta series for `|q| < 1` |
| `jacobi_theta2` | ⚠️ | Correct theta series for `|q| < 1` |
| `jacobi_theta3` | ⚠️ | Correct theta series for `|q| < 1` |
| `jacobi_theta4` | ⚠️ | Correct theta series for `|q| < 1` |
| `lambert_w` | ⚠️ | Principal branch only; no `W_{-1}` and fragile near branch points |
| `fresnel_c` | ✅ | Series with the correct coefficients |
| `fresnel_s` | ✅ | Series with the correct coefficients |

### 2.2 `statistics` — ⚠️ callable through the `Statistics` package

The numeric library functions (`mean`, `median`, `standard_deviation`, `variance`, `quantile`, `mode`, `histogram`, distribution constructors, `cdf`, `pdf`, `sample`) remain available, and the module now also registers a `Statistics` package in the calculator. Both the qualified bracket form (`Statistics[Mean]([...])`) and unqualified calls are dispatched.

| Command | Status | What actually works | Main limitation |
|---|---|---|---|
| `Statistics` / `with` | ⚠️ | `Statistics[Command](...)` and unqualified exports, plus `with(Statistics)` | `Statistics:-Command` spelling is not parsed; use brackets. `Beta` is exported only through the qualified form |
| `RandomVariable` | ⚠️ | Wraps a distribution and accepts it in every distribution query | Numeric parameters only; no symbolic/parameterized distributions |
| `Normal`, `Uniform`, `Binomial`, `Poisson`, `Exponential`, `Beta`, `Gamma`, `ChiSquare`, `StudentT`, `Bernoulli`, `DiscreteUniform`, `Geometric`, `LogNormal`, `Weibull` | ⚠️ | Distribution constructors with parameter validation (Maple parameterization, including `Exponential(b)` scale parameter) | Numeric parameters only; bare `Beta(a,b)` remains the Beta function, so use `Statistics[Beta](a,b)` |
| `PDF`, `CDF`, `Quantile` | ⚠️ | Numeric density/CDF for distributions and inverse CDF/quantile for distributions; `Quantile` also computes sample quantiles for numeric data lists and column-wise for numeric `Matrix` inputs (returning a `Vector`) using Maple's default method 7 (`q = 1/3 + (n + 1/3)*p`) | Evaluation point/quantile must be numeric; data `Quantile` supports no `method`/`ignore`/`weights` options; symbolic points stay unevaluated |
| `Probability` | ⚠️ | `Probability(X <= x)`, `<`, `>=`, `>`, `=`, `<>`, bounded `and` events, and `Probability(dist, a, b)` | No `or`, no symbolic events, and comparisons must reference the same distribution |
| `Mean`, `Median`, `Mode`, `Variance`, `StandardDeviation` | ⚠️ | Data lists (`[1,2,3]`, `DataSeries(...)`), distribution objects, and `Mean`/`Median`/`Variance`/`StandardDeviation(Matrix)` column-wise vectors | Numeric data only; matrix-column support currently applies to `Mean`, `Median`, `Variance`, and `StandardDeviation`; `Mode` returns a list for ties; sample variance uses `n-1` |
| `Skewness`, `Kurtosis` | ⚠️ | Maple's coefficient of skewness and coefficient of kurtosis for data, closed forms for distributions | Requires enough data (`n >= 3` / `n >= 4`); kurtosis is not the excess form (a normal has kurtosis `3`) |
| `Covariance`, `Correlation` | ⚠️ | Two equal-length numeric lists; sample covariance (`n-1`) | No matrix/list-of-pairs form or weights |
| `Describe` | ⚠️ | `record` with count, mean, median, variance, standard deviation, min/max, quartiles, and (when available) skewness | Subset of Maple's summary record; no options |
| `Sample` | ⚠️ | `Sample(dist, n)` returns a list; `Sample(dist, [m,n])` returns an m-by-n nested list; optional seed and `method=default` are accepted | Non-Maple seed argument; only the default sample method is supported (other `method`/range/out option forms stay unevaluated); large binomial/Poisson/Student-T samples use normal approximations, so the stream is not Maple's |
| `Regression` | ⚠️ | `Regression(X, Y, v)` returns the least-squares line; `Regression(X, Y)` returns `[intercept, slope]` | Linear only; no options or output modules |
| `LinearFit` | ⚠️ | Simple linear form plus Maple's list-of-basis form (`LinearFit([1, x], X, Y, x)`) and point-list form | Algebraic parameter models, operator form, weights, `output`, and `summarize` are not handled |
| `Fit` | ⚠️ | Least-squares fit for an explicit model `Fit(f, X, Y, v)` (lists or `Vector`s/one-column `Matrix`es) and the XY-matrix form `Fit(f, XY, v)` (delegates to CurveFitting fit) | No `output`/`weights`/`summarize`/`initialvalues` options; unsupported forms stay unevaluated |
| `OneTTest` / `OneSampleTTest` | ⚠️ | Two-sided one-sample t-test returning `record(statistic=..., pvalue=..., degreesoffreedom=...)` | No options/alternatives/confidence intervals |
| `TwoTTest` / `TwoSampleTTest` | ⚠️ | Welch's two-sample t-test record | No pooled-variance option, paired form, or alternatives |
| `OneSampleChiSquareTest` | ⚠️ | Two-sided chi-square test for a variance against `sigma0^2` | No options or one-sided alternatives |
| `OneWayANOVA` | ⚠️ | ANOVA record with `F`, `pvalue`, and both degrees of freedom | No table formatting, post-hoc tests, or options |
| `Histogram`, `ScatterPlot`, `BoxPlot` | ⚠️ | Return data descriptors (`Histogram(edges, counts)`, `ScatterPlot(points)`, `BoxPlot(five-number summary)`) | Not rendered graphics; no Maple plot options |
| `DataSeries` | ⚠️ | Wraps a numeric list so it is accepted by the descriptive commands | Wrapper only; no labels, metadata, or Maple data-structure operations |

### 2.3 `plot` / `plots` / `plottools` — ⚠️ inert descriptors

The numeric `plot` library (`Plot2D`/`Plot3D` samplers, `implicitplot`, `listplot`, `pointplot`, `spacecurve`, `animate`) remains. The calculator now also registers `plots` and `plottools` packages, so the full table surface below is callable — qualified (`plots[pointplot](...)`, `plottools[circle](...)`) or unqualified. Because this is a text calculator, every command validates its arguments and returns an inert `PLOT(...)` or `PLOT3D(...)` descriptor that preserves the original call; `setoptions`/`setoptions3d` return inert option calls. Malformed or unsupported forms stay unevaluated.

| Command | Status | What actually works | Main limitation |
|---|---|---|---|
| `plot`, `plot3d` | ⚠️ | Require at least one argument; return `PLOT(plot(...))` / `PLOT3D(plot3d(...))` | No rendering; no option handling |
| `display` | ⚠️ | Combines plot descriptors/sets; chooses `PLOT3D` when any child is a 3D descriptor | No rendering or option merging |
| `animate` | ⚠️ | Requires an expression and a parameter/range; returns an inert descriptor | No frame generation |
| `pointplot`, `pointplot3d`, `listplot`, `listplot3d`, `matrixplot`, `textplot` | ⚠️ | Validate list/set data and return the matching descriptor | No rendering; no data validation beyond list shape |
| `polarplot`, `logplot`, `semilogplot`, `loglogplot`, `complexplot` | ⚠️ | Require at least one argument; return an inert descriptor | No rendering, sampling, or axis transformations |
| `parametricplot` | ⚠️ | Requires a parametric specification list `[x(t), y(t), t=a..b]` (or three separate arguments ending in a parameter range) and returns an inert descriptor | No sampling or rendering; malformed specifications stay unevaluated |
| `contourplot`, `contourplot3d`, `densityplot` | ⚠️ | Require at least one range; return an inert descriptor | No contour/density computation |
| `implicitplot`, `implicitplot3d` | ⚠️ | Require two/three ranges; return an inert descriptor | No curve/surface solving |
| `fieldplot`, `fieldplot3d`, `gradplot` | ⚠️ | Require two/three ranges; return an inert descriptor | No vector-field evaluation |
| `spacecurve`, `tubeplot` | ⚠️ | Require a range; return an inert 3D descriptor | No curve/tube geometry |
| `inequal` | ⚠️ | Requires two ranges; returns an inert descriptor | No region computation |
| `odeplot` | ⚠️ | Requires at least two arguments; returns an inert descriptor | No `dsolve` numerical-solution integration |
| `arrow`, `dualaxisplot` | ⚠️ | Require coordinate lists / two arguments and return an inert descriptor | No rendering; 3D arrow chosen by coordinate length |
| `setoptions`, `setoptions3d` | ⚠️ | Return the option call inertly | No global default-option state |
| `plottools`: `line`, `point`, `circle`, `rectangle`, `polygon`, `sphere`, `cylinder`, `cone`, `cube` | ⚠️ | Primitive descriptors that can be passed to `display` | No rendering or geometric operations |

### 2.4 `control_flow` — ❌ library-only

Implemented descriptors: `IfBranch`, `ForLoop`, `WhileLoop`, `Procedure`, `Return`, `Break`, `Next`; helpers `type_check`, `whattype`, `eval_expr`, `evalf_expr`, `evalc_expr`, `print_expr`, `lprint_expr`, `error_raise`.

Status: **string formatting/descriptor stubs**, not an evaluator. Loops return strings like `"body=i"`; procedures return strings; conditions are evaluated by a simplified helper. No parser integration exist for `if`, `for`, `while`, `proc`, `return`, `break`, or `next`.

### 2.5 `packages` — 🟡/❌ library-only

The module defines descriptors for many Maple packages:

`LinearAlgebra`, `VectorCalculus`, `Calculus/Student`, `DEtools/PDEtools`, `Physics`, `Optimization`, `GroupTheory`, `Combinatorics`, `NumberTheory`, `GraphTheory`, `PolynomialTools`, `StringTools`, `ListTools`, `plots/plottools`, `Financial`, `Units`, `ImageTools`, `ArrayTools`, `CurveFitting/Slode`, `PartiallyOrderedSets`, `PolyhedralSets`.

Useful pieces exist (`Polynomial::evaluate`, `Polynomial::derivative`, `Financial::compound`, `Unit` conversion, `CurveFit::fit_linear`, `StringTools::len`, `ListTools` aggregates), but many are placeholders:

| API | Result | Verdict |
|---|---|---|
| `Matrix::determinant` | `1.0` for any matrix larger than 2x2 | ❌ placeholder |
| `Matrix::solve_linear` | Returns `b` unchanged | ❌ placeholder |
| `Matrix::eigenvalues` | Only 1x1/2x2; empty otherwise | ⚠️ |
| `divergence` | `0.0` | ❌ |
| `curl` | `[0, 0, 0]` | ❌ |
| `line_integral` | `0.0` | ❌ |
| `surface_integral` | `0.0` | ❌ |
| `limit_eval` | Returns the limit point | ❌ |
| `ODE::solve` / `PDE::solve` | Formatted strings | ❌ |
| `LinearOpt::solve` | `0.0` | ❌ |
| `NonlinearOpt::solve` | Zero vector | ❌ |
| `Group::elements` | Fictional `name_i` strings | ❌ |
| `Slode::series_solution` | Formatted string | ❌ |
| `PolyhedralSet::approximate_volume` | `1.0` | ❌ |

None of `packages` is wired into the calculator.

---

## 3. Non-Maple names and semantic mismatches

These are the most important compatibility issues to fix or document.

| Name in mathcraft | Maple equivalent | Issue |
|---|---|---|
| `fact` | `factorial` | Non-Maple alias |
| `sgn` | `signum` | Non-Maple alias |
| `lg` | `log10` | Non-Maple alias |
| `pow` | `^` / `power` | Non-Maple function name |
| `nroot` | `surd` / `root` | Non-Maple alias |
| `sine`, `cosine`, `tangent`, `cotangent`, `secant`, `cosecant` | `sin`, `cos`, ... | Non-Maple aliases |
| `asin`, `acos`, `atan` | `arcsin`, `arccos`, `arctan` | Aliases; Maple-canonical forms are the `arc*` names |
| `re`, `im`, `arg` | `Re`, `Im`, `argument` | Lowercase forms are non-Maple |
| `J`, `Y`, `I`, `K` | `BesselJ`, `BesselY`, `BesselI`, `BesselK` | Non-Maple aliases; bare `I` is the imaginary unit |
| `MatrixMultiply(A,B)` | `A.B` / `MatrixMatrixMultiply` | Non-standard top-level name |
| `MatrixRank(A)` | `Rank(A)` | Non-standard top-level name |
| `MatrixInverse`, `Trace`, `Determinant`, `Eigenvalues`, etc. | `LinearAlgebra:-...` | Generally package-level in Maple, not top-level unless loaded |
| `evalf` with two arguments | `evalf(expr, n)` | Works only through the separate `bigfloat` rendering path, not through `call_builtin` |

---

## 4. High-value Maple functions and areas that are missing

### P0 — correctness or capability gaps that block normal Maple use

- [x] **Assumptions (partial)**: `assume`, `forget`, `is`, `coulditbe`, `assuming`, and assumption-aware `simplify` are wired. Still missing: ranges/intervals, `about`, and assumption-aware `solve`/`limit`.
- [ ] **General `solve`**: degree 3+ now works when the polynomial splits into rational-linear and quadratic factors; irreducible cubics/quartics, `RootOf` solutions, symbolic coefficients, inequalities and nonlinear systems remain.
- [ ] **`rsolve`**: general characteristic-root and variable-coefficient recurrences (first/second-order constant coefficients are now supported).
- [ ] **`fsolve`**: arbitrary precision, guaranteed branch selection for transcendental systems, `method`, `digits`, `epsilon`, and unit-bearing options; `avoid`, `maxsols`, starting values, complex rectangles, and procedure lists are now handled.
- [ ] **`int`**: integration by parts, substitution, trig integrals, general partial fractions, symbolic definite bounds, special-function integrals.
- [ ] **`dsolve`**: numeric solving, higher-order ODEs, ODE systems, `pdsolve`.
- [ ] **`series`/`asympt`**: order-carrying series, Laurent/Puiseux series, asymptotic expansions.
- [ ] **Transforms**: the `inttrans` package is registered. `laplace` handles a small table (`1`, `t^n`, `exp(a*t)`, `sin(a*t)`, `cos(a*t)`, `sinh(a*t)`, `cosh(a*t)`, linearity/independent factors) and otherwise stays unevaluated. `invlaplace` handles the inverse of that small table (`1/s^n`, `1/(s-a)`, `s/(s^2±a^2)`, `a/(s^2±a^2)`, linearity/independent factors) and otherwise stays unevaluated. `fourier`, `invfourier`, `ztrans`, and `invztrans` are wired conservatively (linearity/independent-factor pullout only; no closed-form table) and otherwise stay unevaluated. `mellin` is not wired.
- [x] **`VectorCalculus` package**: registered; qualified calls delegate to the existing vector-calculus evaluator (`Gradient`, `Divergence`, `Curl`, `Laplacian`, `DirectionalDiff`, `evalVF`, `CrossProduct`, `PathInt`, `LineIntegral`, `SurfaceIntegral`, `Flux`). Unsupported cases stay unevaluated.
- [ ] **`DifferentialGeometry` package**: registered as a conservative surface (`DGsetup`, `DGinfo`, `ExteriorDerivative`, `LieDerivative`, `Hook`, `Pullback`, `Pushforward`, `Transformation`). Commands currently stay unevaluated (no tensor/frame evaluator).
- [ ] **Orthogonal polynomials (symbolic)**: `ChebyshevT`, `ChebyshevU`, `HermiteH`, `LaguerreL`, `JacobiP`, and `GegenbauerC` evaluate integer-degree symbolic forms to expanded polynomials (Jacobi/Gegenbauer parameters must be exact rationals). The `orthopoly` package is registered with conservative qualified short names (`orthopoly[T]`, `[U]`, `[H]`, `[L]`, `[P]`, `[G]`, `[J]`); the single-letter names are not exported unqualified, and unsupported forms stay unevaluated.
- [ ] **`GraphTheory` package**: registered. `Graph`/`Digraph` construct unweighted graph objects from vertex lists (or counts) and edge lists. `AdjacencyMatrix` returns a 0/1 adjacency matrix; `IncidenceMatrix` uses unsigned incidence for undirected graphs and `-1`/`+1` for directed edges. `ShortestPath` performs an unweighted breadth-first search and returns a vertex list (or `[]` when no path exists). `AllPairsShortestPath` returns the unweighted distance matrix, with `infinity` for unreachable pairs. `IsConnected` reports connectivity of the underlying undirected graph (arc directions ignored, as in Maple), and `ConnectedComponents` returns components as a list of vertex lists using the same underlying graph. `CliqueNumber` computes the exact maximum clique size on the underlying graph by exhaustive search (graphs with more than 18 vertices stay unevaluated). `ChromaticNumber` computes the exact chromatic number of an undirected unweighted graph by backtracking, starting from the clique lower bound; directed and optioned forms stay unevaluated. `MaxMatching` (and Maple's `MaximumMatching` spelling) returns a set of edges forming an exact maximum matching, ignoring arc direction; graphs with more than 20 vertices stay unevaluated. `EulerianCycle` (and Maple's `FindEulerianCycle` spelling) returns a closed vertex trail using Hierholzer's algorithm for undirected and directed graphs; non-Eulerian or optioned forms stay unevaluated. `HamiltonianPath` (and Maple's `FindHamiltonianPath` spelling) returns a vertex path using an exact backtracking search; optioned forms stay unevaluated. `DrawGraph` returns an inert `PLOT(DrawGraph(G))` descriptor for a single graph; optioned or list/set forms stay unevaluated. `IsTree` returns `true` only for an undirected connected graph with exactly `n-1` edges (the empty graph returns `false`); directed or malformed forms stay unevaluated. `DegreeSequence` returns a list of vertex degrees and ignores arc direction for directed graphs. `VertexNeighbors`/`Neighbors` returns the neighbor list for a named vertex, or a list of neighbor lists for the whole graph, over the underlying undirected edges; unknown vertices and malformed forms stay unevaluated. The remaining commands are added incrementally, and unsupported forms stay unevaluated.
- [ ] **`Geometry` package**: registered for 2D analytic geometry. Named objects are kept as inert constructor terms such as `point(A, [x, y])` and `line(l, [A, B])`, so later queries can read their definitions without session state. The `point`, `line`, and `circle` names collide with `plottools` exports, so those constructors are reached through `Geometry[point](...)`, `Geometry[line](...)`, and `Geometry[circle](...)`; the unambiguous commands are also callable directly. `point` accepts `Geometry[point](P, [x, y])` or `Geometry[point](P, x, y)` and returns an inert point object. `line` accepts two point objects as `Geometry[line](l, [A, B])` or as separate arguments and returns an inert line object; equation-based definitions still need axis names and stay unevaluated. `circle` accepts three boundary points, two diameter endpoints, or a center point and radius through `Geometry[circle](...)` and keeps the defining data in an inert circle object. `triangle` accepts three point objects as `triangle(T, [A, B, C])` (or separate arguments) and returns an inert triangle object; side-length and side-angle forms stay unevaluated. `segment` accepts two point objects as `segment(seg, [A, B])` or as separate arguments and returns an inert segment object. `angle` (also `Angle` and `FindAngle`) compares two line or segment directions: parallel lines give `0`, perpendicular lines give `pi/2`, and other numeric directions give an `arccos` expression; circles and malformed forms stay unevaluated. `distance` gives the exact Euclidean distance between two points or between a point and a line, using radicals where needed; unsupported object pairs stay unevaluated. `ArePerpendicular` compares the direction dot product of two lines or segments and returns `true` or `false` when that expression is provably zero or nonzero; symbolic underdetermined cases and the optional condition argument stay unevaluated. `AreParallel` applies the same test to the direction cross product of two lines or segments. `midpoint(C, A, B)` and `midpoint(C, seg)` return the exact midpoint as a point object. `circumcircle(cc, T)` builds a circle from a triangle's exact circumcenter and radius; an optional `centername=name` binding names the center. Collinear triangles stay unevaluated. `incircle(ic, T)` builds the inscribed circle from exact side lengths with the same optional center name. `centroid(G, T)` and `centroid(G, [P1, ...])` return the arithmetic mean of the vertices as a point object. `orthocenter(H, T)` uses the exact circumcenter and Euler-line relation; collinear triangles stay unevaluated. `circumcenter(O, T)` (or a list of three points) returns the circumcenter directly as a point object; `incenter(I, T)` does the same for the weighted vertex average determined by the side lengths. Unsupported, malformed, and optioned forms stay unevaluated.
- [ ] **`StringTools` package**: registered for conservative string operations. `Length(s)` returns the character count of a literal string (and `StringTools[Length](s)` works for names shared with other packages). `SubString(s, m..n)` (also `SubString(s, m, n)`) returns the inclusive one-based slice, with negative endpoints counted from the end; zero, out-of-range, symbolic, malformed, and optioned forms stay unevaluated. `Join(list, sep)` concatenates a list of literal strings with an optional fixed separator (empty by default); non-string items and optioned forms stay unevaluated. `Split(s, sep)` splits on separator characters (or whitespace by default) and preserves empty fields for consecutive separators; symbolic/empty-separator/optioned forms stay unevaluated. `LowerCase(s)` and `UpperCase(s)` case-fold literal strings (ASCII/Unicode case mapping via Rust); symbolic/optioned forms stay unevaluated. `Trim(s, chars?)` trims Unicode whitespace by default, or trims any leading/trailing characters from the literal `chars` set; symbolic/optioned/non-string forms stay unevaluated. `Replace(s, old, new)` replaces all literal occurrences of a non-empty literal `old` string with literal `new`; symbolic/empty-search/optioned/non-string forms stay unevaluated. `Reverse(s)` reverses Unicode scalar values of a literal string; symbolic/optioned forms stay unevaluated. `Find(s, sub)` returns the 1-based Unicode-scalar index of the first literal `sub` occurrence, or `0` when absent; symbolic/empty-substring/optioned forms stay unevaluated. `RegExpMatch(s, pat)` is registered but stays unevaluated (no regex engine dependency; conservative). `Encode(s, enc?)`/`Encode(s, encoding=name)` supports conservative literal encodings `null`, `base64`, `percent`, and `rot13`; unknown encodings and non-literal forms stay unevaluated. `Escape(s, form?)` supports conservative literal forms `xml` (default), `html`, and `regexp`; unknown forms and non-literal inputs stay unevaluated. The remaining commands are added incrementally.

- [ ] **`Logic` package**: registered for conservative boolean operations. `Logic`/`with(Logic)` resolve. `And(args)`/`And([..])`/`And({..})` returns `true` only when every explicit boolean literal is `true`; symbolic, empty, optioned, and non-boolean forms stay unevaluated. `Or(args)`/`Or([..])`/`Or({..})` returns `true` when any explicit boolean literal is `true`; symbolic, empty, optioned, and non-boolean forms stay unevaluated. `Not(arg)` negates an explicit boolean literal; symbolic and wrong-arity forms stay unevaluated. `Xor(args)`/`Xor([..])`/`Xor({..})` returns the parity (odd number of `true` literals); symbolic, empty, optioned, and non-boolean forms stay unevaluated. `Equivalent(args)`/`Equivalent([..])`/`Equivalent({..})` returns `true` when every explicit boolean literal has the same value; symbolic, empty, single-literal, optioned, and non-boolean forms stay unevaluated. `Implies(p, q)` returns `false` only when an explicit `true` antecedent implies an explicit `false` consequent; symbolic, optioned, and wrong-arity forms stay unevaluated. `TruthTable(expr[, vars])` builds a `Matrix` for expressions made only of explicit booleans, listed variables, and the supported boolean operators; up to eight variables are enumerated with `false` before `true`. Unsupported symbols, options, missing variables, and larger tables stay unevaluated. `Satisfy(expr[, vars])` returns the first satisfying assignment as a set of `name = boolean` equations, or `false` when the supported expression is unsatisfiable; unsupported symbols, options, missing variables, and more than eight variables stay unevaluated. `Tautology(expr[, vars])` returns `true` only when a supported boolean expression is true under every enumerated assignment, and `false` when one assignment refutes it; unsupported symbols, options, missing variables, and more than eight variables stay unevaluated. `SimplifyBoolean(expr[, vars])` collapses supported boolean expressions that are always true or false, and otherwise applies conservative constant, identity, idempotence, and double-negation rewrites; unsupported symbols, options, missing variables, and more than eight variables stay unevaluated. `CNF(expr[, vars])` returns a conjunctive normal form built from the supported expression's truth table: each false row contributes an `Or` clause of literals, combined with `And`; constants collapse when the form is always true or false. Unsupported symbols, options, missing variables, and more than eight variables stay unevaluated. `DNF(expr[, vars])` returns a disjunctive normal form built from the supported expression's truth table: each true row contributes an `And` term of literals, combined with `Or`; constants collapse when the form is always true or false. Unsupported symbols, options, missing variables, and more than eight variables stay unevaluated.
- [ ] **General `sum`/`product`**: geometric and symbolic sums, other infinite series, and inert `Product`; numeric finite/`1/x^p`/`RootOf` sums now work under `evalf`.
- [ ] **`evalf`**: arbitrary precision through the normal path, custom `evalf/*` hooks, and `evalc`; the dedicated high-precision complex path already covers documented cases.
- [ ] **Wire special functions**: the `special_fn` formulas are corrected, but the module still needs calculator dispatch; `Dirac` also remains distribution-unsupported.

### P1 — broad Maple surface that users will expect

- [x] **`simplify`, `trig` option**: common-angle reduction, Pythagorean relations for `sin`/`cos` and `sinh`/`cosh`, factoring, and `tan`/`cot` cancellation.
- [x] **`simplify`, general form**: rational cancellation and common denominators, combined fractional and negative integer powers, repeated square roots, reciprocal powers, and the standard identities.
- [x] **`simplify`, `sqrt`/`radical`/`power`/`ln` options**: sign-aware square roots, perfect-power extraction, same-base power combining and `exp`/`ln` rewriting, integer logarithm factoring and assumption-driven log splits. A limited `assume=...` enumeration stands in for Maple's assumption system.
- [x] **`simplify`, special functions and assumptions**: `factorial`/`GAMMA` shift cancellation and recurrence products, boundary values for `binomial`, `exp`/`log` option spellings, and assumption-driven `abs`, `conjugate`, `signum`, `csgn`, integer-multiple-of-`pi` trig rules, and `exp(n*I*pi)`. The `size` option is accepted conservatively (input unchanged).
- [x] **Inert `Power` and modular polynomials**: `Power(a, n)` / `&^` placeholders, `mod`/`modp1` evaluation over exact multivariate rational polynomials, and `RootOf` coefficients in `GF(p^d)`.
- [x] **`Berlekamp` factorization**: monic square-free univariate factorization over a prime field, or over a single `RootOf` extension, answering a set of irreducible factors (§1.1).
- [x] **Inert `Factors`**: `mod` factorization over `GF(p)` or a single `RootOf` extension into `[unit, [[factor, exponent], ...]]`, bivariate Kronecker factorization, `evala` quadratic factors over algebraic/function fields, and the existing flat `modp1(Factors(...))` sequence (§1.1).
- [x] **Inert `Divide`**: `mod`/`modp1` exact division with quotient assignment, plus `evala` division over `RootOf` fields and monic radical divisors (§1.1).
- [x] **Inert `Gcd`**: `mod`/`modp1` GCDs over `GF(p)` or a single `RootOf` extension, `evala` GCDs over a quadratic algebraic/radical extension, and `s`/`t` cofactor assignment only on success (§1.1, §1.7).
- [x] **Inert `Lcm`**: top-level `Lcm(a, b)` stays unevaluated until `mod` computes the monic least common multiple over `GF(p)` or a single `RootOf` extension (§1.1, §1.7).
- [x] **`modp1` data-structure API**: conversion, construction, queries, arithmetic, division/GCD, roots and factorization over `Z_n[x]`, plus `Det`/`Smith`/`Chrem` over matrix and list literals, with field-dependent commands refusing composite moduli (§1.7).
- [ ] **Simplification**: `radnormal`, `rationalize`, `evalc`.
- [ ] **`convert`**: `sincos`, `expln`, `phase`, `fullparfrac`, `Laplace`, `Fourier`, `list`, `set`, `bytes`, `Matrix`, `Vector`. (`base`, `binary`, `decimal`, `float`, `hex`, `octal`, `polar`, `units` and several other forms are already wired.)
- [ ] **Linear algebra**: canonical `Rank`, `RowSpace`, `ColumnSpace`, `Adjoint`, `HermitianTranspose`, `JordanForm`, `LUDecomposition`, `QRDecomposition`, `SingularValues`, `LeastSquares`, `MatrixExponential`, symbolic matrices.
- [ ] **`LinearAlgebra` package**: `with(LinearAlgebra)`, package-qualified calls, matrix indexing/slicing.
- [ ] **Number theory package**: divisor/factorization subset done (`phi`, `tau`, `sigma`, `SumOfDivisors`, `mobius`, `divisors`, `ifactors`); quadratic symbols, `primroot`, `order`, `lambda`, `msqrt`, `mroot`, `bernoulli`, `euler`, `fibonacci`, `numbpart`, and `combinat` `choose`/`permute` are also wired; `catalan` and `combinat` partition construction are still missing.
- [ ] **Combinatorics**: `combinat` breadth (`partition`, `subsets`, `cartprod`, `bell`, `stirling1/2`); `choose` and `permute` are implemented.
- [ ] **List/string tools**: real `ListTools`, `StringTools`, `map`, `select`, `remove`, `zip`, `seq`, `add`, `mul`.
- [x] **Statistics package**: wired the existing functions and added distributions, `with(Statistics)`, `Sample`, `Histogram`/`ScatterPlot`/`BoxPlot` descriptors, regression, and hypothesis-test records. Remaining: symbolic distributions, options/output modules, and rendered plots.
- [ ] **Plotting**: actual rendering and calculator integration for `plot`, `plot3d`, `implicitplot`, `listplot`, `pointplot`, `spacecurve`, `animate`.
- [ ] **Units/Physics**: `Units`, `Physics`, dimensional analysis, unit conversion.

### P2 — package and language completeness

- [ ] **Control flow**: real parser/evaluator for `if`, `for`, `while`, `proc`, `return`, `break`, `next`.
- [ ] **Packages**: `Optimization`, `GroupTheory`, `GraphTheory`, `PolynomialTools`, `CurveFitting`, `Slode`, `PartiallyOrderedSets`, `PolyhedralSets`, `ImageTools`, `ArrayTools`, `Financial`.
- [ ] **Types and properties**: `type`, `whattype`, `attributes`, `properties`.
- [ ] **Display/printing**: `print`, `lprint`, `printf`, `interface`, `Digits`, `Order`.

---

## 5. Known correctness caveats in the wired surface

1. **`rem` stays univariate; `gcd`/`lcm` are multivariate but main-variable driven.** Polynomial `rem(a, b, x)` works for one free variable, and the two-argument numeric `rem` keeps the float-remainder fallback. Polynomial `gcd`/`lcm` accept multivariate and algebraic-coefficient input, but the recursive tower-field computation is organized around one chosen main variable, so a common factor confined to the remaining variables can be missed.
2. **`rsolve` is deliberately partial.** It covers first- and second-order constant-coefficient recurrences with constant forcing and initial conditions; higher order, variable coefficients, nonconstant forcing, and systems stay unevaluated.
3. **`Eigenvalues`/`Eigenvectors` are exact only for supported shapes.** They handle 1×1, 2×2, and triangular matrices. Larger non-triangular matrices and defective triangular matrices stay unevaluated rather than returning a wrong answer. `NullSpace` is general for exact numeric matrices.
4. **`special_fn` is corrected but still library-only.** The known-wrong formulas were replaced and tested, but the module remains unreachable from the calculator; several helpers are real-branch or convergence-region limited.
5. **`erfc` is now available normally.** Both `call_builtin` and the higher-precision `evalf` path support it.
6. **`series`/`taylor` do not carry an order term.** They return ordinary truncated polynomials, not Maple `series` objects.
7. **`dsolve(..., numeric)` is explicitly unsupported.**
8. **`solve` handles higher degrees only when they split into linear/quadratic factors.** Factors of degree three or more that are irreducible over the rationals still leave the call unevaluated instead of returning a partial set.
9. **`fsolve` is primarily a ten-digit `f64` solver.** It scans polynomials for all real roots (and uses Durand–Kerner for complex polynomial roots), uses Newton iteration elsewhere, and accepts intervals, starting values, `avoid`, `maxsols`, and procedure lists, but its branch choice is not symbolic.
10. **`limit` is numeric sampling.** It can misclassify oscillatory limits, limits with parameters, and some one-sided cases.
11. **`sum` and `product` are pattern-based.** They handle only `i`, `i^2`, `i^3`, and constants.
12. **`convert` silently returns the input for unknown forms.** There is no diagnostic.
13. **`factor`/`normal`/`simplify` are deliberately limited.** They are not full Maple algebraic engines.
14. **`special_fn` relies on numerical approximations.** Quadrature, series truncation, and Runge–Kutta integration are accurate in their stated domains but do not provide Maple's analytic continuation, branch tracking, or symbolic identities.
15. **`packages` contains many placeholders.** See the table in §2.5.
16. **Help text has at least one inconsistency.** It says `sqrt(2)` stays exact in one section and shows `1.414213562` in the Examples section.
17. **Inert `Power` needs a non-negative integer exponent and `m ≥ 2`.** A symbol exponent or a non-integer modulus leaves the inert form unevaluated; a `RootOf` coefficient requires a prime modulus and an irreducible modulus polynomial, and is otherwise left unevaluated.
18. **`modp1` is a univariate `Z_n[x]` structure.** Multivariate and `RootOf`-coefficient arguments fall back to plain reduced expressions; `Embed` stays unevaluated; `Det`/`Smith`/`Chrem` accept matrix and list literals over a prime modulus; multi-value answers print as comma-separated expression sequences, and a comma at the top level now parses into the same `exprseq` shape (§1.7).
19. **Assumptions are deliberately shallow.** `assume` stores exactly one property per variable, replacing any earlier one; there are no intervals, no compound properties, and no dependency tracking. `is` answers only when the stored property or an exact value proves the predicate, and `coulditbe` treats "not refuted" as `true`.
20. **`assuming` and `assume` only reach the commands that consult assumptions.** `simplify` and `is`/`coulditbe` see them; `solve`, `limit`, `int` and the rest do not. A relation or `::` node therefore prints as written instead of folding to `true`/`false`.
21. **Number-theory functions are exact but range-limited.** `phi`, `tau`, `sigma`, `mobius`, `divisors` and `ifactors` factor with deterministic Miller–Rabin and Pollard's rho for inputs up to about `3.3e24`; larger or non-positive arguments stay unevaluated rather than approximate. `sigma[2](52)` is the supported two-dimensional spelling for `sigma`; the one-dimensional `sigma(52, 2)` form is read with the subscript first, so use `SumOfDivisors(52, 2)` when the divisor argument comes first.
22. **Modular roots and integer sequences are deliberately bounded.** `msqrt` returns the smallest nonnegative root (Maple accepts any root) and only searches composite moduli up to one million; `mroot` additionally requires a prime root order and searches large non-invertible cases only up to one hundred thousand. `bernoulli`, `euler`, `fibonacci` and `numbpart` stay unevaluated when the exact result would overflow `i128`. `fibonacci` also accepts negative indices, applying `F(-n) = (-1)^(n+1) F(n)` to both numbers and polynomials.

---

## 6. Decision checklist

Choose the track(s) to work on next.

### Track A — Wire what already exists (fastest visible coverage)
- [ ] Expose `special_fn` through `call_builtin` (formulas are now corrected and tested).
- [x] Expose `statistics` through a `Statistics` package and unqualified names (numeric distributions and tests; see §2.2).
- [x] Expose `plot` descriptors through the `plots`/`plottools` packages and unqualified names (inert `PLOT`/`PLOT3D` descriptors; see §2.3).
- [ ] Replace `packages` placeholders or hide them from the public API.

### Track B — Fix correctness first (highest trust impact) — completed
- [x] Fix `rem` vs polynomial remainder, and `gcd`/`lcm` semantics (multivariate and algebraic polynomials; numeric fallback retained).
- [x] Add `erfc` to `call_builtin` with a stable numeric implementation.
- [x] Implement `rsolve` for first/second-order constant-coefficient recurrences; leave unsupported shapes unevaluated.
- [x] Implement `Eigenvalues`, `Eigenvectors`, `NullSpace` for exact small/triangular matrices.
- [x] Fix the incorrect `special_fn` formulas (numeric quadrature/series where a closed form is unavailable).
- [x] Add regression tests for every corrected function.

### Track C — Expand core Maple capability (highest long-term value)
- [x] Assumptions (`assume`, `is`, `coulditbe`, `assuming`) — conservative, one property per variable; ranges and `about` still missing.
- [ ] General `solve` + `RootOf`.
- [ ] Integration techniques + symbolic definite integrals.
- [ ] `dsolve` numeric and broader ODE coverage; `pdsolve`.
- [ ] Series/asympt/transforms.
- [ ] General `sum`/`product` and inert `Product`; numeric `Sum` is covered under `evalf`.
- [ ] Arbitrary-precision/complex `evalf` through the normal path and custom hooks; the dedicated high-precision path is in place.

### Track D — Package breadth and UX
- [ ] `LinearAlgebra`, `Statistics`, `plots`, `numtheory`, `combinat`, `ListTools`, `StringTools`, `Units`, `Physics`.
- [ ] `RegularChains`: ring/triangular-chain descriptors and exact inspection are wired; full triangular decomposition, regular-chain arithmetic, real solving and subpackages remain.
- [ ] `Groebner`: qualified `Basis`/`NormalForm`/`Reduce` are wired conservatively (exact univariate GCD basis and reduction; trivial multivariate cases only); full Buchberger/F4-style multivariate solving remains.- [ ] Real control-flow parsing/evaluation.
- [ ] Plot rendering.
- [ ] Help text generated from the actual dispatch tables so it cannot drift.

### Special-function / mathematics list audit (2026)

- Audited the user-provided Maple mathematics function list (elementary/trig/hyperbolic/complex/rounding/combinatorial/Gamma/Bessel/orthogonal/elliptic/Airy-Cylinder/Mathieu/Heun/hypergeometric/integrals-error/Zeta-polylog/distribution/calculus/solve/simplification sections).
- Wired missing names into numeric dispatch (`src/symbolic/builtins.rs`) where feasible: `erfi`, `lnGAMMA`, `pochhammer`, `FresnelC/S/g/f`, `LambertW`, `Dirac`, `Heaviside`, `EllipticK/E/F/Pi`, `JacobiAM/SN/CN/DN/Theta1-4`, `ChebyshevT/U`, `HermiteH`, `LaguerreL` (numeric), `GegenbauerC`, `JacobiP` (numeric), `Psi/digamma`, `Ei/Li/Si/Ci/Shi/Chi/Ssi`, `dawson`, `Wrightomega` (real), `SphericalY` (real simplified), `AiryAi/Bi`, `StruveH/L`, `AngerJ/WeberE`, `polylog/Zeta/harmonic/LerchPhi` (basic real cases), Kelvin `Ber/Bei/Her/Hei` (series, partial), `Stirling1/2/BellB` (integer-arg numeric).
- Added calculus handlers for `mtaylor`, `hypergeom` (numeric real series via `special_fn::hypergeom`), and a `FunctionAdvisor` stub (`src/symbolic/calculus.rs`).
- Names without full numeric coverage are recognized to avoid unknown-function numeric errors and may return `NaN`/error for unsupported numeric domains; symbolic calls remain unevaluated where the pipeline keeps them.
- Focused regression: `tests/special_functions_batch.rs`.

---

## 7. Suggested next step

If the goal is a credible Maple-compatible calculator rather than a broad library, the highest-value sequence is:

1. **Track B** (correctness and trust) — done in the working tree.
2. **Track C P0** (assumptions, general solve, integration, series, `evalf`).
3. **Track A** for statistics/plotting and for wiring the now-corrected special functions.
4. **Track D** for package breadth.

---

## 8. Track B verification

| Check | Result |
|---|---|
| `cargo test --no-default-features --test maple_functions` | 42 passed |
| `cargo test --no-default-features --test cli_tests` | 94 passed |
| `cargo test --no-default-features --lib` | 295 passed |
| `cargo test --no-default-features --lib symbolic::special_fn` | 21 passed |
| `cargo test --no-default-features --test symbolic_api --test operators --test parser_tests --test ast_tests --test dag_tests` | all passed |

The full `--lib` run now passes on this host; the earlier AESNI and `control_flow` failures noted during Track B are no longer present.

Files changed for Track B: `src/symbolic/{builtins,calculus,linear_algebra,pipeline,render,special_fn}.rs`, `src/ffi/c_api.rs`, `tests/{cli_tests,maple_functions}.rs`, plus this untracked audit document.
