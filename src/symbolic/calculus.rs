#![allow(missing_docs)]
#![allow(missing_docs)]
#![allow(missing_docs)]
#![allow(missing_docs)]
#![allow(missing_docs)]
//! Maple's calculus commands: `eval`, `limit`, `solve`, `simplify`.
//!
//! They read a [`Term`] tree and answer with another one, because their answer
//! can still hold free symbols — `eval(a*x, x=2)` is `2*a` and `solve(a*x-b,
//! x)` is `b/a`. Only the parts of the answer with no free symbol left are
//! evaluated, which is exactly how the rest of the pipeline behaves.
//!
//! They are lowered while the tree is still structured (see [`crate::symbolic::pipeline`])
//! rather than through [`crate::symbolic::builtins::call_builtin`], because by
//! then the arguments would already have been evaluated into numbers and the
//! equations (`x=2`) and free symbols they need would be gone.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::dag::symbol::OpKind;
use crate::packages;
use crate::symbolic::convert::coefficients_term;
use crate::symbolic::diff::{self, mentions};
use crate::symbolic::factor::{coefficients, free_variables, poly_divmod, poly_to_term};
use crate::symbolic::identity;
use crate::symbolic::int;
use crate::symbolic::linear_algebra;
use crate::symbolic::pipeline::{Term, collapse};
use crate::symbolic::value::{Algebraic, Rat, Value};

/// Lowers `eval`, `limit`, `solve` and `simplify` while the structure is still
/// there to read, returning `None` for every other name so the caller falls
/// back to ordinary function lowering.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    // `rand`, `randomize` and names assigned a `rand(a..b)` procedure are all
    // evaluated while the call structure is still available.
    if let Some(term) = crate::symbolic::random::command(name, children) {
        return Some(term);
    }
    match name {
        "eval" => eval(children),
        "evalc" => evalc_command(children),
        "evalf" => evalf_command(children),
        "evalhf" => evalhf_command(children),
        "kernelopts" => kernelopts_command(children),
        "simplify" => simplify(children),
        "assume" => assume_command(children),
        "assuming" => assuming_command(children),
        "forget" => forget_command(children),
        "about" => about_command(children),
        "is" => is_command(children),
        "coulditbe" => coulditbe_command(children),
        "limit" => limit(children),
        "solve" => solve(children),
        "isolate" => isolate_command(children),
        "fsolve" => fsolve(children),
        "dsolve" => dsolve(children),
        "pdsolve" => crate::symbolic::odetools::command("pdsolve", children),
        "initialcondition" => crate::symbolic::odetools::command("initialcondition", children),
        "pdetest" => crate::symbolic::odetools::command("pdetest", children),
        "odetest" => crate::symbolic::odetools::command("odetest", children),
        "dchange" => crate::symbolic::odetools::command("dchange", children),
        "separability" => crate::symbolic::odetools::command("separability", children),
        "odeadvisor" => crate::symbolic::odetools::command("odeadvisor", children),
        "symgen" => crate::symbolic::odetools::command("symgen", children),
        "intfactor" => crate::symbolic::odetools::command("intfactor", children),
        "reduceOrder" | "reduce_order" => {
            crate::symbolic::odetools::command("reduceOrder", children)
        }
        "ODEInvariants" => crate::symbolic::odetools::command("ODEInvariants", children),
        "ConservedCurrents" => crate::symbolic::odetools::command("ConservedCurrents", children),
        "ConservedCurrentTest" => {
            crate::symbolic::odetools::command("ConservedCurrentTest", children)
        }
        "DEplot" => crate::symbolic::odetools::command("DEplot", children),
        "DEplot3d" => crate::symbolic::odetools::command("DEplot3d", children),
        "dfieldplot" => crate::symbolic::odetools::command("dfieldplot", children),
        "phaseportrait" => crate::symbolic::odetools::command("phaseportrait", children),
        "PDEplot" => crate::symbolic::odetools::command("PDEplot", children),
        "rsolve" => rsolve(children),
        "isolve" => isolve(children),
        "msolve" => msolve(children),
        "numer" => numer(children),
        "denom" => denom(children),
        "coeff" => coeff(children),
        "coeffs" => coeffs(children),
        "content" => content(children),
        "resultant" => resultant_command(children),
        "discrim" => discrim_command(children),
        "lcoeff" => extremal_coefficient(children, true),
        "tcoeff" => extremal_coefficient(children, false),
        "maxnorm" => maxnorm(children),
        "max" => crate::symbolic::extrema::max_command(children),
        "min" => crate::symbolic::extrema::min_command(children),
        "alias" => alias_command(children),
        "assign" => assign_command(children),
        "unassign" => unassign_command(children),
        "protect" => protect_command(children),
        "unprotect" => unprotect_command(children),
        "help" => help_command(children, false),
        "example" => help_command(children, true),
        "gc" => gc_command(children),
        "interface" => interface_command(children),
        "type" => type_command(children),
        "whattype" => whattype_command(children),
        "evalb" => evalb_command(children),
        "ifelse" => ifelse_command(children),
        "nops" => nops_command(children),
        "op" => op_command(children),
        "degree" => degree_command(children, true),
        "ldegree" => degree_command(children, false),
        "subs" => subs(children),
        "algsubs" => algsubs(children),
        "sort" => sort_command(children),
        "indets" => indets(children),
        "has" => has(children),
        "depends" => depends_command(children),
        "subsop" => subsop(children),
        "evalindets" => evalindets(children),
        "eliminate" => eliminate_command(children),
        "collect" => collect(children),
        "combine" => combine(children),
        "factor" => factor_command(children),
        "Factors" => crate::symbolic::factors::command(children),
        "Gcd" => crate::symbolic::gcd::command(children),
        "Lcm" => crate::symbolic::gcd::lcm_command(children),
        "normal" => normal_command(children),
        "convert" => convert_command(children),
        "float" => float_command(children),
        "identify" => identify_command(children),
        "polar" => polar_command(children),
        "charfcn" => charfcn_command(children),
        "discont" => discont_command(children),
        "fdiscont" => crate::symbolic::numerical::fdiscont_command(children),
        "fnormal" => crate::symbolic::numerical::fnormal_command(children),
        "chebyshev" => crate::symbolic::numapprox::chebyshev_command(children),
        "pade" => crate::symbolic::numapprox::pade_command(children),
        "minimax" => crate::symbolic::numapprox::minimax_command(children),
        "rational" => crate::symbolic::numapprox::rational_command(children),
        "continued_fraction" => crate::symbolic::numapprox::continued_fraction_command(children),
        "PolynomialInterpolation" | "polynomial_interpolation" => {
            crate::symbolic::curve_fitting::polynomial_interpolation_command(children)
        }
        "Interpolation" => crate::symbolic::curve_fitting::interpolation_command(children),
        "Spline" => crate::symbolic::curve_fitting::spline_command(children),
        "Fit" => crate::symbolic::curve_fitting::fit_command(children),
        "Bisection" => crate::symbolic::root_finding::bisection_command(children),
        "Newton" => crate::symbolic::root_finding::newton_command(children),
        "Secant" => crate::symbolic::root_finding::secant_command(children),
        "iscont" => iscont_command(children),
        "diff" => diff_command(children),
        "implicitdiff" => implicitdiff_command(children),
        "residue" => residue_command(children),
        "asympt" => asympt_command(children),
        "fdiff" => fdiff_command(children),
        "__apply" => apply_command(children),
        // Maple's `f(n, x)` differentiation forms. The one-argument calls fall
        // through to the ordinary built-ins.
        "sign" => sign_command(children),
        "abs" | "sgn" | "signum" | "trunc" | "round" | "frac" | "floor" | "ceil" => {
            derivative_form_command(name, children)
                .or_else(|| rounding_constant_command(name, children))
        }
        "int" => int_command(children)
            .map(|t| crate::symbolic::identity::simplify(&t))
            .map(keep),
        "LegendreP" | "LegendreQ" => crate::symbolic::legendre::command(name, children),
        "ChebyshevT" | "ChebyshevU" | "HermiteH" | "LaguerreL" | "JacobiP" | "GegenbauerC" => {
            crate::symbolic::orthopoly::command(name, children)
        }
        "with" => with_command(children),
        "irem" => integer_division_command("irem", children),
        "iquo" => integer_division_command("iquo", children),
        "rem" => polynomial_division_command("rem", children),
        "quo" => polynomial_division_command("quo", children),
        "divide" => polynomial_division_command("divide", children),
        "prem" => pseudo_division_command("prem", children),
        "sprem" => pseudo_division_command("sprem", children),
        "gcd" => crate::symbolic::poly_gcd::gcd_command(children),
        "lcm" => crate::symbolic::poly_gcd::lcm_command(children),
        "gcdex" => gcdex(children),
        "psqrt" | "proot" => crate::symbolic::poly_root::command(name, children),
        "realroot" => crate::symbolic::realroot::command(children),
        "roots" => crate::symbolic::roots::command(children),
        "series" => series_command(children)
            .map(|t| identity::simplify(&t))
            .map(keep),
        "taylor" => taylor_command(children)
            .map(|t| identity::simplify(&t))
            .map(keep),
        "mtaylor" => mtaylor_command(children)
            .map(|t| identity::simplify(&t))
            .map(keep),
        "FunctionAdvisor" => function_advisor_command(children),
        "hypergeom" => hypergeom_command(children),
        "sum" => sum_command(children)
            .map(|t| identity::simplify(&t))
            .map(keep),
        "Sum" => sum_inert(children),
        "product" => product_command(children)
            .map(|t| identity::simplify(&t))
            .map(keep),
        "mul" => mul_command(children)
            .map(|t| identity::simplify(&t))
            .map(keep),
        "Product" => product_inert(children),
        "Matrix" => linear_algebra::linear_algebra_command("Matrix", children),
        "Vector" => linear_algebra::linear_algebra_command("Vector", children),
        "IdentityMatrix" => linear_algebra::linear_algebra_command("IdentityMatrix", children),
        "ZeroMatrix" => linear_algebra::linear_algebra_command("ZeroMatrix", children),
        "DiagonalMatrix" => linear_algebra::linear_algebra_command("DiagonalMatrix", children),
        "RandomMatrix" => linear_algebra::linear_algebra_command("RandomMatrix", children),
        "Transpose" => linear_algebra::linear_algebra_command("Transpose", children),
        "HermitianTranspose" => {
            linear_algebra::linear_algebra_command("HermitianTranspose", children)
        }
        "Dimension" => linear_algebra::linear_algebra_command("Dimension", children),
        "Trace" => linear_algebra::linear_algebra_command("Trace", children),
        "Determinant" => linear_algebra::linear_algebra_command("Determinant", children),
        "MatrixInverse" => linear_algebra::linear_algebra_command("MatrixInverse", children),
        "GaussianElimination" => {
            linear_algebra::linear_algebra_command("GaussianElimination", children)
        }
        "GaussJordan" => linear_algebra::linear_algebra_command("GaussJordan", children),
        "ReducedRowEchelonForm" => {
            linear_algebra::linear_algebra_command("ReducedRowEchelonForm", children)
        }
        "LUDecomposition" => linear_algebra::linear_algebra_command("LUDecomposition", children),
        "QRDecomposition" => linear_algebra::linear_algebra_command("QRDecomposition", children),
        "SingularValues" => linear_algebra::linear_algebra_command("SingularValues", children),
        "MatrixRank" => linear_algebra::linear_algebra_command("MatrixRank", children),
        "Rank" => match children.first() {
            Some(Term::Call(name, _)) if name == "Matrix" => {
                linear_algebra::linear_algebra_command("Rank", children)
            }
            // `Rank` is also a Magma package command for Cayley tables.
            _ => crate::packages::command("Rank", children),
        },
        "CharacteristicPolynomial" => {
            linear_algebra::linear_algebra_command("CharacteristicPolynomial", children)
        }
        "Eigenvalues" => linear_algebra::linear_algebra_command("Eigenvalues", children),
        "Eigenvectors" => linear_algebra::linear_algebra_command("Eigenvectors", children),
        "JordanForm" => linear_algebra::linear_algebra_command("JordanForm", children),
        "SchurForm" => linear_algebra::linear_algebra_command("SchurForm", children),
        "MatrixExponential" => {
            linear_algebra::linear_algebra_command("MatrixExponential", children)
        }
        "MatrixFunction" => linear_algebra::linear_algebra_command("MatrixFunction", children),
        "LinearSolve" => linear_algebra::linear_algebra_command("LinearSolve", children),
        "LeastSquares" => linear_algebra::linear_algebra_command("LeastSquares", children)
            .or_else(|| crate::symbolic::curve_fitting::least_squares_command(children)),
        "NullSpace" => linear_algebra::linear_algebra_command("NullSpace", children),
        "GramSchmidt" => linear_algebra::linear_algebra_command("GramSchmidt", children),
        "Basis" => linear_algebra::linear_algebra_command("Basis", children),
        "DotProduct" => linear_algebra::linear_algebra_command("DotProduct", children),
        "OuterProduct" => linear_algebra::linear_algebra_command("OuterProduct", children),
        "Angle" => linear_algebra::linear_algebra_command("Angle", children),
        "Distance" => linear_algebra::linear_algebra_command("Distance", children),
        "Multiply" => linear_algebra::linear_algebra_command("Multiply", children),
        "Norm" => linear_algebra::linear_algebra_command("Norm", children),
        "Normalize" => linear_algebra::linear_algebra_command("Normalize", children),
        "Gradient" => crate::symbolic::vector_calculus::command("Gradient", children),
        "Divergence" => crate::symbolic::vector_calculus::command("Divergence", children),
        "Curl" => crate::symbolic::vector_calculus::command("Curl", children),
        "Laplacian" => crate::symbolic::vector_calculus::command("Laplacian", children),
        "DirectionalDiff" => {
            crate::symbolic::vector_calculus::command("DirectionalDiff", children)
        }
        "evalVF" => crate::symbolic::vector_calculus::command("evalVF", children),
        "CrossProduct" => crate::symbolic::vector_calculus::command("CrossProduct", children),
        "PathInt" => crate::symbolic::vector_calculus::command("PathInt", children),
        "LineIntegral" => crate::symbolic::vector_calculus::command("LineIntegral", children),
        "SurfaceIntegral" => {
            crate::symbolic::vector_calculus::command("SurfaceIntegral", children)
        }
        "Flux" => crate::symbolic::vector_calculus::command("Flux", children),
        "MatrixMultiply" => linear_algebra::linear_algebra_command("MatrixMultiply", children),
        "&^" => power_inert(children),
        "mod" => mod_command(children, symmetric_mod()),
        "mods" => mod_command(children, true),
        "modp" => mod_command(children, false),
        "modp1" => crate::symbolic::modp1::command(children),
        "modp2" => crate::symbolic::modp2::command(children),
        "chrem" => crate::symbolic::chrem::command(children),
        "D" => D_command(children),
        "Limit" => lazy_command("Limit", children),
        "Diff" => lazy_command("Diff", children),
        "Table" => crate::symbolic::data_structures::command("Table", children),
        "Array" => crate::symbolic::data_structures::command("Array", children),
        "Int" => lazy_command("Int", children),
        "Eval" => eval_placeholder(children),
        "AFactor" => afactor_command(children),
        "evala" => evala_command(children),
        "value" => value_command(children),
        "__quoted_call" => quoted_call_command(children),
        // User procedures are installed by `name := proc(...) ... end proc`
        // and stand in for built-in calls of the same name.
        _ if crate::symbolic::userproc::is_defined(name) => {
            let Some(term) = crate::symbolic::userproc::call(name, children) else {
                return None;
            };
            // A direct `evalf/f`(args) call asks for a numerical answer at the
            // session precision, just as `evalf('f'(args))` does.
            if name.starts_with("evalf/") {
                Some(Term::Call("evalf".to_owned(), vec![term]))
            } else {
                Some(term)
            }
        }
        _ if packages::handles(name) => packages::command(name, children),
        _ => None,
    }
}

/// `gc()` — Maple returns `NULL` but the command-line interface prints a
/// one-line memory report. The calculator has no heap to collect, so the
/// counters are deterministic.
fn gc_command(children: &[Term]) -> Option<Term> {
    if !children.is_empty() {
        return None;
    }
    Some(Term::Var(
        "bytes used=0, alloc=0, time=0.000".to_owned(),
    ))
}

/// `help(topic)` and `example(topic)` answer a bundled synopsis. The quoted
/// forms `'topic'` arrive as an `uneval` wrapper, which is unwrapped here.
fn help_command(children: &[Term], example: bool) -> Option<Term> {
    let topic = match children {
        [] => None,
        [Term::Var(topic)] => Some(topic.as_str()),
        [Term::Call(name, args)] if name == "uneval" => match args.as_slice() {
            [Term::Var(topic)] => Some(topic.as_str()),
            _ => return None,
        },
        _ => return None,
    };
    let text = if example {
        crate::symbolic::help::example(topic)
    } else {
        crate::symbolic::help::help(topic)
    };
    Some(Term::Var(text))
}

/// `interface(name)` queries a display option; `interface(name=value)` changes
/// it and answers the old value. Several names answer an expression sequence.
fn interface_command(children: &[Term]) -> Option<Term> {
    let mut answers = Vec::new();
    for child in children {
        match child {
            Term::Var(name) => answers.push(crate::symbolic::interface::query(name)?),
            Term::Call(eq, args) if eq == "eq" && args.len() == 2 => {
                let Term::Var(name) = &args[0] else {
                    return None;
                };
                answers.push(crate::symbolic::interface::set(name, &args[1])?);
            }
            _ => return None,
        }
    }
    match answers.as_slice() {
        [] => Some(Term::Var("NULL".to_owned())),
        [only] => Some(only.clone()),
        many => Some(Term::Call("exprseq".to_owned(), many.to_vec())),
    }
}

/// `type(expr, t)` — a structural type test; it never consults assumptions.
fn type_command(children: &[Term]) -> Option<Term> {
    let [expression, type_term] = children else {
        return None;
    };
    Some(boolean_term(crate::symbolic::types::is_type(
        expression,
        type_term,
    )))
}

/// `whattype(expr)` — the basic data type of the top-level object.
fn whattype_command(children: &[Term]) -> Option<Term> {
    let [expression] = children else {
        return None;
    };
    // Maple evaluates the argument first, so a closed numeric expression is
    // reported by its value (`whattype(1+1)` is `integer`).
    let evaluated = match collapse(expression).ok().flatten() {
        Some(value) => Term::Num(value),
        None => expression.clone(),
    };
    Some(Term::Var(
        crate::symbolic::types::whattype_name(&evaluated).to_owned(),
    ))
}

/// Maple's structured boolean test. `modp1` objects are data structures, never
/// bare integers, so `evalb(zero = 0)` is false even for the zero polynomial.
fn evalb_command(children: &[Term]) -> Option<Term> {
    let [term] = children else {
        return None;
    };
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
    {
        let left_object = is_modp1_marker(&args[0]);
        let right_object = is_modp1_marker(&args[1]);
        if left_object || right_object {
            return Some(boolean_term(left_object && right_object && args[0] == args[1]));
        }
    }
    crate::symbolic::types::predicate(term).map(boolean_term)
}

/// `ifelse(condition, yes, no)` — selects a branch when the condition is
/// decidable from the expression itself, and stays unevaluated otherwise.
fn ifelse_command(children: &[Term]) -> Option<Term> {
    let [condition, yes, no] = children else {
        return None;
    };
    let chosen = crate::symbolic::types::predicate(condition)?;
    Some(if chosen { yes.clone() } else { no.clone() })
}

/// `nops(e)` — the number of operands of a list, set, sum or product.
fn nops_command(children: &[Term]) -> Option<Term> {
    let [expression] = children else {
        return None;
    };
    let count = crate::symbolic::types::operands(expression).len();
    Some(Term::Num(Value::from_int(i128::try_from(count).ok()?)))
}

/// `op(i, e)`, `op(i..j, e)`, `op(list, e)` and the one-argument all-operands
/// form. Nested selectors are applied one level at a time.
fn op_command(children: &[Term]) -> Option<Term> {
    match children {
        [expression] => Some(Term::Call(
            "exprseq".to_owned(),
            crate::symbolic::types::operands(expression),
        )),
        [selector, expression] => crate::symbolic::types::select(expression, selector),
        [first, rest @ .., expression] => {
            let mut current = expression.clone();
            for selector in std::iter::once(first).chain(rest) {
                current = crate::symbolic::types::select(&current, selector)?;
            }
            Some(current)
        }
        _ => None,
    }
}

fn is_modp1_marker(term: &Term) -> bool {
    matches!(term, Term::Call(name, args) if name == "__modp1" && args.len() == 3)
}

fn boolean_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

/// `evalhf(expr)` — evaluates numeric expressions at hardware-float precision.
/// It reuses the arbitrary-precision evaluator at 15 significant digits, which
/// is what Maple prints for a double, and only accepts functions listed in
/// `evalhf/fcnlist`.
fn evalhf_command(children: &[Term]) -> Option<Term> {
    let [expression] = children else {
        return None;
    };
    if !crate::symbolic::evalhf::supports(expression) {
        return None;
    }
    Some(Term::Call(
        "evalf".to_owned(),
        vec![
            expression.clone(),
            Term::Num(Value::from_int(15)),
        ],
    ))
}

/// `evalc(expr)` — Maple's real-assumption evaluation. Symbols are treated as
/// real, and numeric complex subexpressions collapse through the ordinary
/// evaluator while symbolic `Re`, `Im` and `conjugate` stay as calls.
fn evalc_command(children: &[Term]) -> Option<Term> {
    let [expression] = children else {
        return None;
    };
    Some(expression.clone())
}

/// `evalf(expr[, n])` — validated while the term is still structural, so a
/// bad digit count raises the same user-facing error as any other command.
/// `evalf[n](expr)` reaches here with `n` moved to the second argument by the
/// parser. Everything else is left for the arbitrary-precision evaluator.
fn evalf_command(children: &[Term]) -> Option<Term> {
    // A user constant contributes its `evalf/constant/K` value wherever it
    // appears in an `evalf` request. Keeping the `evalf` wrapper preserves an
    // explicit digit count such as `evalf[20](K)`.
    if let Some(Term::Var(name)) = children.first()
        && let Some(value) = crate::symbolic::userproc::constant_hook(name)
    {
        let mut wrapped = vec![value];
        wrapped.extend(children[1..].iter().cloned());
        return Some(Term::Call("evalf".to_owned(), wrapped));
    }
    // `evalf(Eval(Diff(f, x), x=a))` is another spelling of the same
    // translation. Lowercase `eval` has already been rewritten above. This
    // must run before the two-argument digit check: `evalf(expr)` has only one
    // child but still needs the rewrite.
    if let Some(first) = children.first()
        && let Term::Call(name, args) = first
        && name == "Eval"
        && let Some(Term::Call(diff_name, diff_args)) = args.first()
        && (diff_name == "diff" || diff_name == "Diff")
        && let Some(term) = fdiff_from_diff(diff_args, &args[1..])
    {
        // Keep `evalf(expr, n)`'s precision: reducing the whole call to a bare
        // `fdiff` would silently fall back to `Digits`.
        let mut wrapped = vec![term];
        wrapped.extend(children[1..].iter().cloned());
        return Some(Term::Call("evalf".to_owned(), wrapped));
    }
    let [_, precision] = children else {
        return None;
    };
    let Term::Num(Value::Exact(rational)) = precision else {
        return Some(error_term("evalf: the digit count must be a positive integer"));
    };
    if rational.den != 1
        || rational.num < 1
        || rational.num > i128::try_from(crate::symbolic::bigfloat::MAX_DIGITS).unwrap_or(i128::MAX)
    {
        return Some(error_term(&format!(
            "evalf: the digit count must be a positive integer <= {}",
            crate::symbolic::bigfloat::MAX_DIGITS
        )));
    }
    None
}

/// `kernelopts(maxdigits)` — the largest precision a `Digits` assignment or an
/// `evalf` request may ask for. Other `kernelopts` options stay unevaluated.
fn kernelopts_command(children: &[Term]) -> Option<Term> {
    match children {
        [Term::Var(option)] if option == "maxdigits" => Some(Term::Num(Value::from_int(
            i128::try_from(crate::symbolic::bigfloat::MAX_DIGITS).unwrap_or(i128::MAX),
        ))),
        _ => None,
    }
}

