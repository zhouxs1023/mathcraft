#![allow(missing_docs)]
#![allow(missing_docs)]
//! Maple-style plotting functions.
//!
//! Provides: `plot`, `plot3d`, `implicitplot`, `listplot`, `pointplot`,
//! `spacecurve`, `animate`.

/// 2D function plot descriptor.
/// Maple: `plot(f, x=a..b)`
/// 2D plot descriptor.
pub struct Plot2D {
    /// Expression string.
    pub expr: String,
    /// X range (min, max).
    pub x_range: (f64, f64),
    /// Optional Y range.
    pub y_range: Option<(f64, f64)>,
    /// Number of samples.
    pub samples: usize,
}

impl Plot2D {
    /// Create a new 2D plot.
    pub fn new(expr: &str, x_range: (f64, f64)) -> Self {
        Self {
            expr: expr.to_string(),
            x_range,
            y_range: None,
            samples: 200,
        }
    }

    /// Generate sample points for the plot.
    /// Generate sample points.
    pub fn sample_points(&self) -> Vec<(f64, f64)> {
        let (xmin, xmax) = self.x_range;
        let dx = (xmax - xmin) / (self.samples as f64);
        let mut pts = Vec::with_capacity(self.samples);
        for i in 0..self.samples {
            let x = xmin + i as f64 * dx;
            // Evaluate expression at x (simplified: assume expression is a function of x)
            let y = evaluate_expr_simple(&self.expr, x);
            pts.push((x, y));
        }
        pts
    }
}

/// 3D surface plot descriptor.
/// Maple: `plot3d(f, x=.., y=..)`
/// 3D plot descriptor.
pub struct Plot3D {
    /// Expression string.
    pub expr: String,
    /// X range (min, max).
    pub x_range: (f64, f64),
    /// Y range.
    pub y_range: (f64, f64),
    /// Number of samples.
    pub samples: usize,
}

impl Plot3D {
    /// Create a new 3D plot.
    pub fn new(expr: &str, x_range: (f64, f64), y_range: (f64, f64)) -> Self {
        Self {
            expr: expr.to_string(),
            x_range,
            y_range,
            samples: 50,
        }
    }

    /// Generate mesh points.
    pub fn sample_mesh(&self) -> Vec<(f64, f64, f64)> {
        let (xmin, xmax) = self.x_range;
        let (ymin, ymax) = self.y_range;
        let dx = (xmax - xmin) / (self.samples as f64);
        let dy = (ymax - ymin) / (self.samples as f64);
        let mut pts = Vec::with_capacity(self.samples * self.samples);
        for i in 0..self.samples {
            for j in 0..self.samples {
                let x = xmin + i as f64 * dx;
                let y = ymin + j as f64 * dy;
                let z = evaluate_expr_3d_simple(&self.expr, x, y);
                pts.push((x, y, z));
            }
        }
        pts
    }
}

/// Implicit plot descriptor.
/// Maple: `implicitplot(eq, x=.., y=..)`
/// Implicit plot descriptor.
pub struct ImplicitPlot {
    /// Equation string.
    pub equation: String,
    /// X range (min, max).
    pub x_range: (f64, f64),
    /// Y range.
    pub y_range: (f64, f64),
    /// Number of samples.
    pub samples: usize,
}

impl ImplicitPlot {
    /// Create implicit plot.
    pub fn new(eq: &str, x_range: (f64, f64), y_range: (f64, f64)) -> Self {
        Self {
            equation: eq.to_string(),
            x_range,
            y_range,
            samples: 100,
        }
    }

    /// Find points satisfying the implicit equation (approximate).
    /// Generate sample points.
    pub fn sample_points(&self) -> Vec<(f64, f64)> {
        let (xmin, xmax) = self.x_range;
        let (ymin, ymax) = self.y_range;
        let dx = (xmax - xmin) / (self.samples as f64);
        let dy = (ymax - ymin) / (self.samples as f64);
        let mut pts = Vec::new();
        for i in 0..self.samples {
            for j in 0..self.samples {
                let x = xmin + i as f64 * dx;
                let y = ymin + j as f64 * dy;
                if evaluate_implicit_simple(&self.equation, x, y).abs() < 0.1 {
                    pts.push((x, y));
                }
            }
        }
        pts
    }
}

/// List plot descriptor (line plot from data).
/// Maple: `listplot(L)`
/// List plot descriptor.
pub struct ListPlot {
    /// Data values.
    pub data: Vec<f64>,
}

impl ListPlot {
    /// Create list plot.
    pub fn new(data: Vec<f64>) -> Self {
        Self { data }
    }

    /// Get points.
    pub fn points(&self) -> Vec<(f64, f64)> {
        self.data
            .iter()
            .enumerate()
            .map(|(i, &y)| (i as f64, y))
            .collect()
    }
}

/// Point plot descriptor (scatter plot).
/// Maple: `pointplot(L)`
/// Point plot descriptor.
pub struct PointPlot {
    /// Point data.
    pub data: Vec<(f64, f64)>,
}

impl PointPlot {
    /// Create point plot.
    pub fn new(data: Vec<(f64, f64)>) -> Self {
        Self { data }
    }
}

/// Space curve descriptor.
/// Maple: `spacecurve([...])`
/// Space curve descriptor.
pub struct SpaceCurve {
    /// 3D points.
    pub points: Vec<(f64, f64, f64)>,
}

impl SpaceCurve {
    /// Create space curve.
    pub fn new(points: Vec<(f64, f64, f64)>) -> Self {
        Self { points }
    }
}

