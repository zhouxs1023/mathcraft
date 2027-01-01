//! Maple-style plotting commands (inert descriptors).
//!
//! The text calculator does not render graphics.  Each command validates its
//! arguments enough to reject obviously malformed calls and returns an inert
//! `PLOT(...)` / `PLOT3D(...)` descriptor that preserves the original call.
//! Unsupported forms return `None` so the expression stays unevaluated.

use crate::symbolic::pipeline::Term;

/// A 2D plot descriptor.
fn plot2d(name: &str, children: &[Term]) -> Term {
    Term::Call(
        "PLOT".to_owned(),
        vec![Term::Call(name.to_owned(), children.to_vec())],
    )
}

/// A 3D plot descriptor.
fn plot3d(name: &str, children: &[Term]) -> Term {
    Term::Call(
        "PLOT3D".to_owned(),
        vec![Term::Call(name.to_owned(), children.to_vec())],
    )
}

fn is_range(term: &Term) -> bool {
    matches!(term, Term::Call(name, args) if name == ".." && args.len() == 2)
}

fn equation_has_range(term: &Term) -> bool {
    matches!(term, Term::Call(name, args) if name == "eq" && args.len() == 2 && is_range(&args[1]))
}

fn has_range_arg(children: &[Term]) -> bool {
    children
        .iter()
        .any(|child| equation_has_range(child) || is_range(child))
}

fn range_count(children: &[Term]) -> usize {
    children
        .iter()
        .filter(|child| equation_has_range(child) || is_range(child))
        .count()
}

fn list_items(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" => Some(args),
        _ => None,
    }
}

fn looks_numeric_matrix(term: &Term) -> bool {
    let Some(rows) = list_items(term) else {
        return false;
    };
    !rows.is_empty() && rows.iter().all(|row| list_items(row).is_some())
}

fn contains_3d_plot(term: &Term) -> bool {
    match term {
        Term::Call(name, _) if name == "PLOT3D" => true,
        Term::Call(_, args) | Term::Op(_, args) => args.iter().any(contains_3d_plot),
        _ => false,
    }
}

/// Dispatches top-level / `plots` / `plottools` plotting commands.
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "plot" => cmd_plot(children),
        "plot2d" => cmd_plot2d(children),
        "plot3d" => cmd_plot3d(children),
        "display" => cmd_display(children),
        "animate" => cmd_animate(children),
        "animate3d" => cmd_animate3d(children),
        "pointplot" => cmd_pointplot(children),
        "pointplot3d" => cmd_pointplot3d(children),
        "polarplot" => cmd_polarplot(children),
        "parametricplot" => cmd_parametricplot(children),
        "contourplot" => cmd_contourplot(children),
        "contourplot3d" => cmd_contourplot3d(children),
        "implicitplot" => cmd_implicitplot(children),
        "implicitplot3d" => cmd_implicitplot3d(children),
        "fieldplot" => cmd_fieldplot(children),
        "fieldplot3d" => cmd_fieldplot3d(children),
        "gradplot" => cmd_gradplot(children),
        "spacecurve" => cmd_spacecurve(children),
        "tubeplot" => cmd_tubeplot(children),
        "listplot" => cmd_listplot(children),
        "listplot3d" => cmd_listplot3d(children),
        "matrixplot" => cmd_matrixplot(children),
        "densityplot" => cmd_densityplot(children),
        "logplot" => cmd_logplot(children),
        "semilogplot" => cmd_semilogplot(children),
        "loglogplot" => cmd_loglogplot(children),
        "textplot" => cmd_textplot(children),
        "textplot3d" => cmd_textplot3d(children),
        "arrow" => cmd_arrow(children),
        "inequal" => cmd_inequal(children),
        "odeplot" => cmd_odeplot(children),
        "complexplot" => cmd_complexplot(children),
        "dualaxisplot" => cmd_dualaxisplot(children),
        "setoptions" => cmd_setoptions(children),
        "setoptions3d" => cmd_setoptions3d(children),
        "line" => cmd_line(children),
        "point" => cmd_point(children),
        "circle" => cmd_circle(children),
        "rectangle" => cmd_rectangle(children),
        "polygon" => cmd_polygon(children),
        "polygonplot" => cmd_polygonplot(children),
        "polygonplot3d" => cmd_polygonplot3d(children),
        "sphere" => cmd_sphere(children),
        "cylinder" => cmd_cylinder(children),
        "cone" => cmd_cone(children),
        "cube" => cmd_cube(children),
        _ => None,
    }
}

fn cmd_plot(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("plot", children))
}

/// `plot2d` is the explicit 2D alias of Maple's `plot`; the UI samples the
/// preserved call into an interactive curve.
fn cmd_plot2d(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("plot2d", children))
}

fn cmd_plot3d(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot3d("plot3d", children))
}

fn cmd_display(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    if children.iter().any(contains_3d_plot) {
        Some(plot3d("display", children))
    } else {
        Some(plot2d("display", children))
    }
}

fn cmd_animate(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot2d("animate", children))
}

fn cmd_animate3d(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot3d("animate3d", children))
}

fn cmd_pointplot(children: &[Term]) -> Option<Term> {
    let [points, ..] = children else { return None; };
    list_items(points)?;
    Some(plot2d("pointplot", children))
}

fn cmd_pointplot3d(children: &[Term]) -> Option<Term> {
    let [points, ..] = children else { return None; };
    list_items(points)?;
    Some(plot3d("pointplot3d", children))
}

fn cmd_polarplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("polarplot", children))
}