fn error_term(message: &str) -> Term {
    Term::Call("__error".to_owned(), vec![Term::Var(message.to_owned())])
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Evaluates a term when it has no free symbol left, and leaves it alone when
/// one remains.
fn keep(term: Term) -> Term {
    match collapse(&term) {
        Ok(Some(value)) => Term::Num(value),
        _ => term,
    }
}

/// Maple's Boolean values are the names `true` and `false`.
fn boolean(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

fn value_of(term: &Term) -> Option<Value> {
    collapse(term).ok().flatten()
}

/// Reads `name=value`, the equation form every command's bindings use.
fn as_equation(term: &Term) -> Option<(&str, &Term)> {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
        && let Term::Var(bound) = &args[0]
    {
        return Some((bound, &args[1]));
    }
    None
}

/// Replaces every occurrence of `name` in `term` with `value`.
fn substitute(term: &Term, name: &str, value: &Term) -> Term {
    match term {
        Term::Var(bound) if bound == name => value.clone(),
        Term::Const(bound) if *bound == name => value.clone(),
        Term::Op(op, args) => Term::Op(*op, substitute_all(args, name, value)),
        Term::Call(func, args) => Term::Call(func.clone(), substitute_all(args, name, value)),
        _ => term.clone(),
    }
}

fn substitute_all(terms: &[Term], name: &str, value: &Term) -> Vec<Term> {
    terms
        .iter()
        .map(|term| substitute(term, name, value))
        .collect()
}

const fn undefined() -> Term {
    Term::Num(Value::Float(f64::NAN))
}

fn infinity(positive: bool) -> Term {
    let from = Term::Const("infinity");
    if positive {
        from
    } else {
        Term::Op(OpKind::Neg, vec![from])
    }
}

// ---------------------------------------------------------------------------
// eval
// ---------------------------------------------------------------------------

/// `eval(f, x=v)` — the maple replacement form: substitute, then evaluate what
/// the substitution made constant. The other bindings in `f` were already
/// applied while lowering, so `a:=5` shows in the answer.
fn eval(children: &[Term]) -> Option<Term> {
    // Maple rewrites an `eval(diff(...))` whose derivative cannot be performed
    // symbolically into `fdiff(...)`. The inner `diff` was already tried while
    // lowering, so what survives here is exactly that unsupported case.
    if let Some(first) = children.first()
        && let Term::Call(name, args) = first
        && (name == "diff" || name == "Diff")
        && children.len() > 1
        && let Some(term) = fdiff_from_diff(args, &children[1..])
    {
        return Some(term);
    }
    let (expr, bindings) = match children {
        [] => return None,
        // `eval(x)` has nothing to replace: what it reads is what it is.
        [expr] => (expr, &children[0..0]),
        _ => (&children[0], &children[1..]),
    };
    let mut result = expr.clone();
    for binding in bindings {
        let (name, value) = as_equation(binding)?;
        result = substitute(&result, name, value);
    }
    Some(keep(result))
}

// ---------------------------------------------------------------------------
// simplify
// ---------------------------------------------------------------------------

/// `simplify(f)` — applies the standard identities, cancels and gathers the
/// rational part, and hands the structure back; the printer already collects
/// like terms and extracts common factors for the rest.
///
/// `simplify(f, trig)` takes the trigonometric path instead: multiple angles
/// are pulled back to a common angle, the Pythagorean relations reduce the
/// expression, and common factors are cancelled. The one-argument form keeps
/// its historical identity set (including double-angle results).
fn simplify(children: &[Term]) -> Option<Term> {
    match children {
        [expression] => {
            // A session `assume(x > 0)` turns on the assumption path; with no
            // session entry the historical identity set is unchanged.
            let variables = crate::symbolic::assumptions::session_assumptions();
            if variables.is_empty() {
                // The identities come first, then the rational part is
                // cancelled and gathered over one denominator, and any newer
                // structure is given another identity pass.  This keeps
                // `sqrt(x)*sqrt(x) = x` and `(x^2-1)/(x-1) = x+1` in the same
                // simplification.
                let simplified = crate::symbolic::identity::simplify(expression);
                let rational = crate::symbolic::normal::simplify_rational(&simplified);
                Some(keep(crate::symbolic::identity::simplify(&rational)))
            } else {
                let mut options = crate::symbolic::simplify_options::Options::default();
                options.absorb_variables(&variables);
                Some(crate::symbolic::simplify_options::simplify(
                    expression, &options,
                ))
            }
        }
        [expression, options @ ..] if !options.is_empty() => {
            // `simplify(f, trig, ...)` and the other Maple options share one
            // parser; an unknown option still hands the call back as read.
            let mut options = crate::symbolic::simplify_options::Options::parse(options)?;
            options.absorb_variables(&crate::symbolic::assumptions::session_assumptions());
            Some(crate::symbolic::simplify_options::simplify(
                expression, &options,
            ))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// assumptions
// ---------------------------------------------------------------------------

/// `simplify` with the session assumptions but no explicit options.
fn simplify_with_session(expression: &Term) -> Term {
    let mut options = crate::symbolic::simplify_options::Options::default();
    options.absorb_variables(&crate::symbolic::assumptions::session_assumptions());
    crate::symbolic::simplify_options::simplify(expression, &options)
}

/// `assume(cond, ...)` records the properties and echoes the call, the way
/// the calculator shows a command it has carried out.
fn assume_command(children: &[Term]) -> Option<Term> {
    crate::symbolic::assumptions::assume(children);
    Some(Term::Call("assume".to_owned(), children.to_vec()))
}

/// `expr assuming cond` — the pipeline installs the condition while `expr` is
/// lowered, so this is only a fallback for a call that already has children.
fn assuming_command(children: &[Term]) -> Option<Term> {
    let [expression, condition] = children else {
        return None;
    };
    Some(crate::symbolic::assumptions::with_assumptions(
        std::slice::from_ref(condition),
        || simplify_with_session(expression),
    ))
}

/// `forget(x)` drops a session assumption.
fn forget_command(children: &[Term]) -> Option<Term> {
    for child in children {
        if let Term::Var(name) = child {
            crate::symbolic::assumptions::forget(name);
        }
    }
    Some(Term::Call("forget".to_owned(), children.to_vec()))
}

/// `about(x)` — reports the property currently recorded for a name, using
/// Maple's two-line wording for a name that carries assumptions.
fn about_command(children: &[Term]) -> Option<Term> {
    let [term] = children else {
        return None;
    };
    let Term::Var(name) = term else {
        let shown = crate::symbolic::render::render(term, 10);
        return Some(Term::Var(format!(
            "{shown}: nothing known about this object"
        )));
    };
    let found = crate::symbolic::assumptions::session_assumptions()
        .into_iter()
        .find(|(known, _)| known == name);
    match found {
        Some((_, assumption)) => Some(Term::Var(format!(
            "Originally {name}, renamed {name}~:\n  is assumed to be: {}",
            assumption.description()
        ))),
        None => Some(Term::Var(format!(
            "{name}: nothing known about this object"
        ))),
    }
}

fn is_command(children: &[Term]) -> Option<Term> {
    let table = crate::symbolic::assumptions::session_assumptions();
    let truth = match children {
        [query] => crate::symbolic::assumptions::evaluate_query(query, &table),
        [expression, property] => {
            crate::symbolic::assumptions::is_property(expression, property, &table)
        }
        _ => return None,
    };
    Some(truth.as_term())
}

fn coulditbe_command(children: &[Term]) -> Option<Term> {
    let table = crate::symbolic::assumptions::session_assumptions();
    let truth = match children {
        [query] => crate::symbolic::assumptions::coulditbe_query(query, &table),
        [expression, property] => {
            crate::symbolic::assumptions::coulditbe(expression, property, &table)
        }
        _ => return None,
    };
    Some(truth.as_term())
}

// ---------------------------------------------------------------------------
// limit
// ---------------------------------------------------------------------------

/// Probe distances, ordered from the far side of the point inwards.
const EPSILONS: [f64; 9] = [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9];
/// Probe magnitudes, walking out along the axis for a limit at infinity.
const MAGNITUDES: [f64; 9] = [1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9];

/// What a single side of the approach did.
enum Side {
    /// The samples settle on a value.
    Finite(f64),
    /// The samples run away with this sign.
    Infinite(bool),
    /// Nothing usable: the function oscillates or is undefined here.
    Missing,
}

fn limit_of(f: &Term, var: &str, point: &Term) -> Term {
    // A function continuous at the point is its own limit: this also keeps
    // exact answers (`limit(x^2, x=3)` is `9`, not `9.0`).
    if let Some(value) = value_of(&substitute(f, var, point))
        && value.to_f64().is_finite()
    {
        return Term::Num(value);
    }

    let at = point_value(point);
    // A rounded constant inside a product with the limit variable can turn a
    // finite limit into a divergence. Detect that shape exactly, because the
    // double-precision probes below would cancel away the tiny error.
    if let Some(at) = at
        && let Some(positive) = premature_evalf_linear_sign(f, var, at)
    {
        return infinity(positive);
    }

    match at {
        // A finite point: approach from both sides.
        Some(at) if at.is_finite() => {
            let left: Vec<f64> = EPSILONS
                .iter()
                .filter_map(|eps| eval_at(f, var, at - eps))
                .collect();
            let right: Vec<f64> = EPSILONS
                .iter()
                .filter_map(|eps| eval_at(f, var, at + eps))
                .collect();
            merge_sides(&analyze(&left), &analyze(&right))
        }
        // A limit at ±∞: walk outwards along the axis instead.
        Some(at) => {
            let positive = at.is_sign_positive();
            let outward: Vec<f64> = MAGNITUDES
                .iter()
                .map(|magnitude| if positive { *magnitude } else { -*magnitude })
                .filter_map(|step| eval_at(f, var, step))
                .collect();
            match analyze(&outward) {
                Side::Finite(value) => snap(value),
                Side::Infinite(sign) => infinity(sign),
                Side::Missing => undefined(),
            }
        }
        None => undefined(),
    }
}

/// Detects `x*(rounded - rational(x))` at an infinite limit.
///
/// This is the cautionary example from `evalf/details`: rounding a constant
/// early leaves a tiny error that a linearly growing factor turns into a true
/// divergence. Sampling in `f64` cannot see it (the subtraction cancels), so
/// compare the rounded constant with the exact rational function instead.
fn premature_evalf_linear_sign(f: &Term, var: &str, point: f64) -> Option<bool> {
    if point.is_finite() {
        return None;
    }
    let Term::Op(OpKind::Mul, factors) = f else {
        return None;
    };
    let mut saw_variable = false;
    let mut rest = Vec::new();
    for factor in factors {
        if matches!(factor, Term::Var(name) if name == var) {
            saw_variable = true;
        } else {
            rest.push(factor);
        }
    }
    if !saw_variable || rest.len() != 1 {
        return None;
    }
    let Term::Op(OpKind::Sub, args) = rest[0] else {
        return None;
    };
    if args.len() != 2 {
        return None;
    }
    let (rounded, rational, flipped) = if let Some(value) = rounded_evalf_constant(&args[0]) {
        (value, &args[1], false)
    } else if let Some(value) = rounded_evalf_constant(&args[1]) {
        (value, &args[0], true)
    } else {
        return None;
    };
    if !mentions(rational, var) {
        return None;
    }

    // A rational probe far enough out that `1/probe` is far below the rounding
    // error, yet small enough to stay inside `i128`.
    let probe = Rat::from_int(10_i128.pow(18));
    let rational_value = exact_rational_at(rational, var, probe)?;
    let rounded_value = float_as_rat(rounded)?;
    let difference = if flipped {
        rational_value.sub(rounded_value)?
    } else {
        rounded_value.sub(rational_value)?
    };
    (difference.num != 0).then(|| (difference.num > 0) == point.is_sign_positive())
}

/// The float a nested `evalf` call will produce, if `term` is one.
fn rounded_evalf_constant(term: &Term) -> Option<f64> {
    if let Term::Num(Value::Float(value)) = term {
        return Some(*value);
    }
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "evalf" || args.is_empty() || args.len() > 2 {
        return None;
    }
    let value = collapse(&args[0]).ok().flatten()?.to_f64();
    let digits = match args.get(1) {
        Some(Term::Num(Value::Exact(rational))) if rational.den == 1 && rational.num >= 1 => {
            usize::try_from(rational.num).ok()?
        }
        Some(_) => return None,
        None => crate::symbolic::bigfloat::default_digits(),
    };
    Some(crate::symbolic::bigfloat::round_to_digits(value, digits))
}

/// Keeps the decimal digits a rounded float actually carries, so comparing it
/// with an exact rational does not reintroduce binary noise.
fn float_as_rat(value: f64) -> Option<Rat> {
    const SCALE: i128 = 10_i128.pow(17);
    if !value.is_finite() || (value * SCALE as f64).abs() >= i128::MAX as f64 {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let scaled = (value * SCALE as f64).round() as i128;
    Rat::new(scaled, SCALE)
}

/// Evaluates a rational expression exactly, binding `var` to `n`.
fn exact_rational_at(term: &Term, var: &str, n: Rat) -> Option<Rat> {
    match term {
        Term::Var(name) if name == var => Some(n),
        Term::Num(Value::Exact(value)) => Some(*value),
        Term::Op(OpKind::Add, args) => fold_exact(args, var, n, Rat::add),
        Term::Op(OpKind::Sub, args) => fold_exact(args, var, n, Rat::sub),
        Term::Op(OpKind::Mul, args) => fold_exact(args, var, n, Rat::mul),
        Term::Op(OpKind::Div, args) => fold_exact(args, var, n, Rat::div),
        Term::Op(OpKind::Neg, args) => exact_rational_at(args.first()?, var, n)?.neg(),
        Term::Op(OpKind::Pow, args) => {
            let [base, exponent] = args.as_slice() else {
                return None;
            };
            let Term::Num(Value::Exact(exponent)) = exponent else {
                return None;
            };
            if exponent.den != 1 {
                return None;
            }
            exact_rational_at(base, var, n)?.pow_int(i64::try_from(exponent.num).ok()?)
        }
        _ => None,
    }
}

fn fold_exact(
    args: &[Term],
    var: &str,
    n: Rat,
    op: fn(Rat, Rat) -> Option<Rat>,
) -> Option<Rat> {
    let mut values = args.iter().map(|arg| exact_rational_at(arg, var, n));
    let mut acc = values.next().flatten()?;
    for value in values {
        acc = op(acc, value?)?;
    }
    Some(acc)
}

/// Evaluates `f` at one probe point, dropping it when the answer is not a
/// finite number (a pole or a gap in the domain).
fn eval_at(f: &Term, var: &str, at: f64) -> Option<f64> {
    if !at.is_finite() {
        return None;
    }
    let probe = Term::Num(Value::from_f64(at));
    let value = value_of(&substitute(f, var, &probe))?.to_f64();
    value.is_finite().then_some(value)
}

/// Decides what a ordered run of probe samples is doing.
fn analyze(samples: &[f64]) -> Side {
    let Some(&prev) = samples.get(samples.len().saturating_sub(2)) else {
        return Side::Missing;
    };
    let Some(&last) = samples.last() else {
        return Side::Missing;
    };
    // Settled when the last step is small next to the value itself.
    if (last - prev).abs() <= 1e-4 * (1.0 + last.abs()) {
        return Side::Finite(last);
    }
    // Still moving: it is running away if it grew by orders of magnitude.
    let first = samples.first().copied().unwrap_or(last);
    if last.abs() > 1e6 && last.abs() > first.abs() * 8.0 && last.abs() >= prev.abs() {
        return Side::Infinite(last.is_sign_positive());
    }
    Side::Missing
}

/// Merges the two sides into the limit both of them have to agree on.
fn merge_sides(left: &Side, right: &Side) -> Term {
    match (left, right) {
        (Side::Finite(a), Side::Finite(b)) => {
            let tol = 1e-5 * (1.0 + a.abs().max(b.abs()));
            if (a - b).abs() <= tol {
                snap((a + b) / 2.0)
            } else {
                // The two sides disagree: a jump, or a pole.
                undefined()
            }
        }
        // One side has no samples at all: a one-sided limit.
        (Side::Finite(a), Side::Missing) | (Side::Missing, Side::Finite(a)) => snap(*a),
        (Side::Infinite(a), Side::Infinite(b)) if a == b => infinity(*a),
        // A pole: the function blows up, but both sides agree on the sign.
        (Side::Infinite(a), Side::Finite(_)) | (Side::Finite(_), Side::Infinite(a)) => infinity(*a),
        // Opposite signs, or nothing to read at all.
        _ => undefined(),
    }
}

/// Rounds a probe answer onto the nearest exact integer or named constant, so
/// `limit(sin(x)/x, x=0)` reports `1` rather than `1.0000000000000002`.
fn snap(value: f64) -> Term {
    if !value.is_finite() {
        return undefined();
    }
    let rounded = value.round();
    if rounded.abs() <= 1e15 && (value - rounded).abs() <= 1e-7 * (1.0 + value.abs()) {
        return Term::Num(Value::from_int(rounded as i128));
    }
    if let Some(constant) = named_constant(value) {
        return constant;
    }
    if let Some(rational) = small_rational(value) {
        return Term::Num(Value::Exact(rational));
    }
    Term::Num(Value::from_f64(value))
}

/// Recognises a simple rational limit such as `1/9`, which a sampled limit
/// otherwise reports as `0.1111111111`.
fn small_rational(value: f64) -> Option<Rat> {
    for denominator in 2..=16 {
        let scaled = value * f64::from(denominator);
        let numerator = scaled.round();
        if numerator.abs() <= 1e6
            && (scaled - numerator).abs() <= 1e-5 * (1.0 + scaled.abs())
            && let Some(rational) = Rat::new(numerator as i128, i64::from(denominator) as i128)
        {
            return Some(rational);
        }
    }
    None
}

/// The handful of constants a limit commonly lands on.
fn named_constant(value: f64) -> Option<Term> {
    use std::f64::consts::{E, FRAC_PI_2, FRAC_PI_4, PI};
    let pi = || Term::Const("pi");
    let over = |denominator: i128| {
        Term::Op(
            OpKind::Div,
            vec![pi(), Term::Num(Value::from_int(denominator))],
        )
    };
    let candidates: [(f64, Term); 5] = [
        (PI, pi()),
        (FRAC_PI_2, over(2)),
        (FRAC_PI_4, over(4)),
        (E, Term::Const("e")),
        (
            2.0 * PI,
            Term::Op(OpKind::Mul, vec![Term::Num(Value::from_int(2)), pi()]),
        ),
    ];
    candidates
        .into_iter()
        .find(|(target, _)| (value - target).abs() <= 1e-7 * (1.0 + target.abs()))
        .map(|(_, term)| term)
}

fn point_value(point: &Term) -> Option<f64> {
    value_of(point).map(Value::to_f64)
}

// ---------------------------------------------------------------------------
// solve
// ---------------------------------------------------------------------------

/// `solve(f, x)` — the value of `x` that makes `f` zero, for a `f` of degree
/// two or less. `solve({eq1, eq2, ...}, {x, y, ...})` solves a linear system
/// by Gaussian elimination over the rationals. Two roots come back as a
/// `{a, b}` set, matching Maple's answer for a quadratic.
fn solve(children: &[Term]) -> Option<Term> {
    match children {
        // `solve({eq1, eq2, ...}, {x, y, ...})` — a linear system.
        [Term::Call(name, eqs), Term::Call(vname, vars)]
            if name == "set" && vname == "set" && !eqs.is_empty() && !vars.is_empty() =>
        {
            let vars: Vec<&str> = vars
                .iter()
                .filter_map(|v| match v {
                    Term::Var(n) => Some(n.as_str()),
                    _ => None,
                })
                .collect();
            if vars.len() != vars.iter().collect::<std::collections::HashSet<_>>().len() {
                return None;
            }
            let equations: Vec<&Term> = eqs
                .iter()
                .filter_map(|e| match e {
                    Term::Call(en, args) if en == "eq" && args.len() == 2 => Some(e),
                    _ => None,
                })
                .collect();
            if equations.len() != vars.len() {
                return None;
            }
            solve_linear_system(&equations, &vars)
        }
        // `solve(f, x)` — a single equation in one variable.
        [expr, Term::Var(var)] => solve_for(&as_function(expr), var),
        _ => None,
    }
}

/// `f = g` reads as "solve where `f` equals `g`", so the root lives in `f-g`.
fn as_function(term: &Term) -> Term {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
    {
        return Term::Op(OpKind::Sub, vec![args[0].clone(), args[1].clone()]);
    }
    term.clone()
}

/// Solves a square linear system `A * x = b` over the rationals, reporting
/// each variable as `x = value` inside a `set(...)`, mirroring Maple's
/// `solve({x+y=3, x-y=1},{x,y})` → `{x = 2, y = 1}`.
fn solve_linear_system(equations: &[&Term], vars: &[&str]) -> Option<Term> {
    let n = vars.len();

    // Build the augmented matrix: each row is [coeffs..., rhs] where the
    // equation is read as (lhs - rhs) = 0, i.e. coeffs·vars + const = 0,
    // so we move the constant to the right-hand side.
    let mut matrix: Vec<Vec<Rat>> = Vec::with_capacity(n);
    let mut rhs: Vec<Rat> = Vec::with_capacity(n);

    for eq in equations {
        let Term::Call(_, args) = eq else { return None };
        let lhs = &args[0];
        let rhs_term = &args[1];

        // Sample the expression (lhs - rhs) at vars = 0 to get the constant,
        // and at vars = e_i to read off each coefficient.
        let diff = Term::Op(OpKind::Sub, vec![lhs.clone(), rhs_term.clone()]);
        let c = eval_at_all(&diff, vars, &vec![Rat::from_int(0); n])?;

        let mut row = Vec::with_capacity(n);
        for (i, _var) in vars.iter().enumerate() {
            let mut point = vec![Rat::from_int(0); n];
            point[i] = Rat::from_int(1);
            let val = eval_at_all(&diff, vars, &point)?;
            // f(e_i) - f(0) = coeff_i (since f is linear).
            row.push(val.sub(c)?);
        }
        // f(0) = const, and we need coeffs·vars + const = 0, so rhs = -const.
        rhs.push(c.neg()?);
        matrix.push(row);
    }

    let solution = gauss_eliminate(&matrix, &rhs)?;

    // Report each variable as `var = value`, wrapped in a set.
    let mut assignments: Vec<Term> = Vec::with_capacity(n);
    for (i, var) in vars.iter().enumerate() {
        assignments.push(Term::Call(
            "eq".to_owned(),
            vec![
                Term::Var(var.to_string()),
                Term::Num(Value::Exact(solution[i])),
            ],
        ));
    }
    Some(Term::Call("set".to_owned(), assignments))
}

/// Evaluates a term at a given point for all variables, returning `None` if
/// any variable remains free or the value is not a rational.
fn eval_at_all(term: &Term, vars: &[&str], values: &[Rat]) -> Option<Rat> {
    let mut current = term.clone();
    for (var, value) in vars.iter().zip(values) {
        current = substitute(&current, var, &Term::Num(Value::Exact(*value)));
    }
    match collapse(&current) {
        Ok(Some(Value::Exact(r))) => Some(r),
        _ => None,
    }
}

/// Gaussian elimination over the rationals: the unique solution of the
/// square system, or `None` when it has none or is underdetermined.
fn gauss_eliminate(matrix: &[Vec<Rat>], right: &[Rat]) -> Option<Vec<Rat>> {
    let size = right.len();
    let mut rows = Vec::with_capacity(size);
    for (row, value) in matrix.iter().zip(right) {
        let mut augmented = row.clone();
        augmented.resize(size, Rat::from_int(0));
        augmented.push(*value);
        rows.push(augmented);
    }
    for column in 0..size {
        let pivot = (column..size).find(|row| rows[*row][column].num != 0)?;
        rows.swap(column, pivot);
        let lead = rows[column][column];
        for entry in &mut rows[column] {
            *entry = entry.div(lead)?;
        }
        for row in 0..size {
            if row == column {
                continue;
            }
            let factor = rows[row][column];
            if factor.num == 0 {
                continue;
            }
            let pivot_row = rows[column].clone();
            for (entry, pivot_entry) in pivot_row.iter().enumerate() {
                let reduced = factor.mul(*pivot_entry)?;
                rows[row][entry] = rows[row][entry].sub(reduced)?;
            }
        }
    }
    Some(rows.iter().map(|row| row[size]).collect())
}

/// Reads `f` as a polynomial in `var` of degree two or less by sampling it,
/// which needs no polynomial machinery and keeps every coefficient exact.
fn solve_for(f: &Term, var: &str) -> Option<Term> {
    if let Some(term) = solve_low_degree(f, var) {
        return Some(term);
    }

    // Degrees three and above: report the exact roots when the polynomial
    // splits into linear and quadratic factors over the rationals. An
    // irreducible higher-degree factor still leaves the call unevaluated.
    let roots = crate::symbolic::roots::solve_polynomial_roots(f, var)?;
    if roots.is_empty() {
        return None;
    }
    Some(roots_set(roots))
}

/// A single root is returned bare; several roots come back as a set, matching
/// Maple's `solve` output.
fn roots_set(mut roots: Vec<Term>) -> Term {
    if roots.len() == 1 {
        if let Some(root) = roots.pop() {
            return root;
        }
    }
    Term::Call("set".to_owned(), roots)
}

fn solve_low_degree(f: &Term, var: &str) -> Option<Term> {
    let sample = |at: i128| -> Option<Value> {
        let point = Term::Num(Value::from_int(at));
        value_of(&substitute(f, var, &point))
    };

    let c = sample(0)?;
    let at_one = sample(1)?;
    let at_minus_one = sample(-1)?;
    let at_two = sample(2)?;

    // f(x) = a*x^2 + b*x + c, read off from three points.
    let two = Value::from_int(2);
    let a = at_one.add(at_minus_one).div(two).sub(c);
    let b = at_one.sub(at_minus_one).div(two);
    let predicted_two = a
        .mul(Value::from_int(4))
        .add(b.mul(Value::from_int(2)))
        .add(c);
    // Anything past degree two (or not a polynomial at all) does not fit.
    if !fits(&predicted_two, &at_two) {
        return None;
    }

    if a.is_zero() {
        return linear(&b, &c);
    }

    // x = (-b ± sqrt(b^2 - 4ac)) / 2a
    let discriminant = b.mul(b).sub(a.mul(Value::from_int(4)).mul(c));
    let root = discriminant.sqrt();
    let denominator = a.mul(Value::from_int(2));
    let first = b.neg().add(root).div(denominator);
    let second = b.neg().sub(root).div(denominator);
    Some(set_or_single(first, second, discriminant))
}

/// `b*x + c = 0`, or the degenerate answers when the equation has collapsed.
fn linear(b: &Value, c: &Value) -> Option<Term> {
    if b.is_zero() {
        // `0 = 0` holds everywhere, `0 = c` never does: neither is a value for
        // `x`, so the command is reported as unsupported rather than invented.
        return None;
    }
    Some(Term::Num(c.neg().div(*b)))
}

/// A double root is one answer; anything else is a pair, and a pair comes back
/// as a `{a, b}` set the way Maple reports two solutions.
fn set_or_single(first: Value, second: Value, discriminant: Value) -> Term {
    if discriminant.is_zero() || close_enough(&first, &second) {
        return Term::Num(first);
    }
    Term::Call("set".to_owned(), vec![Term::Num(first), Term::Num(second)])
}

/// `RootOf(expr, x)` — an implicit representation of a root of `expr` in `x`,
/// used by `solve` when no closed form exists. Rendered as `RootOf(expr, x)`.
#[allow(dead_code)]
fn root_of(expr: &Term, var: &str) -> Term {
    Term::Call(
        "RootOf".to_owned(),
        vec![expr.clone(), Term::Var(var.to_owned())],
    )
}

fn close_enough(a: &Value, b: &Value) -> bool {
    let (x, y) = (a.to_f64(), b.to_f64());
    (x - y).abs() <= 1e-12 * (1.0 + x.abs().max(y.abs()))
}

/// f=g reads as the zero expression f-g; an expression is already zero.
fn equation_difference(term: &Term) -> Term {
    if let Term::Call(name, args) = term
        && name == "eq"
        && args.len() == 2
    {
        return Term::Op(OpKind::Sub, vec![args[0].clone(), args[1].clone()]);
    }
    term.clone()
}

/// `-constant / coefficient`, keeping the sign outside the fraction so the
/// answer prints as `-b/a` rather than `(-b)/a`.
fn linear_solution(constant: Term, coefficient: Term) -> Term {
    // Put the sign in the numerator so the printer writes `-b/a` rather than
    // `-(b/a)`; building the division directly also avoids wrapping a symbolic
    // denominator in an `expand` marker.
    let numerator = if let Term::Op(OpKind::Neg, args) = &constant
        && args.len() == 1
    {
        args[0].clone()
    } else {
        coefficient_negate(constant)
    };
    if matches!(coefficient, Term::Num(_)) {
        coefficient_quotient(numerator, coefficient)
    } else {
        Term::Op(OpKind::Div, vec![numerator, coefficient])
    }
}

/// isolate(eqn, x) solves a linear or quadratic equation for x and hands
/// back an equation with x on the left. For a quadratic this uses the minus
/// branch, matching Maple's default isolate output.
fn isolate_command(children: &[Term]) -> Option<Term> {
    let [equation, Term::Var(variable)] = children else {
        return None;
    };
    let difference = equation_difference(equation);
    let coefficients = trim_term_coefficients(coefficients_term(&difference, variable)?);
    let degree = term_degree(&coefficients)?;
    let (solution, normalize) = match degree {
        1 => (
            linear_solution(coefficients[0].clone(), coefficients[1].clone()),
            false,
        ),
        2 => {
            let a = &coefficients[2];
            let b = &coefficients[1];
            let c = &coefficients[0];
            let discriminant = coefficient_difference(
                coefficient_product(b.clone(), b.clone()),
                coefficient_product(
                    Term::Num(Value::from_int(4)),
                    coefficient_product(a.clone(), c.clone()),
                ),
            );
            let root = Term::Call("sqrt".to_owned(), vec![discriminant]);
            (
                coefficient_quotient(
                    coefficient_difference(coefficient_negate(b.clone()), root),
                    coefficient_product(Term::Num(Value::from_int(2)), a.clone()),
                ),
                true,
            )
        }
        _ => return None,
    };
    let solution = if normalize {
        simplify_coefficient(crate::symbolic::expand::strip_markers(solution))
    } else {
        solution
    };
    Some(Term::Call(
        "eq".to_owned(),
        vec![Term::Var(variable.clone()), keep(solution)],
    ))
}

/// Checks the sampled value against the degree-two model: exact when the
/// arithmetic stayed rational, approximate once a float is involved.
fn fits(predicted: &Value, actual: &Value) -> bool {
    if predicted.is_zero() {
        return actual.is_zero();
    }
    let (x, y) = (predicted.to_f64(), actual.to_f64());
    x.is_finite() && y.is_finite() && (x - y).abs() <= 1e-9 * (1.0 + x.abs().max(y.abs()))
}

// ---------------------------------------------------------------------------
// fsolve
// ---------------------------------------------------------------------------

/// `fsolve(equations, variables, options)` — floating-point roots of equations,
/// expressions or systems. Numeric sampling and Newton iteration live in the
/// dedicated module; this command only forwards the lowered arguments.
fn fsolve(children: &[Term]) -> Option<Term> {
    crate::symbolic::fsolve::solve(children)
}

// ---------------------------------------------------------------------------
// dsolve
// ---------------------------------------------------------------------------

/// `dsolve(ODE, y(x))` — a symbolic solution of an ordinary differential
/// equation. Currently handles:
///   * `y'(x) = f(x)` — direct integration: `y = ∫f(x)dx + C`
///   * `y'(x) = f(x) * y(x)` — separable: `y = C * exp(∫f(x)dx)`
///   * `y'(x) + P(x)*y(x) = Q(x)` — first-order linear, integrating factor
///
/// Call shapes:
///   `dsolve(ode, y(x))`                       general solution
///   `dsolve({ode, y(a)=b}, y(x))`             initial condition fixes C
///   `dsolve(..., numeric)`                    not implemented → returns None
fn dsolve(children: &[Term]) -> Option<Term> {
    // `dsolve(..., numeric)` is not implemented.
    if children
        .iter()
        .any(|t| matches!(t, Term::Var(n) if n == "numeric"))
    {
        return None;
    }

    let (ode_term, dep) = match children {
        [ode, dep] => (ode, dep),
        _ => return None,
    };

    // If the ODE arrived as a set, split out the differential equation and
    // any initial conditions: `{diff(y(x),x)=x*y(x), y(0)=1}`.
    let (ode, ics) = match ode_term {
        Term::Call(name, args) if name == "set" => {
            let mut main = None;
            let mut conditions = Vec::new();
            for arg in args {
                match arg {
                    Term::Call(en, eargs) if en == "eq" && eargs.len() == 2 => {
                        if is_derivative_eq(arg) {
                            main = Some(arg);
                        } else {
                            conditions.push(arg);
                        }
                    }
                    _ => return None,
                }
            }
            (main?, conditions)
        }
        _ => (ode_term, Vec::new()),
    };

    let (dep_name, ind_name) = match dep {
        Term::Call(name, args) if args.len() == 1 => {
            let Term::Var(ind) = &args[0] else {
                return None;
            };
            (name.as_str(), ind.as_str())
        }
        _ => return None,
    };

    let (lhs, rhs) = match ode {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => (&args[0], &args[1]),
        _ => return None,
    };

    // Put the differentiated side on the left: `x = diff(y(x), x)` is the
    // same equation as `diff(y(x), x) = x`.
    let (lhs, rhs) = if is_diff_call(lhs) {
        (lhs, rhs)
    } else if is_diff_call(rhs) {
        (rhs, lhs)
    } else {
        // A second-order linear ODE written in collected form, e.g.
        // `diff(y(x), x, x) - y(x) = 0`.
        if !ics.is_empty() {
            return None;
        }
        return second_order_constant(lhs, rhs, dep_name, ind_name);
    };

    // The derivative must be `diff(dep(ind), ind, ...)`.
    let Term::Call(_, diff_args) = lhs else {
        return None;
    };
    let [dep_call, ind_vars @ ..] = diff_args.as_slice() else {
        return None;
    };
    if ind_vars.is_empty() {
        return None;
    }
    let Term::Call(dn, di) = dep_call else {
        return None;
    };
    if dn != dep_name || di.len() != 1 {
        return None;
    }
    let Term::Var(iv) = &di[0] else { return None };
    if iv.as_str() != ind_name {
        return None;
    }
    for ind_var in ind_vars {
        let Term::Var(iv) = ind_var else { return None };
        if iv.as_str() != ind_name {
            return None;
        }
    }

    // Higher-order direct integration: `y^(n) = f(x)`.
    let order = ind_vars.len();
    if order > 1 {
        if !ics.is_empty() {
            return None;
        }
        if contains_dep_call(rhs, dep_name) {
            // `y'' = y`, `y'' + y' + y = 0`, … — collected linear form.
            return second_order_constant(lhs, rhs, dep_name, ind_name);
        }
        let mut result = rhs.clone();
        for _ in 0..order {
            result = integrate_wrt(&result, ind_name)?;
        }
        // `_C1*x^(n-1) + _C2*x^(n-2) + ... + _Cn`.
        for i in 1..=order {
            let power = order - i;
            let constant = Term::Var(format!("_C{i}"));
            let term = if power == 0 {
                constant
            } else {
                Term::Op(
                    OpKind::Mul,
                    vec![
                        constant,
                        Term::Op(
                            OpKind::Pow,
                            vec![Term::Var(ind_name.to_owned()), Term::Num(Value::from_int(power as i128))],
                        ),
                    ],
                )
            };
            result = Term::Op(OpKind::Add, vec![result, term]);
        }
        return Some(result);
    }

    // Solve for the general solution.
    let general = if !contains_dep_call(rhs, dep_name) {
        // Case 1: y' = f(x) — direct integration: y = ∫f(x)dx + C.
        let integral = integrate_wrt(rhs, ind_name)?;
        Term::Op(OpKind::Add, vec![integral, Term::Const("_C")])
    } else if let Some(f) = separable_factor(rhs, dep_name, ind_name) {
        // Case 2: y' = f(x) * y — separable: y = C * exp(∫f(x)dx).
        let integral = integrate_wrt(&f, ind_name)?;
        Term::Op(
            OpKind::Mul,
            vec![
                Term::Const("_C"),
                Term::Call("exp".to_owned(), vec![integral]),
            ],
        )
    } else if let Term::Op(OpKind::Sub | OpKind::Add, terms) = rhs {
        // Case 3: y' + P(x)*y = Q(x) — first-order linear.
        let mut dep_terms: Vec<&Term> = Vec::new();
        let mut nondep_terms: Vec<&Term> = Vec::new();
        for t in terms {
            if contains_dep_call(t, dep_name) {
                dep_terms.push(t);
            } else {
                nondep_terms.push(t);
            }
        }
        if dep_terms.len() == 1 && !nondep_terms.is_empty() {
            let dep_term = dep_terms[0];
            let p = linear_coeff_in_y(dep_term, dep_name)?;
            let mut q: Option<Term> = None;
            for t in nondep_terms {
                let t = (*t).clone();
                q = Some(match q {
                    None => t,
                    Some(prev) => Term::Op(OpKind::Add, vec![prev, t]),
                });
            }
            let q = q?;
            let p_int = integrate_wrt(&p, ind_name)?;
            let mu = Term::Call("exp".to_owned(), vec![p_int]);
            let mu_q = Term::Op(OpKind::Mul, vec![mu.clone(), q]);
            let mu_q_int = integrate_wrt(&mu_q, ind_name)?;
            Term::Op(
                OpKind::Div,
                vec![Term::Op(OpKind::Add, vec![mu_q_int, Term::Const("_C")]), mu],
            )
        } else {
            return None;
        }
    } else {
        return None;
    };

    // Apply initial conditions, if any.  Each IC is `dep(a) = b`; substitute
    // the point into the general solution and solve for `_C`.
    let mut result = general;
    for ic in &ics {
        let Term::Call(_, ic_args) = ic else {
            return None;
        };
        let [ic_lhs, ic_rhs] = ic_args.as_slice() else {
            return None;
        };
        let Term::Call(ic_name, ic_args2) = ic_lhs else {
            return None;
        };
        if ic_name != dep_name || ic_args2.len() != 1 {
            return None;
        }
        let ic_point = &ic_args2[0];

        // Evaluate the general solution at x = ic_point, subtract rhs,
        // then solve `a*_C + b = 0` for `_C`.
        let at_point = substitute(&result, ind_name, ic_point);
        let diff = Term::Op(OpKind::Sub, vec![at_point, ic_rhs.clone()]);
        let c_val = solve_for_constant(&diff, "_C")?;
        result = substitute(&result, "_C", &Term::Num(Value::Exact(c_val)));
    }

    Some(result)
}

/// Whether `term` is a `diff(...)` call.
fn is_diff_call(term: &Term) -> bool {
    matches!(term, Term::Call(name, _) if name == "diff")
}

/// Whether `term` is an equation containing a derivative somewhere.
fn is_derivative_eq(term: &Term) -> bool {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            contains_derivative(&args[0]) || contains_derivative(&args[1])
        }
        _ => false,
    }
}

fn contains_derivative(term: &Term) -> bool {
    match term {
        Term::Call(name, args) => {
            name == "diff" || args.iter().any(contains_derivative)
        }
        Term::Op(_, args) => args.iter().any(contains_derivative),
        _ => false,
    }
}

/// Solve a second-order linear ODE with constant coefficients and no forcing,
/// written as `lhs = rhs` in collected form.  Returns the general solution in
/// terms of `exp`; complex characteristic roots stay in exponential form.
fn second_order_constant(
    lhs: &Term,
    rhs: &Term,
    dep_name: &str,
    ind_name: &str,
) -> Option<Term> {
    let expression = Term::Op(OpKind::Sub, vec![lhs.clone(), rhs.clone()]);
    let mut pieces = Vec::new();
    signed_terms(&expression, 1, &mut pieces);

    let mut coefficients = [
        Term::Num(Value::from_int(0)),
        Term::Num(Value::from_int(0)),
        Term::Num(Value::from_int(0)),
    ];
    let mut forcing = Term::Num(Value::from_int(0));

    for (sign, term) in pieces {
        let mut matched = false;
        for order in 0..=2 {
            if let Some(coefficient) = linear_derivative_coefficient(&term, dep_name, ind_name, order)
            {
                let coefficient = if sign < 0 {
                    diff::negate(coefficient)
                } else {
                    coefficient
                };
                coefficients[order] = diff::add(vec![coefficients[order].clone(), coefficient]);
                matched = true;
                break;
            }
        }
        if !matched {
            if contains_dep_call(&term, dep_name) {
                return None;
            }
            let term = if sign < 0 {
                diff::negate(term)
            } else {
                term
            };
            forcing = diff::add(vec![forcing, term]);
        }
    }

    if !is_zero_term(&forcing) {
        return None;
    }
    for coefficient in &coefficients {
        if contains_dep_call(coefficient, dep_name) || mentions(coefficient, ind_name) {
            return None;
        }
    }
    if is_zero_term(&coefficients[2]) {
        return None;
    }

    // a*r^2 + b*r + c = 0.
    let characteristic = Term::Call(
        "eq".to_owned(),
        vec![
            Term::Op(
                OpKind::Add,
                vec![
                    Term::Op(
                        OpKind::Mul,
                        vec![coefficients[2].clone(), square(Term::Var("r".to_owned()))],
                    ),
                    Term::Op(OpKind::Mul, vec![coefficients[1].clone(), Term::Var("r".to_owned())]),
                    coefficients[0].clone(),
                ],
            ),
            Term::Num(Value::from_int(0)),
        ],
    );
    let solved = solve(&[characteristic, Term::Var("r".to_owned())])?;
    let roots = match solved {
        Term::Call(name, items) if name == "set" || name == "list" => items,
        other => vec![other],
    };
    match roots.as_slice() {
        [root] => {
            let exponential = exponential_of(root, ind_name);
            let linear = Term::Op(
                OpKind::Add,
                vec![
                    Term::Const("_C1"),
                    Term::Op(
                        OpKind::Mul,
                        vec![Term::Const("_C2"), Term::Var(ind_name.to_owned())],
                    ),
                ],
            );
            Some(Term::Op(OpKind::Mul, vec![linear, exponential]))
        }
        [first, second] => Some(diff::add(vec![
            Term::Op(
                OpKind::Mul,
                vec![Term::Const("_C1"), exponential_of(first, ind_name)],
            ),
            Term::Op(
                OpKind::Mul,
                vec![Term::Const("_C2"), exponential_of(second, ind_name)],
            ),
        ])),
        _ => None,
    }
}

/// `term` split into signed additive pieces.
fn signed_terms(term: &Term, sign: i32, out: &mut Vec<(i32, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for argument in args {
                signed_terms(argument, sign, out);
            }
        }
        Term::Op(OpKind::Sub, args) if !args.is_empty() => {
            for (index, argument) in args.iter().enumerate() {
                let piece_sign = if index == 0 { sign } else { -sign };
                signed_terms(argument, piece_sign, out);
            }
        }
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            signed_terms(&args[0], -sign, out);
        }
        _ => out.push((sign, term.clone())),
    }
}

fn square(term: Term) -> Term {
    Term::Op(OpKind::Pow, vec![term, Term::Num(Value::from_int(2))])
}

fn exponential_of(root: &Term, ind_name: &str) -> Term {
    if is_zero_term(root) {
        return Term::Num(Value::from_int(1));
    }
    let variable = Term::Var(ind_name.to_owned());
    let argument = match root {
        Term::Num(value) if value.to_f64() == 1.0 => variable,
        Term::Num(value) if value.to_f64() == -1.0 => {
            Term::Op(OpKind::Neg, vec![variable])
        }
        _ => Term::Op(OpKind::Mul, vec![root.clone(), variable]),
    };
    Term::Call("exp".to_owned(), vec![argument])
}

/// The order of `term` when it is exactly `diff(dep(ind), ind$order)`, or
/// `Some(0)` for `dep(ind)`.
fn derivative_of_order(term: &Term, dep_name: &str, ind_name: &str) -> Option<usize> {
    match term {
        Term::Call(name, args) if name == dep_name && args.len() == 1 => {
            matches!(&args[0], Term::Var(v) if v == ind_name).then_some(0)
        }
        Term::Call(name, args) if name == "diff" && args.len() >= 2 => {
            let Term::Call(dn, di) = &args[0] else {
                return None;
            };
            if dn != dep_name || di.len() != 1 {
                return None;
            }
            let Term::Var(iv) = &di[0] else { return None };
            if iv != ind_name {
                return None;
            }
            let mut order = 0;
            for variable in &args[1..] {
                let Term::Var(v) = variable else {
                    return None;
                };
                if v != ind_name {
                    return None;
                }
                order += 1;
            }
            Some(order)
        }
        _ => None,
    }
}

/// If `term` is `c * dep^(order)` for a coefficient `c` that does not mention
/// the dependent function, return `c`.
fn linear_derivative_coefficient(
    term: &Term,
    dep_name: &str,
    ind_name: &str,
    order: usize,
) -> Option<Term> {
    if derivative_of_order(term, dep_name, ind_name) == Some(order) {
        return Some(Term::Num(Value::from_int(1)));
    }
    match term {
        Term::Op(OpKind::Neg, args) if args.len() == 1 => Some(diff::negate(
            linear_derivative_coefficient(&args[0], dep_name, ind_name, order)?,
        )),
        Term::Op(OpKind::Mul, factors) => {
            let mut found = false;
            let mut coefficient = Vec::new();
            for factor in factors {
                if derivative_of_order(factor, dep_name, ind_name) == Some(order) {
                    if found {
                        return None;
                    }
                    found = true;
                } else if contains_dep_call(factor, dep_name) {
                    return None;
                } else {
                    coefficient.push(factor.clone());
                }
            }
            if !found {
                return None;
            }
            Some(product_of(coefficient))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            if derivative_of_order(&args[0], dep_name, ind_name) == Some(order)
                && !contains_dep_call(&args[1], dep_name)
            {
                Some(Term::Op(
                    OpKind::Div,
                    vec![Term::Num(Value::from_int(1)), args[1].clone()],
                ))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn product_of(mut factors: Vec<Term>) -> Term {
    match factors.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => factors.remove(0),
        _ => Term::Op(OpKind::Mul, factors),
    }
}

/// Whether `term` contains a call to the dependent variable `dep_name(...)`, e.g.
/// `y(x)` when `dep_name` is `"y"`.
fn contains_dep_call(term: &Term, dep_name: &str) -> bool {
    match term {
        Term::Call(name, args) if name == dep_name && !args.is_empty() => true,
        Term::Op(_, args) | Term::Call(_, args) => {
            args.iter().any(|t| contains_dep_call(t, dep_name))
        }
        _ => false,
    }
}

/// If `term` is `f(x) * y(x)` or `y(x) * f(x)` where `f` does not mention `y`,
/// returns `f`.  Otherwise `None`.
fn separable_factor<'a>(term: &'a Term, dep_name: &str, _ind_name: &str) -> Option<&'a Term> {
    let Term::Op(OpKind::Mul, factors) = term else {
        return None;
    };
    let mut dep_idx = None;
    for (i, f) in factors.iter().enumerate() {
        if is_dep_call(f, dep_name) {
            dep_idx = Some(i);
        } else if contains_dep_call(f, dep_name) {
            return None; // f itself mentions y in a non-trivial way
        }
    }
    let dep_idx = dep_idx?;
    let other: Vec<&Term> = factors
        .iter()
        .enumerate()
        .filter_map(|(i, f)| if i != dep_idx { Some(f) } else { None })
        .collect();
    if other.len() != 1 {
        return None;
    }
    let f = other[0];
    // f must not mention y at all.
    if contains_dep_call(f, dep_name) {
        return None;
    }
    Some(f)
}

/// Whether `term` is exactly `dep_name(ind_name)`.
fn is_dep_call(term: &Term, dep_name: &str) -> bool {
    match term {
        Term::Call(name, args) => name == dep_name && args.len() == 1,
        _ => false,
    }
}

/// If `term` is `c(x) * y(x)` (a linear term in y), returns `c(x)`.  Handles
/// `y(x)` (coefficient 1), `-y(x)` (coefficient -1), and `c*y` / `y*c`.
fn linear_coeff_in_y<'a>(term: &'a Term, dep_name: &str) -> Option<Term> {
    match term {
        Term::Call(name, _) if name == dep_name => Some(Term::Num(Value::from_int(1))),
        Term::Op(OpKind::Neg, args) => {
            let [arg] = args.as_slice() else { return None };
            if is_dep_call(arg, dep_name) {
                Some(Term::Num(Value::from_int(-1)))
            } else {
                None
            }
        }
        Term::Op(OpKind::Mul, factors) => {
            let mut coeff_factors: Vec<Term> = Vec::new();
            let mut found_dep = false;
            for f in factors {
                if is_dep_call(f, dep_name) {
                    found_dep = true;
                } else if contains_dep_call(f, dep_name) {
                    return None;
                } else {
                    coeff_factors.push(f.clone());
                }
            }
            if !found_dep {
                return None;
            }
            if coeff_factors.is_empty() {
                Some(Term::Num(Value::from_int(1)))
            } else if coeff_factors.len() == 1 {
                coeff_factors.into_iter().next()
            } else {
                Some(Term::Op(OpKind::Mul, coeff_factors))
            }
        }
        _ => None,
    }
}

/// Integrates `expr` with respect to `var`.  Handles constants, powers of
/// `var`, exponentials `exp(a*var)`, and linear combinations.  Returns `None`
/// when no rule applies.
pub(crate) fn integrate_wrt(expr: &Term, var: &str) -> Option<Term> {
    if !mentions(expr, var) {
        // Constant: ∫c dx = c*x.
        return Some(Term::Op(
            OpKind::Mul,
            vec![expr.clone(), Term::Var(var.to_owned())],
        ));
    }
    match expr {
        // ∫x dx = x^2/2 — treat a bare variable as x^1.
        Term::Var(v) if v.as_str() == var => {
            let squared = Term::Op(
                OpKind::Pow,
                vec![Term::Var(var.to_owned()), Term::Num(Value::from_int(2))],
            );
            Some(Term::Op(
                OpKind::Div,
                vec![squared, Term::Num(Value::from_int(2))],
            ))
        }
        Term::Op(OpKind::Add, args) => {
            let terms = args
                .iter()
                .map(|a| integrate_wrt(a, var))
                .collect::<Option<Vec<_>>>()?;
            Some(crate::symbolic::diff::add(terms))
        }
        Term::Op(OpKind::Sub, args) => {
            let (first, rest) = args.split_first()?;
            let mut terms = vec![integrate_wrt(first, var)?];
            for r in rest {
                terms.push(crate::symbolic::diff::negate(integrate_wrt(r, var)?));
            }
            Some(crate::symbolic::diff::add(terms))
        }
        Term::Op(OpKind::Neg, args) => {
            let [arg] = args.as_slice() else { return None };
            Some(crate::symbolic::diff::negate(integrate_wrt(arg, var)?))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            // A constant denominator pulls out of the integral.
            if mentions(&args[1], var) {
                return None;
            }
            Some(Term::Op(
                OpKind::Div,
                vec![integrate_wrt(&args[0], var)?, args[1].clone()],
            ))
        }
        Term::Op(OpKind::Mul, args) => {
            // Split into constant factor (no var) and var-dependent part.
            let (const_part, var_part): (Vec<&Term>, Vec<&Term>) =
                args.iter().partition(|a| !mentions(a, var));
            if var_part.len() != 1 {
                return None;
            }
            let c = const_part
                .iter()
                .map(|a| (*a).clone())
                .fold(None, |acc, t| match acc {
                    None => Some(t),
                    Some(prev) => Some(Term::Op(OpKind::Mul, vec![prev, t])),
                })?;
            let inner = integrate_wrt(var_part[0], var)?;
            Some(Term::Op(OpKind::Mul, vec![c, inner]))
        }
        Term::Op(OpKind::Pow, args) => {
            let [base, exp] = args.as_slice() else {
                return None;
            };
            if !mentions(base, var) {
                return None; // a^v handled below
            }
            let Term::Var(bv) = base else { return None };
            if bv.as_str() != var {
                return None;
            }
            match exp {
                Term::Num(Value::Exact(r)) if r.den == 1 => {
                    let n = r.num;
                    // ∫x^n dx = x^(n+1)/(n+1), n != -1.
                    if n == -1 {
                        return Some(Term::Call("ln".to_owned(), vec![Term::Var(var.to_owned())]));
                    }
                    let new_exp = Term::Num(Value::Exact(Rat::from_int(n + 1)));
                    let denom = Term::Num(Value::from_int(n + 1));
                    Some(Term::Op(
                        OpKind::Div,
                        vec![Term::Op(OpKind::Pow, vec![base.clone(), new_exp]), denom],
                    ))
                }
                _ => None,
            }
        }
        Term::Call(name, args) if name == "exp" && args.len() == 1 => {
            // ∫exp(a*x) dx = exp(a*x)/a, when a is constant.
            let [arg] = args.as_slice() else { return None };
            if !mentions(arg, var) {
                return None; // exp(const) is constant, handled above
            }
            // Look for a*var inside exp.
            match arg {
                Term::Op(OpKind::Mul, factors) => {
                    let (const_part, var_part): (Vec<&Term>, Vec<&Term>) =
                        factors.iter().partition(|a| !mentions(a, var));
                    if var_part.len() != 1 {
                        return None;
                    }
                    let a =
                        const_part
                            .iter()
                            .map(|a| (*a).clone())
                            .fold(None, |acc, t| match acc {
                                None => Some(t),
                                Some(prev) => Some(Term::Op(OpKind::Mul, vec![prev, t])),
                            })?;
                    // ∫exp(a*x) dx = exp(a*x)/a
                    return Some(Term::Op(OpKind::Div, vec![arg.clone(), a]));
                }
                Term::Var(v) if v.as_str() == var => {
                    // ∫exp(x) dx = exp(x)
                    return Some(arg.clone());
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Solves `term = 0` for the constant symbol `name`, assuming `term` is
/// linear in `name`.  Samples at `name = 0` and `name = 1` to read off
/// `a*name + b = 0`, returning `-b/a`.
fn solve_for_constant(term: &Term, name: &str) -> Option<Rat> {
    let f = |at: i128| -> Option<Rat> {
        let t = substitute(term, name, &Term::Num(Value::Exact(Rat::from_int(at))));
        match collapse(&t) {
            Ok(Some(Value::Exact(r))) => Some(r),
            Ok(Some(Value::Float(f))) if f.fract() == 0.0 && f.is_finite() =>
            {
                #[allow(clippy::cast_possible_truncation)]
                Some(Rat::from_int(f as i128))
            }
            _ => None,
        }
    };
    let b = f(0)?;
    let a1 = f(1)?;
    let a = a1.sub(b)?;
    if a.num == 0 {
        return None;
    }
    b.neg()?.div(a)
}

// ---------------------------------------------------------------------------
// rsolve
// ---------------------------------------------------------------------------

/// `rsolve(rec, f)` — solves a linear recurrence with constant coefficients.
///
/// Handles first- and second-order recurrences of the form
/// `f(n) = a1*f(n-1) + a2*f(n-2) + c`, with initial conditions fixing the
/// constants, e.g. `rsolve({f(n)=f(n-1)+f(n-2), f(0)=0, f(1)=1}, f)` gives
/// Binet's formula. Roots are kept exact (including quadratic surds) whenever
/// they fit the algebraic representation; otherwise the call is left
/// unevaluated rather than returning an approximation.
fn rsolve(children: &[Term]) -> Option<Term> {
    let [system, target] = children else {
        return None;
    };
    let fname = match target {
        Term::Var(name) => name.clone(),
        Term::Call(name, args) if args.len() == 1 => name.clone(),
        _ => return None,
    };
    let equations = match system {
        Term::Call(name, args) if name == "set" => args
            .iter()
            .map(|equation| match equation {
                Term::Call(inner, pair) if inner == "eq" && pair.len() == 2 => {
                    Some((pair.first()?.clone(), pair.get(1)?.clone()))
                }
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?,
        Term::Call(name, pair) if name == "eq" && pair.len() == 2 => {
            vec![(pair.first()?.clone(), pair.get(1)?.clone())]
        }
        _ => return None,
    };

    let mut nvar = None;
    let mut recurrence = None;
    let mut initials = std::collections::BTreeMap::new();
    for (lhs, rhs) in equations {
        let Term::Call(lhs_name, lhs_args) = &lhs else {
            continue;
        };
        if lhs_name != &fname || lhs_args.len() != 1 {
            continue;
        }
        let argument = lhs_args.first()?;
        if let Term::Var(name) = argument {
            if recurrence.is_some() {
                return None;
            }
            nvar = Some(name.clone());
            recurrence = Some(rhs);
        } else if let Some(index) = exact_index(argument) {
            initials.insert(index, exact_rat(&rhs)?);
        } else {
            return None;
        }
    }
    let nvar = nvar?;
    let recurrence = recurrence?;
    let (coefficients, constant) = parse_recurrence_side(&recurrence, &fname, &nvar)?;
    match coefficients.as_slice() {
        [a1] => solve_first_order(*a1, constant, &initials, &nvar),
        [a1, a2] => solve_second_order(*a1, *a2, constant, &initials, &nvar),
        _ => None,
    }
}

/// One additive term of a recurrence's right-hand side.
enum RecurrenceTerm {
    Constant(Rat),
    /// `coefficient * f(n - lag)`, with `lag >= 1`.
    State(Rat, usize),
}

/// Reads `f(n) = a1*f(n-1) + ... + c` into `([a1, ..., ad], c)`.
fn parse_recurrence_side(rhs: &Term, fname: &str, nvar: &str) -> Option<(Vec<Rat>, Rat)> {
    let mut signed = Vec::new();
    collect_signed_terms(rhs, 1, &mut signed);

    let mut coefficients: Vec<Rat> = Vec::new();
    let mut constant = Rat::from_int(0);
    for (sign, term) in signed {
        match classify_recurrence_term(&term, fname, nvar)? {
            RecurrenceTerm::Constant(value) => {
                constant = constant.add(signed_rat(sign, value)?)?;
            }
            RecurrenceTerm::State(value, lag) => {
                if lag == 0 {
                    return None;
                }
                let index = lag.checked_sub(1)?;
                if coefficients.len() <= index {
                    coefficients.resize(index.checked_add(1)?, Rat::from_int(0));
                }
                let slot = coefficients.get_mut(index)?;
                *slot = slot.add(signed_rat(sign, value)?)?;
            }
        }
    }
    while coefficients.last().is_some_and(|value| value.num == 0) {
        coefficients.pop();
    }
    if coefficients.is_empty() {
        return None;
    }
    Some((coefficients, constant))
}

/// Flattens `Add`/`Sub`/`Neg` into `(sign, term)` pairs.
fn collect_signed_terms(term: &Term, sign: i128, out: &mut Vec<(i128, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                collect_signed_terms(arg, sign, out);
            }
        }
        Term::Op(OpKind::Sub, args) => {
            let mut iter = args.iter();
            if let Some(first) = iter.next() {
                collect_signed_terms(first, sign, out);
            }
            let opposite = sign.checked_neg().unwrap_or(sign);
            for rest in iter {
                collect_signed_terms(rest, opposite, out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            let opposite = sign.checked_neg().unwrap_or(sign);
            if let Some(inner) = args.first() {
                collect_signed_terms(inner, opposite, out);
            }
        }
        _ => out.push((sign, term.clone())),
    }
}

fn classify_recurrence_term(term: &Term, fname: &str, nvar: &str) -> Option<RecurrenceTerm> {
    if let Some(lag) = recurrence_lag(term, fname, nvar) {
        return Some(RecurrenceTerm::State(Rat::from_int(1), lag));
    }
    match term {
        Term::Op(OpKind::Mul, factors) => {
            let mut lag = None;
            let mut coefficient = Rat::from_int(1);
            for factor in factors {
                if let Some(index) = recurrence_lag(factor, fname, nvar) {
                    if lag.is_some() {
                        return None;
                    }
                    lag = Some(index);
                } else {
                    coefficient = coefficient.mul(exact_rat(factor)?)?;
                }
            }
            Some(RecurrenceTerm::State(coefficient, lag?))
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let lag = recurrence_lag(args.first()?, fname, nvar)?;
            let divisor = exact_rat(args.get(1)?)?;
            Some(RecurrenceTerm::State(Rat::from_int(1).div(divisor)?, lag))
        }
        _ => Some(RecurrenceTerm::Constant(exact_rat(term)?)),
    }
}

/// If `term` is `f(n)` or `f(n - k)`, returns `k`.
fn recurrence_lag(term: &Term, fname: &str, nvar: &str) -> Option<usize> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != fname || args.len() != 1 {
        return None;
    }
    match args.first()? {
        Term::Var(name) if name == nvar => Some(0),
        Term::Op(OpKind::Sub, parts) if parts.len() == 2 => {
            let Term::Var(name) = parts.first()? else {
                return None;
            };
            if name != nvar {
                return None;
            }
            let offset = exact_rat(parts.get(1)?)?;
            if offset.den == 1 && offset.num >= 0 {
                usize::try_from(offset.num).ok()
            } else {
                None
            }
        }
        Term::Op(OpKind::Add, parts) if parts.len() == 2 => {
            let Term::Var(name) = parts.first()? else {
                return None;
            };
            if name != nvar {
                return None;
            }
            let offset = exact_rat(parts.get(1)?)?;
            if offset.den == 1 && offset.num <= 0 {
                usize::try_from(offset.num.checked_neg()?).ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn signed_rat(sign: i128, value: Rat) -> Option<Rat> {
    if sign < 0 { value.neg() } else { Some(value) }
}

fn exact_rat(term: &Term) -> Option<Rat> {
    match collapse(term).ok().flatten()? {
        Value::Exact(value) => Some(value),
        _ => None,
    }
}

fn exact_index(term: &Term) -> Option<usize> {
    let value = exact_rat(term)?;
    if value.den == 1 && value.num >= 0 {
        usize::try_from(value.num).ok()
    } else {
        None
    }
}

fn solve_first_order(
    a1: Rat,
    constant: Rat,
    initials: &std::collections::BTreeMap<usize, Rat>,
    nvar: &str,
) -> Option<Term> {
    let (&index, &value) = initials.iter().next()?;
    if a1.num == 0 {
        return None;
    }
    if a1.num == 1 && a1.den == 1 {
        if constant.num == 0 {
            return Some(Term::Num(Value::Exact(value)));
        }
        let index = Rat::from_int(i128::try_from(index).ok()?);
        let intercept = value.sub(constant.mul(index)?)?;
        let linear = scale_exact_term(constant, Term::Var(nvar.to_owned()))?;
        return Some(add_terms(vec![Term::Num(Value::Exact(intercept)), linear]));
    }
    let particular = constant.div(Rat::from_int(1).sub(a1)?)?;
    let shifted = value.sub(particular)?;
    let power = a1.pow_int(i64::try_from(index).ok()?)?;
    let coefficient = shifted.div(power)?;
    let homogeneous = scale_exact_term(
        coefficient,
        rational_power_term(Algebraic::rational(a1), nvar),
    )?;
    Some(add_terms(vec![
        Term::Num(Value::Exact(particular)),
        homogeneous,
    ]))
}

fn solve_second_order(
    a1: Rat,
    a2: Rat,
    constant: Rat,
    initials: &std::collections::BTreeMap<usize, Rat>,
    nvar: &str,
) -> Option<Term> {
    let mut pairs = initials.iter();
    let (&first_index, &first_value) = pairs.next()?;
    let (&second_index, &second_value) = pairs.next()?;

    let sum = a1.add(a2)?;
    let particular = if constant.num == 0 {
        Rat::from_int(0)
    } else {
        let denominator = Rat::from_int(1).sub(sum)?;
        if denominator.num == 0 {
            return None;
        }
        constant.div(denominator)?
    };

    let discriminant = a1.mul(a1)?.add(Rat::from_int(4).mul(a2)?)?;
    if discriminant.num < 0 {
        return None;
    }
    let root_discriminant = Algebraic::sqrt_rational(discriminant)?;
    let two = Algebraic::rational(Rat::from_int(2));
    let center = Algebraic::rational(a1);
    let root1 = center.add(root_discriminant)?.div(two)?;
    let root2 = center.sub(root_discriminant)?.div(two)?;
    let repeated = discriminant.num == 0;

    let (a, b) = if repeated {
        let power1 = algebraic_pow(root1, first_index)?;
        let power2 = algebraic_pow(root1, second_index)?;
        (
            (power1, algebraic_mul_int(power1, first_index)?),
            (power2, algebraic_mul_int(power2, second_index)?),
        )
    } else {
        (
            (
                algebraic_pow(root1, first_index)?,
                algebraic_pow(root2, first_index)?,
            ),
            (
                algebraic_pow(root1, second_index)?,
                algebraic_pow(root2, second_index)?,
            ),
        )
    };

    let rhs1 = Algebraic::rational(first_value.sub(particular)?);
    let rhs2 = Algebraic::rational(second_value.sub(particular)?);
    let determinant = a.0.mul(b.1)?.sub(a.1.mul(b.0)?)?;
    if determinant.is_zero() {
        return None;
    }
    let c1 = rhs1.mul(b.1)?.sub(a.1.mul(rhs2)?)?.div(determinant)?;
    let c2 = a.0.mul(rhs2)?.sub(rhs1.mul(b.0)?)?.div(determinant)?;

    let basis1 = rational_power_term(root1, nvar);
    let basis2 = if repeated {
        Term::Op(
            OpKind::Mul,
            vec![Term::Var(nvar.to_owned()), rational_power_term(root1, nvar)],
        )
    } else {
        rational_power_term(root2, nvar)
    };

    let mut parts = Vec::new();
    if particular.num != 0 {
        parts.push(Term::Num(Value::Exact(particular)));
    }
    if let Some(term) = scale_algebraic_term(c1, basis1) {
        parts.push(term);
    }
    if let Some(term) = scale_algebraic_term(c2, basis2) {
        parts.push(term);
    }
    Some(add_terms(parts))
}

fn algebraic_pow(mut base: Algebraic, mut exponent: usize) -> Option<Algebraic> {
    let mut result = Algebraic::one();
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = result.mul(base)?;
        }
        exponent >>= 1;
        if exponent > 0 {
            base = base.mul(base)?;
        }
    }
    Some(result)
}

fn algebraic_mul_int(value: Algebraic, integer: usize) -> Option<Algebraic> {
    let integer = Algebraic::rational(Rat::from_int(i128::try_from(integer).ok()?));
    value.mul(integer)
}

/// `root^n`, collapsed to `1` when the root is one.
fn rational_power_term(root: Algebraic, nvar: &str) -> Term {
    if root.is_one() {
        return Term::Num(Value::algebraic(root));
    }
    Term::Op(
        OpKind::Pow,
        vec![
            Term::Num(Value::algebraic(root)),
            Term::Var(nvar.to_owned()),
        ],
    )
}

fn scale_exact_term(coefficient: Rat, term: Term) -> Option<Term> {
    scale_algebraic_term(Algebraic::rational(coefficient), term)
}

fn scale_algebraic_term(coefficient: Algebraic, term: Term) -> Option<Term> {
    if coefficient.is_zero() {
        return None;
    }
    if coefficient.is_one() {
        return Some(term);
    }
    if term == Term::Num(Value::from_int(1)) {
        return Some(Term::Num(Value::algebraic(coefficient)));
    }
    Some(Term::Op(
        OpKind::Mul,
        vec![Term::Num(Value::algebraic(coefficient)), term],
    ))
}

fn add_terms(parts: Vec<Term>) -> Term {
    match parts.len() {
        0 => Term::Num(Value::from_int(0)),
        1 => parts
            .into_iter()
            .next()
            .unwrap_or_else(|| Term::Num(Value::from_int(0))),
        _ => Term::Op(OpKind::Add, parts),
    }
}

// ---------------------------------------------------------------------------
// isolve
// ---------------------------------------------------------------------------

/// Maple's `NULL`: an empty expression sequence, which prints as no answer.
fn null_term() -> Term {
    Term::Call("exprseq".to_owned(), Vec::new())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IntRelation {
    Eq,
    Le,
    Lt,
    Ge,
    Gt,
}

/// An integer linear constraint `coeffs·vars <relation> rhs`. Strict bounds are
/// normalised to inclusive ones because every unknown is an integer.
#[derive(Clone)]
struct IntConstraint {
    coeffs: Vec<i128>,
    rhs: i128,
    relation: IntRelation,
}

/// `isolve(eqns [, vars])` — integer solutions of linear equations and simple
/// bounded inequalities. Unsupported nonlinear or infinite families return
/// `NULL`, matching Maple's "unable to find solutions" answer.
fn isolve(children: &[Term]) -> Option<Term> {
    if children.is_empty() || children.len() > 2 {
        return None;
    }
    let items = constraint_terms(&children[0])?;
    let parameters = parameter_names(children);

    let mut free: Vec<&str> = Vec::new();
    for item in &items {
        collect_vars(item, &mut free);
    }
    free.sort_unstable();
    free.dedup();
    if free.is_empty() {
        return None;
    }
    let vars: Vec<String> = free.iter().map(|name| (*name).to_owned()).collect();

    let constraints = match items
        .iter()
        .map(|item| integer_constraint(item, &vars))
        .collect::<Option<Vec<_>>>()
    {
        Some(constraints) => constraints,
        None => {
            return if items.iter().all(|item| relation_parts(item).is_some()) {
                Some(null_term())
            } else {
                None
            };
        }
    };
    let equalities: Vec<IntConstraint> = constraints
        .iter()
        .filter(|constraint| constraint.relation == IntRelation::Eq)
        .cloned()
        .collect();
    let has_inequalities = constraints
        .iter()
        .any(|constraint| constraint.relation != IntRelation::Eq);

    if has_inequalities {
        return solve_integer_inequalities(&vars, &constraints);
    }

    if vars.len() == 1 && equalities.len() == 1 {
        let constraint = &equalities[0];
        let coefficient = constraint.coeffs[0];
        if coefficient == 0 {
            return if constraint.rhs == 0 {
                Some(assignments_set(
                    &vars,
                    &[Term::Var(integer_parameter(0, &parameters))],
                ))
            } else {
                Some(null_term())
            };
        }
        return if constraint.rhs % coefficient == 0 {
            Some(assignments_set(
                &vars,
                &[integer_term(constraint.rhs / coefficient)],
            ))
        } else {
            Some(null_term())
        };
    }

    if vars.len() == 2 && equalities.len() == 1 {
        let constraint = &equalities[0];
        return solve_integer_equation(
            &vars[0],
            &vars[1],
            constraint.coeffs[0],
            constraint.coeffs[1],
            constraint.rhs,
            &parameters,
        );
    }

    let matrix: Vec<Vec<Rat>> = equalities
        .iter()
        .map(|constraint| {
            constraint
                .coeffs
                .iter()
                .map(|value| Rat::from_int(*value))
                .collect()
        })
        .collect();
    let right: Vec<Rat> = equalities
        .iter()
        .map(|constraint| Rat::from_int(constraint.rhs))
        .collect();
    let Some(reduced) = reduced_system(&matrix, &right, vars.len()) else {
        return Some(null_term());
    };
    let Some(solution) = unique_integer_solution(&reduced, vars.len()) else {
        return Some(null_term());
    };
    Some(assignments_set(
        &vars,
        &solution.iter().map(|value| integer_term(*value)).collect::<Vec<_>>(),
    ))
}

/// Accepts a single relation or a set/list of them, plus an optional set of
/// parameter names.
fn constraint_terms(term: &Term) -> Option<Vec<Term>> {
    match term {
        Term::Call(name, items) if name == "set" || name == "list" => {
            if items.is_empty() {
                return None;
            }
            for item in items {
                relation_parts(item)?;
            }
            Some(items.clone())
        }
        term if relation_parts(term).is_some() => Some(vec![term.clone()]),
        _ => None,
    }
}

fn relation_parts(term: &Term) -> Option<(&Term, &Term, IntRelation)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if args.len() != 2 {
        return None;
    }
    let relation = match name.as_str() {
        "eq" => IntRelation::Eq,
        "le" => IntRelation::Le,
        "lt" => IntRelation::Lt,
        "ge" => IntRelation::Ge,
        "gt" => IntRelation::Gt,
        _ => return None,
    };
    Some((&args[0], &args[1], relation))
}

fn parameter_names(children: &[Term]) -> Vec<String> {
    let Some(term) = children.get(1) else {
        return Vec::new();
    };
    let name = |term: &Term| match term {
        Term::Var(name) => Some(name.clone()),
        Term::Call(kind, args) if kind == "uneval" && args.len() == 1 => match &args[0] {
            Term::Var(name) => Some(name.clone()),
            _ => None,
        },
        _ => None,
    };
    match term {
        Term::Call(kind, items) if kind == "set" || kind == "list" => {
            items.iter().filter_map(name).collect()
        }
        term => name(term).into_iter().collect(),
    }
}

fn integer_parameter(index: usize, explicit: &[String]) -> String {
    explicit
        .get(index)
        .cloned()
        .unwrap_or_else(|| format!("_Z{}", index + 1))
}

fn integer_term(value: i128) -> Term {
    Term::Num(Value::from_int(value))
}

fn assignments_set(names: &[String], values: &[Term]) -> Term {
    Term::Call(
        "set".to_owned(),
        names
            .iter()
            .zip(values)
            .map(|(name, value)| {
                Term::Call(
                    "eq".to_owned(),
                    vec![Term::Var(name.clone()), value.clone()],
                )
            })
            .collect(),
    )
}

/// Samples `expression` to read it as `coeffs·vars + constant`, rejecting
/// nonlinear expressions by checking the reconstructed form at a grid of
/// integer points. The returned right-hand side is `-constant`, so the
/// expression vanishes exactly when `coeffs·vars == rhs`.
fn integer_linear_form(expression: &Term, vars: &[String]) -> Option<(Vec<i128>, i128)> {
    let references: Vec<&str> = vars.iter().map(String::as_str).collect();
    let evaluate = |point: &[i128]| -> Option<Rat> {
        let values: Vec<Rat> = point.iter().map(|value| Rat::from_int(*value)).collect();
        eval_at_all(expression, &references, &values)
    };

    let zero = vec![0i128; vars.len()];
    let constant = evaluate(&zero)?;
    let mut coefficients = Vec::with_capacity(vars.len());
    for index in 0..vars.len() {
        let mut point = zero.clone();
        point[index] = 1;
        coefficients.push(evaluate(&point)?.sub(constant)?);
    }

    let samples = if vars.len() <= 6 {
        4usize.pow(vars.len() as u32)
    } else {
        0
    };
    let grid = [-1i128, 0, 1, 2];
    for code in 0..samples {
        let mut rest = code;
        let mut point = Vec::with_capacity(vars.len());
        for _ in 0..vars.len() {
            point.push(grid[rest % 4]);
            rest /= 4;
        }
        let actual = evaluate(&point)?;
        let mut predicted = constant;
        for (coefficient, value) in coefficients.iter().zip(&point) {
            predicted = predicted.add(coefficient.mul(Rat::from_int(*value))?)?;
        }
        if actual != predicted {
            return None;
        }
    }

    let mut scale = constant.den;
    for coefficient in &coefficients {
        scale = lcm_i128(scale, coefficient.den)?;
    }
    let scaled = |value: Rat| Some(value.num.checked_mul(scale / value.den)?);
    let constant = scaled(constant)?;
    let coefficients = coefficients
        .into_iter()
        .map(scaled)
        .collect::<Option<Vec<_>>>()?;
    Some((coefficients, constant.checked_neg()?))
}

fn lcm_i128(left: i128, right: i128) -> Option<i128> {
    let divisor = Rat::gcd(left.unsigned_abs(), right.unsigned_abs()) as i128;
    left.checked_div(divisor)?.checked_mul(right)
}

fn integer_constraint(term: &Term, vars: &[String]) -> Option<IntConstraint> {
    let (lhs, rhs, relation) = relation_parts(term)?;
    let expression = Term::Op(OpKind::Sub, vec![lhs.clone(), rhs.clone()]);
    let (coeffs, rhs) = integer_linear_form(&expression, vars)?;
    let rhs = match relation {
        IntRelation::Lt => rhs.checked_sub(1)?,
        IntRelation::Gt => rhs.checked_add(1)?,
        _ => rhs,
    };
    Some(IntConstraint {
        coeffs,
        rhs,
        relation,
    })
}

/// Solves `a*x + b*y = c` over the integers. The particular solution is
/// normalised the way Maple presents it, and `_Z1` (or the supplied name)
/// generates the family.
fn solve_integer_equation(v1: &str, v2: &str, a1: i128, a2: i128, c: i128, names: &[String]) -> Option<Term> {
    let first = Term::Var(integer_parameter(0, names));
    let second = Term::Var(integer_parameter(1, names));
    if a1 == 0 && a2 == 0 {
        return if c == 0 {
            Some(assignments_set(
                &[v1.to_owned(), v2.to_owned()],
                &[first, second],
            ))
        } else {
            Some(null_term())
        };
    }
    if a1 == 0 {
        return if c % a2 == 0 {
            Some(assignments_set(
                &[v1.to_owned(), v2.to_owned()],
                &[first, integer_term(c / a2)],
            ))
        } else {
            Some(null_term())
        };
    }
    if a2 == 0 {
        return if c % a1 == 0 {
            Some(assignments_set(
                &[v1.to_owned(), v2.to_owned()],
                &[integer_term(c / a1), second],
            ))
        } else {
            Some(null_term())
        };
    }

    let (mut s, mut t) = extended_gcd(a1, a2)?;
    let mut gcd = a1.checked_mul(s)?.checked_add(a2.checked_mul(t)?)?;
    if gcd < 0 {
        s = s.checked_neg()?;
        t = t.checked_neg()?;
        gcd = gcd.checked_neg()?;
    }
    if gcd == 0 || c % gcd != 0 {
        return Some(null_term());
    }
    let factor = c / gcd;
    let mut x0 = s.checked_mul(factor)?;
    let mut y0 = t.checked_mul(factor)?;
    let mut step_x = a2 / gcd;
    let mut step_y = -(a1 / gcd);

    // Shift the parameter so the second variable is its least non-negative
    // residue, which is the representative Maple prints.
    let magnitude = step_y.unsigned_abs() as i128;
    let shift = if step_y > 0 {
        -(y0.div_euclid(magnitude))
    } else {
        y0.div_euclid(magnitude)
    };
    x0 = x0.checked_add(shift.checked_mul(step_x)?)?;
    y0 = y0.checked_add(shift.checked_mul(step_y)?)?;
    if step_y < 0 {
        step_x = step_x.checked_neg()?;
        step_y = step_y.checked_neg()?;
    }

    Some(assignments_set(
        &[v1.to_owned(), v2.to_owned()],
        &[
            parameter_expression(x0, step_x, &first),
            parameter_expression(y0, step_y, &first),
        ],
    ))
}

fn parameter_expression(base: i128, step: i128, parameter: &Term) -> Term {
    if step == 0 {
        return integer_term(base);
    }
    let offset = match step {
        1 => parameter.clone(),
        -1 => Term::Op(OpKind::Sub, vec![integer_term(0), parameter.clone()]),
        _ => Term::Op(
            OpKind::Mul,
            vec![integer_term(step), parameter.clone()],
        ),
    };
    if base == 0 {
        offset
    } else {
        Term::Op(OpKind::Add, vec![integer_term(base), offset])
    }
}

/// Row-reduced linear system over the rationals, with the pivot row recorded
/// for each column. Inconsistent systems return `None`.
struct ReducedSystem {
    rows: Vec<Vec<Rat>>,
    right: Vec<Rat>,
    pivots: Vec<Option<usize>>,
    rank: usize,
}

fn reduced_system(matrix: &[Vec<Rat>], right: &[Rat], width: usize) -> Option<ReducedSystem> {
    let mut rows: Vec<Vec<Rat>> = matrix
        .iter()
        .zip(right)
        .map(|(row, value)| {
            let mut row = row.clone();
            row.resize(width, Rat::from_int(0));
            row.push(*value);
            row
        })
        .collect();
    let mut pivots = vec![None; width];
    let mut rank = 0usize;
    for column in 0..width {
        let Some(pivot) = (rank..rows.len()).find(|row| rows[*row][column].num != 0) else {
            continue;
        };
        rows.swap(rank, pivot);
        let lead = rows[rank][column];
        for entry in &mut rows[rank] {
            *entry = entry.div(lead)?;
        }
        for row in 0..rows.len() {
            if row == rank || rows[row][column].num == 0 {
                continue;
            }
            let factor = rows[row][column];
            let pivot_row = rows[rank].clone();
            for (entry, value) in rows[row].iter_mut().zip(pivot_row) {
                *entry = entry.sub(factor.mul(value)?)?;
            }
        }
        pivots[column] = Some(rank);
        rank += 1;
    }
    for row in &rows {
        if row[..width].iter().all(|entry| entry.num == 0) && row[width].num != 0 {
            return None;
        }
    }
    let right = rows.iter().map(|row| row[width]).collect();
    Some(ReducedSystem {
        rows,
        right,
        pivots,
        rank,
    })
}

fn unique_integer_solution(system: &ReducedSystem, width: usize) -> Option<Vec<i128>> {
    if system.rank != width {
        return None;
    }
    (0..width)
        .map(|column| {
            let row = system.pivots[column]?;
            let value = system.rows[row][width];
            if value.den == 1 {
                Some(value.num)
            } else {
                None
            }
        })
        .collect()
}

fn floor_div(numerator: i128, denominator: i128) -> Option<i128> {
    let quotient = numerator.checked_div(denominator)?;
    let remainder = numerator.checked_rem(denominator)?;
    if remainder != 0 && ((remainder > 0) != (denominator > 0)) {
        quotient.checked_sub(1)
    } else {
        Some(quotient)
    }
}

fn ceil_div(numerator: i128, denominator: i128) -> Option<i128> {
    let quotient = numerator.checked_div(denominator)?;
    let remainder = numerator.checked_rem(denominator)?;
    if remainder != 0 && ((remainder > 0) == (denominator > 0)) {
        quotient.checked_add(1)
    } else {
        Some(quotient)
    }
}

/// Enumerates integer assignments for linearly bounded constraints. Equalities
/// are reduced first; unbounded variables are left as families, which this
/// command reports as `NULL` instead of guessing a finite answer.
fn solve_integer_inequalities(vars: &[String], constraints: &[IntConstraint]) -> Option<Term> {
    let equalities: Vec<IntConstraint> = constraints
        .iter()
        .filter(|constraint| constraint.relation == IntRelation::Eq)
        .cloned()
        .collect();
    let matrix: Vec<Vec<Rat>> = equalities
        .iter()
        .map(|constraint| {
            constraint
                .coeffs
                .iter()
                .map(|value| Rat::from_int(*value))
                .collect()
        })
        .collect();
    let right: Vec<Rat> = equalities
        .iter()
        .map(|constraint| Rat::from_int(constraint.rhs))
        .collect();
    let Some(reduced) = reduced_system(&matrix, &right, vars.len()) else {
        return Some(null_term());
    };
    let mut fixed: BTreeMap<String, i128> = BTreeMap::new();
    for (column, name) in vars.iter().enumerate() {
        let Some(row) = reduced.pivots[column] else {
            continue;
        };
        if (0..vars.len()).any(|other| other != column && reduced.rows[row][other].num != 0) {
            continue;
        }
        let value = reduced.right[row];
        if value.den != 1 {
            return Some(null_term());
        }
        fixed.insert(name.clone(), value.num);
    }

    let remaining: Vec<String> = vars
        .iter()
        .filter(|name| !fixed.contains_key(*name))
        .cloned()
        .collect();
    let mut bounds: BTreeMap<String, (Option<i128>, Option<i128>)> = BTreeMap::new();
    for name in &remaining {
        bounds.insert(name.clone(), (None, None));
    }

    for constraint in constraints {
        let mut rhs = constraint.rhs;
        let mut active: Vec<(String, i128)> = Vec::new();
        for (name, coefficient) in vars.iter().zip(&constraint.coeffs) {
            if *coefficient == 0 {
                continue;
            }
            if let Some(value) = fixed.get(name) {
                rhs = rhs.checked_sub(coefficient.checked_mul(*value)?)?;
            } else {
                active.push((name.clone(), *coefficient));
            }
        }
        if constraint.relation != IntRelation::Eq {
            if active.len() > 1 {
                return Some(null_term());
            }
            if active.is_empty() {
                let holds = match constraint.relation {
                    IntRelation::Ge | IntRelation::Gt => 0 >= rhs,
                    _ => 0 <= rhs,
                };
                if !holds {
                    return Some(null_term());
                }
                continue;
            }
        }

        let (name, coefficient, limit) = match constraint.relation {
            IntRelation::Eq => {
                if active.len() != 1 {
                    if active.is_empty() && rhs != 0 {
                        return Some(null_term());
                    }
                    continue;
                }
                let (name, coefficient) = active.remove(0);
                if rhs % coefficient != 0 {
                    return Some(null_term());
                }
                let value = rhs / coefficient;
                let entry = bounds.get_mut(&name)?;
                entry.0 = Some(value);
                entry.1 = Some(value);
                continue;
            }
            IntRelation::Le => {
                let (name, coefficient) = active[0].clone();
                (name, coefficient, rhs)
            }
            IntRelation::Lt => {
                let (name, coefficient) = active[0].clone();
                (name, coefficient, rhs)
            }
            IntRelation::Ge => {
                let (name, coefficient) = active[0].clone();
                (name, coefficient, rhs.checked_neg()?)
            }
            IntRelation::Gt => {
                let (name, coefficient) = active[0].clone();
                (name, coefficient, rhs.checked_neg()?)
            }
        };
        let coefficient = if matches!(constraint.relation, IntRelation::Ge | IntRelation::Gt) {
            coefficient.checked_neg()?
        } else {
            coefficient
        };
        let entry = bounds.get_mut(&name)?;
        if coefficient > 0 {
            let upper = floor_div(limit, coefficient)?;
            entry.1 = Some(entry.1.map_or(upper, |old| old.min(upper)));
        } else if coefficient < 0 {
            let lower = ceil_div(limit, coefficient)?;
            entry.0 = Some(entry.0.map_or(lower, |old| old.max(lower)));
        }
    }

    let mut combinations = 1u128;
    for name in &remaining {
        let (lower, upper) = *bounds.get(name)?;
        let (Some(lower), Some(upper)) = (lower, upper) else {
            return Some(null_term());
        };
        if lower > upper {
            return Some(null_term());
        }
        let count = (upper as i128)
            .checked_sub(lower)?
            .checked_add(1)?
            .unsigned_abs();
        combinations = combinations.checked_mul(count)?;
        if combinations > 100_000 {
            return Some(null_term());
        }
    }

    let mut current = fixed;
    let mut solutions = Vec::new();
    enumerate_bounded(0, &remaining, &bounds, &mut current, vars, constraints, &mut solutions)?;
    if solutions.is_empty() {
        return Some(null_term());
    }
    if solutions.len() == 1 {
        return Some(assignments_set(
            vars,
            &solutions[0]
                .iter()
                .map(|value| integer_term(*value))
                .collect::<Vec<_>>(),
        ));
    }
    Some(Term::Call(
        "set".to_owned(),
        solutions
            .iter()
            .map(|values| {
                assignments_set(
                    vars,
                    &values
                        .iter()
                        .map(|value| integer_term(*value))
                        .collect::<Vec<_>>(),
                )
            })
            .collect(),
    ))
}

fn enumerate_bounded(
    index: usize,
    names: &[String],
    bounds: &BTreeMap<String, (Option<i128>, Option<i128>)>,
    current: &mut BTreeMap<String, i128>,
    vars: &[String],
    constraints: &[IntConstraint],
    solutions: &mut Vec<Vec<i128>>,
) -> Option<()> {
    if index == names.len() {
        if constraints.iter().all(|constraint| constraint_holds(constraint, vars, current)) {
            let values = vars
                .iter()
                .map(|name| current.get(name).copied())
                .collect::<Option<Vec<_>>>()?;
            if !solutions.contains(&values) {
                solutions.push(values);
            }
        }
        return Some(());
    }
    let (Some(lower), Some(upper)) = *bounds.get(&names[index])? else {
        return None;
    };
    let mut value = lower;
    while value <= upper {
        current.insert(names[index].clone(), value);
        enumerate_bounded(index + 1, names, bounds, current, vars, constraints, solutions)?;
        value = value.checked_add(1)?;
    }
    current.remove(&names[index]);
    Some(())
}

fn constraint_holds(
    constraint: &IntConstraint,
    vars: &[String],
    values: &BTreeMap<String, i128>,
) -> bool {
    let mut total = 0i128;
    for (name, coefficient) in vars.iter().zip(&constraint.coeffs) {
        if let Some(value) = values.get(name) {
            total += coefficient * value;
        }
    }
    match constraint.relation {
        IntRelation::Eq => total == constraint.rhs,
        IntRelation::Ge | IntRelation::Gt => total >= constraint.rhs,
        _ => total <= constraint.rhs,
    }
}

/// Collects all free variable names from `term`.
fn collect_vars<'a>(term: &'a Term, out: &mut Vec<&'a str>) {
    match term {
        Term::Var(name) => out.push(name.as_str()),
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                collect_vars(arg, out);
            }
        }
        _ => {}
    }
}

/// Extended Euclidean algorithm: returns `(s, t)` with `s*a + t*b = gcd(a, b)`.
pub(crate) fn extended_gcd(a: i128, b: i128) -> Option<(i128, i128)> {
    if a == 0 && b == 0 {
        return None;
    }
    let mut old_r = a;
    let mut r = b;
    let mut old_s = 1i128;
    let mut s = 0i128;
    let mut old_t = 0i128;
    let mut t = 1i128;
    while r != 0 {
        let q = old_r / r;
        let tmp = old_r - q * r;
        old_r = r;
        r = tmp;
        let tmp = old_s - q * s;
        old_s = s;
        s = tmp;
        let tmp = old_t - q * t;
        old_t = t;
        t = tmp;
    }
    Some((old_s, old_t))
}

// ---------------------------------------------------------------------------
// msolve
// ---------------------------------------------------------------------------

/// `msolve(eq, m)` — solutions of `a*x = b (mod m)`.  Returns the least
/// non-negative residue `x0` and the full family `x = x0 + k*(m/g)` where
/// `g = gcd(a, m)`.  Uses `_K` as the integer parameter.
fn msolve(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let m = match &children[1] {
        Term::Num(Value::Exact(r)) if r.den == 1 => r.num,
        _ => return None,
    };
    if m <= 0 {
        return None;
    }

    let (lhs, rhs) = match &children[0] {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => (&args[0], &args[1]),
        _ => return None,
    };

    // Collect variables: expect exactly one.
    let mut vars: Vec<&str> = Vec::new();
    collect_vars(lhs, &mut vars);
    collect_vars(rhs, &mut vars);
    vars.sort();
    vars.dedup();
    if vars.len() != 1 {
        return None;
    }
    let var = vars[0];

    // a*var = b (mod m): read a and b as rationals (den must be 1).
    let f = |at: i128| -> Option<i128> {
        let mut t = Term::Op(OpKind::Sub, vec![lhs.clone(), rhs.clone()]);
        t = substitute(&t, var, &Term::Num(Value::Exact(Rat::from_int(at))));
        match collapse(&t) {
            Ok(Some(Value::Exact(r))) if r.den == 1 => Some(r.num),
            _ => None,
        }
    };
    let c0 = f(0)?;
    let c1 = f(1)?;
    let a = c1 - c0;
    // a*var + c0 = 0 (mod m)  →  a*var = -c0 (mod m)
    let b = (-c0).rem_euclid(m as i128);
    let a_mod = a.rem_euclid(m as i128);

    if a_mod == 0 {
        return if b == 0 {
            // Every residue is a solution.
            Some(Term::Call(
                "set".to_owned(),
                vec![Term::Call(
                    "eq".to_owned(),
                    vec![
                        Term::Var(var.to_string()),
                        Term::Op(
                            OpKind::Add,
                            vec![Term::Var("_K".to_owned()), Term::Num(Value::from_int(0))],
                        ),
                    ],
                )],
            ))
        } else {
            None
        };
    }

    let g = crate::symbolic::builtins::integer_gcd(a_mod.unsigned_abs(), m as u128) as i128;
    if b % g != 0 {
        return None;
    }
    // Reduce: (a/g)*x = b/g (mod m/g), where a/g is invertible mod m/g.
    let a_red = a_mod / g;
    let b_red = (b / g).rem_euclid(m as i128 / g);
    let m_red = m as i128 / g;
    let inv = mod_inverse(a_red, m_red)?;
    let x0 = (inv * b_red).rem_euclid(m_red);

    // General solution: x = x0 + k*(m/g) (mod m).
    let step = Term::Num(Value::from_int(m_red));
    let k = Term::Var("_K".to_owned());
    let x_sol = Term::Op(
        OpKind::Add,
        vec![
            Term::Num(Value::from_int(x0)),
            Term::Op(OpKind::Mul, vec![step, k]),
        ],
    );
    Some(Term::Call(
        "set".to_owned(),
        vec![Term::Call(
            "eq".to_owned(),
            vec![Term::Var(var.to_string()), x_sol],
        )],
    ))
}

/// Modular inverse of `a` modulo `m` (requires gcd(a, m) = 1).
fn mod_inverse(a: i128, m: i128) -> Option<i128> {
    let (s, _) = extended_gcd(a, m)?;
    Some(s.rem_euclid(m))
}

// ---------------------------------------------------------------------------
// diff (extended for higher-order via $)
// ---------------------------------------------------------------------------

/// `diff(f, x)` — first derivative.  `diff(f, x$n)` — nth derivative.
/// `diff(f, x, y)` — mixed partial.
fn diff_command(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    let mut current = children[0].clone();
    for argument in &children[1..] {
        match argument {
            Term::Var(name) => {
                current = diff::derivative(&current, name)?;
            }
            Term::Call(name, args) if name == "$" && args.len() == 2 => {
                // `x$n` means differentiate n times with respect to x.
                let Term::Var(var_name) = &args[0] else {
                    return None;
                };
                let Term::Num(Value::Exact(n)) = &args[1] else {
                    return None;
                };
                if n.den != 1 || n.num < 0 {
                    return None;
                }
                let n = n.num as usize;
                for _ in 0..n {
                    current = diff::derivative(&current, var_name)?;
                }
            }
            _ => return None,
        }
    }
    Some(current)
}

// ---------------------------------------------------------------------------
// fdiff — numerical derivatives
// ---------------------------------------------------------------------------

/// A numeric constant, kept exact when possible so `workprec` can be compared
/// with `1` without going through a float.
fn fdiff_number(term: &Term) -> Option<Term> {
    match term {
        Term::Num(Value::Exact(r)) if r.den > 0 => Some(term.clone()),
        Term::Num(Value::Float(n)) if n.is_finite() && *n > 1.0 => Some(term.clone()),
        _ => None,
    }
}

fn number_greater_than_one(term: &Term) -> Option<bool> {
    match term {
        Term::Num(Value::Exact(r)) => Some(r.den > 0 && r.num > r.den),
        Term::Num(Value::Float(n)) => Some(n.is_finite() && *n > 1.0),
        _ => None,
    }
}

/// Removes the optional `workprec = n` option from an `fdiff` argument list.
/// The help page also accepts the long spelling `workingprecision`.
fn split_fdiff_workprec(children: &[Term]) -> Result<(Vec<Term>, Term), Term> {
    let mut args = Vec::new();
    let mut workprec = Term::Num(Value::from_int(1));
    let mut seen = false;
    for child in children {
        if let Some((name, value)) = as_equation(child)
            && (name == "workprec" || name == "workingprecision")
        {
            let Some(value) = fdiff_number(value) else {
                return Err(error_term(
                    "fdiff: workprec must be a numerical constant greater than 1",
                ));
            };
            if number_greater_than_one(&value) != Some(true) {
                return Err(error_term(
                    "fdiff: workprec must be a numerical constant greater than 1",
                ));
            }
            if seen {
                return Err(error_term("fdiff: workprec may only be given once"));
            }
            workprec = value;
            seen = true;
        } else {
            args.push(child.clone());
        }
    }
    Ok((args, workprec))
}

fn as_list(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, items) if name == "list" => Some(items),
        _ => None,
    }
}

fn exact_positive_integer(term: &Term) -> Option<usize> {
    match term {
        Term::Num(Value::Exact(r)) if r.den == 1 && r.num > 0 => usize::try_from(r.num).ok(),
        _ => None,
    }
}

/// Reads the differentiation variables of `diff` and `fdiff`. A repeated
/// variable means a repeated derivative; `x$2` is accepted as well.
fn diff_variables(terms: &[Term]) -> Option<Vec<String>> {
    let mut variables = Vec::new();
    for term in terms {
        match term {
            Term::Var(name) => variables.push(name.clone()),
            Term::Call(name, args) if name == "$" && args.len() == 2 => {
                let Term::Var(variable) = &args[0] else {
                    return None;
                };
                let count = exact_positive_integer(&args[1]).unwrap_or(0);
                if count == 0 {
                    return None;
                }
                for _ in 0..count {
                    variables.push(variable.clone());
                }
            }
            _ => return None,
        }
    }
    (!variables.is_empty()).then_some(variables)
}

fn diff_bindings(terms: &[Term]) -> Option<Vec<(String, Term)>> {
    let mut bindings = Vec::new();
    for term in terms {
        if let Some(items) = as_list(term) {
            for item in items {
                let (name, value) = as_equation(item)?;
                bindings.push((name.to_owned(), value.clone()));
            }
        } else {
            let (name, value) = as_equation(term)?;
            bindings.push((name.to_owned(), value.clone()));
        }
    }
    (!bindings.is_empty()).then_some(bindings)
}

fn synthetic_variable(index: usize) -> String {
    format!("_fdiffarg{index}")
}

/// Free variables in the order they first appear. Positional procedure forms
/// use this order to map argument positions onto the variables of an assigned
/// expression, e.g. `x, a, n` in the logistic-map example.
fn free_variables_in_order(term: &Term) -> Vec<String> {
    fn walk(term: &Term, names: &mut Vec<String>) {
        match term {
            Term::Var(name) => {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
            Term::Op(_, args) | Term::Call(_, args) => {
                for arg in args {
                    walk(arg, names);
                }
            }
            _ => {}
        }
    }
    let mut names = Vec::new();
    walk(term, &mut names);
    names
}

/// The stable internal form consumed by the arbitrary-precision evaluator.
/// The last argument keeps the user's spelling for unevaluated printing.
fn canonical_fdiff(
    expression: Term,
    variables: Vec<String>,
    bindings: Vec<(String, Term)>,
    workprec: Term,
    original: &[Term],
) -> Term {
    let variable_terms = variables.into_iter().map(Term::Var).collect();
    let binding_terms = bindings
        .into_iter()
        .map(|(name, value)| {
            Term::Call("eq".to_owned(), vec![Term::Var(name), value])
        })
        .collect();
    Term::Call(
        "__fdiff".to_owned(),
        vec![
            expression,
            Term::Call("list".to_owned(), variable_terms),
            Term::Call("list".to_owned(), binding_terms),
            workprec,
            Term::Call("list".to_owned(), original.to_vec()),
        ],
    )
}

/// Builds the canonical form from `eval(diff(...), bindings)` and its inert
/// `Eval`/`Diff` spelling. Maple rewrites these to `fdiff` before `evalf`.
fn fdiff_from_diff(args: &[Term], bindings: &[Term]) -> Option<Term> {
    let (expression, variables) = args.split_first()?;
    let variables = diff_variables(variables)?;
    let bindings = diff_bindings(bindings)?;
    let mut original = vec![Term::Call("diff".to_owned(), args.to_vec())];
    original.extend(bindings.iter().map(|(name, value)| {
        Term::Call(
            "eq".to_owned(),
            vec![Term::Var(name.clone()), value.clone()],
        )
    }));
    Some(canonical_fdiff(
        expression.clone(),
        variables,
        bindings,
        Term::Num(Value::from_int(1)),
        &original,
    ))
}

/// Parses one of the documented `fdiff` calling sequences.
fn fdiff_command(children: &[Term]) -> Option<Term> {
    let (args, workprec) = match split_fdiff_workprec(children) {
        Ok(parts) => parts,
        Err(error) => return Some(error),
    };
    canonical_fdiff_from_args(&args, &workprec, children)
}

fn canonical_fdiff_from_args(args: &[Term], workprec: &Term, original: &[Term]) -> Option<Term> {
    let expression = args.first()?.clone();
    let specs = &args[1..];
    if specs.is_empty() {
        return None;
    }

    let (expression, variables, bindings) = if specs.len() == 1 {
        if let Some((name, value)) = as_equation(&specs[0]) {
            (
                expression,
                vec![name.to_owned()],
                vec![(name.to_owned(), value.clone())],
            )
        } else if let Some(items) = as_list(&specs[0]) {
            let bindings = diff_bindings(items)?;
            let variables = bindings.iter().map(|(name, _)| name.clone()).collect();
            (expression, variables, bindings)
        } else {
            // `fdiff(g, a)` — a one-argument procedure and its evaluation point.
            positional_fdiff(&expression, &[1], std::slice::from_ref(&specs[0]))?
        }
    } else if is_numeric_spec(&specs[0]) {
        let indices = numeric_indices(&specs[0])?;
        let values = match specs.get(1).and_then(as_list) {
            Some(values) => values.to_vec(),
            None => specs[1..].to_vec(),
        };
        positional_fdiff(&expression, &indices, &values)?
    } else if let Some(variable_terms) = as_list(&specs[0]) {
        let variables = diff_variables(variable_terms)?;
        let point_terms = as_list(specs.get(1)?)?;
        let bindings = if point_terms.iter().all(|term| as_equation(term).is_some()) {
            diff_bindings(point_terms)?
        } else if point_terms.len() == variables.len() {
            variables
                .iter()
                .zip(point_terms)
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect()
        } else {
            return None;
        };
        (expression, variables, bindings)
    } else {
        let split = specs
            .iter()
            .position(|term| as_equation(term).is_some())
            .unwrap_or(specs.len());
        if split == 0 || split == specs.len() {
            return None;
        }
        let variables = diff_variables(&specs[..split])?;
        let bindings = diff_bindings(&specs[split..])?;
        (expression, variables, bindings)
    };

    Some(canonical_fdiff(
        expression,
        variables,
        bindings,
        workprec.clone(),
        original,
    ))
}

fn is_numeric_spec(term: &Term) -> bool {
    match term {
        Term::Num(_) => true,
        Term::Call(name, items) if name == "list" => {
            !items.is_empty() && items.iter().all(|item| matches!(item, Term::Num(_)))
        }
        _ => false,
    }
}

fn numeric_indices(term: &Term) -> Option<Vec<usize>> {
    match term {
        Term::Num(_) => Some(vec![exact_positive_integer(term)?]),
        Term::Call(name, items) if name == "list" => {
            items.iter().map(exact_positive_integer).collect()
        }
        _ => None,
    }
}

fn positional_fdiff(
    expression: &Term,
    indices: &[usize],
    values: &[Term],
) -> Option<(Term, Vec<String>, Vec<(String, Term)>)> {
    if indices.iter().any(|index| *index == 0 || *index > values.len()) {
        return None;
    }
    // A bare name is a procedure/operator: give it one dummy argument per
    // supplied point, as in `fdiff(BesselJ, [1], [1/3, 1/2])`.
    let mut expression = match expression {
        Term::Var(name) => Term::Call(
            name.clone(),
            (1..=values.len())
                .map(|index| Term::Var(synthetic_variable(index)))
                .collect(),
        ),
        other => other.clone(),
    };
    for (position, name) in free_variables_in_order(&expression).into_iter().enumerate() {
        let replacement = Term::Var(synthetic_variable(position + 1));
        expression = substitute(&expression, &name, &replacement);
    }
    let variables = indices
        .iter()
        .map(|index| synthetic_variable(*index))
        .collect();
    let bindings = values
        .iter()
        .enumerate()
        .map(|(position, value)| (synthetic_variable(position + 1), value.clone()))
        .collect();
    Some((expression, variables, bindings))
}

/// Lower a chained call such as `D[1,2](F)(a,b)`.
///
/// The parser inserts `__apply` when a call is immediately applied again. An
/// indexed `D` becomes a numerical derivative at the supplied arguments; any
/// other chained call is ordinary multiplication (`(1+2)(3+4)`).
fn apply_command(children: &[Term]) -> Option<Term> {
    let (operator, points) = children.split_first()?;
    // `'f'(x)` is a call whose name was protected from resolution by unevaluation
    // quotes. Maple uses it to reach `evalf/f` instead of the ordinary `f`.
    if let Term::Call(quote, args) = operator
        && quote == "uneval"
        && let [Term::Var(name)] = args.as_slice()
        && !points.is_empty()
    {
        // Resolve here, while lowering: a hook that was installed in the
        // session must be reached even when the quoted call is nested inside an
        // `evalf` or another procedure body. Without a hook, keep the quoted
        // call marked so the printer can show `'f'(x)`.
        return crate::symbolic::userproc::quoted_call(name, points).or_else(|| {
            let mut quoted = vec![Term::Var(name.clone())];
            quoted.extend(points.iter().cloned());
            Some(Term::Call("__quoted_call".to_owned(), quoted))
        });
    }
    if let Some(term) = applied_known_function(operator, points) {
        return Some(term);
    }
    if let Term::Call(name, dargs) = operator
        && name == "D"
        && dargs.len() >= 2
    {
        let (function, indices) = dargs.split_last()?;
        let indices = indices
            .iter()
            .map(exact_positive_integer)
            .collect::<Option<Vec<_>>>()?;
        let count = points.len();
        if indices.iter().any(|index| *index == 0 || *index > count) {
            return None;
        }
        // With symbolic points, differentiate the applied expression directly
        // so `D[1](sin)(x)` becomes `cos(x)` instead of an inert `fdiff`.
        if points.iter().any(|point| !is_numeric_point(point))
            && let Some(term) = symbolic_derivative_application(function, &indices, points)
        {
            return Some(term);
        }
        let arguments = (1..=count)
            .map(|index| Term::Var(synthetic_variable(index)))
            .collect();
        let expression = match function {
            Term::Var(name) => Term::Call(name.clone(), arguments),
            Term::Call(name, existing) => {
                let mut args = existing.clone();
                args.extend(arguments);
                Term::Call(name.clone(), args)
            }
            _ => return None,
        };
        let variables = indices
            .iter()
            .map(|index| synthetic_variable(*index))
            .collect();
        let bindings = (1..=count)
            .map(|index| {
                (
                    synthetic_variable(index),
                    points[index - 1].clone(),
                )
            })
            .collect();
        let mut original = vec![operator.clone()];
        original.extend(points.iter().cloned());
        return Some(canonical_fdiff(
            expression,
            variables,
            bindings,
            Term::Num(Value::from_int(1)),
            &original,
        ));
    }
    if points.is_empty() {
        return Some(operator.clone());
    }
    let mut factors = vec![operator.clone()];
    factors.extend(points.iter().cloned());
    Some(Term::Op(OpKind::Mul, factors))
}

/// Applies a bare known function name to arguments, as in `D(sin)(x)` or
/// `(cos)(x)`. Unknown names keep the ordinary product fallback.
fn applied_known_function(operator: &Term, points: &[Term]) -> Option<Term> {
    if points.is_empty() {
        return None;
    }
    let known = |name: &str| {
        matches!(
            name,
            "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "sinh" | "cosh" | "tanh"
                | "exp" | "ln" | "log" | "sqrt" | "abs" | "arcsin" | "arccos" | "arctan"
        )
    };
    match operator {
        Term::Var(name) if known(name) => Some(Term::Call(name.clone(), points.to_vec())),
        Term::Op(OpKind::Neg, args)
            if matches!(args.as_slice(), [Term::Var(name)] if known(name)) =>
        {
            let Term::Var(name) = &args[0] else {
                return None;
            };
            Some(Term::Op(
                OpKind::Neg,
                vec![Term::Call(name.clone(), points.to_vec())],
            ))
        }
        _ => None,
    }
}

/// Whether a point is a plain number or constant rather than a free symbol.
fn is_numeric_point(term: &Term) -> bool {
    matches!(term, Term::Num(_) | Term::Const(_))
}

/// Differentiates `function` at symbolic points, e.g. `D[1](sin)(x)`.
fn symbolic_derivative_application(
    function: &Term,
    indices: &[usize],
    points: &[Term],
) -> Option<Term> {
    let synthetic = |index: usize| Term::Var(synthetic_variable(index));
    let arguments = (1..=points.len()).map(synthetic).collect::<Vec<_>>();
    let mut expression = match function {
        Term::Var(name) => Term::Call(name.clone(), arguments),
        Term::Call(name, existing) => {
            let mut args = existing.clone();
            args.extend(arguments);
            Term::Call(name.clone(), args)
        }
        _ => return None,
    };
    for index in indices {
        let variable = synthetic_variable(*index);
        expression = diff::derivative(&expression, &variable)?;
    }
    for (position, point) in points.iter().enumerate() {
        expression = substitute(&expression, &synthetic_variable(position + 1), point);
    }
    Some(identity::simplify(&expression))
}

/// Resolves `'f'(args)` to the user's `evalf/f` subroutine when one exists.
/// Without a hook the marked call survives so the printer can show the quotes.
fn quoted_call_command(children: &[Term]) -> Option<Term> {
    let (Term::Var(name), args) = children.split_first()? else {
        return None;
    };
    crate::symbolic::userproc::quoted_call(name, args)
}

// ---------------------------------------------------------------------------
// int (extended for definite integrals)
// ---------------------------------------------------------------------------

/// `int(f, x)` — indefinite integral.  `int(f, x=a..b)` — definite integral.
/// `int` / `Int` — definite and indefinite integration.
///
/// Calling sequences (matching Maple):
///   int(expression, x)                    indefinite
///   Int(expression, x)                    inert indefinite
///   int(expression, x=a..b)               definite
///   Int(expression, x=a..b)               inert definite
///   int(expression, [x, y])               multiple
///   int(expression, x=a..b, opt)          definite with options
///   int(expression, [x=a..b, y=c..d], opt) multiple definite with options
///   Int(expression, x=a..b, opt)          inert definite with options
pub fn int_command(children: &[Term]) -> Option<Term> {
    match children.len() {
        2 => {
            let binding = &children[1];
            let Term::Call(name, args) = binding else {
                return int::int(children);
            };
            if name == "eq" && args.len() == 2 {
                let Term::Var(variable) = &args[0] else {
                    return int::int(children);
                };
                let (lo_val, hi_val) = match &args[1] {
                    Term::Call(op, range_args) if op == ".." && range_args.len() == 2 => {
                        let lo_val = value_of(&range_args[0])?;
                        let hi_val = value_of(&range_args[1])?;
                        (lo_val, hi_val)
                    }
                    _ => return int::int(children),
                };
                let expr = &children[0];
                // Compute the antiderivative F(x), then F(b) - F(a).
                let antideriv = int::int(&[expr.clone(), Term::Var(variable.to_owned())])?;
                let f_hi = substitute(&antideriv, variable, &Term::Num(hi_val));
                let f_lo = substitute(&antideriv, variable, &Term::Num(lo_val));
                let v_hi = value_of(&f_hi)?;
                let v_lo = value_of(&f_lo)?;
                return Some(Term::Num(v_hi.sub(v_lo)));
            }
            return int::int(children);
        }
        // int(expression, x=a..b, opt) — definite with options (options ignored)
        3 => {
            let binding = &children[1];
            let Term::Call(name, args) = binding else {
                return None;
            };
            if name == "eq" && args.len() == 2 {
                let Term::Var(variable) = &args[0] else {
                    return None;
                };
                let (lo_val, hi_val) = match &args[1] {
                    Term::Call(op, range_args) if op == ".." && range_args.len() == 2 => {
                        let lo_val = value_of(&range_args[0])?;
                        let hi_val = value_of(&range_args[1])?;
                        (lo_val, hi_val)
                    }
                    _ => return None,
                };
                let expr = &children[0];
                let antideriv = int::int(&[expr.clone(), Term::Var(variable.to_owned())])?;
                let f_hi = substitute(&antideriv, variable, &Term::Num(hi_val));
                let f_lo = substitute(&antideriv, variable, &Term::Num(lo_val));
                let v_hi = value_of(&f_hi)?;
                let v_lo = value_of(&f_lo)?;
                return Some(Term::Num(v_hi.sub(v_lo)));
            }
            None
        }
        // int(expression, [x, y]) — multiple integration
        // int(expression, [x=a..b, y=c..d, ...], opt) — multiple definite
        _ => {
            let expr = &children[0];
            let bindings = &children[1..];
            let mut result = expr.clone();
            for binding in bindings {
                match binding {
                    Term::Call(name, args) if name == "eq" && args.len() == 2 => {
                        let Term::Var(variable) = &args[0] else {
                            return None;
                        };
                        let (lo_val, hi_val) = match &args[1] {
                            Term::Call(op, range_args) if op == ".." && range_args.len() == 2 => {
                                let lo_val = value_of(&range_args[0])?;
                                let hi_val = value_of(&range_args[1])?;
                                (lo_val, hi_val)
                            }
                            _ => return None,
                        };
                        let antideriv =
                            int::int(&[result.clone(), Term::Var(variable.to_owned())])?;
                        let f_hi = substitute(&antideriv, variable, &Term::Num(hi_val));
                        let f_lo = substitute(&antideriv, variable, &Term::Num(lo_val));
                        let v_hi = value_of(&f_hi)?;
                        let v_lo = value_of(&f_lo)?;
                        result = Term::Num(v_hi.sub(v_lo));
                    }
                    Term::Call(name, vars) if name == "list" => {
                        // Multiple indefinite: integrate over each variable
                        for var_term in vars {
                            let Term::Var(variable) = var_term else {
                                return None;
                            };
                            result = int::int(&[result.clone(), Term::Var(variable.to_owned())])?;
                        }
                    }
                    _ => return None,
                }
            }
            Some(result)
        }
    }
}

// ---------------------------------------------------------------------------
// limit (extended for directional limits)
// ---------------------------------------------------------------------------

/// `limit(f, x=a)` — two-sided limit.
/// `limit(f, x=a, right)` — right-hand limit.
/// `limit(f, x=a, left)` — left-hand limit.
fn limit(children: &[Term]) -> Option<Term> {
    match children {
        [f, binding] => {
            let (name, point) = as_equation(binding)?;
            Some(limit_of(f, name, point))
        }
        [f, binding, Term::Var(direction)] => {
            let (name, point) = as_equation(binding)?;
            let side = match direction.as_str() {
                "right" => LimitSide::Right,
                "left" => LimitSide::Left,
                _ => return None,
            };
            Some(limit_of_one_sided(f, name, point, side))
        }
        _ => None,
    }
}

enum LimitSide {
    Left,
    Right,
}

/// One-sided limit: probe from only the specified side.
fn limit_of_one_sided(f: &Term, var: &str, point: &Term, side: LimitSide) -> Term {
    // Try direct substitution first.
    if let Some(value) = value_of(&substitute(f, var, point))
        && value.to_f64().is_finite()
    {
        return Term::Num(value);
    }

    match point_value(point) {
        Some(at) if at.is_finite() => {
            let samples: Vec<f64> = match side {
                LimitSide::Right => EPSILONS
                    .iter()
                    .filter_map(|eps| eval_at(f, var, at + eps))
                    .collect(),
                LimitSide::Left => EPSILONS
                    .iter()
                    .filter_map(|eps| eval_at(f, var, at - eps))
                    .collect(),
            };
            match analyze(&samples) {
                Side::Finite(value) => snap(value),
                Side::Infinite(sign) => infinity(sign),
                Side::Missing => undefined(),
            }
        }
        Some(at) => {
            // Limit at infinity with a direction doesn't change much.
            let positive = at.is_sign_positive();
            let outward: Vec<f64> = MAGNITUDES
                .iter()
                .map(|magnitude| if positive { *magnitude } else { -*magnitude })
                .filter_map(|step| eval_at(f, var, step))
                .collect();
            match analyze(&outward) {
                Side::Finite(value) => snap(value),
                Side::Infinite(sign) => infinity(sign),
                Side::Missing => undefined(),
            }
        }
        None => undefined(),
    }
}

// ---------------------------------------------------------------------------
// series / taylor
// ---------------------------------------------------------------------------

/// `series(f, x=a, n)` — Taylor series expansion of `f` around `x=a` to order
/// `n-1`: Σ f^(k)(a)/k! * (x-a)^k for k = 0..n-1.
fn series_command(children: &[Term]) -> Option<Term> {
    let (f, var, point, order) = parse_series_args(children)?;
    let mut sum = Term::Num(Value::from_int(0));
    let mut current = f.clone();
    let mut factorial_i128: i128 = 1;
    let mut power = Term::Num(Value::from_int(1)); // (x-a)^0
    let var_term = Term::Var(var.to_owned());
    let point_is_zero = matches!(point, Term::Num(Value::Exact(n)) if n.num == 0)
        || matches!(point, Term::Num(Value::Float(f)) if *f == 0.0);
    // When the expansion point is 0, (x-0) should just be x.
    let delta = if point_is_zero {
        var_term.clone()
    } else {
        Term::Op(OpKind::Sub, vec![var_term.clone(), point.clone()])
    };
    for k in 0..order {
        if k > 0 {
            // current = f^(k)(x)
            current = diff::derivative(&current, &var)?;
            factorial_i128 *= k as i128;
            // power = (x-a)^k
            power = Term::Op(OpKind::Mul, vec![power, delta.clone()]);
        }
        // term = f^(k)(a) / k! * (x-a)^k
        let f_at_a = identity::simplify(&substitute(&current, &var, point));
        // Try exact evaluation; if f^(k)(a) is transcendental (e.g. sin(1)),
        // keep it symbolic rather than converting to a float.  When k! = 1
        // there is nothing to divide, so skip the division node entirely.
        let coeff = if factorial_i128 == 1 {
            match collapse(&f_at_a) {
                Ok(Some(Value::Exact(r))) => Term::Num(Value::Exact(r)),
                Ok(Some(Value::Float(f))) if f == 0.0 => Term::Num(Value::from_int(0)),
                Ok(Some(Value::Float(f))) if f.fract() == 0.0 =>
                {
                    #[allow(clippy::cast_possible_truncation)]
                    Term::Num(Value::from_int(f as i128))
                }
                _ => f_at_a,
            }
        } else {
            match collapse(&f_at_a) {
                Ok(Some(Value::Exact(r))) => match r.div(Rat::from_int(factorial_i128)) {
                    Some(c) => Term::Num(Value::Exact(c)),
                    None => Term::Op(
                        OpKind::Div,
                        vec![
                            Term::Num(Value::Exact(r)),
                            Term::Num(Value::from_int(factorial_i128)),
                        ],
                    ),
                },
                Ok(Some(Value::Float(f))) if f == 0.0 => Term::Num(Value::from_int(0)),
                Ok(Some(Value::Float(f))) if f.fract() == 0.0 => {
                    #[allow(clippy::cast_possible_truncation)]
                    let n = f as i128;
                    let exact_n = Value::Exact(Rat::from_int(n));
                    let exact_fact = Value::Exact(Rat::from_int(factorial_i128));
                    Term::Num(exact_n.div(exact_fact))
                }
                _ => Term::Op(
                    OpKind::Div,
                    vec![f_at_a, Term::Num(Value::from_int(factorial_i128))],
                ),
            }
        };
        // If the coefficient is negative, pull the minus sign out as a
        // subtraction so the output reads `(x-1)^2 - sin(1)/2*(x-1)^2`
        // instead of `(x-1)^2*-sin(1)/2`.
        let coeff_is_negative = match &coeff {
            Term::Op(OpKind::Neg, _) => true,
            Term::Op(OpKind::Div, args) => match args.as_slice() {
                [num, _] => matches!(num, Term::Op(OpKind::Neg, _)),
                _ => false,
            },
            Term::Num(Value::Exact(r)) => r.num < 0,
            Term::Num(Value::Float(f)) => *f < 0.0,
            _ => false,
        };
        let abs_coeff = if coeff_is_negative {
            match &coeff {
                Term::Op(OpKind::Neg, arg) => match arg.as_slice() {
                    [inner] => inner.clone(),
                    _ => coeff.clone(),
                },
                Term::Op(OpKind::Div, args) => match args.as_slice() {
                    [num, den] => match num {
                        Term::Op(OpKind::Neg, inner) => match inner.as_slice() {
                            [inn] => Term::Op(OpKind::Div, vec![inn.clone(), den.clone()]),
                            _ => coeff.clone(),
                        },
                        _ => coeff.clone(),
                    },
                    _ => coeff.clone(),
                },
                Term::Num(Value::Exact(r)) => Term::Num(Value::Exact(Rat {
                    num: -r.num,
                    den: r.den,
                })),
                Term::Num(Value::Float(f)) => Term::Num(Value::from_f64(-(*f))),
                _ => coeff.clone(),
            }
        } else {
            coeff.clone()
        };
        let term = Term::Op(OpKind::Mul, vec![abs_coeff, power.clone()]);
        if coeff_is_negative {
            sum = Term::Op(OpKind::Sub, vec![sum, term]);
        } else {
            sum = Term::Op(OpKind::Add, vec![sum, term]);
        }
    }
    Some(sum)
}

/// `taylor(f, x=a, n)` — same as `series` (Taylor is the standard series).
fn taylor_command(children: &[Term]) -> Option<Term> {
    series_command(children)
}

/// Parse `series(f, x=a, n)` or `taylor(f, x=a, n)` arguments.
fn parse_series_args(children: &[Term]) -> Option<(&Term, &str, &Term, usize)> {
    if children.len() != 3 {
        return None;
    }
    let f = &children[0];
    let (var, point) = match &children[1] {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            let Term::Var(v) = &args[0] else {
                return None;
            };
            (v.as_str(), &args[1])
        }
        _ => return None,
    };
    let Term::Num(Value::Exact(n)) = &children[2] else {
        return None;
    };
    if n.den != 1 || n.num < 1 {
        return None;
    }
    Some((f, var, point, n.num as usize))
}

/// `mtaylor(f, [x=a, y=b, ...], n)` — multivariate Taylor expansion (basic).
///
/// Expands sequentially in the listed variables up to total/order bound `n-1`.
fn mtaylor_command(children: &[Term]) -> Option<Term> {
    if children.len() != 3 {
        return None;
    }
    let mut expr = children[0].clone();
    let vars = match &children[1] {
        Term::Call(name, items) if name == "list" => items.as_slice(),
        _ => return None,
    };
    let Term::Num(Value::Exact(n)) = &children[2] else {
        return None;
    };
    if n.den != 1 || n.num < 1 {
        return None;
    }
    let order = n.num as usize;
    for item in vars {
        let (var, point) = match item {
            Term::Call(name, args) if name == "eq" && args.len() == 2 => {
                let Term::Var(v) = &args[0] else { return None; };
                (v.as_str(), &args[1])
            }
            Term::Var(v) => (v.as_str(), &Term::Num(Value::from_int(0))),
            _ => return None,
        };
        expr = series_expand_one(&expr, var, point, order)?;
        expr = identity::simplify(&expr);
    }
    Some(expr)
}

fn series_expand_one(f: &Term, var: &str, point: &Term, order: usize) -> Option<Term> {
    let mut sum = Term::Num(Value::from_int(0));
    let mut current = f.clone();
    let mut factorial_i128: i128 = 1;
    let mut power = Term::Num(Value::from_int(1));
    let var_term = Term::Var(var.to_owned());
    let point_is_zero = matches!(point, Term::Num(Value::Exact(n)) if n.num == 0)
        || matches!(point, Term::Num(Value::Float(v)) if *v == 0.0);
    let delta = if point_is_zero {
        var_term.clone()
    } else {
        Term::Op(OpKind::Sub, vec![var_term.clone(), point.clone()])
    };
    for k in 0..order {
        if k > 0 {
            current = diff::derivative(&current, var)?;
            factorial_i128 *= k as i128;
            power = Term::Op(OpKind::Mul, vec![power, delta.clone()]);
        }
        let f_at_a = identity::simplify(&substitute(&current, var, point));
        let coeff = if factorial_i128 == 1 {
            f_at_a
        } else {
            match collapse(&f_at_a) {
                Ok(Some(Value::Exact(r))) => match r.div(Rat::from_int(factorial_i128)) {
                    Some(c) => Term::Num(Value::Exact(c)),
                    None => Term::Op(OpKind::Div, vec![Term::Num(Value::Exact(r)), Term::Num(Value::from_int(factorial_i128))]),
                },
                _ => Term::Op(OpKind::Div, vec![f_at_a, Term::Num(Value::from_int(factorial_i128))]),
            }
        };
        let term = if k == 0 { coeff } else { Term::Op(OpKind::Mul, vec![coeff, power.clone()]) };
        sum = Term::Op(OpKind::Add, vec![sum, term]);
    }
    Some(sum)
}

/// `FunctionAdvisor(...)` — basic inert/helpful stub.
fn function_advisor_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return Some(Term::Var("FunctionAdvisor: use FunctionAdvisor(topic, name) (partial stub)".to_owned()));
    }
    // Return unevaluated-like descriptive term.
    Some(Term::Call("FunctionAdvisor".to_owned(), children.to_vec()))
}

/// `hypergeom([a...],[b...],z)` numeric evaluation (real, series) when possible.
fn hypergeom_command(children: &[Term]) -> Option<Term> {
    if children.len() != 3 {
        return None;
    }
    let a = list_of_f64(&children[0])?;
    let b = list_of_f64(&children[1])?;
    let z = eval_to_f64(&children[2])?;
    Some(Term::Num(Value::from_f64(crate::symbolic::special_fn::hypergeom(&a, &b, z))))
}

fn list_of_f64(term: &Term) -> Option<Vec<f64>> {
    let Term::Call(name, items) = term else { return None; };
    if name != "list" {
        return None;
    }
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        out.push(eval_to_f64(it)?);
    }
    Some(out)
}

fn eval_to_f64(term: &Term) -> Option<f64> {
    match collapse(term).ok()? {
        Some(v) => Some(v.to_f64()),
        None => None,
    }
}

// ---------------------------------------------------------------------------
// sum / product
// ---------------------------------------------------------------------------

/// `sum(f, i=m..n)` — symbolic summation.
/// Handles simple polynomial sums with numeric or symbolic bounds.
fn sum_command(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let f = &children[0];
    let binding = &children[1];
    let Term::Call(name, args) = binding else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let Term::Var(variable) = &args[0] else {
        return None;
    };
    let (lo, hi) = match &args[1] {
        Term::Call(op, range_args) if op == ".." && range_args.len() == 2 => {
            (&range_args[0], &range_args[1])
        }
        _ => return None,
    };

    // Build symbolic terms for bounds, whether numeric or symbolic.
    let lo_term = match lo {
        Term::Num(Value::Exact(n)) if n.den == 1 => Term::Num(Value::from_int(n.num)),
        _ => lo.clone(),
    };
    let hi_term = match hi {
        Term::Num(Value::Exact(n)) if n.den == 1 => Term::Num(Value::from_int(n.num)),
        _ => hi.clone(),
    };

    // Helper: sum from 1 to N of var^p
    let sum_1_to_n = |p: i128, n_term: &Term| -> Option<Term> {
        match p {
            1 => sum_formula_linear_symbolic(n_term),
            2 => sum_formula_square_symbolic(n_term),
            3 => sum_formula_cube_symbolic(n_term),
            _ => None,
        }
    };

    // Simple cases: sum of powers of i from lo to hi.
    if is_power_of_var(f, variable) {
        let p = power_of_var(f, variable)?;
        let sum_hi = sum_1_to_n(p, &hi_term)?;
        // When lo == 1, sum(i^p, i=1..hi) already gives the full answer;
        // no need to subtract sum(i^p, i=1..lo-1) = sum(i^p, i=1..0).
        let lo_is_one = matches!(lo, Term::Num(Value::Exact(n)) if n.num == 1 && n.den == 1);
        if lo_is_one {
            return Some(sum_hi);
        }
        // sum(i^p, i=lo..hi) = sum(i^p, i=1..hi) - sum(i^p, i=1..lo-1)
        let lo_minus_1 = Term::Op(
            OpKind::Sub,
            vec![lo_term.clone(), Term::Num(Value::from_int(1))],
        );
        let sum_lo_minus_1 = sum_1_to_n(p, &lo_minus_1)?;
        return Some(Term::Op(OpKind::Sub, vec![sum_hi, sum_lo_minus_1]));
    }

    // sum of a constant c from lo to hi = c * (hi - lo + 1)
    if !diff::mentions(f, variable) {
        // When both bounds are numeric, precompute the count.
        let count = match (lo, hi) {
            (Term::Num(Value::Exact(l)), Term::Num(Value::Exact(h)))
                if l.den == 1 && h.den == 1 =>
            {
                Term::Num(Value::from_int(h.num - l.num + 1))
            }
            _ => Term::Op(
                OpKind::Add,
                vec![
                    Term::Op(OpKind::Sub, vec![hi_term.clone(), lo_term.clone()]),
                    Term::Num(Value::from_int(1)),
                ],
            ),
        };
        return Some(Term::Op(OpKind::Mul, vec![f.clone(), count]));
    }

    None
}

/// `product(f, k)`, `product(f, k=m..n)`, `product(f, k=alpha)`, or
/// `product(f, k=expr)` — symbolic product.
fn product_command(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let f = &children[0];
    let binding = &children[1];

    // Indefinite product: `product(f, k)` where the binding is a bare variable.
    if let Term::Var(variable) = binding {
        return product_indefinite(f, variable);
    }

    // Definite product: `product(f, k = bound)`.
    let Term::Call(name, args) = binding else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let Term::Var(variable) = &args[0] else {
        return None;
    };
    let bound = &args[1];

    // Range product: `product(f, k=m..n)`.
    if let Term::Call(op, range_args) = bound
        && op == ".."
        && range_args.len() == 2
    {
        let lo = &range_args[0];
        let hi = &range_args[1];
        return product_definite_range(f, variable, lo, hi);
    }

    // Product over the roots of a polynomial: `product(f, k=alpha)` where
    // `alpha` is a `RootOf`. Maple multiplies `f` over every root of the
    // defining polynomial; that needs a resultant, so it stays unevaluated
    // here rather than guessing.
    if let Term::Call(root_name, _) = bound
        && root_name == "RootOf"
    {
        return None;
    }

    // Expression bound: `product(f, k=expr)` substitutes `expr` for `k` in `f`.
    Some(substitute(f, variable, bound))
}

/// Indefinite product: a `g` with `g(k+1)/g(k) = f(k)`.
fn product_indefinite(f: &Term, variable: &str) -> Option<Term> {
    // product(k, k) = GAMMA(k)
    if is_power_of_var(f, variable) {
        let p = power_of_var(f, variable)?;
        let gamma_k = Term::Call("GAMMA".to_owned(), vec![Term::Var(variable.to_owned())]);
        return Some(if p == 1 {
            gamma_k
        } else {
            Term::Op(OpKind::Pow, vec![gamma_k, Term::Num(Value::from_int(p))])
        });
    }

    // product(c, k) = c^k for a constant `c`.
    if !diff::mentions(f, variable) {
        return Some(Term::Op(
            OpKind::Pow,
            vec![f.clone(), Term::Var(variable.to_owned())],
        ));
    }

    // product(a*k + b, k) = a^k * GAMMA(k + b/a).
    if let Some((a, b)) = extract_linear_coeffs(f, variable) {
        let k_var = Term::Var(variable.to_owned());
        let b_over_a = b.div(a)?;
        let gamma_k = Term::Call(
            "GAMMA".to_owned(),
            vec![Term::Op(
                OpKind::Add,
                vec![k_var, Term::Num(Value::Exact(b_over_a))],
            )],
        );
        // When a == 1 the a^k factor is 1 and can be dropped.
        if a == Rat::from_int(1) {
            return Some(gamma_k);
        }
        let a_pow_k = Term::Op(OpKind::Pow, vec![Term::Num(Value::Exact(a)), Term::Var(variable.to_owned())]);
        return Some(Term::Op(OpKind::Mul, vec![a_pow_k, gamma_k]));
    }

    None
}

/// Definite product over a range `k = lo..hi`.
fn product_definite_range(f: &Term, variable: &str, lo: &Term, hi: &Term) -> Option<Term> {
    // Numeric bounds: evaluate directly when the range is small.
    if let (Some(m), Some(n)) = (integer_value(lo), integer_value(hi)) {
        if m == n + 1 {
            return Some(Term::Num(Value::from_int(1)));
        }
        if m > n + 1 {
            // product(f, k=m..n) = 1/product(f, k=n+1..m-1)
            let recip = product_definite_range(
                f,
                variable,
                &Term::Num(Value::from_int(n + 1)),
                &Term::Num(Value::from_int(m - 1)),
            )?;
            return Some(Term::Op(
                OpKind::Div,
                vec![Term::Num(Value::from_int(1)), recip],
            ));
        }
        if n - m < 100 {
            return Some(product_numeric_range(f, variable, m, n));
        }
    }

    // product(k, k=0..n) = 0 (the first factor is 0).
    if matches!(lo, Term::Num(Value::Exact(n)) if n.num == 0 && n.den == 1)
        && is_power_of_var(f, variable)
    {
        return Some(Term::Num(Value::from_int(0)));
    }

    // product(k, k=1..n) = n!
    if is_power_of_var(f, variable) {
        let p = power_of_var(f, variable)?;
        if p == 1 {
            if matches!(lo, Term::Num(Value::Exact(n)) if n.num == 1 && n.den == 1) {
                return Some(Term::Call("factorial".to_owned(), vec![hi.clone()]));
            }
            // product(k, k=m..n) = GAMMA(n+1) / GAMMA(m)
            let gamma_num = Term::Call(
                "GAMMA".to_owned(),
                vec![Term::Op(OpKind::Add, vec![hi.clone(), Term::Num(Value::from_int(1))])],
            );
            let gamma_den = Term::Call("GAMMA".to_owned(), vec![lo.clone()]);
            return Some(Term::Op(OpKind::Div, vec![gamma_num, gamma_den]));
        }
        // product(k^p, k=m..n) = (product(k, k=m..n))^p
        let base = product_definite_range(&Term::Var(variable.to_owned()), variable, lo, hi)?;
        return Some(Term::Op(
            OpKind::Pow,
            vec![base, Term::Num(Value::from_int(p))],
        ));
    }

    // product(c, k=m..n) = c^(n-m+1)
    if !diff::mentions(f, variable) {
        let count = Term::Op(
            OpKind::Add,
            vec![
                Term::Op(OpKind::Sub, vec![hi.clone(), lo.clone()]),
                Term::Num(Value::from_int(1)),
            ],
        );
        return Some(Term::Op(OpKind::Pow, vec![f.clone(), count]));
    }

    // product(a*k + b, k=m..n) = a^(n+1-m) * GAMMA(n+1+b/a) / GAMMA(m+b/a)
    if let Some((a, b)) = extract_linear_coeffs(f, variable) {
        let b_over_a = b.div(a)?;
        // When a == 1 and b is an integer, use factorial for a cleaner answer:
        // product(k+b, k=m..n) = (n+b)! / (m+b-1)!
        if a == Rat::from_int(1) && b.den == 1 {
            let b_int = b.num;
            let hi_plus_b = Term::Op(OpKind::Add, vec![hi.clone(), Term::Num(Value::from_int(b_int))]);
            let m_plus_b_minus_1 = Term::Op(OpKind::Add, vec![
                Term::Op(OpKind::Sub, vec![lo.clone(), Term::Num(Value::from_int(1))]),
                Term::Num(Value::from_int(b_int)),
            ]);
            let hi_fact = Term::Call("factorial".to_owned(), vec![hi_plus_b]);
            let lo_fact = Term::Call("factorial".to_owned(), vec![m_plus_b_minus_1]);
            return Some(Term::Op(OpKind::Div, vec![hi_fact, lo_fact]));
        }
        let gamma_num = Term::Call(
            "GAMMA".to_owned(),
            vec![Term::Op(
                OpKind::Add,
                vec![
                    hi.clone(),
                    Term::Num(Value::Exact(b_over_a.add(Rat::from_int(1))?)),
                ],
            )],
        );
        let gamma_den = Term::Call(
            "GAMMA".to_owned(),
            vec![Term::Op(OpKind::Add, vec![lo.clone(), Term::Num(Value::Exact(b_over_a))])],
        );
        let ratio = Term::Op(OpKind::Div, vec![gamma_num, gamma_den]);
        // When a == 1 the a^(n+1-m) factor is 1 and can be dropped.
        if a == Rat::from_int(1) {
            return Some(ratio);
        }
        let count = Term::Op(
            OpKind::Add,
            vec![
                Term::Op(OpKind::Sub, vec![hi.clone(), lo.clone()]),
                Term::Num(Value::from_int(1)),
            ],
        );
        let a_pow = Term::Op(OpKind::Pow, vec![Term::Num(Value::Exact(a)), count]);
        return Some(Term::Op(OpKind::Mul, vec![a_pow, ratio]));
    }

    None
}

/// Extract the coefficients `a`, `b` of `a*k + b` in `f`.
fn extract_linear_coeffs(f: &Term, variable: &str) -> Option<(Rat, Rat)> {
    match f {
        Term::Op(OpKind::Add, args) => {
            let mut a = Rat::from_int(0);
            let mut b = Rat::from_int(0);
            for arg in args {
                let (pa, pb) = extract_linear_coeffs(arg, variable)?;
                a = a.add(pa)?;
                b = b.add(pb)?;
            }
            Some((a, b))
        }
        Term::Op(OpKind::Sub, args) if args.len() == 2 => {
            let (pa, pb) = extract_linear_coeffs(&args[0], variable)?;
            let (na, nb) = extract_linear_coeffs(&args[1], variable)?;
            Some((pa.sub(na)?, pb.sub(nb)?))
        }
        Term::Op(OpKind::Mul, args) if args.len() == 2 => {
            // c * variable
            if let (Term::Num(Value::Exact(c)), Term::Var(v)) = (&args[0], &args[1]) {
                if v == variable && c.den == 1 {
                    return Some((Rat::new(c.num, 1)?, Rat::from_int(0)));
                }
            }
            if let (Term::Var(v), Term::Num(Value::Exact(c))) = (&args[0], &args[1]) {
                if v == variable && c.den == 1 {
                    return Some((Rat::new(c.num, 1)?, Rat::from_int(0)));
                }
            }
            // c * (a*k + b)
            if let Term::Num(Value::Exact(c)) = &args[0] {
                let (pa, pb) = extract_linear_coeffs(&args[1], variable)?;
                let ca = Rat::new(c.num, c.den)?.mul(pa)?;
                let cb = Rat::new(c.num, c.den)?.mul(pb)?;
                return Some((ca, cb));
            }
            None
        }
        Term::Num(Value::Exact(c)) => Some((Rat::from_int(0), Rat::new(c.num, c.den)?)),
        Term::Var(v) if v == variable => Some((Rat::from_int(1), Rat::from_int(0))),
        _ => None,
    }
}

/// Evaluate `product(f, k=m..n)` by direct multiplication for a small range.
fn product_numeric_range(f: &Term, variable: &str, m: i128, n: i128) -> Term {
    let mut result = Term::Num(Value::from_int(1));
    for k in m..=n {
        let k_term = Term::Num(Value::from_int(k));
        let substituted = substitute(f, variable, &k_term);
        result = Term::Op(OpKind::Mul, vec![result, substituted]);
    }
    identity::simplify(&result)
}

/// `mul(f, k=m..n)` — explicit product of a finite sequence.
///
/// Unlike `product`, which computes a closed-form formula, `mul` always
/// multiplies the values out: `mul(x+k, k=0..2)` is `x*(x+1)*(x+2)`.
fn mul_command(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let f = &children[0];
    let binding = &children[1];
    let Term::Call(name, args) = binding else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let Term::Var(variable) = &args[0] else {
        return None;
    };
    let Term::Call(op, range_args) = &args[1] else {
        return None;
    };
    if op != ".." || range_args.len() != 2 {
        return None;
    }
    let lo = integer_value(&range_args[0])?;
    let hi = integer_value(&range_args[1])?;
    if lo > hi {
        // mul(f, k=m..n) with m > n is the empty product = 1.
        return Some(Term::Num(Value::from_int(1)));
    }
    if hi - lo > 1000 {
        // Too many factors to expand explicitly.
        return None;
    }
    let mut result = Term::Num(Value::from_int(1));
    for k in lo..=hi {
        let k_term = Term::Num(Value::from_int(k));
        let substituted = substitute(f, variable, &k_term);
        result = Term::Op(OpKind::Mul, vec![result, substituted]);
    }
    Some(result)
}

/// `Power` — inert form of a power (display only, does not compute).
fn power_inert(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    Some(Term::Call("Power".to_owned(), children.to_vec()))
}

/// Simplifies Maple's higher-derivative notation for `abs` and `signum`.
///
/// `abs(2, x)` is the derivative of `signum(x)`, which Maple prints as
/// `signum(1, x)`; every higher `signum(n, x)` is the same as `signum(1, x)`.
/// The remaining rounding forms are left for the built-ins, which evaluate
/// them at numeric discontinuities and print them unevaluated otherwise.
fn derivative_form_command(name: &str, children: &[Term]) -> Option<Term> {
    let [order, argument] = children else {
        return None;
    };
    let Value::Exact(rational) = collapse(order).ok().flatten()? else {
        return None;
    };
    if rational.den != 1 || rational.num < 1 {
        return None;
    }
    let simplified = match name {
        "abs" if rational.num > 1 => Some(("signum", rational.num - 1)),
        "sign" | "sgn" | "signum" if rational.num > 1 => Some(("signum", 1)),
        _ => None,
    }?;
    Some(Term::Call(
        simplified.0.to_owned(),
        vec![Term::Num(Value::from_int(simplified.1)), argument.clone()],
    ))
}

/// Maple's `sign` is the sign of a polynomial's leading coefficient, with
/// `sign(0) = 1`. The signum aliases keep their own `-1/0/1` rules.
fn sign_command(children: &[Term]) -> Option<Term> {
    if let Some(term) = derivative_form_command("sign", children) {
        return Some(term);
    }
    let (polynomial, rest) = children.split_first()?;
    // Complex numeric values stay with the signum implementation rather than
    // being read as polynomials with numeric coefficients.
    if mentions_imaginary_unit(polynomial) {
        return None;
    }

    let (variables, target): (&[Term], Option<String>) = match rest {
        [] => (&[], None),
        [_, ..] => {
            let (last, before) = rest.split_last()?;
            if matches!(last, Term::Call(name, _) if name == "uneval") {
                (before, assignment_name(last))
            } else {
                (rest, None)
            }
        }
    };
    let mut arguments = vec![polynomial.clone()];
    if variables.is_empty() && target.is_some() {
        let free = free_variables(polynomial)
            .into_iter()
            .map(Term::Var)
            .collect::<Vec<_>>();
        if !free.is_empty() {
            arguments.push(Term::Call("list".to_owned(), free));
        }
    } else if !variables.is_empty() {
        arguments.push(Term::Call("list".to_owned(), variables.to_vec()));
    }
    if let Some(name) = target {
        arguments.push(Term::Call(
            "uneval".to_owned(),
            vec![Term::Var(name)],
        ));
    }

    let coefficient = extremal_coefficient(&arguments, true)?;
    let value = collapse(&coefficient).ok().flatten()?;
    if value.is_complex() {
        return None;
    }
    let number = value.to_f64();
    if number.is_nan() {
        return None;
    }
    // Maple treats a zero leading coefficient as a positive sign, which is
    // why `sign(0)` answers `1` even though `signum(0)` answers `0`.
    Some(Term::Num(Value::from_int(if number < 0.0 { -1 } else { 1 })))
}

fn mentions_imaginary_unit(term: &Term) -> bool {
    match term {
        Term::Const(name) => *name == "I",
        Term::Var(name) => name == "I",
        Term::Op(_, args) | Term::Call(_, args) => args.iter().any(mentions_imaginary_unit),
        _ => false,
    }
}

/// `frac(pi)` is Maple's exact `pi-3` rather than a decimal. The other named
/// constants follow the same rule when their integer part is known; the
/// numeric built-ins still handle ordinary floats and rationals.
fn rounding_constant_command(name: &str, children: &[Term]) -> Option<Term> {
    if name != "frac" {
        return None;
    }
    let [Term::Const(constant)] = children else {
        return None;
    };
    let integer = match *constant {
        "pi" => 3,
        "tau" => 6,
        "e" => 2,
        "phi" => 1,
        _ => return None,
    };
    // The held marker keeps the display layer from collapsing `pi-3` back to
    // the decimal approximation the built-ins would give.
    Some(Term::Call(
        crate::symbolic::simplify_options::HOLD.to_owned(),
        vec![Term::Op(
            OpKind::Sub,
            vec![
                Term::Const(*constant),
                Term::Num(Value::from_int(integer)),
            ],
        )],
    ))
}

/// `Power(a, n) mod m` (and `modp1`): the inert power meets an integer
/// modulus. The base is read as a multivariate polynomial with rational
/// coefficients, raised to the exact power, and reduced mod `m`.
///
/// A plain polynomial reduces coefficient-wise too — Maple's `3*x^2+1 mod 2`
/// answers `x^2+1`. Anything that is not an exact polynomial stays untouched
/// for the display layer or the numeric `floor_mod` fallback.
fn mod_command(children: &[Term], symmetric: bool) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let [argument, modulus] = children else {
        return None;
    };
    let value = collapse(modulus).ok().flatten()?;
    let Value::Exact(rational) = value else {
        return None;
    };
    if rational.den != 1 {
        return None;
    }
    let modulus = rational.num;
    if modulus < 2 {
        return None;
    }

    // `Berlekamp(a, x[, K]) mod p` is a finite-field factorization, not a
    // coefficient-wise reduction.
    if let Term::Call(name, args) = argument
        && name == "Berlekamp"
    {
        return crate::symbolic::berlekamp::command(args, modulus);
    }

    // `Factors(a[, K]) mod p` is a finite-field factorization, not a
    // coefficient-wise reduction. `Factor` is the inert form of the same call
    // and prints as the product of the factors instead of the nested list.
    if let Term::Call(name, args) = argument
        && name == "Factors"
    {
        return crate::symbolic::factors::mod_command(args, modulus);
    }
    if let Term::Call(name, args) = argument
        && name == "Factor"
    {
        return factor_mod_command(args, modulus);
    }

    // `Normal(e) mod p` reduces a rational expression over the field, which
    // includes inverting an algebraic number presented by a `RootOf`.
    if let Term::Call(name, args) = argument
        && name == "Normal"
    {
        return normal_mod_command(args, modulus, symmetric);
    }

    // `Expand(e) mod p` expands first, then reduces each coefficient.
    if let Term::Call(name, args) = argument
        && name == "Expand"
        && let [expression] = args.as_slice()
    {
        let expanded = crate::symbolic::expand::expand(expression);
        // `expand` returns a marker that pins the printed form; reduction has
        // to read the sum it carries, not the marker itself.
        let content = crate::symbolic::expand::expanded(&expanded).unwrap_or(&expanded);
        let poly = crate::symbolic::poly::SparsePoly::from_term(content)?.reduce_mod(modulus)?;
        let poly = if symmetric {
            poly.symmetric_mod(modulus)?
        } else {
            poly
        };
        return Some(poly.to_term());
    }

    // `Power(i, n) mod m` and `i &^ n mod m` must not form `i^n` over the
    // integers first — that can overflow long before the modulus is applied.
    if let Term::Call(name, args) = argument
        && (name == "Power" || name == "&^")
        && let [base, exponent] = args.as_slice()
        && let Some(exponent) = collapse(exponent).ok().flatten()
        && let Value::Exact(exponent) = exponent
        && exponent.den == 1
        && exponent.num >= 0
        && let Ok(exponent) = u32::try_from(exponent.num)
    {
        let base = crate::symbolic::poly::SparsePoly::from_term(base)?.reduce_mod(modulus)?;
        let reduced = crate::symbolic::poly::SparsePoly::pow_mod(&base, exponent, modulus)?;
        let reduced = if symmetric {
            reduced.symmetric_mod(modulus)?
        } else {
            reduced
        };
        return Some(reduced.to_term());
    }

    // `Divide(a, b, 'q') mod p` is field division, not a coefficient-wise
    // reduction.
    if let Term::Call(name, args) = argument
        && name == "Divide"
    {
        return divide_mod_command(args, modulus, symmetric);
    }

    // `Gcd(a, b[, 's', 't']) mod p` is a finite-field GCD, not a
    // coefficient-wise reduction.
    if let Term::Call(name, args) = argument
        && name == "Gcd"
    {
        return crate::symbolic::gcd::mod_command(args, modulus);
    }

    // `Lcm(a, b) mod p` is a finite-field LCM, not a coefficient-wise
    // reduction of an inert call.
    if let Term::Call(name, args) = argument
        && name == "Lcm"
    {
        return crate::symbolic::gcd::mod_lcm_command(args, modulus);
    }

    // `Eval(a, x=n) mod p` evaluates the polynomial first, then reduces the
    // answer; the point itself is not reduced.
    if let Term::Call(name, args) = argument
        && name == "Eval"
    {
        return eval_mod_command(args, modulus);
    }

    let poly = crate::symbolic::poly::SparsePoly::from_term(argument)?;
    let reduced = poly.reduce_mod(modulus)?;
    let reduced = if symmetric {
        reduced.symmetric_mod(modulus)?
    } else {
        reduced
    };
    Some(reduced.to_term())
}

/// `Factor(a[, K]) mod p`: the inert factorization command, rendered as the
/// product of its irreducible factors in the symmetric residue range.
fn factor_mod_command(args: &[Term], modulus: i128) -> Option<Term> {
    let result = crate::symbolic::factors::mod_command(args, modulus)?;
    let Term::Call(list, outer) = &result else {
        return None;
    };
    let [unit, Term::Call(inner_list, entries)] = outer.as_slice() else {
        return None;
    };
    if list != "list" || inner_list != "list" {
        return None;
    }
    let mut factors: Vec<(crate::symbolic::poly::SparsePoly, i128)> = Vec::new();
    for entry in entries {
        let Term::Call(pair, parts) = entry else {
            return None;
        };
        let [factor, Term::Num(Value::Exact(multiplicity))] = parts.as_slice() else {
            return None;
        };
        if pair != "list" || multiplicity.den != 1 || multiplicity.num < 0 {
            return None;
        }
        let polynomial = crate::symbolic::poly::SparsePoly::from_term(factor)?
            .reduce_mod(modulus)?
            .symmetric_mod(modulus)?;
        factors.push((polynomial, multiplicity.num));
    }
    // Maple prints rational factors before algebraic ones, lower degrees first,
    // and within an algebraic degree the positive `RootOf` coefficient first.
    factors.sort_by_key(|(polynomial, _)| modular_factor_key(polynomial));
    // Keep the multiplication flat: `render_marked` prints each top-level
    // factor with its order-preserving sum renderer. A left-nested product
    // would send most factors through the general simplifier instead, which
    // reorders sums and can hide a trailing algebraic constant.
    let mut parts: Vec<Term> = Vec::new();
    for (polynomial, multiplicity) in factors {
        for _ in 0..multiplicity {
            parts.push(flatten_add(polynomial.to_term()));
        }
    }
    let unit = crate::symbolic::poly::SparsePoly::from_term(unit)?
        .reduce_mod(modulus)?
        .symmetric_mod(modulus)?
        .to_term();
    if !is_one_term(&unit) {
        parts.insert(0, unit);
    }
    let product = if parts.is_empty() {
        Term::Num(Value::from_int(1))
    } else {
        Term::Op(OpKind::Mul, parts)
    };
    // Mark the product so the printer keeps the factor order Maple chose
    // instead of sorting the two sums into its canonical multiplication order.
    Some(Term::Call(
        crate::symbolic::absolute_factor::MARKER.to_owned(),
        vec![product],
    ))
}

/// Turns `x+(alpha+2)` into Maple's flat `x+alpha+2` without disturbing any
/// other term shape. Algebraic coefficients are stored as their own sum, so
/// `SparsePoly::to_term` otherwise nests that sum inside the polynomial sum.
fn flatten_add(term: Term) -> Term {
    match term {
        Term::Op(OpKind::Add, args) => {
            let mut flat = Vec::new();
            for arg in args {
                match flatten_add(arg) {
                    Term::Op(OpKind::Add, nested) => flat.extend(nested),
                    other => flat.push(other),
                }
            }
            Term::Op(OpKind::Add, flat)
        }
        other => other,
    }
}

/// A stable print key for a modular factor. The polynomial supplies the
/// mathematical ordering; the term key only breaks exact ties.
fn modular_factor_key(polynomial: &crate::symbolic::poly::SparsePoly) -> (u32, u8, u8, String) {
    let (degree, algebraic, alpha_sign) = polynomial.modular_factor_key();
    (
        degree,
        algebraic,
        alpha_sign,
        crate::symbolic::simplify::term_key(&polynomial.to_term()),
    )
}

/// `Normal(e) mod p`: reduce a rational expression over the field. A quotient
/// whose denominator is an algebraic element is inverted in its finite field.
fn normal_mod_command(args: &[Term], modulus: i128, symmetric: bool) -> Option<Term> {
    let [argument] = args else {
        return None;
    };
    let reduced = match argument {
        Term::Op(OpKind::Div, parts) if parts.len() == 2 => {
            let numerator = crate::symbolic::poly::SparsePoly::from_term(&parts[0])?;
            let denominator = crate::symbolic::poly::SparsePoly::from_term(&parts[1])?;
            let inverse = denominator.inverse_mod(modulus)?;
            numerator.mul(&inverse)?.reduce_mod(modulus)?
        }
        _ => crate::symbolic::poly::SparsePoly::from_term(argument)?.reduce_mod(modulus)?,
    };
    let reduced = if symmetric {
        reduced.symmetric_mod(modulus)?
    } else {
        reduced
    };
    Some(reduced.to_term())
}

/// `Eval(a, x=n, ...) mod p`: evaluate the polynomial over the finite field at
/// the requested point, then reduce the answer modulo `p`.
fn eval_mod_command(args: &[Term], modulus: i128) -> Option<Term> {
    let (expression, bindings) = args.split_first()?;
    let bindings = eval_bindings(bindings)?;
    // The expression must be a polynomial over the field before substitution;
    // anything else (`int(f(x), x)`, a matrix) stays unevaluated.
    let reduced = crate::symbolic::poly::SparsePoly::from_term(expression)?.reduce_mod(modulus)?;
    let mut result = reduced.to_term();
    for (variable, value) in bindings {
        result = substitute(&result, &variable, &value);
    }
    let evaluated = crate::symbolic::poly::SparsePoly::from_term(&result)?.reduce_mod(modulus)?;
    Some(evaluated.to_term())
}

/// `Divide(a, b, 'q') mod p`: exact division in `GF(p)[x1, …, xn]`, or in a
/// finite extension supplied through `RootOf`. The quotient is queued for `q`
/// only when the division succeeds.
fn divide_mod_command(args: &[Term], modulus: i128, symmetric: bool) -> Option<Term> {
    let (left, right, target) = match args {
        [left, right] => (left, right, None),
        [left, right, target] => (left, right, Some(assignment_name(target)?)),
        _ => return None,
    };
    if !crate::symbolic::builtins::is_prime(modulus) {
        return None;
    }
    let left = crate::symbolic::poly::SparsePoly::from_term(left)?.reduce_mod(modulus)?;
    let right = crate::symbolic::poly::SparsePoly::from_term(right)?.reduce_mod(modulus)?;
    if right.is_zero() {
        return Some(boolean(false));
    }
    let (quotient, remainder) = left.divrem(&right)?;
    // `divrem` works over the rationals; reduce both parts to tell an exact
    // division over GF(p) from one that only leaves a multiple of `p`.
    let quotient = quotient.reduce_mod(modulus)?;
    let remainder = remainder.reduce_mod(modulus)?;
    let quotient = if symmetric {
        quotient.symmetric_mod(modulus)?
    } else {
        quotient
    };
    if remainder.is_zero() {
        if let Some(name) = target {
            queue_assignment(name, quotient.to_term());
        }
        Some(boolean(true))
    } else {
        Some(boolean(false))
    }
}

/// `Sum` — inert form of sum (display only, does not compute).
fn sum_inert(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    Some(Term::Call("Sum".to_owned(), children.to_vec()))
}

/// `Product` — inert form of product (display only, does not compute).
fn product_inert(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    Some(Term::Call("Product".to_owned(), children.to_vec()))
}

/// sum(i, i=1..n) = n*(n+1)/2
fn sum_formula_linear_symbolic(n: &Term) -> Option<Term> {
    let n_plus_1 = Term::Op(OpKind::Add, vec![n.clone(), Term::Num(Value::from_int(1))]);
    let product = Term::Op(OpKind::Mul, vec![n.clone(), n_plus_1]);
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(2))],
    ))
}