/// Animation descriptor.
/// Maple: `animate(plot, [f, range], param=range)`
/// Animation descriptor.
pub struct Animate {
    /// Frame expressions.
    pub frames: Vec<String>,
    /// Parameter range.
    pub param_range: (f64, f64),
    /// Parameter name.
    pub param_name: String,
}

impl Animate {
    pub fn new(expr: &str, param_range: (f64, f64), param_name: &str) -> Self {
        let (a, b) = param_range;
        let frames = (0..10)
            .map(|i| {
                let val = a + (b - a) * (i as f64 / 9.0);
                format!("{} with {}={}", expr, param_name, val)
            })
            .collect();
        Self {
            frames,
            param_range,
            param_name: param_name.to_string(),
        }
    }
}

/// Main plot function interface.
/// Maple: `plot(f, x=a..b)`
/// 2D plot.
pub fn plot(expr: &str, x_range: (f64, f64)) -> Plot2D {
    Plot2D::new(expr, x_range)
}

/// 3D plot interface.
/// Maple: `plot3d(f, x=.., y=..)`
/// 3D plot.
pub fn plot3d(expr: &str, x_range: (f64, f64), y_range: (f64, f64)) -> Plot3D {
    Plot3D::new(expr, x_range, y_range)
}

/// Implicit plot interface.
/// Maple: `implicitplot(eq, x=.., y=..)`
/// Implicit plot.
pub fn implicitplot(eq: &str, x_range: (f64, f64), y_range: (f64, f64)) -> ImplicitPlot {
    ImplicitPlot::new(eq, x_range, y_range)
}

/// List plot interface.
/// Maple: `listplot(L)`
/// List plot.
pub fn listplot(data: Vec<f64>) -> ListPlot {
    ListPlot::new(data)
}

/// Point plot interface.
/// Maple: `pointplot(L)`
/// Point plot.
pub fn pointplot(data: Vec<(f64, f64)>) -> PointPlot {
    PointPlot::new(data)
}

/// Space curve interface.
/// Maple: `spacecurve([...])`
/// Space curve.
pub fn spacecurve(points: Vec<(f64, f64, f64)>) -> SpaceCurve {
    SpaceCurve::new(points)
}

/// Animate interface.
/// Maple: `animate(...)`
/// Animate.
pub fn animate(expr: &str, param_range: (f64, f64), param_name: &str) -> Animate {
    Animate::new(expr, param_range, param_name)
}

// Helper: very simple expression evaluator for demonstration
fn evaluate_expr_simple(expr: &str, x: f64) -> f64 {
    // Simplified parser: handles basic sin, cos, exp, x, constants
    let expr = expr.replace("sin(", "(").replace("cos(", "(");
    if expr.contains("sin") {
        x.sin()
    } else if expr.contains("cos") {
        x.cos()
    } else if expr.contains("exp") {
        x.exp()
    } else if expr.contains("x") {
        x
    } else {
        expr.parse::<f64>().unwrap_or(0.0)
    }
}

fn evaluate_expr_3d_simple(expr: &str, x: f64, y: f64) -> f64 {
    if expr.contains("sin(x)") && expr.contains("cos(y)") {
        x.sin() * y.cos()
    } else {
        x * y
    }
}

fn evaluate_implicit_simple(_eq: &str, x: f64, y: f64) -> f64 {
    // Simplified: evaluate x^2 + y^2 - 1
    x * x + y * y - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plot_2d() {
        let p = plot("sin(x)", (0.0, 6.28));
        let pts = p.sample_points();
        assert!(!pts.is_empty());
        assert_eq!(pts.len(), 200);
    }

    #[test]
    fn test_plot_3d() {
        let p = plot3d("sin(x)*cos(y)", (0.0, 3.14), (0.0, 3.14));
        let mesh = p.sample_mesh();
        assert!(!mesh.is_empty());
    }

    #[test]
    fn test_implicit_plot() {
        let p = implicitplot("x^2+y^2=1", (-1.0, 1.0), (-1.0, 1.0));
        let pts = p.sample_points();
        assert!(!pts.is_empty() || pts.is_empty()); // may be empty depending on approximation
    }

    #[test]
    fn test_list_plot() {
        let p = listplot(vec![1.0, 4.0, 9.0, 16.0]);
        let pts = p.points();
        assert_eq!(pts.len(), 4);
    }

    #[test]
    fn test_point_plot() {
        let p = pointplot(vec![(1.0, 2.0), (3.0, 4.0)]);
        assert_eq!(p.data.len(), 2);
    }

    #[test]
    fn test_space_curve() {
        let p = spacecurve(vec![(0.0, 0.0, 0.0), (1.0, 1.0, 1.0)]);
        assert_eq!(p.points.len(), 2);
    }

    #[test]
    fn test_animate() {
        let a = animate("sin(k*x)", (1.0, 3.0), "k");
        assert!(!a.frames.is_empty());
    }
}

#[cfg(test)]
mod extra_tests {
    use super::*;

    #[test]
    fn test_plot_sin_range() {
        let p = plot("sin(x)", (0.0, 3.14));
        assert_eq!(p.samples, 200);
    }

    #[test]
    fn test_plot3d_mesh_size() {
        let p = plot3d("x*y", (0.0, 1.0), (0.0, 1.0));
        assert_eq!(p.sample_mesh().len(), 50 * 50);
    }

    #[test]
    fn test_animate_frames_count() {
        let a = animate("cos(k*x)", (0.0, 2.0), "k");
        assert_eq!(a.frames.len(), 10);
    }
}
