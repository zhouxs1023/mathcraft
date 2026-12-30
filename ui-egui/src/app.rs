use egui::{Color32, Context, Id, Key, KeyboardShortcut, Modifiers, RichText, ScrollArea, Ui};

use crate::mathdoc::MathDoc;
use crate::mathedit::{MathEditResponse, MathEditor};
use crate::render::{FormulaRenderer, em_size_for_input_font};
use crate::session::{OutputLine, Session, eval_rich_on_big_stack};

#[derive(Clone, Copy, PartialEq, Eq)]
enum CellKind {
    Text,
    Math,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FormulaView {
    Svg,
    Latex,
    Plain,
}

impl FormulaView {
    fn label(self) -> &'static str {
        match self {
            Self::Svg => "SVG",
            Self::Latex => "LaTeX",
            Self::Plain => "Plain",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputMode {
    TwoD,
    Linear,
}

impl InputMode {
    fn label(self) -> &'static str {
        match self {
            Self::TwoD => "2D",
            Self::Linear => "Linear",
        }
    }
}

const OUTPUT_COLOR: Color32 = Color32::from_rgb(20, 58, 138);
const ERROR_COLOR: Color32 = Color32::from_rgb(180, 35, 24);

struct Cell {
    kind: CellKind,
    source: String,
    doc: MathDoc,
    outputs: Vec<OutputLine>,
    error: bool,
    exec_count: Option<usize>,
    show_source: bool,
    mode: Option<InputMode>,
}

impl Cell {
    fn text(source: impl Into<String>) -> Self {
        let source = source.into();
        Self {
            kind: CellKind::Text,
            doc: MathDoc::from_text(&source),
            source,
            outputs: Vec::new(),
            error: false,
            exec_count: None,
            show_source: false,
            mode: None,
        }
    }

    fn math(source: impl Into<String>) -> Self {
        let source = source.into();
        Self {
            kind: CellKind::Math,
            doc: MathDoc::from_text(&source),
            source,
            outputs: Vec::new(),
            error: false,
            exec_count: None,
            show_source: false,
            mode: None,
        }
    }

    fn sync_source_from_doc(&mut self) {
        self.source = self.doc.to_maple();
    }

    fn sync_doc_from_source(&mut self) {
        self.doc.set_from_maple(&self.source);
    }
}

const PALETTE_GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "常用符号",
        &[
            ("√", "sqrt(x)"),
            ("a/b", "(a)/(b)"),
            ("x^n", "x^n"),
            ("x_i", "x__i"),
            ("π", "pi"),
        ],
    ),
    (
        "初等函数",
        &[("sin", "sin(x)"), ("cos", "cos(x)"), ("ln", "ln(x)"), ("exp", "exp(x)")],
    ),
    (
        "微积分",
        &[
            ("diff", "diff(x^2, x)"),
            ("int", "int(x, x=0..1)"),
            ("sum", "sum(k, k=1..n)"),
        ],
    ),
    (
        "代数与方程",
        &[
            ("solve", "solve(x^2-4=0, x)"),
            ("expand", "expand((x+1)^2)"),
            ("factor", "factor(x^2-1)"),
            ("simplify", "simplify(sin(x)^2+cos(x)^2)"),
        ],
    ),
];

const HELP_ITEMS: &[(&str, &str)] = &[
    ("2D 输入", "/ 分式，^ 上标，_ 下标，sqrt(...) 根号，( ) 分组，Space 跳出脚本/分式"),
    ("算术", "2+3*4, 1/3+1/6, 20!, sqrt(9/16)"),
    ("精确实数", "1/3 保持分数；1./3 得到浮点；Digits := 20 改变精度"),
    ("符号化简", "a+2a, expand((x+1)^2), factor(x^2-1), simplify(sin(x)^2+cos(x)^2)"),
    ("微积分", "diff(x*sin(x), x), limit(sin(x)/x, x=0), sum(k, k=1..n)"),
    ("方程", "solve(2*x-10=0, x), solve(x^2=1, x)"),
    ("赋值", "a := 5 后可在后续单元使用 a^2+1"),
    ("多语句", "a := 3; b := 4; a^2+b^2"),
    ("抑制输出", "a := 5:   （末尾冒号不显示结果）"),
    ("公式渲染", "Maple 结果 → LaTeX → SVG（STIX Two Math / resvg），可切换 SVG/LaTeX/Plain"),
    ("按键", "Enter 计算；Shift+Enter 可在 Linear 文本框换行；方向键移动 2D 光标"),
];