/// sum(i^2, i=1..n) = n*(n+1)*(2n+1)/6
fn sum_formula_square_symbolic(n: &Term) -> Option<Term> {
    let n_plus_1 = Term::Op(OpKind::Add, vec![n.clone(), Term::Num(Value::from_int(1))]);
    let two_n = Term::Op(OpKind::Mul, vec![Term::Num(Value::from_int(2)), n.clone()]);
    let two_n_plus_1 = Term::Op(OpKind::Add, vec![two_n, Term::Num(Value::from_int(1))]);
    // Use nested binary multiplication so collapse() can fold it (collapse only
    // handles binary Mul/Add nodes).
    let product = Term::Op(
        OpKind::Mul,
        vec![
            Term::Op(OpKind::Mul, vec![n.clone(), n_plus_1]),
            two_n_plus_1,
        ],
    );
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(6))],
    ))
}

/// sum(i^3, i=1..n) = (n*(n+1)/2)^2
fn sum_formula_cube_symbolic(n: &Term) -> Option<Term> {
    let linear = sum_formula_linear_symbolic(n)?;
    Some(Term::Op(
        OpKind::Pow,
        vec![linear, Term::Num(Value::from_int(2))],
    ))
}

// ---------------------------------------------------------------------------
// Non-symbolic sum formula helpers (kept for internal numeric evaluation)
// ---------------------------------------------------------------------------