fn cmd_parametricplot(children: &[Term]) -> Option<Term> {
    let has_valid_spec = match children.first() {
        Some(spec) if list_items(spec).is_some() => list_items(spec)
            .and_then(|items| items.get(2))
            .is_some_and(|range| is_range(range) || equation_has_range(range)),
        Some(_) => children
            .get(2)
            .is_some_and(|range| is_range(range) || equation_has_range(range)),
        None => false,
    };
    if !has_valid_spec {
        return None;
    }
    Some(plot2d("parametricplot", children))
}

fn cmd_contourplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() || !has_range_arg(children) {
        return None;
    }
    Some(plot2d("contourplot", children))
}

fn cmd_contourplot3d(children: &[Term]) -> Option<Term> {
    if children.is_empty() || !has_range_arg(children) {
        return None;
    }
    Some(plot3d("contourplot3d", children))
}

fn cmd_implicitplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() || range_count(children) < 2 {
        return None;
    }
    Some(plot2d("implicitplot", children))
}

fn cmd_implicitplot3d(children: &[Term]) -> Option<Term> {
    if children.is_empty() || range_count(children) < 3 {
        return None;
    }
    Some(plot3d("implicitplot3d", children))
}

fn cmd_fieldplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() || range_count(children) < 2 {
        return None;
    }
    Some(plot2d("fieldplot", children))
}

fn cmd_fieldplot3d(children: &[Term]) -> Option<Term> {
    if children.is_empty() || range_count(children) < 3 {
        return None;
    }
    Some(plot3d("fieldplot3d", children))
}

fn cmd_gradplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() || range_count(children) < 2 {
        return None;
    }
    Some(plot2d("gradplot", children))
}

fn cmd_spacecurve(children: &[Term]) -> Option<Term> {
    if children.is_empty() || !has_range_arg(children) {
        return None;
    }
    Some(plot3d("spacecurve", children))
}

fn cmd_tubeplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() || !has_range_arg(children) {
        return None;
    }
    Some(plot3d("tubeplot", children))
}

fn cmd_listplot(children: &[Term]) -> Option<Term> {
    let [data, ..] = children else { return None; };
    list_items(data)?;
    Some(plot2d("listplot", children))
}

fn cmd_listplot3d(children: &[Term]) -> Option<Term> {
    let [data, ..] = children else { return None; };
    if !looks_numeric_matrix(data) && list_items(data).is_none() {
        return None;
    }
    Some(plot3d("listplot3d", children))
}

fn cmd_matrixplot(children: &[Term]) -> Option<Term> {
    let [data, ..] = children else { return None; };
    list_items(data)?;
    Some(plot3d("matrixplot", children))
}

fn cmd_densityplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() || range_count(children) < 2 {
        return None;
    }
    Some(plot2d("densityplot", children))
}

fn cmd_logplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("logplot", children))
}

fn cmd_semilogplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("semilogplot", children))
}

fn cmd_loglogplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("loglogplot", children))
}

fn cmd_textplot(children: &[Term]) -> Option<Term> {
    let [data, ..] = children else { return None; };
    list_items(data)?;
    Some(plot2d("textplot", children))
}

fn cmd_textplot3d(children: &[Term]) -> Option<Term> {
    let [data, ..] = children else { return None; };
    list_items(data)?;
    Some(plot3d("textplot3d", children))
}

fn cmd_arrow(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    let is_3d = children
        .iter()
        .any(|child| matches!(list_items(child), Some(items) if items.len() == 3));
    if is_3d {
        Some(plot3d("arrow", children))
    } else {
        Some(plot2d("arrow", children))
    }
}

fn cmd_inequal(children: &[Term]) -> Option<Term> {
    if children.is_empty() || range_count(children) < 2 {
        return None;
    }
    Some(plot2d("inequal", children))
}

fn cmd_odeplot(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot2d("odeplot", children))
}

fn cmd_complexplot(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("complexplot", children))
}

fn cmd_dualaxisplot(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot2d("dualaxisplot", children))
}

fn cmd_setoptions(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call("setoptions".to_owned(), children.to_vec()))
}

fn cmd_setoptions3d(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(Term::Call("setoptions3d".to_owned(), children.to_vec()))
}

fn cmd_line(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot2d("line", children))
}

fn cmd_point(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot2d("point", children))
}

fn cmd_circle(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot2d("circle", children))
}

fn cmd_rectangle(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot2d("rectangle", children))
}

fn cmd_polygon(children: &[Term]) -> Option<Term> {
    let [points, ..] = children else { return None; };
    list_items(points)?;
    Some(plot2d("polygon", children))
}

fn cmd_polygonplot(children: &[Term]) -> Option<Term> {
    let [points, ..] = children else { return None; };
    list_items(points)?;
    Some(plot2d("polygonplot", children))
}

fn cmd_polygonplot3d(children: &[Term]) -> Option<Term> {
    let [points, ..] = children else { return None; };
    list_items(points)?;
    Some(plot3d("polygonplot3d", children))
}

fn cmd_sphere(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot3d("sphere", children))
}

fn cmd_cylinder(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot3d("cylinder", children))
}

fn cmd_cone(children: &[Term]) -> Option<Term> {
    if children.len() < 2 {
        return None;
    }
    Some(plot3d("cone", children))
}

fn cmd_cube(children: &[Term]) -> Option<Term> {
    if children.is_empty() {
        return None;
    }
    Some(plot3d("cube", children))
}