pub struct WorksheetApp {
    cells: Vec<Cell>,
    session: Session,
    renderer: FormulaRenderer,
    formula_view: FormulaView,
    input_mode: InputMode,
    next_exec: usize,
    focused_cell: Option<usize>,
    focus_request: Option<usize>,
    pending_run: Option<usize>,
    show_help: bool,
    show_palette: bool,
    palette_open: [bool; 4],
    status: String,
}

impl WorksheetApp {
    pub fn new(ctx: &Context) -> Self {
        setup_fonts(ctx);
        setup_visuals(ctx);

        Self {
            cells: seed_cells(),
            session: Session::new(),
            renderer: FormulaRenderer::new(),
            formula_view: FormulaView::Svg,
            input_mode: InputMode::TwoD,
            next_exec: 0,
            focused_cell: None,
            focus_request: None,
            pending_run: None,
            show_help: false,
            show_palette: true,
            palette_open: [true; 4],
            status: "Ready — 2D 输入：/ 分式、^ 上标、_ 下标、sqrt 根号，Enter 计算".to_owned(),
        }
    }
}

impl eframe::App for WorksheetApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.draw_ui(ctx);
    }
}

impl WorksheetApp {
    fn draw_ui(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Mathcraft Worksheet");
                ui.separator();
                if ui.button("+ Math").clicked() {
                    let idx = self.append_math("");
                    self.request_focus(idx);
                }
                if ui.button("+ Text").clicked() {
                    let idx = self.append_text("");
                    self.request_focus(idx);
                }
                if ui.button("Run All").clicked() {
                    self.run_all();
                }
                if ui.button("Clear Outputs").clicked() {
                    self.clear_outputs();
                }
                if ui.button("Reset Session").clicked() {
                    self.session.clear();
                    self.next_exec = 0;
                    self.status = "Session reset".to_owned();
                }
                if ui.button("Examples").clicked() {
                    self.cells = seed_cells();
                    self.session.clear();
                    self.next_exec = 0;
                    self.status = "Loaded example worksheet".to_owned();
                }
                ui.separator();
                for view in [FormulaView::Svg, FormulaView::Latex, FormulaView::Plain] {
                    if ui.selectable_label(self.formula_view == view, view.label()).clicked() {
                        self.formula_view = view;
                        self.status = format!("Output view: {}", view.label());
                    }
                }
                ui.separator();
                for mode in [InputMode::TwoD, InputMode::Linear] {
                    if ui.selectable_label(self.input_mode == mode, mode.label()).clicked() {
                        for cell in &mut self.cells {
                            if cell.kind == CellKind::Math && cell.mode.is_none() {
                                if mode == InputMode::TwoD {
                                    cell.sync_doc_from_source();
                                } else {
                                    cell.sync_source_from_doc();
                                }
                            }
                        }
                        self.input_mode = mode;
                        self.status = format!("Input mode: {}", mode.label());
                    }
                }
                ui.separator();
                ui.toggle_value(&mut self.show_palette, "Palettes");
                ui.toggle_value(&mut self.show_help, "Help");
            });
        });

        self.show_palette_panel(ctx);

        if self.show_help {
            egui::SidePanel::right("help")
                .resizable(true)
                .default_width(310.0)
                .show(ctx, |ui| {
                    ui.heading("Mathcraft Syntax");
                    ui.label("第三阶段：2D WYSIWYG 公式编辑（/、^、_、sqrt）+ Maple 求值");
                    ui.separator();
                    for (title, body) in HELP_ITEMS {
                        ui.strong(*title);
                        ui.label(*body);
                        ui.add_space(4.0);
                    }
                });
        }

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!(
                        "Cells: {} · Digits: {} · Engine: mathcraft · SVG: STIX Two Math",
                        self.cells.len(),
                        self.session.digits()
                    ));
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                // `set_max_width` widens the ui if given a value larger than the available
                // space, so clamp it to the area left by the side panels (Help / Palettes).
                ui.set_max_width(ui.available_width().min(980.0));
                ui.add_space(14.0);
                ui.heading("Untitled Worksheet");
                ui.label("Maple / Jupyter 风格线性工作表 · Maple → LaTeX → SVG");
                ui.add_space(10.0);

                let cell_count = self.cells.len();
                for idx in 0..cell_count {
                    if idx >= self.cells.len() {
                        break;
                    }
                    self.show_cell(ui, ctx, idx);
                    ui.add_space(8.0);
                }

                ui.horizontal(|ui| {
                    if ui.button("+ 新数学输入行").clicked() {
                        let idx = self.append_math("");
                        self.request_focus(idx);
                    }
                    if ui.button("+ 新文本行").clicked() {
                        let idx = self.append_text("");
                        self.request_focus(idx);
                    }
                });
                ui.add_space(20.0);
            });
        });

        if let Some(idx) = self.pending_run.take() {
            self.run_cell(idx, true);
        }
    }
}