#[allow(dead_code)]
/// sum(i, i=1..n) = n*(n+1)/2
fn sum_formula_linear(n: i128) -> Option<Term> {
    let n_term = Term::Num(Value::from_int(n));
    let n_plus_1 = Term::Num(Value::from_int(n + 1));
    let product = Term::Op(OpKind::Mul, vec![n_term, n_plus_1]);
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(2))],
    ))
}

#[allow(dead_code)]
/// sum(i^2, i=1..n) = n*(n+1)*(2n+1)/6
fn sum_formula_square(n: i128) -> Option<Term> {
    let n_term = Term::Num(Value::from_int(n));
    let n_plus_1 = Term::Num(Value::from_int(n + 1));
    let two_n_plus_1 = Term::Num(Value::from_int(2 * n + 1));
    let product = Term::Op(OpKind::Mul, vec![n_term, n_plus_1, two_n_plus_1]);
    Some(Term::Op(
        OpKind::Div,
        vec![product, Term::Num(Value::from_int(6))],
    ))
}

#[allow(dead_code)]
/// sum(i^3, i=1..n) = (n*(n+1)/2)^2
fn sum_formula_cube(n: i128) -> Option<Term> {
    let linear = sum_formula_linear(n)?;
    Some(Term::Op(
        OpKind::Pow,
        vec![linear, Term::Num(Value::from_int(2))],
    ))
}

