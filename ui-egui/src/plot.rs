//! Numerical plotting for Maple-style `plot2d` / `plot3d` input.
//!
//! The symbolic engine lowers plotting commands to inert `PLOT(...)` and
//! `PLOT3D(...)` descriptors that preserve the original call.  This module
//! samples those expressions numerically (reusing the engine's own `collapse`
//! evaluator so all built-in functions work) and paints interactive,
//! Maple-like 2D curves and 3D surfaces with egui.

use std::collections::HashMap;

use egui::{Color32, Context, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use mathcraft::symbolic::pipeline::collapse;
use mathcraft::symbolic::value::Value;
use mathcraft::symbolic::{Term, evaluate};

const SAMPLES_2D: usize = 240;
const GRID_3D: usize = 48;

const SERIES_COLORS: [Color32; 6] = [
    Color32::from_rgb(30, 80, 200),
    Color32::from_rgb(200, 45, 45),
    Color32::from_rgb(30, 150, 75),
    Color32::from_rgb(165, 80, 190),
    Color32::from_rgb(210, 125, 20),
    Color32::from_rgb(20, 150, 165),
];

/// A single continuous polyline (singularities split the curve into segments).
#[derive(Clone, Debug)]
pub struct Curve {
    pub segments: Vec<Vec<[f64; 2]>>,
    pub color: Color32,
}

/// Sampled 2D plot.
#[derive(Clone, Debug)]
pub struct Plot2D {
    pub series: Vec<Curve>,
    pub x_range: [f64; 2],
    pub y_range: [f64; 2],
    pub x_label: String,
    pub y_label: String,
    pub title: String,
}

/// Sampled 3D surface `z = f(x, y)`, stored row-major (`ny` rows by `nx` cols).
#[derive(Clone, Debug)]
pub struct Plot3D {
    pub values: Vec<f64>,
    pub nx: usize,
    pub ny: usize,
    pub x_range: [f64; 2],
    pub y_range: [f64; 2],
    pub z_range: [f64; 2],
    pub x_label: String,
    pub y_label: String,
    pub z_label: String,
    pub title: String,
    /// Initial orientation angles `[theta, phi]` in degrees (Maple convention).
    pub orientation: [f32; 2],
}

#[derive(Clone, Debug)]
pub enum PlotData {
    TwoD(Plot2D),
    ThreeD(Plot3D),
}

/// Persistent per-cell interactive view state.
#[derive(Clone, Debug)]
pub struct PlotView {
    pub size: Vec2,
    pub zoom: f32,
    /// 2D pan in normalized plot coordinates.
    pub pan: Vec2,
    /// 3D rotation in degrees: yaw around the vertical axis, elevation above it.
    pub yaw: f32,
    pub pitch: f32,
    /// 3D screen-space pan in points.
    pub pan_3d: Vec2,
    pub wireframe: bool,
}

impl Default for PlotView {
    fn default() -> Self {
        Self {
            size: Vec2::new(500.0, 370.0),
            zoom: 1.0,
            pan: Vec2::ZERO,
            yaw: -45.0,
            pitch: 28.0,
            pan_3d: Vec2::ZERO,
            wireframe: false,
        }
    }
}

impl PlotView {
    fn reset(&mut self, data: &PlotData) {
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.pan_3d = Vec2::ZERO;
        match data {
            PlotData::TwoD(_) => {}
            PlotData::ThreeD(plot) => {
                self.yaw = plot.orientation[0];
                self.pitch = plot.orientation[1];
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Numeric evaluation of lowered terms
// ---------------------------------------------------------------------------

fn substitute(term: &Term, env: &HashMap<String, f64>) -> Term {
    match term {
        Term::Var(name) => env
            .get(name)
            .map_or_else(|| term.clone(), |v| Term::Num(Value::from_f64(*v))),
        Term::Num(_) | Term::Const(_) => term.clone(),
        Term::Op(kind, args) => Term::Op(
            *kind,
            args.iter().map(|arg| substitute(arg, env)).collect(),
        ),
        Term::Call(name, args) => Term::Call(
            name.clone(),
            args.iter().map(|arg| substitute(arg, env)).collect(),
        ),
    }
}

/// Evaluates `term` to a finite real number with `env` bound.
fn numeric(term: &Term, env: &HashMap<String, f64>) -> Option<f64> {
    let replaced = substitute(term, env);
    match collapse(&replaced) {
        Ok(Some(value)) => {
            let (re, im) = value.float_parts();
            (im.abs() <= 1e-9 && re.is_finite()).then_some(re)
        }
        _ => None,
    }
}

fn env_from_vars(vars: &HashMap<String, Term>) -> HashMap<String, f64> {
    vars.iter()
        .filter_map(|(name, term)| numeric(term, &HashMap::new()).map(|v| (name.clone(), v)))
        .collect()
}

fn equation(term: &Term) -> Option<(&str, &Term)> {
    match term {
        Term::Call(name, args) if name == "eq" && args.len() == 2 => {
            if let Term::Var(var) = &args[0] {
                Some((var.as_str(), &args[1]))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn range(term: &Term) -> Option<(Option<&str>, [f64; 2])> {
    if let Some((var, rhs)) = equation(term) {
        return range(rhs).map(|(_, bounds)| (Some(var), bounds));
    }
    match term {
        Term::Call(name, args) if name == ".." && args.len() == 2 => {
            let lo = numeric(&args[0], &HashMap::new())?;
            let hi = numeric(&args[1], &HashMap::new())?;
            Some((None, [lo, hi]))
        }
        _ => None,
    }
}

fn list_items(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" => Some(args),
        _ => None,
    }
}

fn option_text(term: &Term) -> Option<String> {
    match term {
        Term::Call(name, args) if name == "__string" && args.len() == 1 => option_text(&args[0]),
        Term::Var(s) => Some(s.trim_matches('"').to_owned()),
        Term::Const(s) => Some((*s).to_owned()),
        _ => None,
    }
}

/// Extracts the inner call from an engine `PLOT(...)` / `PLOT3D(...)` descriptor.
fn descriptor(term: &Term) -> Option<(&'static str, &str, &[Term])> {
    let (outer, inner) = match term {
        Term::Call(name, args) if name == "PLOT" || name == "PLOT3D" => {
            (name.as_str(), args.first()?)
        }
        Term::Call(name, args) if name == "plot2d" || name == "plot3d" => (name.as_str(), term),
        _ => return None,
    };
    match inner {
        Term::Call(name, args) => Some((
            if outer == "PLOT3D" || name == "plot3d" {
                "3d"
            } else {
                "2d"
            },
            name.as_str(),
            args.as_slice(),
        )),
        _ => None,
    }
}

fn valid_range(range: [f64; 2]) -> bool {
    range[0].is_finite() && range[1].is_finite() && range[0] < range[1]
}

/// Parses a plotting term and samples it into drawable geometry.
pub fn plot_from_term(term: &Term, vars: &HashMap<String, Term>) -> Option<PlotData> {
    let (kind, _name, args) = descriptor(term)?;
    if args.is_empty() {
        return None;
    }
    let env = env_from_vars(vars);
    match kind {
        "2d" => plot2d(args, &env),
        "3d" => plot3d(args, &env),
        _ => None,
    }
}

/// Parses a raw Maple plotting source line (used by tests and direct callers).
pub fn plot_from_source(src: &str) -> Option<PlotData> {
    let term = evaluate(src, |name| {
        mathcraft::symbolic::builtins::constant_name(name)
            .map(Term::Const)
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    })
    .ok()?;
    plot_from_term(&term, &HashMap::new())
}

fn parse_options(args: &[Term]) -> (Option<String>, Option<[f32; 2]>, Option<[f64; 2]>) {
    let mut title = None;
    let mut orientation = None;
    let mut view = None;
    for arg in args {
        let Some((name, value)) = equation(arg) else {
            continue;
        };
        match name {
            "title" => title = option_text(value),
            "orientation" => {
                if let Some(items) = list_items(value) {
                    if items.len() == 2 {
                        if let (Some(a), Some(b)) = (
                            numeric(&items[0], &HashMap::new()),
                            numeric(&items[1], &HashMap::new()),
                        ) {
                            orientation = Some([a as f32, b as f32]);
                        }
                    }
                }
            }
            "view" => {
                let items: Vec<&Term> = list_items(value)
                    .map(|items| items.iter().collect())
                    .unwrap_or_else(|| vec![value]);
                let ranges: Vec<[f64; 2]> = items.iter().filter_map(|item| range(item).map(|r| r.1)).collect();
                if let Some(last) = ranges.last() {
                    view = Some(*last);
                }
            }
            _ => {}
        }
    }
    (title, orientation, view)
}

fn plot2d(args: &[Term], env: &HashMap<String, f64>) -> Option<PlotData> {
    let (title, _orientation, _view) = parse_options(args);
    let mut ranges: Vec<(Option<String>, [f64; 2])> = Vec::new();
    let mut exprs: Vec<&Term> = Vec::new();
    for arg in args {
        if let Some((name, bounds)) = range(arg) {
            ranges.push((name.map(str::to_owned), bounds));
        } else if equation(arg).is_none() {
            exprs.push(arg);
        }
    }
    let x_range = ranges
        .first()
        .map_or([-10.0, 10.0], |r| r.1);
    if !valid_range(x_range) {
        return None;
    }
    let x_name = ranges
        .first()
        .and_then(|r| r.0.as_deref())
        .unwrap_or("x");

    // Parametric curve: [fx(t), fy(t), t=a..b].  The range may live inside the
    // list (Maple's `[x(t), y(t), t=a..b]`) or as an outer argument.  A bare
    // two-function list with an outer `x=...` range is a function list instead.
    if exprs.len() == 1 {
        if let Some(items) = list_items(exprs[0]) {
            let inner_range = items.iter().find_map(range);
            let outer_range = ranges
                .first()
                .map(|(name, bounds)| (name.as_deref(), *bounds));
            let function_items = items
                .iter()
                .filter(|item| range(item).is_none() && equation(item).is_none())
                .count();
            let parametric = if inner_range.is_some() {
                function_items >= 2
            } else if let Some((Some(name), _)) = outer_range {
                // `[cos(t), sin(t)], t=0..2*Pi` — parameter is not the x axis.
                name != "x" && function_items == 2
            } else {
                false
            };
            if parametric {
                let t_range = inner_range
                    .or(outer_range)
                    .unwrap_or((Some("t"), [-10.0, 10.0]));
                let t_name = t_range.0.unwrap_or("t");
                if valid_range(t_range.1) {
                    let mut local = env.clone();
                    let mut segments = Vec::new();
                    let mut current = Vec::new();
                    for i in 0..=SAMPLES_2D {
                        let t = t_range.1[0]
                            + (t_range.1[1] - t_range.1[0]) * (i as f64 / SAMPLES_2D as f64);
                        local.insert(t_name.to_owned(), t);
                        match (numeric(&items[0], &local), numeric(&items[1], &local)) {
                            (Some(x), Some(y)) => current.push([x, y]),
                            _ => {
                                if current.len() > 1 {
                                    segments.push(std::mem::take(&mut current));
                                } else {
                                    current.clear();
                                }
                            }
                        }
                    }
                    if current.len() > 1 {
                        segments.push(current);
                    }
                    if !segments.is_empty() {
                        let (x_range, y_range) = bounds_of_segments(&segments);
                        return Some(PlotData::TwoD(Plot2D {
                            series: vec![Curve {
                                segments,
                                color: SERIES_COLORS[0],
                            }],
                            x_range,
                            y_range,
                            x_label: "x".to_owned(),
                            y_label: "y".to_owned(),
                            title: title.unwrap_or_default(),
                        }));
                    }
                }
            }
        }
    }

    let functions: Vec<&Term> = if exprs.len() == 1 && list_items(exprs[0]).is_some() {
        list_items(exprs[0]).unwrap().iter().collect()
    } else {
        exprs
    };
    if functions.is_empty() {
        return None;
    }

    let mut local = env.clone();
    let mut series = Vec::new();
    for (idx, func) in functions.iter().enumerate() {
        let mut segments = Vec::new();
        let mut current = Vec::new();
        for i in 0..=SAMPLES_2D {
            let x = x_range[0] + (x_range[1] - x_range[0]) * (i as f64 / SAMPLES_2D as f64);
            local.insert(x_name.to_owned(), x);
            match numeric(func, &local) {
                Some(y) => current.push([x, y]),
                None => {
                    if current.len() > 1 {
                        segments.push(std::mem::take(&mut current));
                    } else {
                        current.clear();
                    }
                }
            }
        }
        if current.len() > 1 {
            segments.push(current);
        }
        if !segments.is_empty() {
            series.push(Curve {
                segments,
                color: SERIES_COLORS[idx % SERIES_COLORS.len()],
            });
        }
    }
    if series.is_empty() {
        return None;
    }
    // The x axis keeps the requested sampling interval; only y auto-fits the data.
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for curve in &series {
        for point in curve.segments.iter().flatten() {
            min_y = min_y.min(point[1]);
            max_y = max_y.max(point[1]);
        }
    }
    let y_range = if min_y.is_finite() && max_y.is_finite() {
        let span = (max_y - min_y).max(1e-9);
        [min_y - span * 0.08, max_y + span * 0.08]
    } else {
        [-10.0, 10.0]
    };
    Some(PlotData::TwoD(Plot2D {
        series,
        x_range,
        y_range,
        x_label: x_name.to_owned(),
        y_label: "y".to_owned(),
        title: title.unwrap_or_default(),
    }))
}

fn bounds_of_segments(segments: &[Vec<[f64; 2]>]) -> ([f64; 2], [f64; 2]) {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in segments.iter().flatten() {
        min_x = min_x.min(point[0]);
        max_x = max_x.max(point[0]);
        min_y = min_y.min(point[1]);
        max_y = max_y.max(point[1]);
    }
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return ([-10.0, 10.0], [-10.0, 10.0]);
    }
    let dx = (max_x - min_x).max(1e-9);
    let dy = (max_y - min_y).max(1e-9);
    (
        [min_x - dx * 0.06, max_x + dx * 0.06],
        [min_y - dy * 0.08, max_y + dy * 0.08],
    )
}

fn plot3d(args: &[Term], env: &HashMap<String, f64>) -> Option<PlotData> {
    let (title, orientation, view) = parse_options(args);
    let mut ranges: Vec<(Option<String>, [f64; 2])> = Vec::new();
    let mut expr = None;
    for arg in args {
        if let Some((name, bounds)) = range(arg) {
            ranges.push((name.map(str::to_owned), bounds));
        } else if equation(arg).is_none() && expr.is_none() {
            expr = Some(arg);
        }
    }
    let func = expr?;
    let x_range = ranges.first().map_or([-5.0, 5.0], |r| r.1);
    let y_range = ranges.get(1).map_or(x_range, |r| r.1);
    if !valid_range(x_range) || !valid_range(y_range) {
        return None;
    }
    let x_name = ranges
        .first()
        .and_then(|r| r.0.as_deref())
        .unwrap_or("x");
    let y_name = ranges
        .get(1)
        .and_then(|r| r.0.as_deref())
        .unwrap_or("y");

    let mut local = env.clone();
    let mut values = vec![f64::NAN; GRID_3D * GRID_3D];
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    for j in 0..GRID_3D {
        let y = y_range[0] + (y_range[1] - y_range[0]) * (j as f64 / (GRID_3D - 1) as f64);
        local.insert(y_name.to_owned(), y);
        for i in 0..GRID_3D {
            let x = x_range[0] + (x_range[1] - x_range[0]) * (i as f64 / (GRID_3D - 1) as f64);
            local.insert(x_name.to_owned(), x);
            if let Some(z) = numeric(func, &local) {
                values[j * GRID_3D + i] = z;
                min_z = min_z.min(z);
                max_z = max_z.max(z);
            }
        }
    }
    if !min_z.is_finite() || !max_z.is_finite() {
        return None;
    }
    let mut z_range = [min_z, max_z];
    if let Some(z) = view {
        if valid_range(z) {
            z_range = z;
        }
    }
    let span = (z_range[1] - z_range[0]).max(1e-9);
    z_range = [z_range[0] - span * 0.04, z_range[1] + span * 0.04];

    Some(PlotData::ThreeD(Plot3D {
        values,
        nx: GRID_3D,
        ny: GRID_3D,
        x_range,
        y_range,
        z_range,
        x_label: x_name.to_owned(),
        y_label: y_name.to_owned(),
        z_label: "z".to_owned(),
        title: title.unwrap_or_default(),
        orientation: orientation.unwrap_or([-45.0, 28.0]),
    }))
}

// ---------------------------------------------------------------------------
// Interactive egui rendering
// ---------------------------------------------------------------------------

/// Paints an interactive plot widget and updates its persistent view state.
///
/// `cell`/`line` identify the owning output so the resize grip keeps a stable
/// interaction id when a worksheet contains several plots.
pub fn show(
    ui: &mut Ui,
    ctx: &Context,
    data: &PlotData,
    view: &mut PlotView,
    cell: usize,
    line: usize,
) {
    let width = view.size.x.min(ui.available_width().max(160.0));

    // Toolbar lives in normal vertical flow (an overlay child UI would move the
    // parent cursor backwards and overlap the next output line).
    let toolbar = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui.small_button("−").on_hover_text("Zoom out").clicked() {
                view.zoom = (view.zoom * 0.8).max(0.15);
            }
            if ui.small_button("+").on_hover_text("Zoom in").clicked() {
                view.zoom = (view.zoom * 1.25).min(12.0);
            }
            if ui.small_button("Reset").on_hover_text("Reset view").clicked() {
                view.reset(data);
            }
            if matches!(data, PlotData::ThreeD(_))
                && ui
                    .small_button(if view.wireframe { "Shaded" } else { "Wireframe" })
                    .on_hover_text("Toggle shaded surface / wireframe")
                    .clicked()
            {
                view.wireframe = !view.wireframe;
            }
            let title = match data {
                PlotData::TwoD(p) => p.title.as_str(),
                PlotData::ThreeD(p) => p.title.as_str(),
            };
            if !title.is_empty() {
                ui.label(egui::RichText::new(title).small().strong());
            }
        })
        .response;
    let toolbar_h = toolbar.rect.height();

    let strip_h = 14.0;
    let plot_h = (view.size.y - toolbar_h - strip_h - 12.0).clamp(150.0, 1100.0);
    let (frame, _) = ui.allocate_exact_size(Vec2::new(width, plot_h), Sense::hover());

    let frame_painter = ui.painter_at(frame);
    frame_painter.rect_filled(frame, 6.0, Color32::from_rgb(252, 252, 250));
    frame_painter.rect_stroke(
        frame,
        6.0,
        Stroke::new(1.0, Color32::from_rgb(180, 186, 196)),
        egui::StrokeKind::Middle,
    );

    // Inner drawing area leaves room for axis tick labels inside the frame.
    let plot_rect = Rect::from_min_max(
        Pos2::new(frame.min.x + 38.0, frame.min.y + 8.0),
        Pos2::new(frame.max.x - 12.0, frame.max.y - 22.0),
    );
    let canvas_id = ui
        .id()
        .with(("mathcraft-plot-canvas", cell, line));
    let response = ui.interact(plot_rect, canvas_id, Sense::drag());
    match data {
        PlotData::TwoD(plot) => show_2d(ui, ctx, plot, view, frame, plot_rect, &response),
        PlotData::ThreeD(plot) => show_3d(ui, ctx, plot, view, frame, plot_rect, &response, cell, line),
    }

    // Dedicated resize strip in flow, with a corner-style grip at its right end.
    let (strip, _) = ui.allocate_exact_size(Vec2::new(width, strip_h), Sense::hover());
    let grip = Rect::from_center_size(
        Pos2::new(strip.max.x - 12.0, strip.center().y),
        Vec2::new(20.0, strip_h),
    );
    let grip_id = ui
        .id()
        .with(("mathcraft-plot", cell, line))
        .with("resize-grip");
    let grip_resp = ui
        .interact(grip, grip_id, Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
    let grip_painter = ui.painter_at(strip);
    for k in 0..3 {
        let off = k as f32 * 4.0;
        grip_painter.line_segment(
            [
                Pos2::new(grip.max.x - 6.0 - off, grip.min.y + 10.0),
                Pos2::new(grip.max.x - 2.0 - off, grip.min.y + 4.0),
            ],
            Stroke::new(1.4, Color32::from_gray(130)),
        );
    }
    if grip_resp.dragged() {
        let d = grip_resp.drag_delta();
        view.size.x = (view.size.x + d.x).clamp(260.0, 1600.0);
        view.size.y = (view.size.y + d.y).clamp(230.0, 1200.0);
    }
}

fn show_2d(
    ui: &mut Ui,
    ctx: &Context,
    plot: &Plot2D,
    view: &mut PlotView,
    frame: Rect,
    rect: Rect,
    response: &egui::Response,
) {
    // Interaction: wheel zooms around the cursor, drag pans the view.
    if response.hovered() {
        let scroll = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll != 0.0 {
            if let Some(pos) = response.hover_pos() {
                let old_span_x = (plot.x_range[1] - plot.x_range[0]) / view.zoom as f64;
                let old_span_y = (plot.y_range[1] - plot.y_range[0]) / view.zoom as f64;
                let old_cx =
                    (plot.x_range[0] + plot.x_range[1]) * 0.5 - view.pan.x as f64 * old_span_x;
                let old_cy =
                    (plot.y_range[0] + plot.y_range[1]) * 0.5 + view.pan.y as f64 * old_span_y;
                let fx = (pos.x - rect.min.x) / rect.width();
                let fy = (rect.max.y - pos.y) / rect.height();
                let data_x = old_cx + (fx as f64 - 0.5) * old_span_x;
                let data_y = old_cy + (0.5 - fy as f64) * old_span_y;
                let factor = if scroll > 0.0 { 1.12 } else { 1.0 / 1.12 };
                view.zoom = (view.zoom * factor).clamp(0.15, 12.0);
                let new_span_x = (plot.x_range[1] - plot.x_range[0]) / view.zoom as f64;
                let new_span_y = (plot.y_range[1] - plot.y_range[0]) / view.zoom as f64;
                let base_cx = (plot.x_range[0] + plot.x_range[1]) * 0.5;
                let base_cy = (plot.y_range[0] + plot.y_range[1]) * 0.5;
                view.pan.x =
                    ((base_cx + (fx as f64 - 0.5) * new_span_x - data_x) / new_span_x) as f32;
                view.pan.y =
                    ((data_y - (0.5 - fy as f64) * new_span_y - base_cy) / new_span_y) as f32;
            }
        }
    }
    if response.dragged() {
        let d = response.drag_delta();
        view.pan.x -= d.x / rect.width();
        view.pan.y -= d.y / rect.height();
    }
    if response.double_clicked() {
        view.zoom = 1.0;
        view.pan = Vec2::ZERO;
    }

    let x_span = (plot.x_range[1] - plot.x_range[0]) / view.zoom as f64;
    let y_span = (plot.y_range[1] - plot.y_range[0]) / view.zoom as f64;
    let center_x = (plot.x_range[0] + plot.x_range[1]) * 0.5 - view.pan.x as f64 * x_span;
    let center_y = (plot.y_range[0] + plot.y_range[1]) * 0.5 + view.pan.y as f64 * y_span;
    let x_range = [center_x - x_span * 0.5, center_x + x_span * 0.5];
    let y_range = [center_y - y_span * 0.5, center_y + y_span * 0.5];

    let to_screen = |x: f64, y: f64| -> Pos2 {
        Pos2::new(
            rect.min.x + ((x - x_range[0]) / (x_range[1] - x_range[0])) as f32 * rect.width(),
            rect.max.y - ((y - y_range[0]) / (y_range[1] - y_range[0])) as f32 * rect.height(),
        )
    };

    let painter = ui.painter_at(frame);
    // Light grid + axes through the origin (or bottom-left when origin is outside).
    let axis_x = 0.0f64.clamp(x_range[0], x_range[1]);
    let axis_y = 0.0f64.clamp(y_range[0], y_range[1]);
    let tick_count = 6;
    let x_step = nice_step((x_range[1] - x_range[0]) / tick_count as f64);
    let y_step = nice_step((y_range[1] - y_range[0]) / tick_count as f64);
    let first_x_tick = (x_range[0] / x_step).ceil() * x_step;
    let mut x = first_x_tick;
    while x <= x_range[1] {
        let p = to_screen(x, axis_y);
        painter.line_segment(
            [Pos2::new(p.x, rect.min.y), Pos2::new(p.x, rect.max.y)],
            Stroke::new(0.5, Color32::from_rgb(230, 232, 236)),
        );
        painter.line_segment(
            [Pos2::new(p.x, p.y - 3.0), Pos2::new(p.x, p.y + 3.0)],
            Stroke::new(1.0, Color32::from_rgb(80, 84, 92)),
        );
        painter.text(
            Pos2::new(p.x, rect.max.y + 2.0),
            egui::Align2::CENTER_TOP,
            format_tick(x),
            egui::FontId::proportional(9.0),
            Color32::from_gray(80),
        );
        x += x_step;
    }
    let first_y_tick = (y_range[0] / y_step).ceil() * y_step;
    let mut y = first_y_tick;
    while y <= y_range[1] {
        let p = to_screen(axis_x, y);
        painter.line_segment(
            [Pos2::new(rect.min.x, p.y), Pos2::new(rect.max.x, p.y)],
            Stroke::new(0.5, Color32::from_rgb(230, 232, 236)),
        );
        painter.line_segment(
            [Pos2::new(p.x - 3.0, p.y), Pos2::new(p.x + 3.0, p.y)],
            Stroke::new(1.0, Color32::from_rgb(80, 84, 92)),
        );
        painter.text(
            Pos2::new(rect.min.x - 3.0, p.y),
            egui::Align2::RIGHT_CENTER,
            format_tick(y),
            egui::FontId::proportional(9.0),
            Color32::from_gray(80),
        );
        y += y_step;
    }
    let origin = to_screen(axis_x, axis_y);
    painter.line_segment(
        [Pos2::new(rect.min.x, origin.y), Pos2::new(rect.max.x, origin.y)],
        Stroke::new(1.2, Color32::from_gray(50)),
    );
    painter.line_segment(
        [Pos2::new(origin.x, rect.min.y), Pos2::new(origin.x, rect.max.y)],
        Stroke::new(1.2, Color32::from_gray(50)),
    );
    painter.text(
        Pos2::new(rect.max.x - 4.0, origin.y - 4.0),
        egui::Align2::RIGHT_BOTTOM,
        &plot.x_label,
        egui::FontId::proportional(10.0),
        Color32::from_gray(40),
    );
    painter.text(
        Pos2::new(origin.x + 6.0, rect.min.y + 2.0),
        egui::Align2::LEFT_TOP,
        &plot.y_label,
        egui::FontId::proportional(10.0),
        Color32::from_gray(40),
    );

    // Maple-style arrowheads on the positive ends of visible zero axes.
    let axis_color = Color32::from_gray(50);
    if x_range[0] <= 0.0 && x_range[1] >= 0.0 {
        let y = origin.y;
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(rect.max.x + 1.0, y),
                Pos2::new(rect.max.x - 7.0, y - 3.5),
                Pos2::new(rect.max.x - 7.0, y + 3.5),
            ],
            axis_color,
            Stroke::NONE,
        ));
    }
    if y_range[0] <= 0.0 && y_range[1] >= 0.0 {
        let x = origin.x;
        painter.add(Shape::convex_polygon(
            vec![
                Pos2::new(x, rect.min.y - 1.0),
                Pos2::new(x - 3.5, rect.min.y + 7.0),
                Pos2::new(x + 3.5, rect.min.y + 7.0),
            ],
            axis_color,
            Stroke::NONE,
        ));
    }

    painter.text(
        Pos2::new(rect.min.x + 4.0, rect.max.y - 3.0),
        egui::Align2::LEFT_BOTTOM,
        "Drag to pan · Wheel to zoom · Double-click resets",
        egui::FontId::proportional(9.0),
        Color32::from_gray(150),
    );

    for curve in &plot.series {
        for segment in &curve.segments {
            for pair in segment.windows(2) {
                if let Some(clipped) = clip_line(
                    to_screen(pair[0][0], pair[0][1]),
                    to_screen(pair[1][0], pair[1][1]),
                    rect,
                ) {
                    painter.line_segment(clipped, Stroke::new(2.0, curve.color));
                }
            }
        }
    }
}

/// Liang–Barsky clip of a screen-space segment to `rect`.
fn clip_line(a: Pos2, b: Pos2, rect: Rect) -> Option<[Pos2; 2]> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    for (p, q) in [
        (-dx, a.x - rect.min.x),
        (dx, rect.max.x - a.x),
        (-dy, a.y - rect.min.y),
        (dy, rect.max.y - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    Some([
        Pos2::new(a.x + t0 * dx, a.y + t0 * dy),
        Pos2::new(a.x + t1 * dx, a.y + t1 * dy),
    ])
}

fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let exp = raw.log10().floor();
    let scale = 10f64.powf(exp);
    let frac = raw / scale;
    let nice = if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 5.0 {
       5.0
    } else {
        10.0
    };
    nice * scale
}

fn format_tick(v: f64) -> String {
    if v.abs() < 1e-10 {
        return "0".to_owned();
    }
    if v.abs() >= 1e5 || v.abs() < 1e-3 {
        format!("{v:.1e}")
    } else {
        format!("{v:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

// ---------------------------------------------------------------------------
// 3D surface projection and rendering
// ---------------------------------------------------------------------------

/// Orbit projection.  Returns `(screen_x, screen_y_down, depth)` in normalized
/// box coordinates (input coordinates are mapped to `[-1, 1]` by the caller).
/// Larger depth means closer to the viewer (paint last).
fn project(x: f64, y: f64, z: f64, yaw: f32, pitch: f32) -> (f32, f32, f32) {
    let a = yaw.to_radians() as f64;
    let b = pitch.to_radians() as f64;
    // Yaw about the vertical axis: `u` is screen-right, `v` is ground depth
    // (positive toward the viewer).
    let u = x * a.cos() + y * a.sin();
    let v = -x * a.sin() + y * a.cos();
    // Elevation: height moves up (negative screen-y), near ground moves down.
    let sy = -z * b.cos() + v * b.sin();
    let depth = z * b.sin() + v * b.cos();
    (u as f32, sy as f32, depth as f32)
}

fn surface_color(z_norm: f32, shade: f32) -> Color32 {
    // Maple-like blue -> cyan -> yellow -> red height shading with diffuse light.
    let t = z_norm.clamp(0.0, 1.0);
    let (r, g, b) = if t < 0.33 {
        let k = t / 0.33;
        (30.0 + 20.0 * k, 90.0 + 110.0 * k, 200.0 + 40.0 * k)
    } else if t < 0.66 {
        let k = (t - 0.33) / 0.33;
        (50.0 + 180.0 * k, 200.0 + 35.0 * k, 240.0 - 180.0 * k)
    } else {
        let k = (t - 0.66) / 0.34;
        (230.0 + 20.0 * k, 235.0 - 145.0 * k, 60.0 - 20.0 * k)
    };
    let s = shade.clamp(0.45, 1.15);
    Color32::from_rgb(
        (r * s).clamp(0.0, 255.0) as u8,
        (g * s).clamp(0.0, 255.0) as u8,
        (b * s).clamp(0.0, 255.0) as u8,
    )
}

/// A tiny CPU rasterizer with a per-pixel depth buffer.
///
/// Depth sorting whole surface quads (painter's algorithm) breaks down as soon
/// as the surface is rotated to a grazing angle: intersecting or steeply folded
/// quads paint over nearer ones, exposing mesh edges as stray straight lines
/// across the plot.  Rasterizing triangles with interpolated depth gives exact
/// hidden-surface removal from every viewing angle.
struct DepthBuffer {
    width: usize,
    height: usize,
    pixels: Vec<Color32>,
    depth: Vec<f32>,
}

#[derive(Clone, Copy)]
struct SurfaceVertex {
    x: f32,
    y: f32,
    d: f32,
    rgb: [f32; 3],
}

impl DepthBuffer {
    fn new(width: usize, height: usize, background: Color32) -> Self {
        Self {
            width,
            height,
            pixels: vec![background; width * height],
            depth: vec![f32::NEG_INFINITY; width * height],
        }
    }

    fn line(
        &mut self,
        a: (f32, f32, f32),
        b: (f32, f32, f32),
        color: Color32,
        bias: f32,
    ) {
        let steps = (a.0 - b.0).abs().max((a.1 - b.1).abs()).ceil() as i32;
        for s in 0..=steps {
            let t = if steps == 0 { 0.0 } else { s as f32 / steps as f32 };
            let x = (a.0 + (b.0 - a.0) * t).round() as i32;
            let y = (a.1 + (b.1 - a.1) * t).round() as i32;
            if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
                continue;
            }
            let d = a.2 + (b.2 - a.2) * t + bias;
            let idx = (y as usize) * self.width + (x as usize);
            if d > self.depth[idx] {
                self.depth[idx] = d;
                self.pixels[idx] = color;
            }
        }
    }

    fn triangle(&mut self, a: SurfaceVertex, b: SurfaceVertex, c: SurfaceVertex) {
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area.abs() < 1e-5 {
            return;
        }
        let inv = 1.0 / area;
        let min_x = (a.x.min(b.x).min(c.x).floor() as i32).max(0);
        let max_x = (a.x.max(b.x).max(c.x).ceil() as i32).min(self.width as i32 - 1);
        let min_y = (a.y.min(b.y).min(c.y).floor() as i32).max(0);
        let max_y = (a.y.max(b.y).max(c.y).ceil() as i32).min(self.height as i32 - 1);
        for py in min_y..=max_y {
            let cy = py as f32 + 0.5;
            for px in min_x..=max_x {
                let cx = px as f32 + 0.5;
                let wb = ((cx - a.x) * (c.y - a.y) - (c.x - a.x) * (cy - a.y)) * inv;
                let wc = ((b.x - a.x) * (cy - a.y) - (b.y - a.y) * (cx - a.x)) * inv;
                let wa = 1.0 - wb - wc;
                if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                    continue;
                }
                let d = wa * a.d + wb * b.d + wc * c.d;
                let idx = (py as usize) * self.width + px as usize;
                if d > self.depth[idx] {
                    self.depth[idx] = d;
                    self.pixels[idx] = Color32::from_rgb(
                        (wa * a.rgb[0] + wb * b.rgb[0] + wc * c.rgb[0]).clamp(0.0, 255.0) as u8,
                        (wa * a.rgb[1] + wb * b.rgb[1] + wc * c.rgb[1]).clamp(0.0, 255.0) as u8,
                        (wa * a.rgb[2] + wb * b.rgb[2] + wc * c.rgb[2]).clamp(0.0, 255.0) as u8,
                    );
                }
            }
        }
    }
}

fn show_3d(
    ui: &mut Ui,
    ctx: &Context,
    plot: &Plot3D,
    view: &mut PlotView,
    frame: Rect,
    rect: Rect,
    response: &egui::Response,
    cell: usize,
    line: usize,
) {
    if response.hovered() {
        let scroll = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll != 0.0 {
            let factor = if scroll > 0.0 { 1.12 } else { 1.0 / 1.12 };
            view.zoom = (view.zoom * factor).clamp(0.2, 8.0);
        }
    }
    let shift = ctx.input(|i| i.modifiers.shift);
    if response.dragged_by(egui::PointerButton::Secondary) || (shift && response.dragged()) {
        view.pan_3d += response.drag_delta();
    } else if response.dragged() {
        let d = response.drag_delta();
        view.yaw += d.x * 0.65;
        view.pitch = (view.pitch - d.y * 0.55).clamp(-80.0, 80.0);
    }
    if response.double_clicked() {
        view.reset(&PlotData::ThreeD(plot.clone()));
    }

    let wireframe = view.wireframe;
    let background = Color32::from_rgb(252, 252, 250);
    let desired_w = (rect.width().round() as usize).clamp(32, 512);
    let desired_h = (rect.height().round() as usize).clamp(32, 420);
    let shrink = ((desired_w * desired_h) as f32 / 150_000.0).sqrt().max(1.0);
    let bw = ((desired_w as f32 / shrink).round() as usize).max(32);
    let bh = ((desired_h as f32 / shrink).round() as usize).max(32);
    let px_per_unit_x = bw as f32 / rect.width();
    let px_per_unit_y = bh as f32 / rect.height();
    let mut buffer = DepthBuffer::new(bw, bh, background);

    let painter = ui.painter_at(frame);
    let center = rect.center() + view.pan_3d;
    let scale = rect.width().min(rect.height()) * 0.38 * view.zoom;
    let norm = |x: f64, r: [f64; 2]| ((x - r[0]) / (r[1] - r[0]) * 2.0 - 1.0) as f32;
    let map = |x: f64, y: f64, z: f64| -> (f32, f32, f32) {
        let (sx, sy, d) = project(
            norm(x, plot.x_range) as f64,
            norm(y, plot.y_range) as f64,
            norm(z, plot.z_range) as f64,
            view.yaw,
            view.pitch,
        );
        (
            (center.x + sx * scale - rect.min.x) * px_per_unit_x,
            (center.y + sy * scale - rect.min.y) * px_per_unit_y,
            d,
        )
    };

    // Sample and rasterize the surface with per-pixel depth testing.
    let dx = (plot.x_range[1] - plot.x_range[0]) / (plot.nx - 1) as f64;
    let dy = (plot.y_range[1] - plot.y_range[0]) / (plot.ny - 1) as f64;
    let z_span = (plot.z_range[1] - plot.z_range[0]).max(1e-9);
    let wire_color = Color32::from_rgb(30, 80, 200);
    for j in 0..plot.ny - 1 {
        for i in 0..plot.nx - 1 {
            let x0 = plot.x_range[0] + i as f64 * dx;
            let x1 = x0 + dx;
            let y0 = plot.y_range[0] + j as f64 * dy;
            let y1 = y0 + dy;
            let z00 = plot.values[j * plot.nx + i];
            let z10 = plot.values[j * plot.nx + i + 1];
            let z11 = plot.values[(j + 1) * plot.nx + i + 1];
            let z01 = plot.values[(j + 1) * plot.nx + i];
            if !z00.is_finite() || !z10.is_finite() || !z11.is_finite() || !z01.is_finite() {
                continue;
            }
            // Diffuse shading from the local surface slope.
            let dzdx = ((z10 + z11) - (z00 + z01)) * 0.5;
            let dzdy = ((z01 + z11) - (z00 + z10)) * 0.5;
            let shade = (0.88 - 0.18 * dzdx - 0.12 * dzdy).clamp(0.5, 1.15) as f32;
            let projected: [(f32, f32, f32); 4] = [
                map(x0, y0, z00),
                map(x1, y0, z10),
                map(x1, y1, z11),
                map(x0, y1, z01),
            ];
            if wireframe {
                for k in 0..4 {
                    buffer.line(projected[k], projected[(k + 1) % 4], wire_color, 0.003);
                }
            } else {
                let vertex = |k: usize, z: f64| SurfaceVertex {
                    x: projected[k].0,
                    y: projected[k].1,
                    d: projected[k].2,
                    rgb: {
                        let c = surface_color(((z - plot.z_range[0]) / z_span) as f32, shade);
                        [c.r() as f32, c.g() as f32, c.b() as f32]
                    },
                };
                let v = [
                    vertex(0, z00),
                    vertex(1, z10),
                    vertex(2, z11),
                    vertex(3, z01),
                ];
                buffer.triangle(v[0], v[1], v[2]);
                buffer.triangle(v[0], v[2], v[3]);
            }
        }
    }

    // Axis bounding box with depth so hidden edges never show through.
    let corners = [
        (plot.x_range[0], plot.y_range[0], plot.z_range[0]),
        (plot.x_range[1], plot.y_range[0], plot.z_range[0]),
        (plot.x_range[1], plot.y_range[1], plot.z_range[0]),
        (plot.x_range[0], plot.y_range[1], plot.z_range[0]),
        (plot.x_range[0], plot.y_range[0], plot.z_range[1]),
        (plot.x_range[1], plot.y_range[0], plot.z_range[1]),
        (plot.x_range[1], plot.y_range[1], plot.z_range[1]),
        (plot.x_range[0], plot.y_range[1], plot.z_range[1]),
    ];
    let projected_corners: [(f32, f32, f32); 8] =
        std::array::from_fn(|k| map(corners[k].0, corners[k].1, corners[k].2));
    let edge_color = Color32::from_rgb(140, 146, 156);
    for (a, b) in [
        (0, 1), (1, 2), (2, 3), (3, 0),
        (4, 5), (5, 6), (6, 7), (7, 4),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ] {
        buffer.line(projected_corners[a], projected_corners[b], edge_color, 0.0);
    }

    let image = egui::ColorImage::new([bw, bh], background);
    let mut image = image;
    image.pixels = buffer.pixels;
    let texture = ctx.load_texture(
        format!("mathcraft_plot3d_{cell}_{line}"),
        image,
        egui::TextureOptions::LINEAR,
    );
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );

    let label_font = egui::FontId::proportional(9.0);
    let label_color = Color32::from_gray(70);
    for (idx, name) in [(1, &plot.x_label), (3, &plot.y_label), (7, &plot.z_label)] {
        let (bx, by, _) = projected_corners[idx];
        let pos = Pos2::new(rect.min.x + bx / px_per_unit_x, rect.min.y + by / px_per_unit_y);
        painter.text(pos + Vec2::new(4.0, -4.0), egui::Align2::LEFT_BOTTOM, name, label_font.clone(), label_color);
    }

    painter.text(
        Pos2::new(rect.min.x + 4.0, rect.max.y - 14.0),
        egui::Align2::LEFT_BOTTOM,
        "Drag to rotate · Wheel to zoom · Shift+drag to pan",
        egui::FontId::proportional(9.0),
        Color32::from_gray(130),
    );
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_plot2d_and_plot3d_sources() {
        let p2 = plot_from_source("plot2d(sin(x), x=0..2*Pi)").expect("2d plot");
        match p2 {
            PlotData::TwoD(plot) => {
                assert_eq!(plot.series.len(), 1);
                assert!(plot.series[0].segments[0].len() > 100);
                assert!((plot.x_range[0] - 0.0).abs() < 1e-6);
                assert!((plot.x_range[1] - 2.0 * std::f64::consts::PI).abs() < 1e-6);
                assert!(plot.y_range[1] > 0.9 && plot.y_range[0] < -0.9);
            }
            _ => panic!("expected 2D plot"),
        }

        let p3 = plot_from_source("plot3d(x^2+y^2, x=-2..2, y=-2..2)").expect("3d plot");
        match p3 {
            PlotData::ThreeD(plot) => {
                assert_eq!(plot.values.len(), GRID_3D * GRID_3D);
                assert!(plot.z_range[1] > 7.0);
            }
            _ => panic!("expected 3D plot"),
        }
    }

    #[test]
    fn samples_engine_descriptor_with_session_vars() {
        // Mirrors how Session::eval_lines lowers `plot2d(...)` to a PLOT descriptor
        // while leaving unbound session variables as `Term::Var`.
        let term = evaluate("plot2d(a*sin(x), x=0..Pi)", |name| {
            mathcraft::symbolic::builtins::constant_name(name)
                .map(Term::Const)
                .unwrap_or_else(|| Term::Var(name.to_owned()))
        })
        .expect("parses");
        assert!(matches!(&term, Term::Call(name, _) if name == "PLOT"));
        let mut vars = HashMap::new();
        vars.insert("a".to_owned(), Term::Num(Value::from_f64(3.0)));
        let plot = plot_from_term(&term, &vars).expect("plot");
        match plot {
            PlotData::TwoD(p) => assert!(p.y_range[1] > 2.8),
            _ => panic!("expected 2D plot"),
        }
    }

    #[test]
    fn supports_multiple_curves_and_parametric_plot2d() {
        let multi = plot_from_source("plot2d([sin(x), cos(x)], x=0..Pi)").expect("multi");
        match multi {
            PlotData::TwoD(p) => assert_eq!(p.series.len(), 2),
            _ => panic!("expected 2D"),
        }
        let param =
            plot_from_source("plot2d([cos(t), sin(t), t=0..2*Pi])").expect("parametric");
        match param {
            PlotData::TwoD(p) => {
                assert_eq!(p.series.len(), 1);
                assert!(p.x_range[0] < -0.9 && p.x_range[1] > 0.9);
            }
            _ => panic!("expected 2D"),
        }
    }

    #[test]
    fn renders_interactive_plots_without_panicking() {
        let ctx = Context::default();
        let data = plot_from_source("plot2d(sin(x), x=0..2*Pi)").expect("2d");
        let mut view = PlotView::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, ctx, &data, &mut view, 0, 0);
            });
        });
        let data3 = plot_from_source("plot3d(sin(x)*cos(y), x=-2..2, y=-2..2)").expect("3d");
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, ctx, &data3, &mut view, 0, 1);
            });
        });
    }

    #[test]
    fn depth_buffer_hides_occluded_geometry_regardless_of_draw_order() {
        let near = SurfaceVertex { x: 4.0, y: 4.0, d: 0.9, rgb: [255.0, 0.0, 0.0] };
        let far = SurfaceVertex { x: 4.0, y: 4.0, d: 0.1, rgb: [0.0, 0.0, 255.0] };
        let tri = |v: SurfaceVertex| [
            SurfaceVertex { x: 1.0, y: 1.0, ..v },
            SurfaceVertex { x: 8.0, y: 1.0, ..v },
            SurfaceVertex { x: 4.0, y: 8.0, ..v },
        ];
        let red = Color32::from_rgb(255, 0, 0);
        for (first, second) in [(near, far), (far, near)] {
            let mut buffer = DepthBuffer::new(10, 10, Color32::WHITE);
            let a = tri(first);
            let b = tri(second);
            buffer.triangle(a[0], a[1], a[2]);
            buffer.triangle(b[0], b[1], b[2]);
            assert_eq!(buffer.pixels[4 * 10 + 4], red);
        }

        let mut buffer = DepthBuffer::new(10, 10, Color32::WHITE);
        let a = tri(near);
        buffer.triangle(a[0], a[1], a[2]);
        buffer.line((1.0, 4.0, 0.2), (8.0, 4.0, 0.2), Color32::from_rgb(0, 0, 255), 0.0);
        assert_eq!(buffer.pixels[4 * 10 + 4], red, "line behind surface must be hidden");
        buffer.line((1.0, 4.0, 0.95), (8.0, 4.0, 0.95), Color32::from_rgb(0, 255, 0), 0.0);
        assert_eq!(buffer.pixels[4 * 10 + 4], Color32::from_rgb(0, 255, 0));
    }

    #[test]
    fn rotated_plot3d_renders_shaded_and_wireframe() {
        let ctx = Context::default();
        let data = plot_from_source("plot3d(sin(x)*cos(y), x=-2..2, y=-2..2)").expect("3d");
        let mut view = PlotView::default();
        for (yaw, pitch) in [(-45.0, 28.0), (0.0, 0.0), (90.0, -60.0), (215.0, 75.0)] {
            view.yaw = yaw;
            view.pitch = pitch;
            view.wireframe = pitch == 0.0;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(ui, ctx, &data, &mut view, 0, 2);
                });
            });
        }
    }
}
