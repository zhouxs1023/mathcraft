//! Maple-style `Optimization` package (numeric, partial).
//!
//! Provides small numeric solvers for common optimization forms. Unsupported or
//! non-numeric problems stay unevaluated (`None`) rather than returning a
//! guessed answer.

use crate::symbolic::numerical::{as_list, free_variables, number, substitute, variable};
use crate::symbolic::pipeline::Term;
use crate::symbolic::value::Value;

fn exprseq(items: Vec<Term>) -> Term {
    Term::Call("exprseq".to_owned(), items)
}

fn is_relation(name: &str) -> bool {
    matches!(name, "eq" | "lt" | "le" | "gt" | "ge" | "ne")
}

fn relation(name: &str, left: f64, right: f64) -> bool {
    match name {
        "eq" => (left - right).abs() <= 1e-9,
        "lt" => left < right - 1e-9,
        "le" => left <= right + 1e-9,
        "gt" => left > right + 1e-9,
        "ge" => left >= right - 1e-9,
        "ne" => (left - right).abs() > 1e-9,
        _ => false,
    }
}

fn eval_term_at(term: &Term, vars: &[String], point: &[f64]) -> Term {
    let mut out = term.clone();
    for (name, &value) in vars.iter().zip(point.iter()) {
        out = substitute(&out, name, &Term::Num(Value::from_f64(value)));
    }
    crate::symbolic::identity::simplify(&out)
}

fn objective_value(objective: &Term, vars: &[String], point: &[f64]) -> Option<f64> {
    let value = number(&eval_term_at(objective, vars, point))?;
    value.is_finite().then_some(value)
}

fn parse_range(term: &Term) -> Option<(f64, f64)> {
    match term {
        Term::Call(name, args) if name == ".." && args.len() == 2 => {
            Some((number(&args[0])?, number(&args[1])?))
        }
        _ => None,
    }
}

fn parse_var_range(term: &Term) -> Option<(String, f64, f64)> {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            let var = variable(&args[0])?.to_owned();
            let (lo, hi) = parse_range(&args[1])?;
            Some((var, lo, hi))
        }
        _ => None,
    }
}

fn parse_constraints(term: &Term) -> Vec<Term> {
    match term {
        Term::Call(name, args) if name == "set" || name == "list" || name == "and" => {
            let mut out = Vec::new();
            for arg in args {
                out.extend(parse_constraints(arg));
            }
            out
        }
        Term::Call(name, args) if is_relation(name) && args.len() == 2 => vec![term.clone()],
        _ => Vec::new(),
    }
}