impl WorksheetApp {
    /// Maple-style collapsible palette sidebar with a top-left arrow to hide/show it.
    fn show_palette_panel(&mut self, ctx: &Context) {
        if !self.show_palette {
            // When collapsed, show only a small expand arrow (no side panel) so there
            // is no empty panel strip left of the worksheet.
            egui::Area::new(Id::new("palette_expand"))
                .fixed_pos(egui::pos2(6.0, 34.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let resp = ui.add_sized([24.0, 24.0], egui::Button::new("▶"));
                    if resp.on_hover_text("展开左侧栏").clicked() {
                        self.show_palette = true;
                    }
                });
            return;
        }

        egui::SidePanel::left("palettes")
            .resizable(true)
            .default_width(210.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([20.0, 20.0], egui::Button::new("◀").frame(false))
                        .on_hover_text("收起左侧栏")
                        .clicked()
                    {
                        self.show_palette = false;
                    }
                    ui.strong("Palettes");
                });
                ui.label("点击插入到当前输入单元");
                ui.separator();
                ScrollArea::vertical().show(ui, |ui| {
                    for (group_idx, (title, items)) in PALETTE_GROUPS.iter().enumerate() {
                        let header = egui::CollapsingHeader::new(*title)
                            .id_salt(("palette_group", group_idx))
                            .open(Some(self.palette_open[group_idx]))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for (label, template) in *items {
                                        if ui.button(*label).on_hover_text(*template).clicked() {
                                            self.insert_text(template);
                                        }
                                    }
                                });
                            });
                        if header.header_response.clicked() {
                            self.palette_open[group_idx] = !self.palette_open[group_idx];
                        }
                        ui.separator();
                    }
                    ui.label(format!("Digits = {}", self.session.digits()));
                    let vars = self.session.var_names();
                    if vars.is_empty() {
                        ui.label("Variables: (none)");
                    } else {
                        ui.label(format!("Variables: {}", vars.join(", ")));
                    }
                });
            });
    }

    fn show_cell(&mut self, ui: &mut Ui, ctx: &Context, idx: usize) {
        let kind = self.cells[idx].kind;
        let exec_label = self.cells[idx]
            .exec_count
            .map(|n| format!("[{n}]>"))
            .unwrap_or_else(|| "[ ]>".to_owned());
        let prompt = if kind == CellKind::Math {
            exec_label
        } else {
            "#".to_owned()
        };

        let frame = egui::Frame::default()
            .fill(Color32::from_gray(250))
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_gray(222)))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .corner_radius(4.0);

        frame.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.label(
                    RichText::new(prompt)
                        .monospace()
                        .color(if kind == CellKind::Math {
                            Color32::from_rgb(166, 45, 38)
                        } else {
                            Color32::from_gray(120)
                        })
                        .strong(),
                );

                ui.vertical(|ui| {
                    self.show_cell_buttons(ui, idx);
                    if idx >= self.cells.len() {
                        return;
                    }

                    let input_id = Id::new(("cell_input", idx));
                    if self.focus_request == Some(idx) {
                        ui.memory_mut(|mem| mem.request_focus(input_id));
                        self.focus_request = None;
                    }

                    let effective_mode = self.cells[idx].mode.unwrap_or(self.input_mode);
                    match kind {
                        CellKind::Math => {
                            ui.horizontal(|ui| {
                                ui.small("Input:");
                                for mode in [InputMode::TwoD, InputMode::Linear] {
                                    let selected = effective_mode == mode;
                                    if ui.selectable_label(selected, mode.label()).clicked() {
                                        let cell = &mut self.cells[idx];
                                        if mode == InputMode::TwoD {
                                            cell.sync_doc_from_source();
                                        } else {
                                            cell.sync_source_from_doc();
                                        }
                                        cell.mode = Some(mode);
                                        self.status = format!("Cell {} input mode: {}", idx + 1, mode.label());
                                    }
                                }
                                ui.label(RichText::new("  / 分式  ^ 上标  _ 下标  sqrt 根号  Space 跳出").small().color(Color32::from_gray(120)));
                            });

                            let (gained_focus, has_focus, enter_pressed) = {
                                let cell = &mut self.cells[idx];
                                match effective_mode {
                                    InputMode::TwoD => {
                                        let size = two_d_font_size(ui);
                                        let MathEditResponse { response, enter_pressed, changed } =
                                            MathEditor::show(ui, input_id, &mut cell.doc, size, ui.available_width().max(260.0));
                                        if changed {
                                            cell.sync_source_from_doc();
                                        }
                                        (response.gained_focus(), response.has_focus(), enter_pressed)
                                    }
                                    InputMode::Linear => {
                                        let r = TextEditBuilder::new(&mut cell.source, idx)
                                            .hint_text("输入线性 Maple 公式，例如 2+3*4、expand((x+1)^2)")
                                            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                                            .show(ui, input_id);
                                        (r.gained_focus, r.has_focus, false)
                                    }
                                }
                            };

                            if gained_focus {
                                self.focused_cell = Some(idx);
                            }
                            if effective_mode == InputMode::Linear && has_focus && plain_enter_pressed(ctx) {
                                self.pending_run = Some(idx);
                            }
                            if effective_mode == InputMode::TwoD && enter_pressed {
                                self.pending_run = Some(idx);
                            }

                            ui.label(
                                RichText::new(format!("Maple: {}", self.cells[idx].source))
                                    .small()
                                    .monospace()
                                    .color(Color32::from_gray(130)),
                            );
                        }
                        CellKind::Text => {
                            let edit = TextEditBuilder::new(&mut self.cells[idx].source, idx)
                                .hint_text("文本说明（不会计算）")
                                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                                .show(ui, input_id);
                            if edit.gained_focus {
                                self.focused_cell = Some(idx);
                            }
                        }
                    }

                    if kind == CellKind::Math {
                        self.show_outputs(ui, ctx, idx);
                    }
                });
            });
        });
    }

    fn show_outputs(&mut self, ui: &mut Ui, ctx: &Context, idx: usize) {
        let outputs = self.cells[idx].outputs.clone();
        if outputs.is_empty() {
            ui.label(
                RichText::new("按 Enter 计算")
                    .italics()
                    .color(Color32::from_gray(150)),
            );
            return;
        }

        let error = self.cells[idx].error;
        let show_source = self.cells[idx].show_source;
        let view = self.formula_view;
        let mode = self.cells[idx].mode.unwrap_or(self.input_mode);
        let formula_em_size = match mode {
            // 2D editor and SVG both use STIX Two Math with the same digit ratio.
            InputMode::TwoD => two_d_font_size(ui),
            InputMode::Linear => em_size_for_input_font(input_font_size(ui)),
        };

        for line in &outputs {
            match view {
                FormulaView::Svg if !error && !line.latex.is_empty() => {
                    match self.renderer.texture(ctx, &line.latex, OUTPUT_COLOR, formula_em_size) {
                        Ok(tex) => {
                            let available = ui.available_width().max(40.0);
                            let scale = (available / tex.size.x).min(1.0);
                            let response = ui.add(
                                egui::Image::new(&tex.handle)
                                    .fit_to_exact_size(tex.size * scale)
                                    .sense(egui::Sense::hover()),
                            );
                            response.on_hover_text(format!("Maple: {}", line.text));
                        }
                        Err(err) => {
                            ui.label(
                                RichText::new(format!("= {}", line.text))
                                    .monospace()
                                    .color(ERROR_COLOR),
                            )
                            .on_hover_text(format!("SVG 渲染失败: {err}"));
                        }
                    }
                }
                FormulaView::Latex if !error && !line.latex.is_empty() => {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("= {}", line.latex))
                                .text_style(egui::TextStyle::Monospace)
                                .monospace()
                                .color(OUTPUT_COLOR),
                        )
                        .wrap(),
                    );
                }
                _ => {
                    let color = if error { ERROR_COLOR } else { OUTPUT_COLOR };
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("= {}", line.text))
                                .text_style(egui::TextStyle::Monospace)
                                .monospace()
                                .color(color),
                        )
                        .wrap(),
                    );
                }
            }
            if show_source && !error && !line.latex.is_empty() {
                ui.label(
                    RichText::new(format!("LaTeX: {}", line.latex))
                        .small()
                        .monospace()
                        .color(Color32::from_gray(120)),
                );
            }
        }

        if !error {
            ui.horizontal(|ui| {
                if ui.small_button("TeX").clicked() {
                    self.cells[idx].show_source = !show_source;
                }
                if ui.small_button("Copy TeX").clicked() {
                    let latex = outputs
                        .iter()
                        .map(|line| line.latex.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ctx.copy_text(latex);
                    self.status = "LaTeX copied to clipboard".to_owned();
                }
                if ui.small_button("Copy SVG").clicked() {
                    let svgs = outputs
                        .iter()
                        .filter(|line| !line.latex.is_empty())
                        .map(|line| {
                            self.renderer
                                .latex_to_svg(&line.latex, OUTPUT_COLOR, formula_em_size)
                        })
                        .collect::<Result<Vec<_>, _>>();
                    match svgs {
                        Ok(svgs) if !svgs.is_empty() => {
                            ctx.copy_text(svgs.join("\n"));
                            self.status = "SVG copied to clipboard".to_owned();
                        }
                        Ok(_) => self.status = "No SVG output to copy".to_owned(),
                        Err(err) => self.status = format!("SVG error: {err}"),
                    }
                }
            });
        }
    }

    fn show_cell_buttons(&mut self, ui: &mut Ui, idx: usize) {
        ui.horizontal(|ui| {
            ui.small(if self.cells[idx].kind == CellKind::Math {
                "Math Input"
            } else {
                "Text"
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Del").clicked() {
                    self.delete_cell(idx);
                    return;
                }
                if ui.small_button("↓").clicked() && idx + 1 < self.cells.len() {
                    self.cells.swap(idx, idx + 1);
                }
                if ui.small_button("↑").clicked() && idx > 0 {
                    self.cells.swap(idx, idx - 1);
                }
                if ui.small_button("+T").clicked() {
                    let new_idx = self.insert_after(idx, Cell::text(""));
                    self.request_focus(new_idx);
                }
                if ui.small_button("+M").clicked() {
                    let new_idx = self.insert_after(idx, Cell::math(""));
                    self.request_focus(new_idx);
                }
                if self.cells[idx].kind == CellKind::Math && ui.small_button("Run").clicked() {
                    self.pending_run = Some(idx);
                }
            });
        });
    }

    fn run_cell(&mut self, idx: usize, advance: bool) {
        if idx >= self.cells.len() || self.cells[idx].kind != CellKind::Math {
            return;
        }
        let src = self.cells[idx].source.trim().to_owned();
        if src.is_empty() {
            self.cells[idx].outputs.clear();
            self.cells[idx].error = false;
            return;
        }

        let taken = std::mem::replace(&mut self.session, Session::empty());
        let (returned, result) = eval_rich_on_big_stack(taken, src);
        self.session = returned;

        self.next_exec += 1;
        let cell = &mut self.cells[idx];
        cell.exec_count = Some(self.next_exec);
        match result {
            Ok(outputs) => {
                cell.outputs = outputs;
                cell.error = false;
                self.status = format!("Execution [{}] finished", self.next_exec);
            }
            Err(err) => {
                cell.outputs = vec![OutputLine {
                    text: format!("Error: {err}"),
                    latex: String::new(),
                }];
                cell.error = true;
                self.status = format!("Execution [{}] failed", self.next_exec);
            }
        }

        if advance {
            if idx + 1 < self.cells.len() {
                self.request_focus(idx + 1);
            } else {
                let new_idx = self.append_math("");
                self.request_focus(new_idx);
            }
        }
    }

    fn run_all(&mut self) {
        let indices: Vec<usize> = self
            .cells
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == CellKind::Math)
            .map(|(i, _)| i)
            .collect();
        for idx in indices {
            self.run_cell(idx, false);
            if self.cells[idx].error {
                break;
            }
        }
    }

    fn clear_outputs(&mut self) {
        for cell in &mut self.cells {
            cell.outputs.clear();
            cell.error = false;
            cell.exec_count = None;
        }
        self.status = "Outputs cleared".to_owned();
    }

    fn insert_text(&mut self, text: &str) {
        let target = self
            .focused_cell
            .filter(|&i| i < self.cells.len() && self.cells[i].kind == CellKind::Math)
            .or_else(|| self.cells.iter().rposition(|c| c.kind == CellKind::Math));
        let idx = match target {
            Some(i) => i,
            None => self.append_math(""),
        };
        let mode = self.cells[idx].mode.unwrap_or(self.input_mode);
        if mode == InputMode::TwoD {
            self.cells[idx].doc.insert_maple(text);
            self.cells[idx].sync_source_from_doc();
        } else {
            self.cells[idx].source.push_str(text);
        }
        self.request_focus(idx);
        self.status = format!("Inserted `{text}` into cell {}", idx + 1);
    }

    fn append_math(&mut self, source: &str) -> usize {
        self.cells.push(Cell::math(source));
        self.cells.len() - 1
    }

    fn append_text(&mut self, source: &str) -> usize {
        self.cells.push(Cell::text(source));
        self.cells.len() - 1
    }

    fn insert_after(&mut self, idx: usize, cell: Cell) -> usize {
        let pos = (idx + 1).min(self.cells.len());
        self.cells.insert(pos, cell);
        pos
    }

    fn delete_cell(&mut self, idx: usize) {
        if idx < self.cells.len() {
            self.cells.remove(idx);
        }
        if self.cells.is_empty() {
            self.cells.push(Cell::math(""));
        }
        self.focused_cell = None;
        self.status = "Cell deleted".to_owned();
    }

    fn request_focus(&mut self, idx: usize) {
        self.focus_request = Some(idx);
        self.focused_cell = Some(idx);
    }
}