/// Check if `term` is `var^p` for some power p.
fn is_power_of_var(term: &Term, var: &str) -> bool {
    match term {
        Term::Op(OpKind::Pow, args) => {
            let [base, exp] = args.as_slice() else {
                return false;
            };
            let _ = exp;
            matches!(base, Term::Var(b) if b == var)
        }
        Term::Var(v) if v == var => true,
        _ => false,
    }
}

/// Return the power p if `term` is `var^p` or `var`.
fn power_of_var(term: &Term, var: &str) -> Option<i128> {
    match term {
        Term::Op(OpKind::Pow, args) => {
            let [base, exp] = args.as_slice() else {
                return None;
            };
            if let Term::Var(b) = base {
                if b == var {
                    if let Term::Num(Value::Exact(e)) = exp {
                        return Some(e.num);
                    }
                }
            }
            None
        }
        Term::Var(v) if v == var => Some(1),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// D operator
// ---------------------------------------------------------------------------

/// `implicitdiff(F, y, x)` — the first implicit derivative `dy/dx` of an
/// equation or expression `F(x, y)`, computed as `-F_x / F_y`.
fn implicitdiff_command(children: &[Term]) -> Option<Term> {
    let [expression, dependent, independent] = children else {
        return None;
    };
    let (Term::Var(y), Term::Var(x)) = (dependent, independent) else {
        return None;
    };
    let equation = match expression {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            Term::Op(OpKind::Sub, args.clone())
        }
        _ => expression.clone(),
    };
    let f_x = diff::derivative(&equation, x)?;
    let f_y = diff::derivative(&equation, y)?;
    if is_zero_term(&f_y) {
        return None;
    }
    let quotient = Term::Op(OpKind::Div, vec![f_x, f_y]);
    let negative = Term::Op(OpKind::Neg, vec![quotient]);
    Some(identity::simplify(&crate::symbolic::normal::normal(&negative)))
}

/// `residue(f, x=a)` — the residue at a simple pole, computed by removing the
/// pole factor and evaluating `(x-a) f(x)` at `a`.
fn residue_command(children: &[Term]) -> Option<Term> {
    let [f, binding] = children else {
        return None;
    };
    let (x, point) = as_equation(binding)?;
    let shifted = Term::Op(OpKind::Sub, vec![Term::Var(x.to_owned()), point.clone()]);
    let product = Term::Op(OpKind::Mul, vec![shifted, f.clone()]);
    let normalized = crate::symbolic::normal::normal(&product);
    let at = substitute(&normalized, x, point);
    let value = value_of(&at)?;
    Some(Term::Num(value))
}

/// `asympt(f, x, n)` — the first `n` terms of the asymptotic expansion at
/// infinity, obtained by expanding `f(1/t)` at `t = 0` and substituting back.
fn asympt_command(children: &[Term]) -> Option<Term> {
    let [f, Term::Var(variable), order] = children else {
        return None;
    };
    let _ = exact_positive_integer(order)?;
    if let Some(coefficients) = laurent_coefficients(f, variable)
        && coefficients.keys().all(|power| *power >= 0)
    {
        return Some(identity::simplify(f));
    }
    let temporary = "__asympt_t";
    let inverse = Term::Op(OpKind::Div, vec![
        Term::Num(Value::from_int(1)),
        Term::Var(temporary.to_owned()),
    ]);
    let substituted = substitute(f, variable, &inverse);
    let normalized = crate::symbolic::normal::normal(&substituted);
    let stripped = strip_expansion_markers(&normalized);
    let rewritten = division_to_powers(&stripped);
    let binding = Term::Call("eq".to_owned(), vec![
        Term::Var(temporary.to_owned()),
        Term::Num(Value::from_int(0)),
    ]);
    let truncated = series_command(&[rewritten, binding, order.clone()])?;
    let back = substitute(
        &truncated,
        temporary,
        &Term::Op(OpKind::Div, vec![
            Term::Num(Value::from_int(1)),
            Term::Var(variable.clone()),
        ]),
    );
    let folded = collapse_inverse_powers(&back);
    Some(folded)
}

/// Rewrites `(1/x)^n` as `1/x^n` after the back-substitution, which keeps the
/// asymptotic answer in the usual descending-power form.
fn collapse_inverse_powers(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let base = collapse_inverse_powers(&args[0]);
            let exponent = collapse_inverse_powers(&args[1]);
            if let (Term::Op(OpKind::Div, parts), Term::Num(Value::Exact(power))) =
                (&base, &exponent)
                && parts.len() == 2
                && matches!(&parts[0], Term::Num(Value::Exact(r)) if r.num == r.den)
                && power.den == 1
                && power.num > 0
            {
                return Term::Op(
                    OpKind::Div,
                    vec![
                        Term::Num(Value::from_int(1)),
                        Term::Op(OpKind::Pow, vec![parts[1].clone(), exponent]),
                    ],
                );
            }
            Term::Op(OpKind::Pow, vec![base, exponent])
        }
        Term::Op(OpKind::Mul, args) => {
            let mut mapped: Vec<Term> = Vec::new();
            for argument in args {
                let folded = collapse_inverse_powers(argument);
                match folded {
                    Term::Op(OpKind::Mul, inner) => mapped.extend(inner),
                    other => mapped.push(other),
                }
            }
            let mut inverse_base: Option<Term> = None;
            let mut inverse_terms = Vec::new();
            let mut others = Vec::new();
            for argument in mapped.iter().cloned() {
                let is_inverse = matches!(
                    &argument,
                    Term::Op(OpKind::Div, parts)
                        if parts.len() == 2
                            && matches!(&parts[0], Term::Num(Value::Exact(r)) if r.num == r.den)
                );
                if is_inverse {
                    let Term::Op(OpKind::Div, parts) = &argument else {
                        unreachable!()
                    };
                    let same_base = inverse_base
                        .as_ref()
                        .is_none_or(|base| base == &parts[1]);
                    if same_base {
                        inverse_base = Some(parts[1].clone());
                        inverse_terms.push(argument);
                        continue;
                    }
                }
                others.push(argument);
            }
            if let Some(base) = inverse_base {
                if inverse_terms.len() == 1 {
                    others.extend(inverse_terms);
                } else {
                    others.push(Term::Op(
                        OpKind::Div,
                        vec![
                            Term::Num(Value::from_int(1)),
                            Term::Op(
                                OpKind::Pow,
                                vec![
                                    base,
                                    Term::Num(Value::from_int(inverse_terms.len() as i128)),
                                ],
                            ),
                        ],
                    ));
                }
            }
            let parts = if others.is_empty() { mapped } else { others };
            Term::Op(OpKind::Mul, parts)
        }
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter().map(collapse_inverse_powers).collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter().map(collapse_inverse_powers).collect(),
        ),
        _ => term.clone(),
    }
}