fn collect_bounds(vars: &[String], constraints: &[Term]) -> (Vec<f64>, Vec<f64>) {
    let mut lo = vec![f64::NEG_INFINITY; vars.len()];
    let mut hi = vec![f64::INFINITY; vars.len()];
    for c in constraints {
        let Term::Call(name, args) = c else { continue; };
        if args.len() != 2 {
            continue;
        }
        if let Some(v) = variable(&args[0]) {
            if let Some(idx) = vars.iter().position(|x| x == v) {
                if let Some(n) = number(&args[1]) {
                    match name.as_str() {
                        "ge" | "gt" => lo[idx] = lo[idx].max(n),
                        "le" | "lt" => hi[idx] = hi[idx].min(n),
                        "eq" => {
                            lo[idx] = lo[idx].max(n);
                            hi[idx] = hi[idx].min(n);
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(v) = variable(&args[1]) {
            if let Some(idx) = vars.iter().position(|x| x == v) {
                if let Some(n) = number(&args[0]) {
                    match name.as_str() {
                        "le" | "lt" => lo[idx] = lo[idx].max(n),
                        "ge" | "gt" => hi[idx] = hi[idx].min(n),
                        "eq" => {
                            lo[idx] = lo[idx].max(n);
                            hi[idx] = hi[idx].min(n);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    (lo, hi)
}

fn clamp_point(point: &mut [f64], lo: &[f64], hi: &[f64]) {
    for i in 0..point.len() {
        if point[i] < lo[i] {
            point[i] = lo[i];
        }
        if point[i] > hi[i] {
            point[i] = hi[i];
        }
        if !point[i].is_finite() {
            point[i] = if lo[i].is_finite() && hi[i].is_finite() {
                0.5 * (lo[i] + hi[i])
            } else if lo[i].is_finite() {
                lo[i]
            } else if hi[i].is_finite() {
                hi[i]
            } else {
                0.0
            };
        }
    }
}

fn initial_point(vars: &[String], constraints: &[Term]) -> Vec<f64> {
    let (lo, hi) = collect_bounds(vars, constraints);
    let mut p = vec![0.0; vars.len()];
    for i in 0..vars.len() {
        p[i] = if lo[i].is_finite() && hi[i].is_finite() {
            0.5 * (lo[i] + hi[i])
        } else if lo[i].is_finite() {
            lo[i] + 1.0
        } else if hi[i].is_finite() {
            hi[i] - 1.0
        } else {
            0.0
        };
    }
    clamp_point(&mut p, &lo, &hi);
    p
}

fn holds_constraint(term: &Term, vars: &[String], point: &[f64]) -> Option<bool> {
    let evaled = eval_term_at(term, vars, point);
    match &evaled {
        Term::Call(name, args) if is_relation(name) && args.len() == 2 => {
            Some(relation(name, number(&args[0])?, number(&args[1])?))
        }
        Term::Var(name) if name == "true" => Some(true),
        Term::Var(name) if name == "false" => Some(false),
        _ => None,
    }
}

fn penalty(objective: &Term, vars: &[String], point: &[f64], constraints: &[Term], minimize: bool) -> Option<f64> {
    let base = objective_value(objective, vars, point)?;
    let mut pen = 0.0;
    for c in constraints {
        let Term::Call(name, args) = c else { continue; };
        if args.len() != 2 {
            continue;
        }
        let l = number(&eval_term_at(&args[0], vars, point))?;
        let r = number(&eval_term_at(&args[1], vars, point))?;
        let violation = match name.as_str() {
            "le" | "lt" => (l - r).max(0.0),
            "ge" | "gt" => (r - l).max(0.0),
            "eq" => (l - r).abs(),
            _ => 0.0,
        };
        pen += violation * violation;
    }
    let big = 1e6;
    Some(if minimize {
        base + big * pen
    } else {
        -base + big * pen
    })
}

fn nelder_mead(objective: &Term, vars: &[String], constraints: &[Term], minimize: bool) -> Option<(f64, Vec<f64>)> {
    let n = vars.len();
    if n == 0 || n > 8 {
        return None;
    }
    let start = initial_point(vars, constraints);
    let (lo, hi) = collect_bounds(vars, constraints);
    let mut simplex: Vec<Vec<f64>> = Vec::with_capacity(n + 1);
    simplex.push(start.clone());
    for i in 0..n {
        let mut p = start.clone();
        let step = if lo[i].is_finite() && hi[i].is_finite() {
            ((hi[i] - lo[i]) * 0.1).abs().max(0.5)
        } else {
            1.0
        };
        p[i] += step;
        clamp_point(&mut p, &lo, &hi);
        simplex.push(p);
    }
    let mut values: Vec<f64> = simplex
        .iter()
        .map(|p| penalty(objective, vars, p, constraints, minimize))
        .collect::<Option<_>>()?;

    let alpha = 1.0;
    let gamma = 2.0;
    let rho = 0.5;
    let sigma = 0.5;
    for _ in 0..5000 {
        let mut idx: Vec<usize> = (0..=n).collect();
        idx.sort_by(|&a, &b| values[a].partial_cmp(&values[b]).unwrap_or(std::cmp::Ordering::Equal));
        simplex = idx.iter().map(|&i| simplex[i].clone()).collect();
        values = idx.iter().map(|&i| values[i]).collect();

        let mut spread: f64 = 0.0;
        for d in 0..n {
            let minv = simplex.iter().map(|p| p[d]).fold(f64::INFINITY, f64::min);
            let maxv = simplex.iter().map(|p| p[d]).fold(f64::NEG_INFINITY, f64::max);
            spread = spread.max((maxv - minv).abs());
        }
        let vspread = (values[n] - values[0]).abs();
        if spread < 1e-8 && vspread < 1e-8 {
            break;
        }

        let mut centroid = vec![0.0; n];
        for i in 0..n {
            for d in 0..n {
                centroid[d] += simplex[i][d];
            }
        }
        for d in 0..n {
            centroid[d] /= n as f64;
        }

        let mut xr = vec![0.0; n];
        for d in 0..n {
            xr[d] = centroid[d] + alpha * (centroid[d] - simplex[n][d]);
        }
        clamp_point(&mut xr, &lo, &hi);
        let fr = penalty(objective, vars, &xr, constraints, minimize)?;

        if fr < values[n - 1] && fr >= values[0] {
            simplex[n] = xr;
            values[n] = fr;
            continue;
        }
        if fr < values[0] {
            let mut xe = vec![0.0; n];
            for d in 0..n {
                xe[d] = centroid[d] + gamma * (xr[d] - centroid[d]);
            }
            clamp_point(&mut xe, &lo, &hi);
            let fe = penalty(objective, vars, &xe, constraints, minimize)?;
            if fe < fr {
                simplex[n] = xe;
                values[n] = fe;
            } else {
                simplex[n] = xr;
                values[n] = fr;
            }
            continue;
        }
        let mut xc = vec![0.0; n];
        for d in 0..n {
            xc[d] = centroid[d] + rho * (simplex[n][d] - centroid[d]);
        }
        clamp_point(&mut xc, &lo, &hi);
        let fc = penalty(objective, vars, &xc, constraints, minimize)?;
        if fc < values[n] {
            simplex[n] = xc;
            values[n] = fc;
            continue;
        }
        let best = simplex[0].clone();
        for i in 1..=n {
            for d in 0..n {
                simplex[i][d] = best[d] + sigma * (simplex[i][d] - best[d]);
            }
            clamp_point(&mut simplex[i], &lo, &hi);
            values[i] = penalty(objective, vars, &simplex[i], constraints, minimize)?;
        }
    }

    let mut best_i = 0;
    for i in 1..=n {
        if values[i] < values[best_i] {
            best_i = i;
        }
    }
    let point = simplex[best_i].clone();
    let val = objective_value(objective, vars, &point)?;
    for c in constraints {
        if holds_constraint(c, vars, &point) == Some(false) {
            let Term::Call(name, args) = c else { return None; };
            if args.len() != 2 { return None; }
            let l = number(&eval_term_at(&args[0], vars, &point))?;
            let r = number(&eval_term_at(&args[1], vars, &point))?;
            let bad = match name.as_str() {
                "le" | "lt" => l > r + 1e-4,
                "ge" | "gt" => l + 1e-4 < r,
                "eq" => (l - r).abs() > 1e-4,
                _ => true,
            };
            if bad {
                return None;
            }
        }
    }
    Some((val, point))
}

fn solve_result(value: f64, vars: &[String], point: &[f64]) -> Term {
    let assigns: Vec<Term> = vars
        .iter()
        .zip(point.iter())
        .map(|(name, &v)| {
            Term::Call(
                "eq".to_owned(),
                vec![Term::Var(name.clone()), Term::Num(Value::from_f64(v))],
            )
        })
        .collect();
    exprseq(vec![
        Term::Num(Value::from_f64(value)),
        Term::Call("list".to_owned(), assigns),
    ])
}

fn is_option_like(term: &Term) -> bool {
    matches!(term, Term::Call(name, args) if name == "eq" && args.len() == 2 && matches!(&args[0], Term::Var(_)))
        && !matches!(term, Term::Call(name, args) if name == "eq" && args.len() == 2 && matches!(&args[1], Term::Call(r, _) if r == ".."))
}

fn parse_problem(children: &[Term]) -> Option<(Term, Vec<String>, Vec<Term>)> {
    if children.is_empty() {
        return None;
    }
    let objective = children[0].clone();
    let mut vars: Vec<String> = Vec::new();
    let mut constraints: Vec<Term> = Vec::new();
    let mut explicit_vars = false;

    for child in &children[1..] {
        if is_option_like(child) && parse_var_range(child).is_none() {
            continue;
        }
        if let Some((v, lo, hi)) = parse_var_range(child) {
            vars.push(v.clone());
            constraints.push(Term::Call(
                "ge".to_owned(),
                vec![Term::Var(v.clone()), Term::Num(Value::from_f64(lo))],
            ));
            constraints.push(Term::Call(
                "le".to_owned(),
                vec![Term::Var(v), Term::Num(Value::from_f64(hi))],
            ));
            explicit_vars = true;
            continue;
        }
        if let Some(items) = as_list(child) {
            let all_vars = !items.is_empty() && items.iter().all(|item| variable(item).is_some());
            if all_vars {
                vars = items
                    .iter()
                    .filter_map(|t| variable(t).map(str::to_owned))
                    .collect();
                explicit_vars = true;
                continue;
            }
            let mut used = false;
            for item in items {
                if let Some((v, lo, hi)) = parse_var_range(item) {
                    vars.push(v.clone());
                    constraints.push(Term::Call(
                        "ge".to_owned(),
                        vec![Term::Var(v.clone()), Term::Num(Value::from_f64(lo))],
                    ));
                    constraints.push(Term::Call(
                        "le".to_owned(),
                        vec![Term::Var(v), Term::Num(Value::from_f64(hi))],
                    ));
                    explicit_vars = true;
                    used = true;
                } else {
                    let cs = parse_constraints(item);
                    if !cs.is_empty() {
                        constraints.extend(cs);
                        used = true;
                    } else if let Some(v) = variable(item) {
                        vars.push(v.to_owned());
                        explicit_vars = true;
                        used = true;
                    }
                }
            }
            if used {
                continue;
            }
        }
        if let Some(v) = variable(child) {
            vars.push(v.to_owned());
            explicit_vars = true;
            continue;
        }
        let cs = parse_constraints(child);
        if !cs.is_empty() {
            constraints.extend(cs);
        }
    }

    if !explicit_vars {
        vars = free_variables(&objective);
        for c in &constraints {
            for v in free_variables(c) {
                if !vars.contains(&v) {
                    vars.push(v);
                }
            }
        }
        vars.sort();
        vars.dedup();
    } else {
        let mut seen = Vec::new();
        for v in vars {
            if !seen.contains(&v) {
                seen.push(v);
            }
        }
        vars = seen;
        for c in &constraints {
            for v in free_variables(c) {
                if !vars.contains(&v) {
                    vars.push(v);
                }
            }
        }
    }
    Some((objective, vars, constraints))
}

fn minimize_command(children: &[Term], minimize: bool) -> Option<Term> {
    let (objective, vars, constraints) = parse_problem(children)?;
    if vars.is_empty() {
        let val = number(&objective)?;
        return Some(exprseq(vec![
            Term::Num(Value::from_f64(val)),
            Term::Call("list".to_owned(), vec![]),
        ]));
    }
    let (_score, point) = nelder_mead(&objective, &vars, &constraints, minimize)?;
    let actual = objective_value(&objective, &vars, &point)?;
    Some(solve_result(actual, &vars, &point))
}

fn option_bool(children: &[Term], key: &str) -> Option<bool> {
    for child in children {
        if let Term::Call(name, args) = child {
            if name == "eq" && args.len() == 2 {
                if matches!(&args[0], Term::Var(n) if n == key) {
                    return match &args[1] {
                        Term::Var(v) if v == "true" => Some(true),
                        Term::Var(v) if v == "false" => Some(false),
                        _ => None,
                    };
                }
            }
        }
    }
    None
}

fn lpsolve_command(children: &[Term]) -> Option<Term> {
    // Numeric fallback for small linear programs. Options like assume are ignored
    // by parse_problem; only maximize is interpreted here.
    let minimize = !matches!(option_bool(children, "maximize"), Some(true));
    minimize_command(children, minimize)
}

fn collect_residuals(term: &Term) -> Vec<Term> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" => {
            let mut out = Vec::new();
            for arg in args {
                out.extend(collect_residuals(arg));
            }
            out
        }
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            vec![Term::Op(
                crate::dag::symbol::OpKind::Sub,
                vec![args[0].clone(), args[1].clone()],
            )]
        }
        _ => vec![term.clone()],
    }
}

fn lssolve_command(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    let residuals = collect_residuals(&children[0]);
    if residuals.is_empty() {
        return None;
    }
    let mut squares: Vec<Term> = Vec::new();
    for r in &residuals {
        squares.push(Term::Op(
            crate::dag::symbol::OpKind::Pow,
            vec![r.clone(), Term::Num(Value::from_int(2))],
        ));
    }
    let objective = if squares.len() == 1 {
        squares.pop().unwrap_or_else(|| Term::Num(Value::from_int(0)))
    } else {
        Term::Op(crate::dag::symbol::OpKind::Add, squares)
    };
    let mut problem = vec![objective];
    problem.extend(children.iter().skip(1).cloned());
    minimize_command(&problem, true)
}

fn nlpsolve_command(children: &[Term]) -> Option<Term> {
    let minimize = !matches!(option_bool(children, "maximize"), Some(true));
    minimize_command(children, minimize)
}

fn qpsolve_command(children: &[Term]) -> Option<Term> {
    // Numeric fallback for small quadratic programs. Supports the common
    // QPSolve(objective, constraints) form; options are best-effort.
    let minimize = !matches!(option_bool(children, "maximize"), Some(true));
    minimize_command(children, minimize)
}

fn interactive_command(_children: &[Term]) -> Option<Term> {
    // No GUI in this text calculator. Keep the call unevaluated-like as an
    // explicit inert descriptor rather than guessing.
    Some(Term::Call("Interactive".to_owned(), vec![]))
}

/// Dispatch Optimization package commands.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Minimize" => minimize_command(children, true),
        "Maximize" => minimize_command(children, false),
        "LPSolve" => lpsolve_command(children),
        "LSSolve" => lssolve_command(children),
        "NLPSolve" => nlpsolve_command(children),
        "QPSolve" => qpsolve_command(children),
        "Interactive" => interactive_command(children),
        _ => None,
    }
}