fn input_font_size(ui: &Ui) -> f32 {
    ui.style()
        .text_styles
        .get(&egui::TextStyle::Monospace)
        .map_or(12.0, |id| id.size)
}

fn two_d_font_size(ui: &Ui) -> f32 {
    (input_font_size(ui) + 4.0).max(16.0)
}

struct TextEditResult {
    gained_focus: bool,
    has_focus: bool,
}

struct TextEditBuilder<'a> {
    source: &'a mut String,
    idx: usize,
    hint: &'static str,
    return_key: KeyboardShortcut,
}

impl<'a> TextEditBuilder<'a> {
    fn new(source: &'a mut String, idx: usize) -> Self {
        Self {
            source,
            idx,
            hint: "",
            return_key: KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter),
        }
    }

    fn hint_text(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }

    fn return_key(mut self, return_key: KeyboardShortcut) -> Self {
        self.return_key = return_key;
        self
    }

    fn show(self, ui: &mut Ui, id: Id) -> TextEditResult {
        let response = egui::TextEdit::multiline(self.source)
            .id(id)
            .code_editor()
            .return_key(self.return_key)
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .hint_text(self.hint)
            .show(ui)
            .response;

        let _ = self.idx;
        TextEditResult {
            gained_focus: response.gained_focus(),
            has_focus: response.has_focus(),
        }
    }
}