/// Removes `expand`/`collect` markers throughout `term`, so the series engine
/// sees the underlying expression instead of a non-differentiable marker call.
fn strip_expansion_markers(term: &Term) -> Term {
    let stripped = crate::symbolic::expand::expanded(term).unwrap_or(term);
    match stripped {
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter().map(strip_expansion_markers).collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter().map(strip_expansion_markers).collect(),
        ),
        _ => stripped.clone(),
    }
}

/// Rewrites divisions as multiplication by a negative power so repeated
/// differentiation keeps a rational expression in product form.
fn division_to_powers(term: &Term) -> Term {
    match term {
        Term::Op(OpKind::Div, args) if args.len() == 2 => Term::Op(OpKind::Mul, vec![
            division_to_powers(&args[0]),
            Term::Op(OpKind::Pow, vec![
                division_to_powers(&args[1]),
                Term::Num(Value::from_int(-1)),
            ]),
        ]),
        Term::Op(op, args) => Term::Op(
            *op,
            args.iter().map(division_to_powers).collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter().map(division_to_powers).collect(),
        ),
        _ => term.clone(),
    }
}

/// `D(f)` — differential operator.  `D(sin)` is `cos`, `D(exp)` is `exp`,
/// `D(f)(x)` applies the operator to `x`.
#[allow(non_snake_case)]
fn D_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    let f = &children[0];
    match f {
        Term::Var(name) => match name.as_str() {
            "sin" => Some(Term::Var("cos".to_owned())),
            "cos" => Some(Term::Op(OpKind::Neg, vec![Term::Var("sin".to_owned())])),
            "exp" => Some(Term::Var("exp".to_owned())),
            "tan" => Some(Term::Call(
                "sec".to_owned(),
                vec![Term::Var("tan".to_owned())],
            )),
            _ => None,
        },
        Term::Call(name, args) if name == "sin" && args.len() == 1 => {
            // D(sin(x)) = cos(x)
            Some(Term::Call("cos".to_owned(), args.clone()))
        }
        Term::Call(name, args) if name == "cos" && args.len() == 1 => {
            // D(cos(x)) = -sin(x)
            Some(Term::Op(
                OpKind::Neg,
                vec![Term::Call("sin".to_owned(), args.clone())],
            ))
        }
        Term::Call(name, args) if name == "exp" && args.len() == 1 => {
            // D(exp(x)) = exp(x)
            Some(Term::Call("exp".to_owned(), args.clone()))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Lazy forms: Limit, Diff, Int, Eval, AFactor
// ---------------------------------------------------------------------------

/// `Limit(f, x=a)`, `Diff(f, x)`, `Int(f, x)` — lazy (unevaluated) forms.
/// Stored as-is; `value()` triggers computation.
fn lazy_command(name: &str, children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call(name.to_owned(), children.to_vec()))
}

/// `Eval(a, x=n)` / `Eval(a, [x=n, ...])` — Maple's placeholder for evaluation
/// at a point. The call stays inert until `value` substitutes the bindings;
/// `mod(Eval(a, x=n), p)` evaluates and reduces in one step.
fn eval_placeholder(children: &[Term]) -> Option<Term> {
    let (expression, bindings) = children.split_first()?;
    if bindings.is_empty() {
        return None;
    }
    // Reject shapes `value` could never resolve, such as `Eval(a, 1)`.
    eval_bindings(bindings)?;
    Some(Term::Call(
        "Eval".to_owned(),
        std::iter::once(expression.clone())
            .chain(bindings.iter().cloned())
            .collect(),
    ))
}

/// Reads the point bindings of `Eval`: either one equation per argument,
/// `x=1, y=2`, or a single list of equations, `[x=1, y=2]`.
fn eval_bindings(terms: &[Term]) -> Option<Vec<(String, Term)>> {
    let mut bindings = Vec::new();
    for term in terms {
        match term {
            Term::Call(name, items) if name == "list" => {
                for item in items {
                    let (variable, value) = as_equation(item)?;
                    bindings.push((variable.to_owned(), value.clone()));
                }
            }
            _ => {
                let (variable, value) = as_equation(term)?;
                bindings.push((variable.to_owned(), value.clone()));
            }
        }
    }
    Some(bindings)
}

/// `AFactor(p)` — the inert placeholder for an absolute factorization.
/// `evala(AFactor(p))` does the work.
fn afactor_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(Term::Call(
        "AFactor".to_owned(),
        vec![children.first()?.clone()],
    ))
}

/// `evala(expr)` — evaluates the `AFactor` and `Divide` forms in `expr`; an
/// unsupported factorization or division leaves the whole call unevaluated.
fn evala_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    if let Term::Call(name, args) = &children[0]
        && name == "Divide"
    {
        return divide_evala_command(args);
    }
    if let Term::Call(name, args) = &children[0]
        && name == "Factors"
    {
        return crate::symbolic::factors::evala_command(args);
    }
    if let Term::Call(name, args) = &children[0]
        && name == "Gcd"
    {
        return crate::symbolic::gcd::evala_command(args);
    }
    crate::symbolic::absolute_factor::evala(children.first()?)
}

/// `evala(Divide(a, b, 'q'))`: exact division over an algebraic number field.
///
/// Rational and single-`RootOf` coefficients go through the exact sparse
/// polynomial arithmetic. A radical coefficient such as `sqrt(z)` has no
/// finite coefficient representation here, so a monic univariate divisor is
/// handled at the term level and the quotient is confirmed by multiplying it
/// back out.
fn divide_evala_command(args: &[Term]) -> Option<Term> {
    let (left, right, target) = match args {
        [left, right] => (left, right, None),
        [left, right, target] => (left, right, Some(assignment_name(target)?)),
        _ => return None,
    };

    if let (Some(left_poly), Some(right_poly)) = (
        crate::symbolic::poly::SparsePoly::from_term(left),
        crate::symbolic::poly::SparsePoly::from_term(right),
    ) {
        if right_poly.is_zero() {
            return Some(boolean(false));
        }
        let (quotient, remainder) = left_poly.divrem(&right_poly)?;
        if !remainder.is_zero() {
            return Some(boolean(false));
        }
        if let Some(name) = target {
            queue_assignment(name, quotient.to_term());
        }
        return Some(boolean(true));
    }

    let (quotient, remainder) = divide_laurent(left, right)?;
    // A nonzero remainder can still hide a radical relation this conservative
    // pass does not reduce, so leave the call unevaluated rather than answer
    // `false` incorrectly.
    if !is_zero_term(&remainder) {
        return None;
    }
    if let Some(name) = target {
        queue_assignment(name, quotient);
    }
    Some(boolean(true))
}

/// Exact division by a monic polynomial in one variable, keeping non-polynomial
/// coefficients (`sqrt(z)`, `RootOf(...)`) intact.
fn divide_laurent(numerator: &Term, denominator: &Term) -> Option<(Term, Term)> {
    let mut variables = free_variables(numerator);
    for variable in free_variables(denominator) {
        if !variables.contains(&variable) {
            variables.push(variable);
        }
    }

    for variable in variables {
        let Some(numerator_coefficients) = laurent_coefficients(numerator, &variable) else {
            continue;
        };
        let Some(denominator_coefficients) = laurent_coefficients(denominator, &variable) else {
            continue;
        };
        let mut denominator_coefficients = denominator_coefficients;
        if numerator_coefficients.keys().any(|power| *power < 0)
            || denominator_coefficients.keys().any(|power| *power < 0)
        {
            continue;
        }
        let Some(divisor_power) = leading_power(&denominator_coefficients) else {
            continue;
        };
        if divisor_power == 0 {
            continue;
        }
        let Some(leading_coefficient) = denominator_coefficients.get(&divisor_power).cloned()
        else {
            continue;
        };
        // A rational unit can be divided out exactly. A leading coefficient
        // that mentions another variable is not a unit of the polynomial ring,
        // so leave it to the `SparsePoly` path or the conservative fallback.
        let monic = leading_coefficient == Term::Num(Value::from_int(1));
        let reciprocal = match &leading_coefficient {
            Term::Num(Value::Exact(value)) => {
                Rat::new(value.den, value.num).map(|value| Term::Num(Value::Exact(value)))
            }
            _ => None,
        };
        if !monic && reciprocal.is_none() {
            continue;
        }
        if !monic {
            let Some(reciprocal) = &reciprocal else {
                continue;
            };
            // Divide the rational factor out of the divisor, keeping the
            // long division monic, then divide the quotient back by it.
            for coefficient in denominator_coefficients.values_mut() {
                *coefficient = identity::simplify(&multiply_coefficients(
                    coefficient.clone(),
                    reciprocal.clone(),
                ));
            }
            denominator_coefficients.retain(|_, coefficient| !is_zero_term(coefficient));
        }

        let mut remainder = numerator_coefficients;
        let mut quotient: BTreeMap<i128, Term> = BTreeMap::new();
        while let Some(power) = leading_power(&remainder) {
            if power < divisor_power {
                break;
            }
            let coefficient = remainder.get(&power)?.clone();
            let shift = power.checked_sub(divisor_power)?;
            add_flat_coefficient(&mut quotient, shift, coefficient.clone());
            for (&denominator_power, denominator_coefficient) in &denominator_coefficients {
                let product_power = denominator_power.checked_add(shift)?;
                let product = identity::simplify(&multiply_coefficients(
                    coefficient.clone(),
                    denominator_coefficient.clone(),
                ));
                let negative = identity::simplify(&negate_coefficient(product));
                add_flat_coefficient(&mut remainder, product_power, negative);
            }
            remainder.retain(|_, coefficient| !is_zero_term(coefficient));
            // The leading term must cancel. If a coefficient identity is not
            // recognised, stop instead of looping forever.
            if leading_power(&remainder).is_some_and(|next| next >= power) {
                return None;
            }
        }

        if !monic {
            let Some(reciprocal) = &reciprocal else {
                return None;
            };
            for coefficient in quotient.values_mut() {
                *coefficient = identity::simplify(&multiply_coefficients(
                    coefficient.clone(),
                    reciprocal.clone(),
                ));
            }
            quotient.retain(|_, coefficient| !is_zero_term(coefficient));
        }
        let quotient = flat_polynomial_term(&quotient, &variable);
        let remainder = flat_polynomial_term(&remainder, &variable);
        return Some((quotient, remainder));
    }
    None
}

/// The largest non-zero exponent in a Laurent coefficient map.
fn leading_power(coefficients: &BTreeMap<i128, Term>) -> Option<i128> {
    coefficients
        .iter()
        .rev()
        .find(|(_, coefficient)| !is_zero_term(coefficient))
        .map(|(power, _)| *power)
}

/// Adds one coefficient into a Laurent map, simplifying and dropping zero.
fn add_flat_coefficient(coefficients: &mut BTreeMap<i128, Term>, power: i128, value: Term) {
    let value = identity::simplify(&value);
    let combined = match coefficients.remove(&power) {
        Some(previous) => identity::simplify(&add_coefficients(previous, value)),
        None => value,
    };
    if !is_zero_term(&combined) {
        coefficients.insert(power, combined);
    }
}

/// Rewrites a Laurent coefficient map as the polynomial term in `variable`.
fn flat_polynomial_term(coefficients: &BTreeMap<i128, Term>, variable: &str) -> Term {
    let base = Term::Var(variable.to_owned());
    let mut out: Option<Term> = None;
    for (&power, coefficient) in coefficients.iter().rev() {
        let coefficient = identity::simplify(coefficient);
        if is_zero_term(&coefficient) {
            continue;
        }
        let piece = if power == 0 {
            coefficient
        } else {
            identity::simplify(&multiply_coefficients(
                coefficient,
                power_coefficient(base.clone(), power),
            ))
        };
        out = Some(match out {
            None => piece,
            Some(previous) => identity::simplify(&add_coefficients(previous, piece)),
        });
    }
    out.unwrap_or_else(|| Term::Num(Value::from_int(0)))
}

/// `value(expr)` — forces evaluation of lazy forms.
fn value_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    let term = &children[0];
    match term {
        Term::Call(name, args) if name == "Limit" => {
            // value(Limit(f, x=a)) -> compute limit(f, x=a)
            command("limit", args)
        }
        Term::Call(name, args) if name == "Diff" => {
            // value(Diff(f, x)) -> compute diff(f, x)
            command("diff", args)
        }
        Term::Call(name, args) if name == "Int" => {
            // value(Int(f, x)) -> compute int(f, x)
            command("int", args)
        }
        Term::Call(name, args) if name == "Eval" => {
            if let Some(Term::Call(diff_name, diff_args)) = args.first()
                && (diff_name == "diff" || diff_name == "Diff")
                && let Some(term) = fdiff_from_diff(diff_args, &args[1..])
            {
                return Some(term);
            }
            eval_value(args)
        }
        _ => None,
    }
}

/// `value(Eval(a, x=n, ...))` — substitute every binding and evaluate what
/// became constant, exactly as `eval` does.
fn eval_value(args: &[Term]) -> Option<Term> {
    let (expression, bindings) = args.split_first()?;
    let bindings = eval_bindings(bindings)?;
    let mut result = expression.clone();
    for (variable, value) in bindings {
        result = substitute(&result, &variable, &value);
    }
    Some(keep(result))
}

// ---------------------------------------------------------------------------
// numer / denom / coeff / subs
// ---------------------------------------------------------------------------

/// `numer(expr)` — the numerator of a rational expression. `numer(a/b)` is `a`;
/// anything else comes back unchanged (`numer(5)` is `5`, `numer(x)` is `x`).
fn numer(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    match &children[0] {
        Term::Op(OpKind::Div, args) if args.len() == 2 => Some(args[0].clone()),
        term => Some(term.clone()),
    }
}

/// `denom(expr)` — the denominator of a rational expression. `denom(a/b)` is
/// `b`; anything else has denominator `1` (`denom(5)` is `1`, `denom(x)` is `1`).
fn denom(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    match &children[0] {
        Term::Op(OpKind::Div, args) if args.len() == 2 => Some(args[1].clone()),
        _ => Some(Term::Num(Value::from_int(1))),
    }
}

/// `resultant(a, b, x)` — the Sylvester determinant of `a` and `b` with respect
/// to `x`. With no variable, exactly one free variable must occur.
fn resultant_command(children: &[Term]) -> Option<Term> {
    let variable = match children {
        [left, right] => {
            let vars = crate::symbolic::factor::free_variables(&Term::Op(
                OpKind::Add,
                vec![left.clone(), right.clone()],
            ));
            let [variable] = vars.as_slice() else {
                return None;
            };
            variable.clone()
        }
        [_, _, Term::Var(variable)] => variable.clone(),
        _ => return None,
    };
    let (left, right) = match children {
        [left, right] | [left, right, _] => (left, right),
        _ => return None,
    };
    let left_coefficients = trim_term_coefficients(crate::symbolic::convert::coefficients_term(
        left, &variable,
    )?);
    let right_coefficients = trim_term_coefficients(crate::symbolic::convert::coefficients_term(
        right, &variable,
    )?);
    resultant_of(&left_coefficients, &right_coefficients)
}

fn resultant_of(left: &[Term], right: &[Term]) -> Option<Term> {
    let left_degree = term_degree(left);
    let right_degree = term_degree(right);
    let (Some(left_degree), Some(right_degree)) = (left_degree, right_degree) else {
        return Some(Term::Num(Value::from_int(0)));
    };
    if left_degree == 0 || right_degree == 0 {
        let constant = if left_degree == 0 { &left[0] } else { &right[0] };
        let exponent = if left_degree == 0 { right_degree } else { left_degree };
        return Some(power_term(constant.clone(), exponent));
    }
    let size = left_degree + right_degree;
    if size > 8 {
        return None;
    }
    let mut matrix = vec![vec![zero_term(); size]; size];
    for row in 0..right_degree {
        for (column, coefficient) in left.iter().rev().enumerate() {
            matrix[row][row + column] = coefficient.clone();
        }
    }
    for row in 0..left_degree {
        for (column, coefficient) in right.iter().rev().enumerate() {
            matrix[right_degree + row][row + column] = coefficient.clone();
        }
    }
    Some(keep(simplify_coefficient(determinant_term(&matrix))))
}

fn determinant_term(matrix: &[Vec<Term>]) -> Term {
    let size = matrix.len();
    if size == 0 {
        return Term::Num(Value::from_int(1));
    }
    if size == 1 {
        return matrix[0][0].clone();
    }
    let mut sum = zero_term();
    for column in 0..size {
        let mut minor = Vec::with_capacity(size - 1);
        for row in &matrix[1..] {
            let mut entries = Vec::with_capacity(size - 1);
            for (index, entry) in row.iter().enumerate() {
                if index != column {
                    entries.push(entry.clone());
                }
            }
            minor.push(entries);
        }
        let term = coefficient_product(matrix[0][column].clone(), determinant_term(&minor));
        sum = if column % 2 == 0 {
            coefficient_sum(sum, term)
        } else {
            coefficient_difference(sum, term)
        };
    }
    sum
}

fn power_term(base: Term, exponent: usize) -> Term {
    let mut result = Term::Num(Value::from_int(1));
    for _ in 0..exponent {
        result = coefficient_product(result, base.clone());
    }
    result
}

/// `discrim(p, x)` — the discriminant of a polynomial, computed from the
/// resultant with its derivative:
/// `(-1)^(n*(n-1)/2) * resultant(p, p', x) / lcoeff(p, x)`.
fn discrim_command(children: &[Term]) -> Option<Term> {
    let (polynomial, variable) = match children {
        [polynomial] => {
            let vars = crate::symbolic::factor::free_variables(polynomial);
            let [variable] = vars.as_slice() else {
                return None;
            };
            (polynomial, variable.clone())
        }
        [polynomial, Term::Var(variable)] => (polynomial, variable.clone()),
        _ => return None,
    };
    let coefficients = trim_term_coefficients(crate::symbolic::convert::coefficients_term(
        polynomial,
        &variable,
    )?);
    let degree = term_degree(&coefficients)?;
    if degree <= 1 {
        return Some(Term::Num(Value::from_int(1)));
    }
    let derivative = diff::derivative(polynomial, &variable)?;
    let derivative_coefficients = trim_term_coefficients(
        crate::symbolic::convert::coefficients_term(&derivative, &variable)?,
    );
    let mut resultant = resultant_of(&coefficients, &derivative_coefficients)?;
    if (degree * (degree - 1) / 2) % 2 == 1 {
        resultant = coefficient_negate(resultant);
    }
    let answer = coefficient_quotient(resultant, coefficients[degree].clone());
    Some(keep(simplify_coefficient(answer)))
}

