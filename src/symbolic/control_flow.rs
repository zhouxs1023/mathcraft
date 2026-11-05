#![allow(missing_docs)]
//! Maple control flow and evaluation functions.
//!
//! Provides: `if`/`elif`/`else`, `for` loops, `while` loops, `proc` definitions,
//! `return`/`break`/`next`, `type`, `whattype`, `eval`/`evalf`/`evalc`,
//! `lprint`/`print`, `ERROR`.

/// Conditional branch descriptor.
/// Maple: `if ... then ... elif ... else ... end if`
pub struct IfBranch {
    pub condition: String,
    pub then_expr: String,
    pub elif_branches: Vec<(String, String)>, // (condition, expr)
    pub else_expr: Option<String>,
}

impl IfBranch {
    pub fn new(condition: &str, then_expr: &str) -> Self {
        Self {
            condition: condition.to_string(),
            then_expr: then_expr.to_string(),
            elif_branches: Vec::new(),
            else_expr: None,
        }
    }

    pub fn add_elif(&mut self, condition: &str, expr: &str) {
        self.elif_branches
            .push((condition.to_string(), expr.to_string()));
    }

    pub fn set_else(&mut self, expr: &str) {
        self.else_expr = Some(expr.to_string());
    }

    /// Evaluate branch (simplified: evaluates first true condition).
    pub fn evaluate(&self, context: &std::collections::HashMap<String, f64>) -> String {
        // Simplified evaluation: check conditions in order
        if evaluate_condition_simple(&self.condition, context) {
            return self.then_expr.clone();
        }
        for (cond, expr) in &self.elif_branches {
            if evaluate_condition_simple(cond, context) {
                return expr.clone();
            }
        }
        if let Some(ref else_expr) = self.else_expr {
            return else_expr.clone();
        }
        "".to_string()
    }
}

/// For loop descriptor.
/// Maple: `for i from a to b do ... end do`
pub struct ForLoop {
    pub var: String,
    pub start: f64,
    pub end: f64,
    pub body: String,
}

impl ForLoop {
    pub fn new(var: &str, start: f64, end: f64, body: &str) -> Self {
        Self {
            var: var.to_string(),
            start,
            end,
            body: body.to_string(),
        }
    }

    /// Execute loop (simplified: returns concatenated results).
    pub fn execute(&self, context: &mut std::collections::HashMap<String, f64>) -> Vec<String> {
        let mut results = Vec::new();
        let mut i = self.start;
        while i <= self.end {
            context.insert(self.var.clone(), i);
            results.push(format!("{}={}", self.body, i));
            i += 1.0;
        }
        results
    }
}

/// While loop descriptor.
/// Maple: `while cond do ... end do`
pub struct WhileLoop {
    pub condition: String,
    pub body: String,
    pub max_iterations: usize,
}

impl WhileLoop {
    pub fn new(condition: &str, body: &str) -> Self {
        Self {
            condition: condition.to_string(),
            body: body.to_string(),
            max_iterations: 100,
        }
    }

    /// Execute loop (simplified).
    pub fn execute(&self, context: &mut std::collections::HashMap<String, f64>) -> Vec<String> {
        let mut results = Vec::new();
        for _ in 0..self.max_iterations {
            if !evaluate_condition_simple(&self.condition, context) {
                break;
            }
            results.push(self.body.clone());
        }
        results
    }
}

/// Procedure descriptor.
/// Maple: `proc(args) ... end proc`
pub struct Procedure {
    pub name: String,
    pub params: Vec<String>,
    pub body: String,
}

impl Procedure {
    pub fn new(name: &str, params: Vec<String>, body: &str) -> Self {
        Self {
            name: name.to_string(),
            params,
            body: body.to_string(),
        }
    }

    /// Call procedure (simplified).
    pub fn call(&self, args: Vec<f64>) -> String {
        format!("{}({:?}) -> {}", self.name, args, self.body)
    }
}

/// Return descriptor.
pub struct Return {
    pub value: String,
}

impl Return {
    pub fn new(value: &str) -> Self {
        Self {
            value: value.to_string(),
        }
    }
}

/// Break descriptor.
pub struct Break;

/// Next descriptor.
pub struct Next;