fn plain_enter_pressed(ctx: &Context) -> bool {
    ctx.input(|input| {
        let ime_active = input
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::Ime(_)));
        !ime_active
            && input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.is_none()
                )
            })
    })
}

fn seed_cells() -> Vec<Cell> {
    vec![
        Cell::text(
            "Mathcraft Worksheet — 第三阶段：2D WYSIWYG 公式编辑\n\
              输入支持 / 分式、^ 上标、_ 下标、sqrt 根号（可继续输入，Space 可跳出脚本/分式）。\n\
              Enter 计算；结果以 Maple → LaTeX → SVG（STIX Two Math）渲染，可切换 SVG/LaTeX/Plain。",
        ),
        Cell::math("2+3*4"),
        Cell::math("1/3 + 1/6"),
        Cell::math("a := 5"),
        Cell::math("a^2 + 2*a + 1"),
        Cell::math("sqrt(2) + 1"),
        Cell::math("expand((x+1)^2)"),
        Cell::math("diff(x*sin(x), x)"),
        Cell::math("sum(k, k=1..n)"),
        Cell::math("solve(x^2 - 4 = 0, x)"),
        Cell::math(""),
    ]
}

fn setup_visuals(ctx: &Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = Color32::from_gray(242);
    visuals.window_fill = Color32::from_gray(250);
    ctx.set_visuals(visuals);
}