/// eliminate(eqns, vars) removes each variable from the equations in turn,
/// returning [equations-for-the-eliminated-variables, remaining].
fn eliminate_command(children: &[Term]) -> Option<Term> {
    let [equations, variables] = children else {
        return None;
    };
    let mut remaining = match equations {
        Term::Call(kind, items) if kind == "set" || kind == "list" => {
            items.iter().map(equation_difference).collect()
        }
        _ => vec![equation_difference(equations)],
    };
    let variables = match variables {
        Term::Var(name) => vec![name.clone()],
        Term::Call(kind, items) if kind == "set" || kind == "list" => items
            .iter()
            .map(|item| match item {
                Term::Var(name) => Some(name.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    let mut assignments = Vec::new();
    for variable in &variables {
        let (chosen, solution) = find_linear_equation(&remaining, variable)?;
        assignments.push(Term::Call(
            "eq".to_owned(),
            vec![Term::Var(variable.clone()), keep(solution.clone())],
        ));
        let mut next = Vec::new();
        for (index, equation) in remaining.iter().enumerate() {
            if index == chosen {
                continue;
            }
            // The simplifier can leave an `expand` print marker behind;
            // stripping it keeps the next variable readable to the coefficient
            // reader and keeps the answer free of internal calls.
            let substituted = keep(crate::symbolic::expand::strip_markers(
                simplify_coefficient(substitute(equation, variable, &solution)),
            ));
            if !is_zero_term(&substituted) {
                next.push(substituted);
            }
        }
        remaining = next;
    }
    Some(Term::Call(
        "list".to_owned(),
        vec![
            Term::Call("set".to_owned(), assignments),
            Term::Call("set".to_owned(), remaining),
        ],
    ))
}

fn find_linear_equation(equations: &[Term], variable: &str) -> Option<(usize, Term)> {
    for (index, equation) in equations.iter().enumerate() {
        let equation = crate::symbolic::expand::strip_markers(equation.clone());
        let Some(coefficients) = coefficients_term(&equation, variable) else {
            continue;
        };
        let coefficients = trim_term_coefficients(coefficients);
        if coefficients.len() != 2 || is_zero_term(&coefficients[1]) {
            continue;
        }
        let solution = simplify_coefficient(linear_solution(
            coefficients[0].clone(),
            coefficients[1].clone(),
        ));
        let solution = crate::symbolic::expand::expand(&solution);
        let solution = simplify_coefficient(crate::symbolic::expand::strip_markers(solution));
        return Some((index, solution));
    }
    None
}

/// `content(p)` — the positive gcd of the numeric coefficients of an expanded
/// polynomial. `content(p, x)` instead takes the gcd of the coefficients in
/// `x`, so other variables are allowed to remain in the answer.
fn content(children: &[Term]) -> Option<Term> {
    let (polynomial, variables, primitive_name) = match children {
        [polynomial] => (polynomial, None, None),
        [polynomial, variables] => (polynomial, Some(variables), None),
        [polynomial, variables, name] => {
            (polynomial, Some(variables), Some(assignment_name(name)?))
        }
        _ => return None,
    };
    let answer = match variables {
        None => numeric_content(polynomial)?,
        Some(Term::Var(name)) => coefficient_content(polynomial, name)?,
        Some(Term::Call(kind, items)) if kind == "list" || kind == "set" => {
            let mut result = numeric_content(polynomial)?;
            for item in items {
                let Term::Var(name) = item else {
                    return None;
                };
                result = gcd_two(&result, &coefficient_content(polynomial, name)?)?;
            }
            result
        }
        _ => return None,
    };
    if let Some(name) = primitive_name {
        let primitive = coefficient_quotient(polynomial.clone(), answer.clone());
        queue_assignment(name, keep(primitive));
    }
    Some(answer)
}

fn coefficient_content(polynomial: &Term, variable: &str) -> Option<Term> {
    let coefficients = crate::symbolic::convert::coefficients_term(polynomial, variable)?;
    let mut result = coefficients.first()?.clone();
    for coefficient in &coefficients[1..] {
        result = gcd_two(&result, coefficient)?;
    }
    Some(result)
}

fn gcd_two(left: &Term, right: &Term) -> Option<Term> {
    match crate::symbolic::poly_gcd::gcd_command(&[left.clone(), right.clone()]) {
        Some(term @ Term::Num(_)) => Some(term),
        Some(Term::Call(name, _)) if name == "__error" => None,
        other => other,
    }
}

fn numeric_content(polynomial: &Term) -> Option<Term> {
    let mut scalars: Vec<Term> = Vec::new();
    collect_numeric_scales(polynomial, &mut scalars);
    let mut result = Term::Num(Value::from_int(0));
    for scalar in scalars {
        result = gcd_two(&result, &scalar)?;
    }
    Some(result)
}

/// Numeric factors in front of monomials. Exponents are not coefficients, so a
/// power such as `x^2` contributes nothing here.
fn collect_numeric_scales(term: &Term, out: &mut Vec<Term>) {
    match term {
        Term::Num(value @ Value::Exact(_)) => out.push(Term::Num(value.abs())),
        Term::Op(OpKind::Add | OpKind::Sub, args) => {
            for arg in args {
                collect_numeric_scales(arg, out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            for arg in args {
                collect_numeric_scales(arg, out);
            }
        }
        Term::Op(OpKind::Mul, args) => {
            for arg in args {
                collect_numeric_scales(arg, out);
            }
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            collect_numeric_scales(&args[0], out);
            if let Term::Num(Value::Exact(rational)) = &args[1] {
                if let Some(inverse) = Rat::new(rational.den, rational.num) {
                    out.push(Term::Num(Value::Exact(inverse).abs()));
                }
            }
        }
        _ => {}
    }
}

/// `coeff(p, x)`, `coeff(p, x, n)`, or `coeff(p, x^n)` — the coefficient of
/// `x^n` in `p`.
///
/// With two arguments the power is read from the second argument: `x` means
/// `x^1` and `x^n` means that power. A number or a product as the second
/// argument is not valid, so the call stays unevaluated. The polynomial does
/// not need to be expanded: products and non-negative integer powers are
/// multiplied out, and every factor free of `x` belongs to the coefficient.
fn coeff(children: &[Term]) -> Option<Term> {
    let (p, variable, n) = match children {
        [p, target] => {
            let (variable, n) = coeff_target(target)?;
            (p, variable, n)
        }
        [p, target, exponent] => {
            let Term::Var(variable) = target else {
                return None;
            };
            let exponent = integer_value(exponent)?;
            (p, variable.as_str(), i64::try_from(exponent).ok()?)
        }
        _ => return None,
    };
    let coefficients = coefficients_term(p, variable)?;
    if n < 0 {
        return Some(Term::Num(Value::from_int(0)));
    }
    let index = usize::try_from(n).ok()?;
    Some(
        coefficients
            .get(index)
            .cloned()
            .unwrap_or_else(|| Term::Num(Value::from_int(0))),
    )
}

/// The variable and power named by the second argument of `coeff`.
///
/// `x` is `x^1`; `x^n` is that power for a nonzero integer `n`. A number, a
/// product, or a fractional power is not a valid target.
fn coeff_target(term: &Term) -> Option<(&str, i64)> {
    match term {
        Term::Var(name) => Some((name.as_str(), 1)),
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let Term::Var(name) = &args[0] else {
                return None;
            };
            let n = integer_value(&args[1])?;
            if n == 0 {
                return None;
            }
            Some((name.as_str(), i64::try_from(n).ok()?))
        }
        _ => None,
    }
}

/// An integer literal, including the unary minus the parser keeps around.
fn integer_value(term: &Term) -> Option<i128> {
    match term {
        Term::Num(Value::Exact(value)) if value.den == 1 => Some(value.num),
        Term::Op(OpKind::Neg, args) if args.len() == 1 => {
            integer_value(args.first()?)?.checked_neg()
        }
        _ => None,
    }
}

thread_local! {
    /// The value Maple's global `mod` name has been assigned. Assigning
    /// `` `mod` := mods `` switches ordinary `mod` and `chrem` to the symmetric
    /// residue range.
    static MOD_FUNCTION: RefCell<Option<String>> = const { RefCell::new(None) };

    /// Names introduced by `alias(name = value)`. The name is bound to the
    /// value for evaluation, while the printer shows the short name again.
    static ALIASES: RefCell<Vec<(String, Term)>> = const { RefCell::new(Vec::new()) };

    /// Names bound by a command while it is evaluated. `coeffs(p, x, 't')`
    /// queues `t` here; the REPL drains the queue after each line. Keeping it
    /// out of the return value leaves the terms and the coefficients separate.
    #[allow(clippy::missing_const_for_thread_local)]
    static PENDING_ASSIGNMENTS: RefCell<Vec<(String, Term)>> = const { RefCell::new(Vec::new()) };

    /// Names marked by `protect(...)` that assignments must not overwrite.
    static PROTECTED_NAMES: RefCell<std::collections::BTreeSet<String>> =
        const { RefCell::new(std::collections::BTreeSet::new()) };
}

/// Whether `name` has been protected by `protect(name)`.
#[must_use]
pub fn is_protected(name: &str) -> bool {
    PROTECTED_NAMES.with(|protected| protected.borrow().contains(name))
}

/// `protect(name, ...)` — marks names so later assignments are refused.
fn protect_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    let mut names = Vec::new();
    for child in children {
        let Term::Var(name) = child else {
            return None;
        };
        names.push(name.clone());
    }
    PROTECTED_NAMES.with(|protected| {
        let mut protected = protected.borrow_mut();
        for name in names {
            protected.insert(name);
        }
    });
    Some(Term::Var("NULL".to_owned()))
}

/// `unprotect(name, ...)` — removes `protect` restrictions from names.
fn unprotect_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    let mut names = Vec::new();
    for child in children {
        let Term::Var(name) = child else {
            return None;
        };
        names.push(name.clone());
    }
    PROTECTED_NAMES.with(|protected| {
        let mut protected = protected.borrow_mut();
        for name in names {
            protected.remove(&name);
        }
    });
    Some(Term::Var("NULL".to_owned()))
}

/// `assign(name = value)` or `assign(name, value)` — queues a session binding
/// and returns `NULL`, mirroring Maple's assignment statement.
fn assign_command(children: &[Term]) -> Option<Term> {
    let (name, value) = match children {
        [Term::Call(eq, pair)] if eq == "eq" => {
            let [Term::Var(name), value] = pair.as_slice() else {
                return None;
            };
            (name.clone(), value.clone())
        }
        [Term::Var(name), value] => (name.clone(), value.clone()),
        _ => return None,
    };
    if is_protected(&name) {
        return None;
    }
    queue_assignment(name, keep(value));
    Some(Term::Var("NULL".to_owned()))
}

/// `unassign(name, ...)` — clears session bindings by rebinding each name to
/// itself, so later lookups resolve it back to a free symbol.
fn unassign_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    let mut names = Vec::new();
    for child in children {
        let Term::Var(name) = child else {
            return None;
        };
        names.push(name.clone());
    }
    for name in names {
        queue_assignment(name.clone(), Term::Var(name));
    }
    Some(Term::Var("NULL".to_owned()))
}

/// Records a Maple `alias(name = value)`. The value is queued as an ordinary
/// binding so later lines resolve the short name to it.
fn alias_command(children: &[Term]) -> Option<Term> {
    let [Term::Call(name, pair)] = children else {
        return None;
    };
    if name != "eq" {
        return None;
    }
    let [Term::Var(alias), value] = pair.as_slice() else {
        return None;
    };
    ALIASES.with(|aliases| {
        let mut aliases = aliases.borrow_mut();
        aliases.retain(|(existing, _)| existing != alias);
        aliases.push((alias.clone(), value.clone()));
    });
    queue_assignment(alias.clone(), value.clone());
    Some(Term::Var(alias.clone()))
}

/// The short name to print for an aliased term, if it has one.
#[must_use]
pub fn alias_display(term: &Term) -> Option<String> {
    ALIASES.with(|aliases| {
        let aliases = aliases.borrow();
        if let Some((name, _)) = aliases.iter().find(|(_, value)| value == term) {
            return Some(name.clone());
        }
        // Reducing a `RootOf` modulo p rewrites its defining polynomial, but
        // keeps the extension variable. That is enough to recognise an alias
        // again when a finite-field answer prints the reduced representative.
        if let Term::Call(name, args) = term
            && name == "RootOf"
            && let Some(Term::Var(variable)) = args.last()
        {
            return aliases.iter().find_map(|(alias, value)| {
                if let Term::Call(modulus, definition) = value
                    && modulus == "RootOf"
                    && definition.last() == Some(&Term::Var(variable.clone()))
                {
                    Some(alias.clone())
                } else {
                    None
                }
            });
        }
        None
    })
}

/// Records an assignment to Maple's global modular function (`mod`).
pub fn set_mod_function(name: Option<&str>) {
    MOD_FUNCTION.with(|function| {
        *function.borrow_mut() = name.map(ToOwned::to_owned);
    });
}

/// Whether `` `mod` := mods `` is in effect for this session.
#[must_use]
pub fn symmetric_mod() -> bool {
    MOD_FUNCTION.with(|function| function.borrow().as_deref() == Some("mods"))
}

/// Takes the names queued by commands such as [`coeffs`] while they run.
///
/// The REPL calls this after every line so `coeffs(p, x, 't')` makes `t`
/// available to later inputs. Embedders that evaluate `coeffs` can drain it
/// themselves to observe the binding.
#[must_use]
pub fn take_pending_assignments() -> Vec<(String, Term)> {
    PENDING_ASSIGNMENTS.with(|pending| std::mem::take(&mut *pending.borrow_mut()))
}

/// Looks up a name a command queued earlier in the same input. Lowering visits
/// the elements of a top-level expression sequence from left to right, so
/// `lcoeff(f, order=o, 'm'), m` can show the monomial `lcoeff` just bound even
/// though the REPL only records pending assignments after the whole line.
#[must_use]
pub fn pending_assignment(name: &str) -> Option<Term> {
    PENDING_ASSIGNMENTS.with(|pending| {
        pending
            .borrow()
            .iter()
            .rev()
            .find(|(bound, _)| bound == name)
            .map(|(_, value)| value.clone())
    })
}

/// `coeffs(p)`, `coeffs(p, x)`, or `coeffs(p, x, 't')` — every coefficient of
/// the polynomial `p` in the indeterminate(s) `x`.
///
/// With no `x` every free variable of `p` is an indeterminate. With a third
/// argument the corresponding monomials are also bound to that name, so
/// `coeffs(s, v, 't')` leaves `t` as the terms matching the returned
/// coefficients one for one.
///
/// Maple's own coefficient order follows its internal polynomial storage and
/// is not uniform even across its help-page examples. This implementation uses
/// one deterministic order: descending total degree, then descending
/// lexicographic order on the exponents in the given indeterminate order.
fn coeffs(children: &[Term]) -> Option<Term> {
    let (p, variables, target) = match children {
        [p] => (p, free_variables(p), None),
        [p, x] => (p, coeffs_variables(x)?, None),
        [p, x, t] => (p, coeffs_variables(x)?, Some(assignment_name(t)?)),
        _ => return None,
    };

    let mut entries = coefficients_by_monomial(p, &variables)?;
    entries.retain(|(_, coefficient)| !is_zero_term(coefficient));
    entries.sort_by(|(left, _), (right, _)| compare_monomials(left, right));

    let coefficients = entries
        .iter()
        .map(|(_, coefficient)| coefficient.clone())
        .collect();
    if let Some(name) = target {
        let terms = entries
            .iter()
            .map(|(exponents, _)| monomial_term(&variables, exponents))
            .collect();
        queue_assignment(name, expression_sequence(terms));
    }
    Some(expression_sequence(coefficients))
}

/// The indeterminates named by the second argument of `coeffs`: one variable,
/// or a list/set of variables in the order written.
fn coeffs_variables(term: &Term) -> Option<Vec<String>> {
    match term {
        Term::Var(name) => Some(vec![name.clone()]),
        Term::Call(kind, args) if matches!(kind.as_str(), "list" | "set") && !args.is_empty() => {
            let mut variables: Vec<String> = Vec::new();
            for arg in args {
                let Term::Var(name) = arg else {
                    return None;
                };
                if !variables.iter().any(|existing| existing == name) {
                    variables.push(name.clone());
                }
            }
            Some(variables)
        }
        _ => None,
    }
}

/// The name a third argument binds. It accepts the quoted `'t'` the parser
/// turns into `uneval(t)` as well as a bare, unassigned `t`.
pub(crate) fn assignment_name(term: &Term) -> Option<String> {
    match term {
        Term::Var(name) => Some(name.clone()),
        Term::Call(name, args) if name == "uneval" && args.len() == 1 => {
            let Term::Var(bound) = &args[0] else {
                return None;
            };
            Some(bound.clone())
        }
        _ => None,
    }
}

pub(crate) fn queue_assignment(name: String, value: Term) {
    PENDING_ASSIGNMENTS.with(|pending| pending.borrow_mut().push((name, value)));
}

/// Splits `p` into `(exponent vector, coefficient)` pairs for each monomial in
/// `variables`. Coefficients are terms, so anything not containing one of the
/// chosen indeterminates stays symbolic.
fn coefficients_by_monomial(p: &Term, variables: &[String]) -> Option<Vec<(Vec<u32>, Term)>> {
    let Some((variable, rest)) = variables.split_first() else {
        return Some(vec![(Vec::new(), p.clone())]);
    };
    let coefficients = coefficients_term(p, variable)?;
    let mut entries = Vec::new();
    for (power, coefficient) in coefficients.iter().enumerate() {
        if is_zero_term(coefficient) {
            continue;
        }
        let power = u32::try_from(power).ok()?;
        for (mut exponents, coefficient) in coefficients_by_monomial(coefficient, rest)? {
            exponents.insert(0, power);
            entries.push((exponents, coefficient));
        }
    }
    Some(entries)
}

/// Descending total degree, then descending lexicographic order. For one
/// indeterminate this is Maple's descending power order.
fn compare_monomials(left: &[u32], right: &[u32]) -> Ordering {
    let left_degree: u64 = left.iter().map(|&power| u64::from(power)).sum();
    let right_degree: u64 = right.iter().map(|&power| u64::from(power)).sum();
    right_degree.cmp(&left_degree).then_with(|| right.cmp(left))
}

/// A monomial as a term: `x^2*y`, or `1` when every exponent is zero.
fn monomial_term(variables: &[String], exponents: &[u32]) -> Term {
    let mut factors = Vec::new();
    for (variable, &exponent) in variables.iter().zip(exponents) {
        if exponent == 0 {
            continue;
        }
        let base = Term::Var(variable.clone());
        if exponent == 1 {
            factors.push(base);
        } else {
            factors.push(Term::Op(
                OpKind::Pow,
                vec![base, Term::Num(Value::from_int(i128::from(exponent)))],
            ));
        }
    }
    match factors.len() {
        0 => Term::Num(Value::from_int(1)),
        1 => factors
            .pop()
            .unwrap_or_else(|| Term::Num(Value::from_int(1))),
        _ => Term::Op(OpKind::Mul, factors),
    }
}

/// An expression sequence, written as one term. An empty sequence is Maple's
/// `0`; a single element needs no `exprseq` wrapper.
fn expression_sequence(mut items: Vec<Term>) -> Term {
    match items.len() {
        0 => Term::Num(Value::from_int(0)),
        1 => items.pop().unwrap_or_else(|| Term::Num(Value::from_int(0))),
        _ => Term::Call("exprseq".to_owned(), items),
    }
}

/// The monomial order used by `lcoeff(p, order=o)` and `tcoeff(p, order=o)`.
#[derive(Clone, Copy)]
enum MonomialOrder {
    /// Pure lexicographic order: compare exponents from the first variable.
    Plex,
    /// Graded lexicographic order: total degree, then lexicographic order.
    Grlex,
    /// Graded reverse lexicographic order: total degree, then the smallest
    /// exponent at the last differing variable is greatest.
    Tdeg,
}

impl MonomialOrder {
    /// Compares two exponent vectors, where `Greater` means a larger monomial.
    fn compare(self, left: &[u32], right: &[u32]) -> Ordering {
        match self {
            Self::Plex => left.cmp(right),
            Self::Grlex => total_degree(left)
                .cmp(&total_degree(right))
                .then_with(|| left.cmp(right)),
            Self::Tdeg => total_degree(left).cmp(&total_degree(right)).then_with(|| {
                left.iter()
                    .zip(right)
                    .rev()
                    .find_map(|(left, right)| (left != right).then_some(right.cmp(left)))
                    .unwrap_or(Ordering::Equal)
            }),
        }
    }
}

fn total_degree(exponents: &[u32]) -> u64 {
    exponents.iter().map(|&power| u64::from(power)).sum()
}

/// `maxnorm(p)` — the infinity norm of an expanded polynomial.
///
/// For real coefficients this is the largest absolute value among them; for
/// complex coefficients Maple takes the larger of the absolute real and
/// imaginary parts of each coefficient, so `maxnorm((3-4*I)*x - 3*I*y)` is `4`.
fn maxnorm(children: &[Term]) -> Option<Term> {
    let [polynomial] = children else {
        return None;
    };
    // A constant is a polynomial in no variables.
    let variables = free_variables(polynomial);
    let entries = coefficients_by_monomial(polynomial, &variables)?;

    let mut best: Option<Value> = None;
    let mut saw_coefficient = false;
    for (_, coefficient) in entries {
        if is_zero_term(&coefficient) {
            continue;
        }
        let value = collapse(&coefficient).ok().flatten()?;
        saw_coefficient = true;
        let norm = coefficient_infinity_norm(value);
        best = Some(match best {
            None => norm,
            Some(current) => {
                if norm.to_f64() > current.to_f64() {
                    norm
                } else {
                    current
                }
            }
        });
    }

    if !saw_coefficient {
        return Some(Term::Num(Value::from_int(0)));
    }
    Some(Term::Num(best.unwrap_or(Value::from_int(0))))
}

/// The infinity norm of one coefficient: `max(|Re(c)|, |Im(c)|)` for a complex
/// coefficient, and `|c|` otherwise.
fn coefficient_infinity_norm(value: Value) -> Value {
    match value {
        Value::Complex(re, im) => {
            let re_abs = Value::algebraic(re).abs();
            let im_abs = Value::algebraic(im).abs();
            if im_abs.to_f64() > re_abs.to_f64() {
                im_abs
            } else {
                re_abs
            }
        }
        Value::FloatComplex(re, im) => {
            let re_abs = re.abs();
            let im_abs = im.abs();
            Value::Float(if im_abs > re_abs { im_abs } else { re_abs })
        }
        other => other.abs(),
    }
}

/// `lcoeff(p, ...)` and `tcoeff(p, ...)` — the coefficient of the leading or
/// trailing monomial of `p`.
///
/// Without an indeterminate or order every free variable is used in the
/// sorted order returned by [`free_variables`], and the monomials are compared
/// with graded lexicographic order, Maple's default `sort` order. A list or set
/// of indeterminates uses lexicographic order in the order written, which is
/// the same as nesting `lcoeff`/`tcoeff` over those variables. An order
/// argument selects `plex`, `grlex`, or `tdeg` explicitly. The optional third
/// argument is bound to the selected monomial.
fn extremal_coefficient(children: &[Term], leading: bool) -> Option<Term> {
    let (polynomial, variables, order, target) = extremal_arguments(children)?;
    let mut entries = coefficients_by_monomial(polynomial, &variables)?;
    entries.retain(|(_, coefficient)| !is_zero_term(coefficient));

    let selected = if leading {
        entries
            .iter()
            .max_by(|(left, _), (right, _)| order.compare(left, right))
    } else {
        entries
            .iter()
            .min_by(|(left, _), (right, _)| order.compare(left, right))
    };

    match selected {
        Some((exponents, coefficient)) => {
            if let Some(name) = target {
                queue_assignment(name, monomial_term(&variables, exponents));
            }
            Some(coefficient.clone())
        }
        None => {
            // The zero polynomial has no monomial to select.
            if let Some(name) = target {
                queue_assignment(name, Term::Num(Value::from_int(0)));
            }
            Some(Term::Num(Value::from_int(0)))
        }
    }
}

/// Reads the polynomial, indeterminates, monomial order, and optional binding
/// name of an `lcoeff`/`tcoeff` call.
fn extremal_arguments(
    children: &[Term],
) -> Option<(&Term, Vec<String>, MonomialOrder, Option<String>)> {
    let (polynomial, selection, target) = match children {
        [polynomial] => (polynomial, None, None),
        [polynomial, selection] => (polynomial, Some(selection), None),
        [polynomial, selection, target] => (polynomial, Some(selection), Some(target)),
        _ => return None,
    };
    let target = match target {
        Some(term) => Some(assignment_name(term)?),
        None => None,
    };
    let (variables, order) = match selection {
        None => (free_variables(polynomial), MonomialOrder::Grlex),
        Some(term) => match order_argument(term) {
            Some(order) => order,
            None => (coeffs_variables(term)?, MonomialOrder::Plex),
        },
    };
    Some((polynomial, variables, order, target))
}

/// Reads `order=plex(x1, ..., xn)` and its `grlex`/`tdeg` forms.
fn order_argument(term: &Term) -> Option<(Vec<String>, MonomialOrder)> {
    let (name, value) = as_equation(term)?;
    if name != "order" {
        return None;
    }
    let Term::Call(order, args) = value else {
        return None;
    };
    let order = match order.as_str() {
        "plex" => MonomialOrder::Plex,
        "grlex" => MonomialOrder::Grlex,
        "tdeg" => MonomialOrder::Tdeg,
        _ => return None,
    };
    let mut variables: Vec<String> = Vec::new();
    for arg in args {
        let Term::Var(name) = arg else {
            return None;
        };
        if !variables.contains(name) {
            variables.push(name.clone());
        }
    }
    if variables.is_empty() {
        return None;
    }
    Some((variables, order))
}

/// `degree(p, ...)` and `ldegree(p, ...)` — the highest or lowest degree of a
/// polynomial.
///
/// With one indeterminate the degree is its exponent, which may be negative:
/// `degree(1/x, x)` is `-1`. With no second argument every free variable is
/// used and the answer is the total degree. A set of indeterminates also uses
/// the total degree, while a list uses lexicographic order in the order written
/// and answers the total degree of the selected monomial, so `[x, y]` and
/// `[y, x]` can disagree. The zero polynomial has degree `-infinity` and
/// ldegree `infinity`; input that is not a generalized polynomial in the
/// chosen indeterminates answers `FAIL`.
fn degree_command(children: &[Term], leading: bool) -> Option<Term> {
    let (polynomial, selection) = match children {
        [polynomial] => (polynomial, None),
        [polynomial, selection] => (polynomial, Some(selection)),
        _ => return None,
    };
    // `expand` and `collect` only pin the printed form; measuring the content
    // makes `degree(expand(p), x)` and `degree(collect(p, x), x)` work.
    let polynomial = crate::symbolic::expand::strip_markers(polynomial.clone());

    let (variables, order) = match selection {
        None => (free_variables(&polynomial), DegreeOrder::Total),
        Some(term) => degree_variables(term)?,
    };

    if is_zero_term(&polynomial) {
        return Some(infinity(!leading));
    }

    let Some(entries) = monomials_by_variables(&polynomial, &variables) else {
        return Some(Term::Var("FAIL".to_owned()));
    };
    if entries.is_empty() {
        return Some(infinity(!leading));
    }

    let selected = if leading {
        entries
            .iter()
            .max_by(|(left, _), (right, _)| order.compare(left, right))
    } else {
        entries
            .iter()
            .min_by(|(left, _), (right, _)| order.compare(left, right))
    };
    let (exponents, _) = selected?;
    let degree = exponents
        .iter()
        .try_fold(0i128, |sum, &power| sum.checked_add(power))?;
    Some(Term::Num(Value::from_int(degree)))
}

/// How `degree`/`ldegree` compare the monomials of their indeterminates.
#[derive(Clone, Copy)]
enum DegreeOrder {
    /// A set or no indeterminate: compare total degree.
    Total,
    /// A list: compare lexicographically in the order written.
    Lex,
}

impl DegreeOrder {
    fn compare(self, left: &[i128], right: &[i128]) -> Ordering {
        match self {
            Self::Total => exponent_sum(left).cmp(&exponent_sum(right)),
            Self::Lex => left.cmp(right),
        }
    }
}

fn exponent_sum(exponents: &[i128]) -> i128 {
    exponents
        .iter()
        .fold(0i128, |sum, &power| sum.saturating_add(power))
}

/// The indeterminates of a `degree`/`ldegree` call. A bare name is one
/// indeterminate; a set or list gives several, and only a list makes their
/// order significant. An empty selector names no indeterminates, and the
/// vector degree of an empty list is `0` by definition.
fn degree_variables(term: &Term) -> Option<(Vec<String>, DegreeOrder)> {
    match term {
        Term::Var(name) => Some((vec![name.clone()], DegreeOrder::Total)),
        Term::Call(kind, args) if matches!(kind.as_str(), "list" | "set") => {
            let mut variables: Vec<String> = Vec::new();
            for arg in args {
                let Term::Var(name) = arg else {
                    return None;
                };
                if !variables.iter().any(|existing| existing == name) {
                    variables.push(name.clone());
                }
            }
            let order = if kind == "list" {
                DegreeOrder::Lex
            } else {
                DegreeOrder::Total
            };
            Some((variables, order))
        }
        _ => None,
    }
}

/// Splits `term` into monomials in `variables`, each as an exponent vector and
/// a coefficient. Negative integer exponents are kept, so Laurent polynomials
/// such as `1/x+x` work.
fn monomials_by_variables(term: &Term, variables: &[String]) -> Option<Vec<(Vec<i128>, Term)>> {
    let Some((variable, rest)) = variables.split_first() else {
        return Some(vec![(Vec::new(), term.clone())]);
    };
    let coefficients = laurent_coefficients(term, variable)?;
    let mut entries = Vec::new();
    for (power, coefficient) in coefficients {
        if is_zero_term(&coefficient) {
            continue;
        }
        for (mut exponents, coefficient) in monomials_by_variables(&coefficient, rest)? {
            exponents.insert(0, power);
            entries.push((exponents, coefficient));
        }
    }
    Some(entries)
}

/// The coefficients of `term` as a Laurent polynomial in `variable`, keyed by
/// exponent. Returns `None` when `term` is not polynomial in that variable.
fn laurent_coefficients(term: &Term, variable: &str) -> Option<BTreeMap<i128, Term>> {
    match term {
        Term::Num(_) | Term::Const(_) => Some(BTreeMap::from([(0, term.clone())])),
        Term::Var(name) if name == variable => {
            Some(BTreeMap::from([(1, Term::Num(Value::from_int(1)))]))
        }
        Term::Var(_) => Some(BTreeMap::from([(0, term.clone())])),
        Term::Op(OpKind::Add, args) => {
            let mut result = BTreeMap::new();
            for arg in args {
                add_laurent(&mut result, &laurent_coefficients(arg, variable)?, false);
            }
            Some(result)
        }
        Term::Op(OpKind::Sub, args) => {
            let mut args = args.iter();
            let mut result = laurent_coefficients(args.next()?, variable)?;
            for arg in args {
                add_laurent(&mut result, &laurent_coefficients(arg, variable)?, true);
            }
            Some(result)
        }
        Term::Op(OpKind::Neg, args) => {
            let mut result = laurent_coefficients(args.first()?, variable)?;
            for coefficient in result.values_mut() {
                *coefficient = negate_coefficient(std::mem::replace(
                    coefficient,
                    Term::Num(Value::from_int(0)),
                ));
            }
            result.retain(|_, coefficient| !is_zero_term(coefficient));
            Some(result)
        }
        Term::Op(OpKind::Mul, args) => {
            let mut result = unit_laurent();
            for arg in args {
                result = multiply_laurent(&result, &laurent_coefficients(arg, variable)?)?;
            }
            result.retain(|_, coefficient| !is_zero_term(coefficient));
            Some(result)
        }
        Term::Op(OpKind::Div, args) if args.len() == 2 => {
            let numerator = laurent_coefficients(&args[0], variable)?;
            let denominator = laurent_coefficients(&args[1], variable)?;
            let (divisor_power, divisor) = denominator.iter().next()?;
            if denominator.len() != 1 || is_zero_term(divisor) {
                return None;
            }
            let mut result = BTreeMap::new();
            for (power, coefficient) in numerator {
                let power = power.checked_sub(*divisor_power)?;
                result.insert(power, divide_coefficient(coefficient, divisor.clone()));
            }
            result.retain(|_, coefficient| !is_zero_term(coefficient));
            Some(result)
        }
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            let exponent = integer_value(&args[1])?;
            if exponent == 0 {
                return Some(unit_laurent());
            }
            let base = laurent_coefficients(&args[0], variable)?;

            // A monomial power stays one term, so large exponents cost the
            // same as small ones and negative exponents are polynomial.
            if let Some((&base_power, base_coefficient)) = base.iter().next()
                && base.len() == 1
            {
                if is_zero_term(base_coefficient) {
                    return None;
                }
                let power = base_power.checked_mul(exponent)?;
                return Some(BTreeMap::from([(
                    power,
                    power_coefficient(base_coefficient.clone(), exponent),
                )]));
            }
            if exponent < 0 {
                // The inverse of a sum such as `(x+1)^-1` is not a
                // polynomial.
                return None;
            }
            power_laurent(&base, exponent)
        }
        _ => {
            if mentions(term, variable) {
                None
            } else {
                Some(BTreeMap::from([(0, term.clone())]))
            }
        }
    }
}

fn unit_laurent() -> BTreeMap<i128, Term> {
    BTreeMap::from([(0, Term::Num(Value::from_int(1)))])
}

/// Raises a Laurent polynomial to a nonnegative power by repeated squaring.
fn power_laurent(base: &BTreeMap<i128, Term>, mut exponent: i128) -> Option<BTreeMap<i128, Term>> {
    let mut result = unit_laurent();
    let mut factor = base.clone();
    while exponent > 0 {
        if exponent % 2 == 1 {
            result = multiply_laurent(&result, &factor)?;
        }
        exponent /= 2;
        if exponent > 0 {
            factor = multiply_laurent(&factor, &factor)?;
        }
    }
    Some(result)
}

/// Adds `other` into `accumulator`, optionally negating its coefficients.
fn add_laurent(
    accumulator: &mut BTreeMap<i128, Term>,
    other: &BTreeMap<i128, Term>,
    subtract: bool,
) {
    for (&power, coefficient) in other {
        let coefficient = if subtract {
            negate_coefficient(coefficient.clone())
        } else {
            coefficient.clone()
        };
        accumulate_coefficient(accumulator, power, coefficient);
    }
    accumulator.retain(|_, coefficient| !is_zero_term(coefficient));
}

/// Adds one coefficient at one exponent, folding it into an existing entry.
fn accumulate_coefficient(accumulator: &mut BTreeMap<i128, Term>, power: i128, coefficient: Term) {
    if let Some(slot) = accumulator.get_mut(&power) {
        let previous = std::mem::replace(slot, Term::Num(Value::from_int(0)));
        *slot = add_coefficients(previous, coefficient);
    } else {
        accumulator.insert(power, coefficient);
    }
}

fn multiply_laurent(
    left: &BTreeMap<i128, Term>,
    right: &BTreeMap<i128, Term>,
) -> Option<BTreeMap<i128, Term>> {
    let mut result = BTreeMap::new();
    for (&left_power, left_coefficient) in left {
        for (&right_power, right_coefficient) in right {
            let power = left_power.checked_add(right_power)?;
            let coefficient =
                multiply_coefficients(left_coefficient.clone(), right_coefficient.clone());
            accumulate_coefficient(&mut result, power, coefficient);
        }
    }
    result.retain(|_, coefficient| !is_zero_term(coefficient));
    Some(result)
}

fn add_coefficients(left: Term, right: Term) -> Term {
    if is_zero_term(&left) {
        return right;
    }
    if is_zero_term(&right) {
        return left;
    }
    keep(Term::Op(OpKind::Add, vec![left, right]))
}

fn negate_coefficient(term: Term) -> Term {
    keep(Term::Op(OpKind::Neg, vec![term]))
}

fn multiply_coefficients(left: Term, right: Term) -> Term {
    keep(Term::Op(
        OpKind::Mul,
        vec![product_sign(left), product_sign(right)],
    ))
}

/// Rewrites `-u` as `(-1)*u` so product identities can see through the sign:
/// `sqrt(z)*(-sqrt(z))` then folds to `-z` instead of staying opaque.
fn product_sign(term: Term) -> Term {
    if let Term::Op(OpKind::Neg, args) = &term
        && let [inner] = args.as_slice()
    {
        return keep(Term::Op(
            OpKind::Mul,
            vec![Term::Num(Value::from_int(-1)), inner.clone()],
        ));
    }
    term
}

fn divide_coefficient(left: Term, right: Term) -> Term {
    keep(Term::Op(OpKind::Div, vec![left, right]))
}

fn power_coefficient(base: Term, exponent: i128) -> Term {
    keep(Term::Op(
        OpKind::Pow,
        vec![base, Term::Num(Value::from_int(exponent))],
    ))
}

fn is_zero_term(term: &Term) -> bool {
    if let Term::Num(value) = term {
        return value.is_zero();
    }
    if matches!(collapse(term), Ok(Some(value)) if value.is_zero()) {
        return true;
    }
    // Symbolic cancellation such as `a-a` is folded by the printer; using the
    // same view keeps a coefficient that would display as `0` out of the
    // returned sequence.
    crate::symbolic::render::render(term, 10) == "0"
}

/// `sort(list)` orders a list, and `sort(p, x)` orders the terms of a
/// polynomial by descending powers of `x`. The second argument may also be a
/// list or set of variables, or the keyword `descending`.
fn sort_command(children: &[Term]) -> Option<Term> {
    let (target, option) = match children {
        [target] => (target, None),
        [target, option] => (target, Some(option)),
        _ => return None,
    };
    match target {
        Term::Call(kind, items) if kind == "list" || kind == "exprseq" => {
            let mut items = items.clone();
            let descending = matches!(option, Some(Term::Var(name)) if name == "descending");
            items.sort_by(compare_terms);
            if descending {
                items.reverse();
            }
            Some(Term::Call(kind.clone(), items))
        }
        Term::Call(kind, _) if kind == "set" => Some(target.clone()),
        _ => sort_polynomial(target, option),
    }
}

fn compare_terms(left: &Term, right: &Term) -> Ordering {
    if let (Term::Num(a), Term::Num(b)) = (left, right) {
        let (a_re, a_im) = a.float_parts();
        let (b_re, b_im) = b.float_parts();
        return a_re
            .partial_cmp(&b_re)
            .unwrap_or(Ordering::Equal)
            .then(a_im.partial_cmp(&b_im).unwrap_or(Ordering::Equal));
    }
    if let (Term::Var(a), Term::Var(b)) = (left, right) {
        return a.cmp(b);
    }
    crate::symbolic::render::render(left, 10)
        .cmp(&crate::symbolic::render::render(right, 10))
}

fn sort_polynomial(term: &Term, option: Option<&Term>) -> Option<Term> {
    let variables = match option {
        None => crate::symbolic::factor::free_variables(term),
        Some(Term::Var(name)) if name == "descending" => {
            crate::symbolic::factor::free_variables(term)
        }
        Some(Term::Var(name)) => vec![name.clone()],
        Some(Term::Call(kind, items)) if kind == "list" || kind == "set" => items
            .iter()
            .map(|item| match item {
                Term::Var(name) => Some(name.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    let expanded = crate::symbolic::expand::expand(term);
    let mut terms = Vec::new();
    collect_additive_terms(&expanded, false, &mut terms);
    if terms.len() < 2 {
        return Some(expanded);
    }
    terms.sort_by(|(left_negative, left), (right_negative, right)| {
        let left_key = polynomial_key(left, &variables);
        let right_key = polynomial_key(right, &variables);
        let total_left: i64 = left_key.iter().sum();
        let total_right: i64 = right_key.iter().sum();
        total_right
            .cmp(&total_left)
            .then_with(|| {
                for (a, b) in left_key.iter().zip(right_key.iter()) {
                    let order = b.cmp(a);
                    if order != Ordering::Equal {
                        return order;
                    }
                }
                Ordering::Equal
            })
            .then_with(|| compare_terms(right, left))
            .then_with(|| left_negative.cmp(right_negative))
    });
    let mut result: Option<Term> = None;
    for (negative, term) in terms {
        result = Some(match result {
            None if negative => Term::Op(OpKind::Neg, vec![term]),
            None => term,
            Some(sum) if negative => Term::Op(OpKind::Sub, vec![sum, term]),
            Some(sum) => Term::Op(OpKind::Add, vec![sum, term]),
        });
    }
    Some(result.unwrap_or_else(|| Term::Num(Value::from_int(0))))
}

fn collect_additive_terms(term: &Term, negative: bool, out: &mut Vec<(bool, Term)>) {
    match term {
        Term::Op(OpKind::Add, args) => {
            for arg in args {
                collect_additive_terms(arg, negative, out);
            }
        }
        Term::Op(OpKind::Sub, args) if !args.is_empty() => {
            collect_additive_terms(&args[0], negative, out);
            for arg in &args[1..] {
                collect_additive_terms(arg, !negative, out);
            }
        }
        Term::Op(OpKind::Neg, args) => {
            for arg in args {
                collect_additive_terms(arg, !negative, out);
            }
        }
        _ => out.push((negative, term.clone())),
    }
}

fn polynomial_key(term: &Term, variables: &[String]) -> Vec<i64> {
    variables
        .iter()
        .map(|variable| power_in(term, variable))
        .collect()
}

fn power_in(term: &Term, variable: &str) -> i64 {
    match term {
        Term::Var(name) if name == variable => 1,
        Term::Op(OpKind::Mul, args) => args.iter().map(|arg| power_in(arg, variable)).sum(),
        Term::Op(OpKind::Pow, args) if args.len() == 2 => {
            if matches!(&args[0], Term::Var(name) if name == variable)
                && let Some(exponent) = integer_value(&args[1])
            {
                i64::try_from(exponent).unwrap_or(0)
            } else {
                0
            }
        }
        Term::Op(OpKind::Neg, args) => args.first().map_or(0, |arg| power_in(arg, variable)),
        _ => 0,
    }
}

/// `indets(expr)` — the set of names appearing in `expr`. The two-argument
/// form keeps the ones whose surface type matches, as in `indets(e, name)`.
fn indets(children: &[Term]) -> Option<Term> {
    let (expression, filter) = match children {
        [expression] => (expression, None),
        [expression, filter] => (expression, Some(filter)),
        _ => return None,
    };
    let mut names: Vec<Term> = Vec::new();
    collect_indets(expression, filter, &mut names);
    names.sort_by(|left, right| {
        crate::symbolic::render::render(left, 10).cmp(&crate::symbolic::render::render(right, 10))
    });
    names.dedup();
    Some(Term::Call("set".to_owned(), names))
}

/// The default `indets` type is `name`, so function calls are not listed unless
/// the caller asks for `function` (or a type that the call itself matches).
fn collect_indets(term: &Term, filter: Option<&Term>, out: &mut Vec<Term>) {
    match term {
        Term::Var(name) if !matches!(name.as_str(), "true" | "false" | "FAIL" | "undefined") => {
            if filter.is_none() || filter.is_some_and(|f| crate::symbolic::types::is_type(term, f)) {
                out.push(term.clone());
            }
        }
        Term::Call(name, args) => {
            if filter.is_some_and(|f| crate::symbolic::types::is_type(term, f))
                && !matches!(
                    name.as_str(),
                    "list" | "set" | "exprseq" | "eq" | "lt" | "le" | "gt" | "ge" | "ne" | "and" | "or" | "not"
                )
            {
                out.push(term.clone());
            }
            for arg in args {
                collect_indets(arg, filter, out);
            }
        }
        Term::Op(_, args) => {
            for arg in args {
                collect_indets(arg, filter, out);
            }
        }
        // Numbers and constants are not indeterminates, even when a numeric
        // type would match them; `indets` reports names and functions only.
        _ => {}
    }
}

/// `depends(expr, x, ...)` — whether `expr` depends on any of the given names.
/// With no variable argument it returns the indeterminates of `expr`.
fn depends_command(children: &[Term]) -> Option<Term> {
    let (expression, targets) = children.split_first()?;
    if targets.is_empty() {
        return indets(std::slice::from_ref(expression));
    }
    let mut names = Vec::new();
    collect_dependency_names(targets, &mut names);
    let variables = free_variables(expression);
    Some(boolean(
        names.iter().any(|target| variables.iter().any(|var| var == target)),
    ))
}

fn collect_dependency_names(terms: &[Term], out: &mut Vec<String>) {
    for term in terms {
        match term {
            Term::Var(name) => out.push(name.clone()),
            Term::Call(kind, items) if kind == "list" || kind == "set" => {
                collect_dependency_names(items, out);
            }
            _ => {}
        }
    }
}

/// `has(expr, target)` — whether `target` occurs anywhere in `expr`, itself
/// included. A list or set as the second argument asks whether any member
/// occurs, matching Maple's treatment.
fn has(children: &[Term]) -> Option<Term> {
    let [expression, targets] = children else {
        return None;
    };
    let found = match targets {
        Term::Call(kind, items) if kind == "list" || kind == "set" => {
            items.iter().any(|item| contains_term(expression, item))
        }
        _ => contains_term(expression, targets),
    };
    Some(boolean(found))
}

fn contains_term(term: &Term, target: &Term) -> bool {
    if term == target {
        return true;
    }
    match term {
        Term::Op(_, args) | Term::Call(_, args) => {
            args.iter().any(|arg| contains_term(arg, target))
        }
        _ => false,
    }
}

/// `subsop(i=val, expr)` — replace operand `i`; a list/set entry set to `NULL`
/// is removed, mirroring Maple's list surgery.
fn subsop(children: &[Term]) -> Option<Term> {
    let (expression, replacements) = children.split_last()?;
    if replacements.is_empty() {
        return None;
    }
    let mut result = expression.clone();
    for replacement in replacements {
        let (index, value) = subsop_binding(replacement)?;
        if index == 0 {
            result = subsop_head(&result, value)?;
        } else {
            result = subsop_operand(&result, index, value)?;
        }
    }
    Some(keep(result))
}

/// Reads the `i=value` binding of `subsop`. The left side is a position, so it
/// is a number rather than the name `as_equation` expects.
fn subsop_binding(term: &Term) -> Option<(usize, &Term)> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let index = match &args[0] {
        Term::Num(Value::Exact(value)) if value.den == 1 => usize::try_from(value.num).ok()?,
        Term::Var(name) => name.trim().parse().ok()?,
        _ => return None,
    };
    Some((index, &args[1]))
}

fn subsop_head(term: &Term, value: &Term) -> Option<Term> {
    match term {
        Term::Call(_, args) => match value {
            Term::Var(name) => Some(Term::Call(name.clone(), args.clone())),
            _ => None,
        },
        _ => None,
    }
}

fn subsop_operand(term: &Term, index: usize, value: &Term) -> Option<Term> {
    if let Term::Call(kind, items) = term
        && (kind == "list" || kind == "set" || kind == "exprseq")
    {
        if index > items.len() {
            return None;
        }
        let mut items = items.clone();
        if matches!(value, Term::Var(name) if name == "NULL") {
            items.remove(index - 1);
        } else {
            items[index - 1] = value.clone();
        }
        return Some(Term::Call(kind.clone(), items));
    }
    let (kind, mut items) = match term {
        Term::Op(kind, args) => (Some(*kind), args.clone()),
        Term::Call(_, args) => (None, args.clone()),
        _ => return None,
    };
    if index > items.len() {
        return None;
    }
    items[index - 1] = value.clone();
    match kind {
        Some(kind) => Some(Term::Op(kind, items)),
        None => {
            if let Term::Call(name, _) = term {
                Some(Term::Call(name.clone(), items))
            } else {
                None
            }
        }
    }
}

/// `evalindets(expr, type, f)` — applies `f` to every subexpression whose
/// surface type matches. `f` may be a user procedure or a built-in function
/// name; an unknown name is kept as an unevaluated call.
fn evalindets(children: &[Term]) -> Option<Term> {
    let [expression, filter, function] = children else {
        return None;
    };
    let Term::Var(function) = function else {
        return None;
    };
    Some(eval_indets(expression, filter, function))
}

fn eval_indets(term: &Term, filter: &Term, function: &str) -> Term {
    let rebuilt = match term {
        Term::Op(kind, args) => Term::Op(
            *kind,
            args.iter()
                .map(|arg| eval_indets(arg, filter, function))
                .collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter()
                .map(|arg| eval_indets(arg, filter, function))
                .collect(),
        ),
        _ => term.clone(),
    };
    if crate::symbolic::types::is_type(&rebuilt, filter) {
        apply_named_function(function, rebuilt)
    } else {
        rebuilt
    }
}

fn apply_named_function(function: &str, argument: Term) -> Term {
    if crate::symbolic::userproc::is_defined(function)
        && let Some(answer) =
            crate::symbolic::userproc::call(function, std::slice::from_ref(&argument))
    {
        return answer;
    }
    let arguments = std::slice::from_ref(&argument);
    if crate::packages::handles(function)
        && let Some(answer) = crate::packages::command(function, arguments)
    {
        return answer;
    }
    if let Some(answer) = command(function, arguments) {
        return answer;
    }
    keep(Term::Call(function.to_owned(), vec![argument]))
}

/// `subs(x=val, expr)` — substitute `val` for `x` in `expr`, written in Maple's
/// equation form: `subs(x=2, x^2+1)` is `5`.
fn subs(children: &[Term]) -> Option<Term> {
    if children.len() != 2 {
        return None;
    }
    let binding = &children[0];
    let expr = &children[1];
    let (name, value) = match binding {
        Term::Call(bname, args) if bname == "eq" && args.len() == 2 => {
            if let Term::Var(bound) = &args[0] {
                (bound, &args[1])
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(keep(substitute(expr, name, value)))
}

/// algsubs(pattern=replacement, expr) performs algebraic substitution.
/// Polynomial patterns are reduced modulo pattern-replacement, so x^2=y turns
/// x^4 into y^2; non-polynomial patterns fall back to structural and power
/// matching.
fn algsubs(children: &[Term]) -> Option<Term> {
    let [binding, expression] = children else {
        return None;
    };
    let Term::Call(name, args) = binding else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let (pattern, replacement) = (&args[0], &args[1]);
    let answer = algsubs_polynomial(expression, pattern, replacement)
        .unwrap_or_else(|| algsubs_structural(expression, pattern, replacement));
    Some(keep(answer))
}

fn algsubs_polynomial(expression: &Term, pattern: &Term, replacement: &Term) -> Option<Term> {
    let relation = Term::Op(
        OpKind::Sub,
        vec![pattern.clone(), replacement.clone()],
    );
    for variable in crate::symbolic::factor::free_variables(pattern) {
        let Some(relation) = coefficients_term(&relation, &variable) else {
            continue;
        };
        let relation = trim_term_coefficients(relation);
        if term_degree(&relation) == Some(0) {
            continue;
        }
        let Some(expression_coefficients) = coefficients_term(expression, &variable) else {
            continue;
        };
        let (_, remainder) = poly_divmod_term(
            &trim_term_coefficients(expression_coefficients),
            &relation,
        );
        if let Some(answer) = term_polynomial(&remainder, &variable) {
            return Some(simplify_coefficient(answer));
        }
    }
    None
}

fn algsubs_structural(term: &Term, pattern: &Term, replacement: &Term) -> Term {
    if term == pattern {
        return replacement.clone();
    }
    if let Some(answer) = algsubs_power(term, pattern, replacement) {
        return answer;
    }
    match term {
        Term::Op(kind, args) => Term::Op(
            *kind,
            args.iter()
                .map(|arg| algsubs_structural(arg, pattern, replacement))
                .collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter()
                .map(|arg| algsubs_structural(arg, pattern, replacement))
                .collect(),
        ),
        _ => term.clone(),
    }
}

fn algsubs_power(term: &Term, pattern: &Term, replacement: &Term) -> Option<Term> {
    let (pattern_base, pattern_exponent) = match pattern {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => (&args[0], &args[1]),
        _ => return None,
    };
    let pattern_exponent = integer_value(pattern_exponent)?;
    if pattern_exponent <= 1 {
        return None;
    }
    let (base, exponent) = match term {
        Term::Op(OpKind::Pow, args) if args.len() == 2 => (&args[0], &args[1]),
        _ => return None,
    };
    if base != pattern_base {
        return None;
    }
    let exponent = integer_value(exponent)?;
    if exponent < pattern_exponent || exponent % pattern_exponent != 0 {
        return None;
    }
    let quotient = exponent / pattern_exponent;
    if quotient == 1 {
        return Some(replacement.clone());
    }
    Some(simplify_coefficient(Term::Op(
        OpKind::Pow,
        vec![
            replacement.clone(),
            Term::Num(Value::from_int(quotient)),
        ],
    )))
}

// ---------------------------------------------------------------------------
// collect
// ---------------------------------------------------------------------------

/// `collect(p, x)` and `collect(p, x, func)` — `p` gathered by powers of `x`,
/// with the coefficients of each power added together:
/// `collect(x^2+a*x+x, x)` is `x^2+(a+1)*x`. The three-argument form applies
/// `func` to every coefficient, so `collect(zero, x, normal)` can reduce it.
fn collect(children: &[Term]) -> Option<Term> {
    use crate::symbolic::collect::CollectForm;

    if children.is_empty() {
        return None;
    }
    // Shorthand: collect(expr, funcName) collects by functions whose name is funcName.
    if children.len() == 2 {
        if let Term::Var(func_name) = &children[1] {
            if coefficient_function(func_name).is_none() {
                let indets = find_function_indeterminates(&children[0], func_name);
                if !indets.is_empty() {
                    return Some(crate::symbolic::collect::collect_with(
                        &children[0],
                        &indets,
                        CollectForm::Recursive,
                        |c| c,
                    ));
                }
            }
        }
    }

    let (polynomial, indets_arg, form, func_arg) = match children {
        [p, x] => (p, x, CollectForm::Recursive, None),
        [p, x, third] => {
            if let Some(form) = collect_form(third) {
                (p, x, form, None)
            } else {
                (p, x, CollectForm::Recursive, Some(third))
            }
        }
        [p, x, third, fourth] => {
            let form = collect_form(third)?;
            (p, x, form, Some(fourth))
        }
        _ => return None,
    };

    let (indeterminates, _default_form) = parse_collect_indeterminates(indets_arg)?;
    let transform: Box<dyn Fn(Term) -> Term> = if let Some(func_arg) = func_arg {
        let Term::Var(name) = func_arg else {
            return None;
        };
        let f = coefficient_function(name.as_str())?;
        Box::new(f)
    } else {
        Box::new(|c: Term| c)
    };

    Some(crate::symbolic::collect::collect_with(
        polynomial,
        &indeterminates,
        form,
        move |c| transform(c),
    ))
}

fn collect_form(term: &Term) -> Option<crate::symbolic::collect::CollectForm> {
    let Term::Var(name) = term else { return None };
    match name.as_str() {
        "recursive" => Some(crate::symbolic::collect::CollectForm::Recursive),
        "distributed" => Some(crate::symbolic::collect::CollectForm::Distributed),
        _ => None,
    }
}

fn parse_collect_indeterminates(
    term: &Term,
) -> Option<(Vec<Term>, Option<crate::symbolic::collect::CollectForm>)> {
    match term {
        Term::Call(kind, items) if kind == "list" => {
            let mut indets = Vec::new();
            for item in items {
                if !is_collect_indeterminate(item) {
                    return None;
                }
                indets.push(item.clone());
            }
            Some((indets, None))
        }
        Term::Call(kind, items) if kind == "set" => {
            let mut indets = Vec::new();
            for item in items {
                if !is_collect_indeterminate(item) {
                    return None;
                }
                indets.push(item.clone());
            }
            Some((indets, None))
        }
        Term::Var(_) | Term::Call(_, _) => Some((vec![term.clone()], None)),
        _ => None,
    }
}

fn is_collect_indeterminate(term: &Term) -> bool {
    match term {
        Term::Var(_) => true,
        Term::Call(_, _) => true,
        _ => false,
    }
}

fn find_function_indeterminates(expr: &Term, func_name: &str) -> Vec<Term> {
    let mut found: Vec<Term> = Vec::new();
    collect_function_indeterminates(expr, func_name, &mut found);
    // dedupe preserving order
    let mut deduped: Vec<Term> = Vec::new();
    for t in found {
        if !deduped.iter().any(|d| d == &t) {
            deduped.push(t);
        }
    }
    deduped
}

fn collect_function_indeterminates(term: &Term, func_name: &str, out: &mut Vec<Term>) {
    match term {
        Term::Call(name, _) if name == func_name => out.push(term.clone()),
        Term::Op(_, args) | Term::Call(_, args) => {
            for arg in args {
                collect_function_indeterminates(arg, func_name, out);
            }
        }
        _ => {}
    }
}

/// The coefficient transformations Maple accepts as `collect`'s third/fourth
/// argument. An unknown name leaves the call unevaluated.
fn coefficient_function(name: &str) -> Option<fn(Term) -> Term> {
    match name {
        "normal" => Some(simplify_coefficient),
        "simplify" => Some(full_simplify),
        "factor" => Some(|term| crate::symbolic::factor::factor(&term)),
        "expand" => Some(|term| crate::symbolic::expand::expand(&term)),
        _ => None,
    }
}

/// `simplify` applied to a coefficient: the identities, then rational
/// cancellation. The collected input is already expanded, so `normal` runs
/// first to put the coefficient over one denominator.
fn full_simplify(term: Term) -> Term {
    let normalized = identity::simplify(&crate::symbolic::normal::normal(&term));
    identity::simplify(&crate::symbolic::normal::simplify_rational(&normalized))
}

// ---------------------------------------------------------------------------
// combine
// ---------------------------------------------------------------------------

/// `combine(f[, opt])` — folds trig/log/exp products and, with the
/// `conjugate` option, pushes `conjugate` over products/sums/powers.
fn combine(children: &[Term]) -> Option<Term> {
    match children {
        [expr] => Some(crate::symbolic::combine::combine(expr)),
        [expr, Term::Var(option)] if option == "conjugate" => {
            Some(crate::symbolic::combine::combine_conjugate(expr))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// factor
// ---------------------------------------------------------------------------

/// `factor(p)` — writes `p` as a product of factors, picking out common
/// monomial content, rational roots and the square and cube identities.
fn factor_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(crate::symbolic::factor::factor(&children[0]))
}

// ---------------------------------------------------------------------------
// normal
// ---------------------------------------------------------------------------

/// `normal(f)` — one fraction in lowest terms, numerator and denominator
/// expanded.
fn normal_command(children: &[Term]) -> Option<Term> {
    if children.len() != 1 {
        return None;
    }
    Some(crate::symbolic::normal::normal(&children[0]))
}

// ---------------------------------------------------------------------------
// convert
// ---------------------------------------------------------------------------

/// `float(expr[, digits])` — Maple's exact-to-software-float conversion, the
/// standalone spelling of `convert(expr, float[, digits])`.
fn float_command(children: &[Term]) -> Option<Term> {
    if !(1..=2).contains(&children.len()) {
        return None;
    }
    let digits = match children.get(1) {
        None => None,
        Some(Term::Num(value)) => requested_digits(value),
        Some(Term::Var(name)) => name.parse::<usize>().ok(),
        _ => None,
    };
    Some(crate::symbolic::convert::convert_float(
        &children[0],
        digits,
    ))
}

/// identify(float) recognizes a decimal as a simple closed form such as a
/// rational, pi, e, sqrt(n), ln(2), ln(10), or a small rational multiple of
/// one of those constants. Constants collapse during top-level evaluation, so
/// the pi/e/log candidates come back at float precision.
fn identify_command(children: &[Term]) -> Option<Term> {
    let [expression] = children else {
        return None;
    };
    let value = value_of(expression)?;
    if value.is_exact() {
        return Some(expression.clone());
    }
    let (real, imaginary) = value.float_parts();
    if imaginary != 0.0 {
        return Some(expression.clone());
    }
    let tolerance = 1e-7 * real.abs().max(1.0);
    let known = [
        (Term::Const("pi"), std::f64::consts::PI),
        (Term::Const("e"), std::f64::consts::E),
        (identify_sqrt(2), 2.0_f64.sqrt()),
        (identify_sqrt(3), 3.0_f64.sqrt()),
        (identify_sqrt(5), 5.0_f64.sqrt()),
        (identify_sqrt(7), 7.0_f64.sqrt()),
        (identify_sqrt(10), 10.0_f64.sqrt()),
        (identify_ln(2), 2.0_f64.ln()),
        (identify_ln(10), 10.0_f64.ln()),
    ];
    for (candidate, expected) in known {
        if (real - expected).abs() <= tolerance {
            return Some(candidate);
        }
    }
    let pi_tolerance = tolerance / std::f64::consts::PI.max(1.0);
    if let Some(ratio) =
        rational_approximation(real / std::f64::consts::PI, 64, pi_tolerance)
    {
        return Some(rational_multiple(Term::Const("pi"), ratio));
    }
    for radicand in 2_i128..=20 {
        let root = (radicand as f64).sqrt();
        let root_tolerance = tolerance / root.abs().max(1.0);
        if let Some(ratio) = rational_approximation(real / root, 16, root_tolerance) {
            return Some(rational_multiple(identify_sqrt(radicand), ratio));
        }
    }
    if let Some(ratio) = rational_approximation(real, 1_000_000, tolerance) {
        return Some(Term::Num(Value::Exact(ratio)));
    }
    Some(expression.clone())
}

fn identify_sqrt(radicand: i128) -> Term {
    Term::Call(
        "sqrt".to_owned(),
        vec![Term::Num(Value::from_int(radicand))],
    )
}

fn identify_ln(argument: i128) -> Term {
    Term::Call(
        "ln".to_owned(),
        vec![Term::Num(Value::from_int(argument))],
    )
}

fn rational_multiple(constant: Term, rational: Rat) -> Term {
    if rational.num == 0 {
        return Term::Num(Value::from_int(0));
    }
    coefficient_product(Term::Num(Value::Exact(rational)), constant)
}

/// The first continued-fraction convergent within tolerance, provided its
/// denominator stays within maximum_denominator.
fn rational_approximation(
    value: f64,
    maximum_denominator: i128,
    tolerance: f64,
) -> Option<Rat> {
    if !value.is_finite() {
        return None;
    }
    let mut current = value;
    let mut h_previous = 0_i128;
    let mut h = 1_i128;
    let mut k_previous = 1_i128;
    let mut k = 0_i128;
    for _ in 0..64 {
        let whole = current.floor();
        if !whole.is_finite() || whole.abs() > i128::MAX as f64 {
            return None;
        }
        let whole = whole as i128;
        let h_next = whole.checked_mul(h)?.checked_add(h_previous)?;
        let k_next = whole.checked_mul(k)?.checked_add(k_previous)?;
        if k_next == 0 || k_next.abs() > maximum_denominator {
            return None;
        }
        let candidate = Rat::new(h_next, k_next)?;
        if (candidate.to_f64() - value).abs() <= tolerance {
            return Some(candidate);
        }
        let remainder = current - whole as f64;
        if remainder.abs() < f64::EPSILON {
            return None;
        }
        current = 1.0 / remainder;
        h_previous = h;
        h = h_next;
        k_previous = k;
        k = k_next;
    }
    None
}

/// `convert(expr, form[, var])` — rewrites `expr` into `form`, the way
/// Maple's `convert` does.
fn convert_command(children: &[Term]) -> Option<Term> {
    // Maple quotes the form name in its help (`convert(n, 'base', beta)`);
    // both the bare and quoted spellings select a conversion.
    let form = match children.get(1) {
        Some(Term::Var(name)) => name.as_str(),
        Some(Term::Call(name, args)) if name == "uneval" => match args.as_slice() {
            [Term::Var(name)] => name.as_str(),
            _ => return None,
        },
        _ => return None,
    };
    if form == "base" {
        if !(3..=4).contains(&children.len()) {
            return None;
        }
        return crate::symbolic::convert::convert_base(&children[0], &children[2..]);
    }
    if form == "units" {
        return crate::symbolic::convert::convert_units(children);
    }
    // `float` takes an optional digit count rather than a variable.
    if form == "float" || form == "sfloat" {
        if !(2..=3).contains(&children.len()) {
            return None;
        }
        let digits = match children.get(2) {
            Some(Term::Num(value)) => requested_digits(value),
            Some(Term::Var(name)) => name.parse::<usize>().ok(),
            _ => None,
        };
        return Some(crate::symbolic::convert::convert_float(
            &children[0],
            digits,
        ));
    }
    // `hex` only accepts the number and the form name.
    if form == "hex" || form == "hexadecimal" {
        if children.len() != 2 {
            return None;
        }
        return Some(crate::symbolic::convert::convert_hex(&children[0]));
    }
    // `octal` takes an optional digit count rather than a variable.
    if form == "octal" {
        if !(2..=3).contains(&children.len()) {
            return None;
        }
        let digits = match children.get(2) {
            Some(Term::Num(value)) => requested_digits(value),
            Some(Term::Var(name)) => name.parse::<usize>().ok(),
            _ => None,
        };
        return Some(crate::symbolic::convert::convert_octal(
            &children[0],
            digits,
        ));
    }
    // `binary` takes an optional digit count rather than a variable, so its
    // third argument is numeric (or a numeric string) instead of a name.
    if form == "decimal" {
        if children.len() != 3 {
            return None;
        }
        return Some(crate::symbolic::convert::convert_decimal(
            &children[0],
            &children[2],
        ));
    }
    if form == "binary" {
        if !(2..=3).contains(&children.len()) {
            return None;
        }
        let digits = match children.get(2) {
            Some(Term::Num(value)) => requested_digits(value),
            Some(Term::Var(name)) => name.parse::<usize>().ok(),
            _ => None,
        };
        return Some(crate::symbolic::convert::convert_binary(
            &children[0],
            digits,
        ));
    }
    if !(2..=3).contains(&children.len()) {
        return None;
    }
    let variable = match children.get(2) {
        Some(Term::Var(name)) => Some(name.as_str()),
        _ => None,
    };
    Some(crate::symbolic::convert::convert(
        &children[0],
        form,
        variable,
    ))
}

/// A positive integer passed as a `convert` precision argument.
fn requested_digits(value: &Value) -> Option<usize> {
    match value {
        Value::Exact(rational) if rational.den == 1 && rational.num > 0 => {
            usize::try_from(rational.num).ok()
        }
        Value::Float(number) if number.is_finite() && *number > 0.0 => Some(*number as usize),
        _ => None,
    }
}

fn charfcn_command(children: &[Term]) -> Option<Term> {
    let [set, point] = children else {
        return None;
    };
    if let Term::Call(name, bounds) = set
        && name == ".."
        && bounds.len() == 2
    {
        let Some(value) = value_of(point) else {
            return Some(Term::Call("charfcn".to_owned(), children.to_vec()));
        };
        let Some(lo) = value_of(&bounds[0]) else {
            return Some(Term::Call("charfcn".to_owned(), children.to_vec()));
        };
        let Some(hi) = value_of(&bounds[1]) else {
            return Some(Term::Call("charfcn".to_owned(), children.to_vec()));
        };
        let inside = lo.to_f64() <= value.to_f64() && value.to_f64() <= hi.to_f64();
        return Some(Term::Num(Value::from_int(i128::from(inside))));
    }
    let elements = match set {
        Term::Call(name, items) if name == "set" || name == "list" => items.as_slice(),
        _ => return Some(Term::Call("charfcn".to_owned(), children.to_vec())),
    };
    let Some(point_value) = value_of(point) else {
        return Some(Term::Call("charfcn".to_owned(), children.to_vec()));
    };
    for element in elements {
        let Some(element_value) = value_of(element) else {
            return Some(Term::Call("charfcn".to_owned(), children.to_vec()));
        };
        if element_value == point_value {
            return Some(Term::Num(Value::from_int(1)));
        }
    }
    Some(Term::Num(Value::from_int(0)))
}

/// `polar(expr)` — the two-argument polar representation.
fn polar_command(children: &[Term]) -> Option<Term> {
    let [term] = children else {
        return None;
    };
    Some(crate::symbolic::convert::to_polar(term))
}

// ---------------------------------------------------------------------------
// polynomial arithmetic (top-level command dispatch)
// ---------------------------------------------------------------------------

/// `rem`, `quo` and `divide` on univariate polynomials.
///
/// Maple's calling sequences are `rem(a, b, x)`, `rem(a, b, x, 'q')`,
/// `quo(a, b, x)`, `quo(a, b, x, 'r')` and `divide(a, b, x[, 'q'])`. The
/// optional name receives the other half of the division. The two-argument
/// forms infer the variable from the inputs, and numeric arguments keep the
/// historical floating-point `rem`/`quo` behaviour.
fn polynomial_division_command(name: &str, children: &[Term]) -> Option<Term> {
    // The numeric two-argument form has no polynomial variable to infer.
    if let [dividend, divisor] = children
        && numeric_term(dividend)
        && numeric_term(divisor)
    {
        return match name {
            "rem" | "quo" => numeric_builtin(name, children),
            "divide" => {
                let remainder = numeric_builtin("rem", children)?;
                Some(boolean(is_zero_term(&remainder)))
            }
            _ => None,
        };
    }

    let (dividend, divisor, variable, assignment) = division_arguments(children)?;

    // Exact rational coefficients take the dense `Rat` path.
    if let (Some(dividend), Some(divisor)) = (
        coefficients(dividend, &variable),
        coefficients(divisor, &variable),
    ) {
        if divisor.iter().all(|value| value.num == 0) {
            return Some(division_by_zero(name));
        }
        let (quotient, remainder) = poly_divmod(&dividend, &divisor)?;
        return Some(division_answer(
            name,
            poly_to_term(&quotient, &variable),
            poly_to_term(&remainder, &variable),
            assignment,
        ));
    }

    // Coefficients may still hold other variables, as in
    // `rem(a*x^2+b*x+c, x-1, x)`.
    let (Some(dividend), Some(divisor)) = (
        coefficients_term(dividend, &variable),
        coefficients_term(divisor, &variable),
    ) else {
        return Some(division_error(
            name,
            &format!("arguments should be polynomials in {variable}"),
        ));
    };
    if divisor.iter().all(is_zero_term) {
        return Some(division_by_zero(name));
    }
    let (quotient, remainder) = poly_divmod_term(&dividend, &divisor);
    let (Some(quotient), Some(remainder)) = (
        term_polynomial(&quotient, &variable),
        term_polynomial(&remainder, &variable),
    ) else {
        return Some(division_error(name, "polynomial degree is too large"));
    };
    Some(division_answer(
        name,
        quotient,
        remainder,
        assignment,
    ))
}

/// Assembles the answer and, when a quoted name was supplied, binds the other
/// half of the division. Maple assigns from `divide` only when the division is
/// exact, so a non-exact `divide(a, b, 'q')` leaves `q` untouched.
fn division_answer(
    name: &str,
    quotient: Term,
    remainder: Term,
    assignment: Option<String>,
) -> Term {
    let exact = is_zero_term(&remainder);
    let (answer, other) = match name {
        "rem" => (remainder, quotient),
        "quo" => (quotient, remainder),
        "divide" => (boolean(exact), quotient),
        _ => (remainder, quotient),
    };
    if let Some(bound) = assignment
        && (name != "divide" || exact)
    {
        queue_assignment(bound, other);
    }
    answer
}

/// `rem` and `quo` report a zero divisor; `divide` simply answers `false`,
/// because nothing is divisible by the zero polynomial.
fn division_by_zero(name: &str) -> Term {
    if name == "divide" {
        boolean(false)
    } else {
        division_error(name, "division by zero")
    }
}

fn division_error(name: &str, message: &str) -> Term {
    Term::Call(
        "__error".to_owned(),
        vec![Term::Var(format!("{name}: {message}"))],
    )
}

fn pseudo_division_command(name: &str, children: &[Term]) -> Option<Term> {
    let (dividend, divisor, variable, m_name, q_name) = pseudo_division_arguments(children)?;
    let (Some(dividend), Some(divisor)) = (
        coefficients_term(dividend, &variable),
        coefficients_term(divisor, &variable),
    ) else {
        return Some(division_error(
            name,
            &format!("arguments should be polynomials in {variable}"),
        ));
    };
    if divisor.iter().all(is_zero_term) {
        return Some(division_error(name, "division by zero"));
    }
    let sparse = name == "sprem";
    let (quotient, remainder, multiplier) =
        pseudo_divmod_term(&dividend, &divisor, sparse)?;
    let quotient = term_polynomial(&quotient, &variable)?;
    let remainder = term_polynomial(&remainder, &variable)?;
    if let Some(bound) = m_name {
        queue_assignment(bound, multiplier);
    }
    if let Some(bound) = q_name {
        queue_assignment(bound, quotient);
    }
    Some(remainder)
}

fn pseudo_division_arguments(
    children: &[Term],
) -> Option<(&Term, &Term, String, Option<String>, Option<String>)> {
    match children {
        [dividend, divisor] => Some((
            dividend,
            divisor,
            single_variable(&children[..2])?,
            None,
            None,
        )),
        [dividend, divisor, variable] => {
            let Term::Var(variable) = variable else {
                return None;
            };
            Some((dividend, divisor, variable.clone(), None, None))
        }
        [dividend, divisor, variable, m_name] => {
            let Term::Var(variable) = variable else {
                return None;
            };
            Some((
                dividend,
                divisor,
                variable.clone(),
                assignment_name(m_name),
                None,
            ))
        }
        [dividend, divisor, variable, m_name, q_name] => {
            let Term::Var(variable) = variable else {
                return None;
            };
            Some((
                dividend,
                divisor,
                variable.clone(),
                assignment_name(m_name),
                assignment_name(q_name),
            ))
        }
        _ => None,
    }
}

fn scale_poly_term(coefficients: &[Term], scalar: &Term) -> Vec<Term> {
    coefficients
        .iter()
        .map(|coefficient| coefficient_product(scalar.clone(), coefficient.clone()))
        .collect()
}

fn pseudo_divmod_term(
    dividend: &[Term],
    divisor: &[Term],
    sparse: bool,
) -> Option<(Vec<Term>, Vec<Term>, Term)> {
    let divisor = trim_term_coefficients(divisor.to_vec());
    let db = term_degree(&divisor)?;
    let lc_b = divisor.last()?.clone();
    let mut remainder = trim_term_coefficients(dividend.to_vec());
    let Some(da) = term_degree(&remainder) else {
        return Some((
            vec![zero_term()],
            vec![zero_term()],
            Term::Num(Value::from_int(1)),
        ));
    };
    if da < db {
        return Some((
            vec![zero_term()],
            remainder,
            Term::Num(Value::from_int(1)),
        ));
    }
    let delta = da - db + 1;
    let mut quotient = vec![zero_term(); delta.max(1)];
    let mut multiplier = Term::Num(Value::from_int(1));
    let mut done = 0usize;
    loop {
        let Some(dr) = term_degree(&remainder) else {
            break;
        };
        if dr < db {
            break;
        }
        if !sparse && done >= delta {
            break;
        }
        let shift = dr - db;
        let lc_r = remainder.last()?.clone();
        remainder = scale_poly_term(&remainder, &lc_b);
        quotient = scale_poly_term(&quotient, &lc_b);
        if shift >= quotient.len() {
            quotient.resize(shift + 1, zero_term());
        }
        quotient[shift] = coefficient_sum(quotient[shift].clone(), lc_r.clone());
        for (index, coefficient) in divisor.iter().enumerate() {
            let target = index + shift;
            if target >= remainder.len() {
                remainder.resize(target + 1, zero_term());
            }
            remainder[target] = coefficient_difference(
                remainder[target].clone(),
                coefficient_product(lc_r.clone(), coefficient.clone()),
            );
        }
        // The leading term cancels by construction.
        if dr < remainder.len() {
            remainder[dr] = zero_term();
        }
        remainder = trim_term_coefficients(remainder);
        multiplier = coefficient_product(multiplier, lc_b.clone());
        done += 1;
    }
    if !sparse {
        while done < delta {
            remainder = trim_term_coefficients(scale_poly_term(&remainder, &lc_b));
            quotient = scale_poly_term(&quotient, &lc_b);
            multiplier = coefficient_product(multiplier, lc_b.clone());
            done += 1;
        }
    }
    Some((
        trim_term_coefficients(quotient),
        trim_term_coefficients(remainder),
        multiplier,
    ))
}

/// `gcdex(a, b, x)` — the extended Euclidean algorithm: answers `[g, s, t]`
/// with `g = s*a + t*b`. The five-argument form binds `s` and `t` to quoted
/// names and returns only `g`. Numeric arguments use the integer version.
fn gcdex(children: &[Term]) -> Option<Term> {
    let (left, right, variable, names) = match children {
        [left, right] => (left, right, None, None),
        [left, right, variable] => (left, right, Some(variable), None),
        [left, right, variable, s, t] => (
            left,
            right,
            Some(variable),
            Some((assignment_name(s)?, assignment_name(t)?)),
        ),
        _ => return None,
    };
    let variable = match variable {
        Some(Term::Var(name)) => name.clone(),
        None => {
            let vars = crate::symbolic::factor::free_variables(left);
            let others = crate::symbolic::factor::free_variables(right);
            let all = crate::symbolic::factor::free_variables(&Term::Op(
                OpKind::Add,
                vec![left.clone(), right.clone()],
            ));
            if all.len() == 1 {
                all[0].clone()
            } else if vars.is_empty() && others.is_empty() {
                return gcdex_integers(left, right, names);
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let a = crate::symbolic::convert::coefficients_term(left, &variable)?;
    let b = crate::symbolic::convert::coefficients_term(right, &variable)?;
    let (g, s, t) = extended_gcd_poly(&a, &b);
    let (g, s, t) = normalize_gcd_answer(g, s, t);
    if let Some((s_name, t_name)) = names {
        queue_assignment(s_name, keep(term_polynomial(&s, &variable)?));
        queue_assignment(t_name, keep(term_polynomial(&t, &variable)?));
        return term_polynomial(&g, &variable).map(keep);
    }
    Some(Term::Call(
        "list".to_owned(),
        vec![
            keep(term_polynomial(&g, &variable)?),
            keep(term_polynomial(&s, &variable)?),
            keep(term_polynomial(&t, &variable)?),
        ],
    ))
}

fn gcdex_integers(left: &Term, right: &Term, names: Option<(String, String)>) -> Option<Term> {
    let a = integer_value(left)?;
    let b = integer_value(right)?;
    let mut old_r = a;
    let mut r = b;
    let mut old_s = 1_i128;
    let mut s = 0_i128;
    let mut old_t = 0_i128;
    let mut t = 1_i128;
    while r != 0 {
        let q = old_r.checked_div(r)?;
        (old_r, r) = (r, old_r.checked_sub(q.checked_mul(r)?)?);
        (old_s, s) = (s, old_s.checked_sub(q.checked_mul(s)?)?);
        (old_t, t) = (t, old_t.checked_sub(q.checked_mul(t)?)?);
    }
    if old_r < 0 {
        old_r = old_r.checked_neg()?;
        old_s = old_s.checked_neg()?;
        old_t = old_t.checked_neg()?;
    }
    if let Some((s_name, t_name)) = names {
        queue_assignment(s_name, Term::Num(Value::from_int(old_s)));
        queue_assignment(t_name, Term::Num(Value::from_int(old_t)));
        return Some(Term::Num(Value::from_int(old_r)));
    }
    Some(Term::Call(
        "list".to_owned(),
        vec![
            Term::Num(Value::from_int(old_r)),
            Term::Num(Value::from_int(old_s)),
            Term::Num(Value::from_int(old_t)),
        ],
    ))
}

fn extended_gcd_poly(a: &[Term], b: &[Term]) -> (Vec<Term>, Vec<Term>, Vec<Term>) {
    let mut r0 = a.to_vec();
    let mut r1 = b.to_vec();
    let mut s0 = vec![Term::Num(Value::from_int(1))];
    let mut s1 = vec![zero_term()];
    let mut t0 = vec![zero_term()];
    let mut t1 = vec![Term::Num(Value::from_int(1))];
    let mut guard = r0.len().max(r1.len()) + 4;
    while term_degree(&r1).is_some() && guard > 0 {
        guard -= 1;
        let (q, remainder) = poly_divmod_term(&r0, &r1);
        let next_s1 = poly_sub_term(&s0, &poly_mul_term_vec(&q, &s1));
        let next_t1 = poly_sub_term(&t0, &poly_mul_term_vec(&q, &t1));
        r0 = std::mem::replace(&mut r1, remainder);
        s0 = std::mem::replace(&mut s1, next_s1);
        t0 = std::mem::replace(&mut t1, next_t1);
    }
    (r0, s0, t0)
}

fn normalize_gcd_answer(
    mut g: Vec<Term>,
    mut s: Vec<Term>,
    mut t: Vec<Term>,
) -> (Vec<Term>, Vec<Term>, Vec<Term>) {
    let Some(leading) = g.last() else {
        return (g, s, t);
    };
    let Term::Num(Value::Exact(value)) = leading else {
        return (g, s, t);
    };
    if value.num < 0 {
        g = poly_negate(&g);
        s = poly_negate(&s);
        t = poly_negate(&t);
    }
    (g, s, t)
}

fn poly_negate(coefficients: &[Term]) -> Vec<Term> {
    coefficients
        .iter()
        .map(|coefficient| coefficient_negate(coefficient.clone()))
        .collect()
}

fn coefficient_negate(term: Term) -> Term {
    if let Term::Num(value) = term {
        Term::Num(value.neg())
    } else {
        Term::Op(OpKind::Neg, vec![term])
    }
}

fn poly_mul_term_vec(left: &[Term], right: &[Term]) -> Vec<Term> {
    let mut result = vec![zero_term(); left.len() + right.len().saturating_sub(1)];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            result[i + j] = coefficient_sum(result[i + j].clone(), coefficient_product(a.clone(), b.clone()));
        }
    }
    trim_term_coefficients(result)
}

fn poly_sub_term(left: &[Term], right: &[Term]) -> Vec<Term> {
    let length = left.len().max(right.len());
    let mut result = Vec::with_capacity(length);
    for index in 0..length {
        let a = left.get(index).cloned().unwrap_or_else(zero_term);
        let b = right.get(index).cloned().unwrap_or_else(zero_term);
        result.push(coefficient_difference(a, b));
    }
    trim_term_coefficients(result)
}

// ---------------------------------------------------------------------------
// polynomial division with symbolic coefficients
// ---------------------------------------------------------------------------

/// Long division whose coefficients may still contain other variables.
///
/// The dense `Rat` path in [`crate::symbolic::factor::poly_divmod`] cannot read
/// `a*x^2+b*x+c` in `x`, so this variant keeps every coefficient as a term and
/// simplifies after each operation.
fn poly_divmod_term(dividend: &[Term], divisor: &[Term]) -> (Vec<Term>, Vec<Term>) {
    let divisor = trim_term_coefficients(divisor.to_vec());
    let leading = divisor.last().cloned().unwrap_or_else(zero_term);
    let divisor_degree = term_degree(&divisor).unwrap_or(0);
    let mut remainder = trim_term_coefficients(dividend.to_vec());
    let mut quotient = vec![zero_term(); remainder.len().saturating_sub(divisor.len()) + 1];
    // Long division removes one degree per step. The counter also stops a
    // pathological coefficient that fails to cancel instead of looping.
    let mut remaining_steps = remainder.len().max(divisor.len()) + 1;

    while let Some(remainder_degree) = term_degree(&remainder) {
        if remainder_degree < divisor_degree || remaining_steps == 0 {
            break;
        }
        remaining_steps -= 1;
        let shift = remainder_degree - divisor_degree;
        let factor = coefficient_quotient(
            remainder.last().cloned().unwrap_or_else(zero_term),
            leading.clone(),
        );
        quotient[shift] = coefficient_sum(quotient[shift].clone(), factor.clone());
        for (index, coefficient) in divisor.iter().enumerate() {
            let target = index + shift;
            if target >= remainder.len() {
                remainder.resize(target + 1, zero_term());
            }
            remainder[target] = coefficient_difference(
                remainder[target].clone(),
                coefficient_product(factor.clone(), coefficient.clone()),
            );
        }
        remainder = trim_term_coefficients(remainder);
    }
    (trim_term_coefficients(quotient), remainder)
}

/// Rebuilds a polynomial term from its coefficient vector, highest power first.
fn term_polynomial(coefficients: &[Term], variable: &str) -> Option<Term> {
    let mut sum = zero_term();
    for (power, coefficient) in coefficients.iter().enumerate().rev() {
        if is_zero_term(coefficient) {
            continue;
        }
        let power = u32::try_from(power).ok()?;
        let monomial = monomial_term(&[variable.to_owned()], &[power]);
        let term = if power == 0 {
            coefficient.clone()
        } else if is_one_term(coefficient) {
            monomial
        } else {
            coefficient_product(coefficient.clone(), monomial)
        };
        sum = coefficient_sum(sum, term);
    }
    Some(sum)
}

fn zero_term() -> Term {
    Term::Num(Value::from_int(0))
}

fn is_one_term(term: &Term) -> bool {
    matches!(term, Term::Num(Value::Exact(value)) if value.num == 1 && value.den == 1)
}

fn trim_term_coefficients(mut coefficients: Vec<Term>) -> Vec<Term> {
    while coefficients.last().is_some_and(is_zero_term) {
        coefficients.pop();
    }
    if coefficients.is_empty() {
        coefficients.push(zero_term());
    }
    coefficients
}

fn term_degree(coefficients: &[Term]) -> Option<usize> {
    coefficients
        .iter()
        .rposition(|coefficient| !is_zero_term(coefficient))
}

fn coefficient_sum(left: Term, right: Term) -> Term {
    if let (Term::Num(a), Term::Num(b)) = (&left, &right) {
        return Term::Num(a.add(*b));
    }
    if is_zero_term(&left) {
        return right;
    }
    if is_zero_term(&right) {
        return left;
    }
    simplify_coefficient(Term::Op(OpKind::Add, vec![left, right]))
}

fn coefficient_difference(left: Term, right: Term) -> Term {
    if let (Term::Num(a), Term::Num(b)) = (&left, &right) {
        return Term::Num(a.sub(*b));
    }
    if is_zero_term(&right) {
        return left;
    }
    simplify_coefficient(Term::Op(OpKind::Sub, vec![left, right]))
}

fn coefficient_product(left: Term, right: Term) -> Term {
    if let (Term::Num(a), Term::Num(b)) = (&left, &right) {
        return Term::Num(a.mul(*b));
    }
    if is_zero_term(&left) || is_zero_term(&right) {
        return zero_term();
    }
    if is_one_term(&left) {
        return right;
    }
    if is_one_term(&right) {
        return left;
    }
    simplify_coefficient(Term::Op(OpKind::Mul, vec![left, right]))
}

fn coefficient_quotient(numerator: Term, denominator: Term) -> Term {
    if let (Term::Num(a), Term::Num(b)) = (&numerator, &denominator)
        && !b.is_zero()
    {
        return Term::Num(a.div(*b));
    }
    if is_one_term(&denominator) {
        return numerator;
    }
    simplify_coefficient(Term::Op(OpKind::Div, vec![numerator, denominator]))
}

fn simplify_coefficient(term: Term) -> Term {
    identity::simplify(&crate::symbolic::normal::normal(&term))
}

/// `with(package, ...)` — makes package exports available as short names.
/// Package commands are already callable unqualified in this calculator, so
/// this returns the requested/exported names in Maple-like form.
fn with_command(children: &[Term]) -> Option<Term> {
    let Some(Term::Var(package)) = children.first() else {
        return Some(Term::Call("with".to_owned(), children.to_vec()));
    };
    let Some(pkg) = crate::packages::PACKAGES
        .iter()
        .find(|pkg| pkg.name == package.as_str())
    else {
        return Some(Term::Call("with".to_owned(), children.to_vec()));
    };
    if children.len() == 1 {
        let names = pkg
            .commands
            .iter()
            .map(|name| Term::Var((*name).to_owned()))
            .collect();
        return Some(Term::Call("list".to_owned(), names));
    }
    let mut out = Vec::new();
    for child in &children[1..] {
        let Term::Var(name) = child else {
            return Some(Term::Call("with".to_owned(), children.to_vec()));
        };
        if !pkg.commands.contains(&name.as_str()) {
            return Some(Term::Call("with".to_owned(), children.to_vec()));
        }
        out.push(Term::Var(name.clone()));
    }
    Some(Term::Call("list".to_owned(), out))
}

/// Splits the arguments of `rem`/`quo`/`divide` into the two operands, the
/// polynomial variable, and an optional quoted assignment name.
fn division_arguments(children: &[Term]) -> Option<(&Term, &Term, String, Option<String>)> {
    match children {
        [dividend, divisor] => {
            let variable = single_variable(children)?;
            Some((dividend, divisor, variable, None))
        }
        [dividend, divisor, third] => {
            if let Some(bound) = quoted_assignment_name(third) {
                // The quoted name is not part of the polynomial, so infer the
                // variable from the two operands alone.
                let variable = single_variable(&children[..2])?;
                Some((dividend, divisor, variable, Some(bound)))
            } else {
                let Term::Var(variable) = third else {
                    return None;
                };
                Some((dividend, divisor, variable.clone(), None))
            }
        }
        [dividend, divisor, variable, assignment] => {
            let Term::Var(variable) = variable else {
                return None;
            };
            let bound = assignment_name(assignment)?;
            Some((dividend, divisor, variable.clone(), Some(bound)))
        }
        _ => None,
    }
}

/// Only a quoted `'q'` is an assignment in the three-argument form; a bare
/// name there is the polynomial variable.
fn quoted_assignment_name(term: &Term) -> Option<String> {
    match term {
        Term::Call(name, args) if name == "uneval" && args.len() == 1 => {
            let Term::Var(bound) = &args[0] else {
                return None;
            };
            Some(bound.clone())
        }
        _ => None,
    }
}

/// True when the term has no free symbols and can be folded to a number.
fn numeric_term(term: &Term) -> bool {
    collapse(term).ok().flatten().is_some()
}

/// Runs a numeric fallback through the ordinary builtins, so `rem(48, 18)`
/// keeps its historical float-remainder behaviour even when only the symbolic
/// pipeline is in use.
fn numeric_builtin(name: &str, children: &[Term]) -> Option<Term> {
    let args = children
        .iter()
        .map(|term| collapse(term).ok().flatten())
        .collect::<Option<Vec<_>>>()?;
    crate::symbolic::builtins::call_builtin(name, &args)
        .ok()
        .map(Term::Num)
}

/// `irem(m, n, 'q')` and `iquo(m, n, 'r')` — integer division with the other
/// half assigned to a name. Symbol operands leave the call unevaluated; a
/// numeric operand that is not an integer is Maple's invalid-input error.
fn integer_division_command(name: &str, children: &[Term]) -> Option<Term> {
    if ![2, 3].contains(&children.len()) {
        return None;
    }
    let bound = children
        .get(2)
        .and_then(assignment_name)
        .filter(|_| children.len() == 3);
    if children.len() == 3 && bound.is_none() {
        return None;
    }

    let (Some(a), Some(b)) = (
        collapse(&children[0]).ok().flatten(),
        collapse(&children[1]).ok().flatten(),
    ) else {
        return None;
    };
    let (Value::Exact(x), Value::Exact(y)) = (a, b) else {
        return Some(integer_division_error(name, "expected integers"));
    };
    if x.den != 1 || y.den != 1 {
        return Some(integer_division_error(name, "expected integers"));
    }
    if y.num == 0 {
        return Some(integer_division_error(name, "division by zero"));
    }
    let quotient = x.num.checked_div(y.num)?;
    let remainder = x.num.checked_sub(quotient.checked_mul(y.num)?)?;
    if let Some(bound) = bound {
        let other = if name == "irem" { quotient } else { remainder };
        queue_assignment(bound, Term::Num(Value::from_int(other)));
    }
    let answer = if name == "irem" { remainder } else { quotient };
    Some(Term::Num(Value::from_int(answer)))
}

fn integer_division_error(name: &str, message: &str) -> Term {
    Term::Call(
        "__error".to_owned(),
        vec![Term::Var(format!("{name}: {message}"))],
    )
}

/// The single free variable shared by all arguments, if there is exactly one.
fn single_variable(children: &[Term]) -> Option<String> {
    let mut names = std::collections::BTreeSet::new();
    for child in children {
        names.extend(free_variables(child));
    }
    if names.len() == 1 {
        names.into_iter().next()
    } else {
        None
    }
}

/// `fdiscont` — numerically find discontinuities (full Maple form).
/// Maple: `fdiscont(f, domain, res, ivar, eqns)`
pub fn fdiscont_command(children: &[Term]) -> Option<Term> {
    crate::symbolic::numerical::fdiscont_command(children)
}

/// `discont` / `fdiscont` — find discontinuities (simplified).
/// Maple: `fdiscont(f, domain, res, ivar, eqns)`
pub fn discont_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    // Accept 2-5 arguments matching Maple's fdiscont signature
    if !(2..=5).contains(&children.len()) {
        return None;
    }
    Some(Term::Call("discont".to_owned(), children.to_vec()))
}

/// `iscont` — test continuity on an interval.
/// Maple: `iscont(expr, x = a .. b)` / `iscont(expr, x = a .. b, 'closed')` / `iscont(expr, x = a .. b, 'open')`
pub fn iscont_command(children: &[Term]) -> Option<Term> {
    if children.len() < 2 || children.len() > 4 {
        return None;
    }
    Some(Term::Call("iscont".to_owned(), children.to_vec()))
}