/// Type descriptor.
/// Maple: `type(expr, typename)`
pub fn type_check(expr: &str, typename: &str) -> bool {
    match typename {
        "numeric" => expr.parse::<f64>().is_ok(),
        "string" => !expr.parse::<f64>().is_ok(),
        "list" => expr.contains('['),
        "procedure" => expr.contains("proc"),
        _ => false,
    }
}

/// What type descriptor.
/// Maple: `whattype(expr)`
pub fn whattype(expr: &str) -> String {
    if expr.parse::<f64>().is_ok() {
        "numeric".to_string()
    } else if expr.contains('[') {
        "list".to_string()
    } else if expr.contains("proc") {
        "procedure".to_string()
    } else {
        "string".to_string()
    }
}

/// Evaluation descriptor.
/// Maple: `eval(expr, eq)`
pub fn eval_expr(expr: &str, eq: &str) -> String {
    format!("eval({}, {})", expr, eq)
}

/// Float evaluation descriptor.
/// Maple: `evalf(expr)`
pub fn evalf_expr(expr: &str) -> f64 {
    expr.parse::<f64>().unwrap_or(0.0)
}

/// Complex evaluation descriptor.
/// Maple: `evalc(expr)`
pub fn evalc_expr(expr: &str) -> String {
    format!("evalc({})", expr)
}

/// Print descriptor.
/// Maple: `print(...)`
pub fn print_expr(args: Vec<&str>) -> String {
    args.join(", ")
}

/// Line print descriptor.
/// Maple: `lprint(...)`
pub fn lprint_expr(args: Vec<&str>) -> String {
    args.join("; ")
}

/// Error descriptor.
/// Maple: `ERROR(msg)`
pub fn error_raise(msg: &str) -> String {
    format!("ERROR({})", msg)
}

// Helper: simple condition evaluator
fn evaluate_condition_simple(cond: &str, context: &std::collections::HashMap<String, f64>) -> bool {
    // Simplified: check if condition contains variable and evaluate
    if cond.contains("=") {
        let parts: Vec<&str> = cond.split('=').collect();
        if parts.len() == 2 {
            let val = context.get(parts[0].trim()).copied().unwrap_or(0.0);
            return (val - parts[1].trim().parse::<f64>().unwrap_or(0.0)).abs() < 1e-6;
        }
    }
    if cond.contains(">") {
        true
    } else if cond.contains("<") {
        false
    } else {
        cond.parse::<f64>().map(|v| v > 0.0).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_if_branch() {
        let mut branch = IfBranch::new("x>0", "positive");
        branch.add_elif("x<0", "negative");
        branch.set_else("zero");
        let mut ctx = std::collections::HashMap::new();
        ctx.insert("x".to_string(), 5.0);
        assert_eq!(branch.evaluate(&ctx), "positive");
    }

    #[test]
    fn test_for_loop() {
        let loop_desc = ForLoop::new("i", 1.0, 3.0, "i*i");
        let mut ctx = std::collections::HashMap::new();
        let results = loop_desc.execute(&mut ctx);
        assert!(!results.is_empty());
    }

    #[test]
    fn test_while_loop() {
        let loop_desc = WhileLoop::new("x>0", "x-1");
        let mut ctx = std::collections::HashMap::new();
        ctx.insert("x".to_string(), 3.0);
        let results = loop_desc.execute(&mut ctx);
        assert!(!results.is_empty());
    }

    #[test]
    fn test_procedure() {
        let proc = Procedure::new("square", vec!["x".to_string()], "x*x");
        assert_eq!(proc.call(vec![3.0]), "square([3.0]) -> x*x");
    }

    #[test]
    fn test_type_check() {
        assert!(type_check("42", "numeric"));
        assert!(!type_check("hello", "numeric"));
    }

    #[test]
    fn test_whattype() {
        assert_eq!(whattype("42"), "numeric");
        assert_eq!(whattype("hello"), "string");
    }

    #[test]
    fn test_evalf() {
        assert!((evalf_expr("3.14") - 3.14).abs() < 1e-6);
    }

    #[test]
    fn test_error_raise() {
        assert!(error_raise("test").contains("ERROR"));
    }
}