fn setup_fonts(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    // STIX Two Math is used by both 2D editor input and SVG formula output.
    fonts.font_data.insert(
        "stix-math".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(latex_rust::STIX_TWO_MATH_OTF)),
    );
    fonts
        .families
        .insert(egui::FontFamily::Name("stix-math".into()), vec!["stix-math".to_owned()]);

    #[cfg(not(target_arch = "wasm32"))]
    {
        let candidates = [
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simhei.ttf",
            r"C:\Windows\Fonts\msyhbd.ttc",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert(
                    "cjk".to_owned(),
                    std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                );
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "cjk".to_owned());
                fonts
                    .families
                    .entry(egui::FontFamily::Monospace)
                    .or_default()
                    .push("cjk".to_owned());
                break;
            }
        }
    }

    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use eframe::egui::containers::panel::PanelState;

    fn frame_input() -> egui::RawInput {
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1180.0, 780.0),
        ));
        input
    }

    fn click_at(input: &mut egui::RawInput, pos: egui::Pos2) {
        use eframe::egui::{Event, PointerButton};
        input.events.push(Event::PointerMoved(pos));
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        });
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
    }

    fn click_at_separate_frames(
        ctx: &Context,
        app: &mut WorksheetApp,
        pos: egui::Pos2,
        time_base: f64,
    ) {
        use eframe::egui::{Event, PointerButton};
        let mut input = frame_input();
        input.time = Some(time_base);
        input.events.push(Event::PointerMoved(pos));
        let _ = ctx.run(input, |ctx| app.draw_ui(ctx));

        let mut input = frame_input();
        input.time = Some(time_base + 0.1);
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        });
        let _ = ctx.run(input, |ctx| app.draw_ui(ctx));

        let mut input = frame_input();
        input.time = Some(time_base + 0.2);
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
        let _ = ctx.run(input, |ctx| app.draw_ui(ctx));
    }

    /// Palette categories collapse/expand on label click, and the top-left arrow
    /// hides/shows the whole left sidebar.
    #[test]
    fn palette_sections_and_sidebar_arrow() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);
        assert!(app.show_palette);

        let mut input = frame_input();
        input.time = Some(1.0);
        let _ = ctx.run(input, |ctx| app.draw_ui(ctx));
        assert!(app.palette_open.iter().all(|&open| open));

        // First category header sits below the title, hint and separator.
        let header_pos = egui::pos2(40.0, 91.0);

        // Click the category label to collapse, then again to expand.
        for expected in [false, true, false, true] {
            let mut input = frame_input();
            input.time = Some(2.0 + (if expected { 2.0 } else { 1.0 }));
            click_at(&mut input, header_pos);
            let _ = ctx.run(input, |ctx| app.draw_ui(ctx));
            assert_eq!(app.palette_open[0], expected, "header click {expected}");
        }

        // Click the top-left arrow to collapse the whole left sidebar.
        let mut input = frame_input();
        input.time = Some(10.0);
        click_at(&mut input, egui::pos2(18.0, 46.0));
        let _ = ctx.run(input, |ctx| app.draw_ui(ctx));
        assert!(!app.show_palette);
        let _ = ctx.run(frame_input(), |ctx| {
            app.draw_ui(ctx);
            assert!(
                ctx.available_rect().min.x < 20.0,
                "sidebar did not collapse: avail={:?}",
                ctx.available_rect()
            );
        });

        // Click the floating arrow to show the sidebar again.
        click_at_separate_frames(&ctx, &mut app, egui::pos2(18.0, 46.0), 11.0);
        assert!(app.show_palette);
        let _ = ctx.run(frame_input(), |ctx| {
            app.draw_ui(ctx);
            assert!(
                ctx.available_rect().min.x > 180.0,
                "sidebar did not expand: avail={:?}",
                ctx.available_rect()
            );
        });
    }

    /// With both Palettes and Help open, worksheet inputs and outputs must fit in the
    /// space between the panels rather than expanding underneath the Help panel.
    #[test]
    fn help_panel_does_not_overlap_cell_content() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);
        app.show_help = true;

        // First frame establishes the panels; evaluate all cells so SVG outputs are present.
        let _ = ctx.run(frame_input(), |ctx| app.draw_ui(ctx));
        app.run_all();

        let _ = ctx.run(frame_input(), |ctx| {
            app.draw_ui(ctx);
            let help = PanelState::load(ctx, Id::new("help")).expect("help panel");
            let available = ctx.available_rect();
            assert!(
                help.rect.min.x >= available.max.x - 1.0,
                "help panel overlaps central area: {:?} vs {:?}",
                help.rect,
                available
            );
            for idx in 0..app.cells.len() {
                if let Some(r) = ctx.read_response(Id::new(("cell_input", idx))) {
                    assert!(
                        r.rect.max.x <= help.rect.min.x,
                        "cell {idx} input extends under help panel: {:?} vs {:?}",
                        r.rect,
                        help.rect
                    );
                }
            }
        });
    }
}
