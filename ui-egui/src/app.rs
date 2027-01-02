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
    /// Whether the optional native linear Maple input line is visible in 2D mode.
    show_linear_input: bool,
    mode: Option<InputMode>,
    /// Persistent zoom/rotation state for plot outputs, aligned with `outputs`.
    plot_views: Vec<crate::plot::PlotView>,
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
            show_linear_input: false,
            mode: None,
            plot_views: Vec::new(),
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
            show_linear_input: false,
            mode: None,
            plot_views: Vec::new(),
        }
    }

    fn sync_source_from_doc(&mut self) {
        self.source = self.doc.to_maple();
    }

    fn sync_doc_from_source(&mut self) {
        self.doc.set_from_maple(&self.source);
    }
}

/// How a palette button inserts its content into the active cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaletteInsert {
    /// Maple snippet parsed into 2D nodes (or appended in Linear mode).
    Maple(&'static str),
    /// A single character inserted verbatim, without 2D key shortcuts.
    Literal(char),
    /// A symbol shown as `glyph` with an English hover hint and engine-safe
    /// spelling (used by the Greek letter palette).
    Named(char, &'static str),
    /// An upright `Sym` node, e.g. the differential `d`.
    Upright(&'static str),
    /// A structured 2D template (tooltip comes from `TemplateKind::tip`).
    Template(TemplateKind),
}

use crate::mathdoc::TemplateKind;

impl PaletteInsert {
    fn label(self) -> &'static str {
        match self {
            Self::Maple(s) | Self::Upright(s) | Self::Named(_, s) => s,
            Self::Template(kind) => kind.tip(),
            Self::Literal(c) => {
                match c {
                    '∖' => "\\",
                    other => {
                        // Static strs for the few literal chars used by palettes.
                        match other {
                            '/' => "/",
                            _ => "",
                        }
                    }
                }
            }
        }
    }
}

/// `(button_label, hover_hint, insert)`. When `hover_hint` is empty, the
/// insert's default label is shown as the tooltip.
type PaletteItems = &'static [(&'static str, &'static str, PaletteInsert)];

/// Sub-groups inside the "常用符号" panel (Maple-style symbol categories).
const COMMON_SYMBOL_GROUPS: &[(&str, PaletteItems)] = &[
    (
        "常数与虚数单位",
        &[
            ("π", "pi", PaletteInsert::Literal('π')),
            ("e", "Euler's number e", PaletteInsert::Maple("e")),
            ("i", "imaginary unit i (I)", PaletteInsert::Maple("I")),
            ("j", "imaginary unit j (I)", PaletteInsert::Maple("I")),
            ("I", "imaginary unit I", PaletteInsert::Maple("I")),
        ],
    ),
    (
        "大运算符",
        &[
            ("∑", "sum", PaletteInsert::Literal('∑')),
            ("∏", "product", PaletteInsert::Literal('∏')),
            ("∫", "integral", PaletteInsert::Literal('∫')),
            ("d", "differential d", PaletteInsert::Upright("d")),
        ],
    ),
    (
        "关系与比较",
        &[
            ("=", "equals", PaletteInsert::Literal('=')),
            ("≠", "not equal", PaletteInsert::Literal('≠')),
            ("≡", "equivalent / identical to", PaletteInsert::Literal('≡')),
            ("≢", "not equivalent", PaletteInsert::Literal('≢')),
            ("≈", "approximately equal", PaletteInsert::Literal('≈')),
            ("∼", "similar / tilde", PaletteInsert::Literal('∼')),
            ("≥", "greater than or equal", PaletteInsert::Literal('≥')),
            (">", "greater than", PaletteInsert::Literal('>')),
            ("≤", "less than or equal", PaletteInsert::Literal('≤')),
            ("<", "less than", PaletteInsert::Literal('<')),
            ("≯", "not greater than", PaletteInsert::Literal('≯')),
            ("≮", "not less than", PaletteInsert::Literal('≮')),
            ("≰", "not less than or equal", PaletteInsert::Literal('≰')),
            ("≱", "not greater than or equal", PaletteInsert::Literal('≱')),
        ],
    ),
    (
        "集合",
        &[
            ("∩", "intersection", PaletteInsert::Literal('∩')),
            ("∪", "union", PaletteInsert::Literal('∪')),
            ("\\", "set minus", PaletteInsert::Literal('∖')),
            ("∅", "empty set", PaletteInsert::Literal('∅')),
            ("∈", "element of", PaletteInsert::Literal('∈')),
            ("∉", "not an element of", PaletteInsert::Literal('∉')),
            ("⊆", "subset or equal", PaletteInsert::Literal('⊆')),
        ],
    ),
    (
        "逻辑",
        &[
            ("¬", "not / negation", PaletteInsert::Literal('¬')),
            ("∧", "and / logical conjunction", PaletteInsert::Literal('∧')),
            ("∨", "or / logical disjunction", PaletteInsert::Literal('∨')),
            ("⊽", "nor", PaletteInsert::Literal('⊽')),
            ("⇒", "implies", PaletteInsert::Literal('⇒')),
            ("∃", "there exists", PaletteInsert::Literal('∃')),
            ("∀", "for all", PaletteInsert::Literal('∀')),
        ],
    ),
    (
        "数系与实虚部",
        &[
            ("ℂ", "complex numbers (C)", PaletteInsert::Literal('ℂ')),
            ("ℝ", "real numbers (R)", PaletteInsert::Literal('ℝ')),
            ("ℕ", "natural numbers (N)", PaletteInsert::Literal('ℕ')),
            ("ℚ", "rational numbers (Q)", PaletteInsert::Literal('ℚ')),
            ("ℤ", "integers (Z)", PaletteInsert::Literal('ℤ')),
            ("ℜ", "real part (Re)", PaletteInsert::Literal('ℜ')),
            ("ℑ", "imaginary part (Im)", PaletteInsert::Literal('ℑ')),
        ],
    ),
    (
        "赋值与线性代数类",
        &[
            (":=", "assignment", PaletteInsert::Maple(":=")),
            ("∥", "parallel / norm", PaletteInsert::Literal('∥')),
            ("⊥", "perpendicular", PaletteInsert::Literal('⊥')),
        ],
    ),
    (
        "算术与排版杂项",
        &[
            ("+", "plus", PaletteInsert::Literal('+')),
            ("−", "minus", PaletteInsert::Literal('−')),
            ("×", "times / multiplication", PaletteInsert::Literal('×')),
            ("/", "division slash", PaletteInsert::Literal('/')),
            ("±", "plus-minus", PaletteInsert::Literal('±')),
            ("∓", "minus-plus", PaletteInsert::Literal('∓')),
            ("∘", "composition", PaletteInsert::Literal('∘')),
            ("∗", "asterisk / star", PaletteInsert::Literal('∗')),
            ("∙", "bullet operator", PaletteInsert::Literal('∙')),
            ("⋅", "dot / multiplication", PaletteInsert::Literal('⋅')),
            ("∇", "nabla / del", PaletteInsert::Literal('∇')),
            ("′", "prime", PaletteInsert::Literal('′')),
            ("!", "factorial", PaletteInsert::Literal('!')),
            ("∠", "angle", PaletteInsert::Literal('∠')),
        ],
    ),
    (
        "特殊字母",
        &[
            ("α", "alpha", PaletteInsert::Named('α', "alpha")),
            ("ℵ", "aleph", PaletteInsert::Literal('ℵ')),
            ("ℏ", "hbar / Planck constant", PaletteInsert::Literal('ℏ')),
            ("ℓ", "script l / ell", PaletteInsert::Literal('ℓ')),
        ],
    ),
];

/// Top-level palette panels. The first ("常用符号") expands into the
/// symbol sub-groups above; the rest hold expression/command templates.
/// Sub-groups inside the "表达式" panel (30 templates, Maple 2022-style).
const EXPRESSION_GROUPS: &[(&str, PaletteItems)] = &[
    (
        "基本运算",
        &[
            ("a+b", "", PaletteInsert::Template(TemplateKind::Add)),
            ("a-b", "", PaletteInsert::Template(TemplateKind::Sub)),
            ("a⋅b", "", PaletteInsert::Template(TemplateKind::MulDot)),
            ("a/b", "", PaletteInsert::Template(TemplateKind::Frac)),
            ("a^b", "", PaletteInsert::Template(TemplateKind::Pow)),
            ("√a", "", PaletteInsert::Template(TemplateKind::Sqrt)),
        ],
    ),
    (
        "根式与绝对值",
        &[
            ("ⁿ√a", "", PaletteInsert::Template(TemplateKind::NthRoot)),
            ("a!", "", PaletteInsert::Template(TemplateKind::Fact)),
            ("|a|", "", PaletteInsert::Template(TemplateKind::Abs)),
        ],
    ),
    (
        "指数与对数",
        &[
            ("e^a", "", PaletteInsert::Template(TemplateKind::ExpE)),
            ("ln(a)", "", PaletteInsert::Template(TemplateKind::Ln)),
            ("log₁₀(a)", "", PaletteInsert::Template(TemplateKind::Log10)),
            ("log_b(a)", "", PaletteInsert::Template(TemplateKind::LogBase)),
        ],
    ),
    (
        "三角函数",
        &[
            ("sin(a)", "", PaletteInsert::Template(TemplateKind::Sin)),
            ("cos(a)", "", PaletteInsert::Template(TemplateKind::Cos)),
            ("tan(a)", "", PaletteInsert::Template(TemplateKind::Tan)),
        ],
    ),
    (
        "组合数与下标",
        &[
            ("C(a,b)", "", PaletteInsert::Template(TemplateKind::Binom)),
            ("a_{_n}", "", PaletteInsert::Template(TemplateKind::SubLiteral)),
            ("a_{n}", "", PaletteInsert::Template(TemplateKind::SubIndex)),
        ],
    ),
    (
        "函数调用",
        &[
            ("f(a)", "", PaletteInsert::Template(TemplateKind::Func1)),
            ("f(a,b)", "", PaletteInsert::Template(TemplateKind::Func2)),
        ],
    ),
    (
        "函数定义与在一点求值",
        &[
            ("f:=a→y", "", PaletteInsert::Template(TemplateKind::Arrow1)),
            ("f:=(a,b)→z", "", PaletteInsert::Template(TemplateKind::Arrow2)),
            ("f(x)|x=a", "", PaletteInsert::Template(TemplateKind::EvalAt)),
        ],
    ),
    (
        "分段函数",
        &[
            ("cases", "", PaletteInsert::Template(TemplateKind::Piecewise2)),
        ],
    ),
    (
        "大运算符",
        &[
            ("∑", "", PaletteInsert::Template(TemplateKind::Sum)),
            ("∏", "", PaletteInsert::Template(TemplateKind::Product)),
            ("d/dx", "", PaletteInsert::Template(TemplateKind::Diff)),
            ("∫f dx", "", PaletteInsert::Template(TemplateKind::IntIndef)),
            ("∫_a^b", "", PaletteInsert::Template(TemplateKind::IntDef)),
        ],
    ),
];

/// Greek letters with English hover hints (matching their Maple spellings).
const GREEK_GROUPS: &[(&str, PaletteItems)] = &[
    (
        "小写字母",
        &[
            ("α", "", PaletteInsert::Named('α', "alpha")),
            ("β", "", PaletteInsert::Named('β', "beta")),
            ("γ", "", PaletteInsert::Named('γ', "gamma")),
            ("δ", "", PaletteInsert::Named('δ', "delta")),
            ("ε", "", PaletteInsert::Named('ε', "epsilon")),
            ("ζ", "", PaletteInsert::Named('ζ', "zeta")),
            ("η", "", PaletteInsert::Named('η', "eta")),
            ("θ", "", PaletteInsert::Named('θ', "theta")),
            ("ι", "", PaletteInsert::Named('ι', "iota")),
            ("κ", "", PaletteInsert::Named('κ', "kappa")),
            ("λ", "", PaletteInsert::Named('λ', "lambda")),
            ("μ", "", PaletteInsert::Named('μ', "mu")),
            ("ν", "", PaletteInsert::Named('ν', "nu")),
            ("ξ", "", PaletteInsert::Named('ξ', "xi")),
            ("ο", "", PaletteInsert::Named('ο', "omicron")),
            ("π", "", PaletteInsert::Named('π', "pi")),
            ("ρ", "", PaletteInsert::Named('ρ', "rho")),
            ("σ", "", PaletteInsert::Named('σ', "sigma")),
            ("τ", "", PaletteInsert::Named('τ', "tau")),
            ("υ", "", PaletteInsert::Named('υ', "upsilon")),
            ("φ", "", PaletteInsert::Named('φ', "phi")),
            ("χ", "", PaletteInsert::Named('χ', "chi")),
            ("ψ", "", PaletteInsert::Named('ψ', "psi")),
            ("ω", "", PaletteInsert::Named('ω', "omega")),
        ],
    ),
    (
        "大写字母",
        &[
            ("Γ", "", PaletteInsert::Named('Γ', "Gamma")),
            ("Δ", "", PaletteInsert::Named('Δ', "Delta")),
            ("Θ", "", PaletteInsert::Named('Θ', "Theta")),
            ("Λ", "", PaletteInsert::Named('Λ', "Lambda")),
            ("Ξ", "", PaletteInsert::Named('Ξ', "Xi")),
            ("Π", "", PaletteInsert::Named('Π', "Pi")),
            ("Σ", "", PaletteInsert::Named('Σ', "Sigma")),
            ("Υ", "", PaletteInsert::Named('Υ', "Upsilon")),
            ("Φ", "", PaletteInsert::Named('Φ', "Phi")),
            ("Ψ", "", PaletteInsert::Named('Ψ', "Psi")),
            ("Ω", "", PaletteInsert::Named('Ω', "Omega")),
        ],
    ),
];

const PALETTE_GROUPS: &[(&str, PaletteItems)] = &[
    ("常用符号", &[]),
    ("表达式", &[]),
    ("希腊字母", &[]),
    (
        "初等函数",
        &[
            ("sin", "", PaletteInsert::Maple("sin(x)")),
            ("cos", "", PaletteInsert::Maple("cos(x)")),
            ("ln", "", PaletteInsert::Maple("ln(x)")),
            ("exp", "", PaletteInsert::Maple("exp(x)")),
        ],
    ),
    (
        "微积分",
        &[
            ("diff", "", PaletteInsert::Maple("diff(x^2, x)")),
            ("int", "", PaletteInsert::Maple("int(x, x=0..1)")),
            ("sum", "", PaletteInsert::Maple("sum(k, k=1..n)")),
        ],
    ),
    (
        "代数与方程",
        &[
            ("solve", "", PaletteInsert::Maple("solve(x^2-4=0, x)")),
            ("expand", "", PaletteInsert::Maple("expand((x+1)^2)")),
            ("factor", "", PaletteInsert::Maple("factor(x^2-1)")),
            ("simplify", "", PaletteInsert::Maple("simplify(sin(x)^2+cos(x)^2)")),
        ],
    ),
];

const PALETTE_HEADER_COUNT: usize = PALETTE_GROUPS.len()
    + COMMON_SYMBOL_GROUPS.len()
    + EXPRESSION_GROUPS.len()
    + GREEK_GROUPS.len();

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
    palette_open: [bool; PALETTE_HEADER_COUNT],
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
            palette_open: [true; PALETTE_HEADER_COUNT],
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

/// Font size for the symbol/template buttons in the Palettes sidebar.
const PALETTE_SYMBOL_FONT_SIZE: f32 = 16.0;

fn show_palette_items(ui: &mut Ui, items: PaletteItems, app: &mut WorksheetApp) {
    ui.horizontal_wrapped(|ui| {
        for (label, hint, insert) in items {
            let hint = if hint.is_empty() { insert.label() } else { *hint };
            let button = egui::Button::new(
                egui::RichText::new(*label).size(PALETTE_SYMBOL_FONT_SIZE),
            )
            .min_size(egui::vec2(30.0, 28.0));
            let response = ui.add(button);
            let hovered = if hint.is_empty() {
                response.on_hover_text(*label)
            } else {
                response.on_hover_text(hint)
            };
            if hovered.clicked() {
                app.insert_palette(*insert);
            }
        }
    });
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
                    let mut open = self.palette_open;
                    for (group_idx, (title, items)) in PALETTE_GROUPS.iter().enumerate() {
                        let header = egui::CollapsingHeader::new(*title)
                            .id_salt(("palette_group", group_idx))
                            .open(Some(open[group_idx]))
                            .show(ui, |ui| {
                                if group_idx == 0 {
                                    for (sub_idx, (sub_title, sub_items)) in COMMON_SYMBOL_GROUPS.iter().enumerate() {
                                        let idx = PALETTE_GROUPS.len() + sub_idx;
                                        let sub_header = egui::CollapsingHeader::new(*sub_title)
                                            .id_salt(("palette_sub_common", sub_idx))
                                            .open(Some(open[idx]))
                                            .show(ui, |ui| { show_palette_items(ui, sub_items, self); });
                                        if sub_header.header_response.clicked() { open[idx] = !open[idx]; }
                                    }
                                } else if group_idx == 1 {
                                    for (sub_idx, (sub_title, sub_items)) in EXPRESSION_GROUPS.iter().enumerate() {
                                        let idx = PALETTE_GROUPS.len() + COMMON_SYMBOL_GROUPS.len() + sub_idx;
                                        let sub_header = egui::CollapsingHeader::new(*sub_title)
                                            .id_salt(("palette_sub_expr", sub_idx))
                                            .open(Some(open[idx]))
                                            .show(ui, |ui| { show_palette_items(ui, sub_items, self); });
                                        if sub_header.header_response.clicked() { open[idx] = !open[idx]; }
                                    }
                                } else if group_idx == 2 {
                                    for (sub_idx, (sub_title, sub_items)) in GREEK_GROUPS.iter().enumerate() {
                                        let idx = PALETTE_GROUPS.len()
                                            + COMMON_SYMBOL_GROUPS.len()
                                            + EXPRESSION_GROUPS.len()
                                            + sub_idx;
                                        let sub_header = egui::CollapsingHeader::new(*sub_title)
                                            .id_salt(("palette_sub_greek", sub_idx))
                                            .open(Some(open[idx]))
                                            .show(ui, |ui| { show_palette_items(ui, sub_items, self); });
                                        if sub_header.header_response.clicked() { open[idx] = !open[idx]; }
                                    }
                                } else {
                                    show_palette_items(ui, items, self);
                                }
                            });
                        if header.header_response.clicked() {
                            open[group_idx] = !open[group_idx];
                        }
                        ui.separator();
                    }
                    self.palette_open = open;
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
                                if effective_mode == InputMode::TwoD
                                    && ui.small_button("Maple 源码").clicked()
                                {
                                    self.cells[idx].show_linear_input = !self.cells[idx].show_linear_input;
                                }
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
                                        // Optional native egui TextEdit for the linear Maple text,
                                        // revealed only on demand so 2D mode has a single input box.
                                        let show_linear = cell.show_linear_input;
                                        let edit_focus = if show_linear {
                                            let source_id = Id::new(("cell_source", idx));
                                            let edit = egui::TextEdit::singleline(&mut cell.source)
                                                .id(source_id)
                                                .font(egui::TextStyle::Monospace)
                                                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                                                .desired_width(f32::INFINITY)
                                                .hint_text("Maple 公式（可选中、复制、粘贴）")
                                                .show(ui);
                                            if edit.response.changed() {
                                                cell.sync_doc_from_source();
                                            }
                                            Some(edit.response)
                                        } else {
                                            None
                                        };
                                        let gained = response.gained_focus()
                                            || edit_focus.as_ref().is_some_and(|r| r.gained_focus());
                                        let focused = response.has_focus()
                                            || edit_focus.as_ref().is_some_and(|r| r.has_focus());
                                        (gained, focused, enter_pressed)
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
                            if (effective_mode == InputMode::Linear || effective_mode == InputMode::TwoD)
                                && has_focus
                                && plain_enter_pressed(ctx)
                            {
                                self.pending_run = Some(idx);
                            }
                            if effective_mode == InputMode::TwoD && enter_pressed {
                                self.pending_run = Some(idx);
                            }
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

        // Keep one interactive view state per output line (plots only use theirs).
        if self.cells[idx].plot_views.len() < outputs.len() {
            self.cells[idx]
                .plot_views
                .resize_with(outputs.len(), crate::plot::PlotView::default);
        }

        for (line_idx, line) in outputs.iter().enumerate() {
            if let Some(plot) = &line.plot {
                let plot_view = &mut self.cells[idx].plot_views[line_idx];
                crate::plot::show(ui, ctx, plot, plot_view, idx, line_idx);
                continue;
            }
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

        let has_formula_output = outputs.iter().any(|line| !line.latex.is_empty());
        if !error && has_formula_output {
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
            self.cells[idx].plot_views.clear();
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
                // Fresh evaluation resets interactive plot zoom/rotation.
                cell.plot_views = cell
                    .outputs
                    .iter()
                    .map(|line| match &line.plot {
                        Some(crate::plot::PlotData::ThreeD(p)) => crate::plot::PlotView {
                            yaw: p.orientation[0],
                            pitch: p.orientation[1],
                            ..crate::plot::PlotView::default()
                        },
                        _ => crate::plot::PlotView::default(),
                    })
                    .collect();
                cell.error = false;
                self.status = format!("Execution [{}] finished", self.next_exec);
            }
            Err(err) => {
                cell.outputs = vec![OutputLine {
                    text: format!("Error: {err}"),
                    latex: String::new(),
                    plot: None,
                }];
                cell.plot_views = vec![crate::plot::PlotView::default()];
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
            cell.plot_views.clear();
            cell.error = false;
            cell.exec_count = None;
        }
        self.status = "Outputs cleared".to_owned();
    }

    fn insert_palette(&mut self, insert: PaletteInsert) {
        match insert {
            PaletteInsert::Maple(text) => self.insert_text(text),
            PaletteInsert::Literal(c) => self.insert_literal(c),
            PaletteInsert::Named(c, name) => self.insert_named(c, name),
            PaletteInsert::Upright(text) => self.insert_upright(text),
            PaletteInsert::Template(kind) => self.insert_template(kind),
        }
    }

    fn insert_literal(&mut self, c: char) {
        let text = c.to_string();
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
            self.cells[idx].doc.insert_literal_char(c);
            self.cells[idx].sync_source_from_doc();
        } else {
            self.cells[idx].source.push_str(&text);
        }
        self.request_focus(idx);
        self.status = format!("Inserted `{text}` into cell {}", idx + 1);
    }

    /// Insert a named symbol: glyph in 2D mode, engine-safe English name in Linear mode.
    fn insert_named(&mut self, glyph: char, maple_name: &str) {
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
            self.cells[idx].doc.insert_literal_char(glyph);
            self.cells[idx].sync_source_from_doc();
        } else {
            self.cells[idx].source.push_str(maple_name);
        }
        self.request_focus(idx);
        self.status = format!("Inserted `{maple_name}` into cell {}", idx + 1);
    }

    fn insert_upright(&mut self, text: &str) {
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
            self.cells[idx].doc.insert_upright(text);
            self.cells[idx].sync_source_from_doc();
        } else {
            self.cells[idx].source.push_str(text);
        }
        self.request_focus(idx);
        self.status = format!("Inserted `{text}` into cell {}", idx + 1);
    }

    fn insert_template(&mut self, kind: TemplateKind) {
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
            self.cells[idx].doc.insert_template(kind);
            self.cells[idx].sync_source_from_doc();
        } else {
            // Linear fallback: insert a readable Maple-ish snippet.
            let text = match kind {
                TemplateKind::Add => "a+b",
                TemplateKind::Sub => "a-b",
                TemplateKind::MulDot => "a⋅b",
                TemplateKind::Frac => "(a)/(b)",
                TemplateKind::Pow => "a^b",
                TemplateKind::Sqrt => "sqrt(a)",
                TemplateKind::Fact => "a!",
                TemplateKind::Binom => "binomial(a, b)",
                TemplateKind::Abs => "abs(a)",
                TemplateKind::NthRoot => "root(a, n)",
                TemplateKind::ExpE => "exp(a)",
                TemplateKind::Ln => "ln(a)",
                TemplateKind::Log10 => "log(10, a)",
                TemplateKind::LogBase => "log(b, a)",
                TemplateKind::Sin => "sin(a)",
                TemplateKind::Cos => "cos(a)",
                TemplateKind::Tan => "tan(a)",
                TemplateKind::Sum => "sum(f, i=k..n)",
                TemplateKind::Product => "product(f, i=k..n)",
                TemplateKind::Diff => "diff(f, x)",
                TemplateKind::IntIndef => "int(f, x)",
                TemplateKind::IntDef => "int(f, x=a..b)",
                TemplateKind::Piecewise2 => "piecewise(x<a, -x, x>=a, x)",
                TemplateKind::EvalAt => "eval(f(x), x=a)",
                TemplateKind::Arrow1 => "f := (a) -> y",
                TemplateKind::Arrow2 => "f := (a,b) -> z",
                TemplateKind::Func1 => "f(a)",
                TemplateKind::Func2 => "f(a,b)",
                TemplateKind::SubLiteral => "a__n",
                TemplateKind::SubIndex => "a[n]",
            };
            self.cells[idx].source.push_str(text);
        }
        self.request_focus(idx);
        self.status = format!("Inserted `{}` into cell {}", kind.tip(), idx + 1);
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
            "Mathcraft Worksheet — 2D WYSIWYG 公式编辑与交互绘图\n\
              输入支持 / 分式、^ 上标、_ 下标、sqrt 根号（可继续输入，Space 可跳出脚本/分式）。\n\
              Enter 计算；结果以 Maple → LaTeX → SVG（STIX Two Math）渲染，可切换 SVG/LaTeX/Plain。\n\
              绘图示例：plot2d / plot3d 输出可缩放、拖动旋转的交互图形。",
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
        Cell::math("plot2d(sin(x), x=0..2*Pi)"),
        Cell::math("plot2d([sin(x), cos(x)], x=0..2*Pi)"),
        Cell::math("plot3d(sin(x)*cos(y), x=-2..2, y=-2..2)"),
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

    // Fall back to STIX Two Math for mathematical symbols missing from the CJK
    // and default UI fonts, so palette glyphs never show as tofu squares.
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let chain = fonts.families.entry(family).or_default();
        let pos = chain
            .iter()
            .position(|name| name == "cjk")
            .map_or(0, |i| i + 1);
        chain.insert(pos, "stix-math".to_owned());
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

    #[test]
    fn seed_cells_include_interactive_plot2d_and_plot3d_examples() {
        use crate::plot::PlotData;
        let ctx = Context::default();
        setup_fonts(&ctx);
        let app = WorksheetApp::new(&ctx);
        let examples: Vec<&str> = app
            .cells
            .iter()
            .filter(|c| {
                c.kind == CellKind::Math
                    && (c.source.starts_with("plot2d(") || c.source.starts_with("plot3d("))
            })
            .map(|c| c.source.as_str())
            .collect();
        assert!(examples.contains(&"plot2d(sin(x), x=0..2*Pi)"));
        assert!(examples.contains(&"plot3d(sin(x)*cos(y), x=-2..2, y=-2..2)"));
        let mut session = Session::new();
        let mut two_d = 0;
        let mut three_d = 0;
        for src in examples {
            let outputs = session.eval_lines(src).expect("plot example evaluates");
            assert_eq!(outputs.len(), 1);
            match outputs[0].plot.as_ref().expect("interactive plot payload") {
                PlotData::TwoD(_) => two_d += 1,
                PlotData::ThreeD(_) => three_d += 1,
            }
        }
        assert!(two_d >= 2 && three_d >= 1);
    }

    #[test]
    fn two_d_mode_shows_one_input_until_source_line_toggled() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);
        app.show_palette = false;
        assert!(app.cells.iter().all(|c| !c.show_linear_input));

        let out = ctx.run(frame_input(), |ctx| app.draw_ui(ctx));
        // Locate the "Maple 源码" toggle in cell 1's Input toolbar.
        let label = out.shapes.iter().find_map(|cs| match &cs.shape {
            egui::Shape::Text(t) if t.galley.text() == "Maple 源码" => Some(t.pos),
            _ => None,
        });
        let pos = egui::pos2(label.expect("source-line toggle").x + 10.0, label.unwrap().y + 8.0);
        click_at_separate_frames(&ctx, &mut app, pos, 1.0);
        assert!(app.cells[1].show_linear_input);

        // When revealed, the native linear Maple input supports OS copy/paste.
        ctx.memory_mut(|m| m.request_focus(Id::new(("cell_source", 1))));
        let mut input = frame_input();
        input.time = Some(2.0);
        input.events.push(egui::Event::Key {
            key: Key::A, pressed: true, repeat: false,
            modifiers: Modifiers::COMMAND, physical_key: None,
        });
        let _ = ctx.run(input, |ctx| app.draw_ui(ctx));
        let mut input = frame_input();
        input.time = Some(2.1);
        input.events.push(egui::Event::Copy);
        let out = ctx.run(input, |ctx| app.draw_ui(ctx));
        assert!(
            out.platform_output.commands.iter().any(
                |c| matches!(c, egui::OutputCommand::CopyText(t) if t == "2+3*4")
            ),
            "linear Maple input should copy `2+3*4`, got {:?}",
            out.platform_output.commands
        );
    }

    #[test]
    fn full_app_clipboard_round_trip() {
        use eframe::egui::{Event, Key, Modifiers, PointerButton, pos2};
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);
        app.show_palette = false;

        fn run(ctx: &Context, app: &mut WorksheetApp, events: Vec<Event>) -> egui::FullOutput {
            let mut input = frame_input();
            input.time = Some(1.0);
            input.events = events;
            ctx.run(input, |ctx| app.draw_ui(ctx))
        }

        let out = run(&ctx, &mut app, vec![]);
        let inactive = egui::Visuals::light().widgets.inactive.bg_stroke.color;
        let mut input_rects: Vec<egui::Rect> = out.shapes.iter().filter_map(|cs| {
            if let egui::Shape::Rect(r) = &cs.shape {
                if r.stroke.color == inactive && r.rect.height() < 60.0 && r.rect.width() > 100.0 {
                    return Some(r.rect);
                }
            }
            None
        }).filter(|r| r.min.y > 100.0 && r.max.y < 758.0).collect();
        input_rects.sort_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap());
        // Find the visible input rect belonging to cell 1 (`2+3*4`) and drag across it.
        let mut selected = false;
        for rect in input_rects {
            let y = rect.center().y;
            let start = pos2(rect.min.x + 5.0, y);
            let end = pos2(rect.min.x + 90.0, y);

            run(&ctx, &mut app, vec![Event::PointerMoved(start)]);
            run(&ctx, &mut app, vec![Event::PointerButton {
                pos: start, button: PointerButton::Primary, pressed: true, modifiers: Default::default(),
            }]);
            run(&ctx, &mut app, vec![Event::PointerMoved(end)]);
            run(&ctx, &mut app, vec![Event::PointerButton {
                pos: end, button: PointerButton::Primary, pressed: false, modifiers: Default::default(),
            }]);
            if app.cells[1].doc.copy_maple() == "2+3*4" && app.cells[1].doc.has_selection() {
                selected = true;
                break;
            }
        }
        assert!(selected, "mouse drag should select `2+3*4` in cell 1");
        let out = run(&ctx, &mut app, vec![Event::Copy]);
        assert!(
            out.platform_output.commands.iter().any(
                |c| matches!(c, egui::OutputCommand::CopyText(t) if t == "2+3*4")
            ),
            "expected copied `2+3*4`, got {:?}",
            out.platform_output.commands
        );

        // Paste into a brand-new 2D math cell.
        let new_idx = app.append_math("");
        app.request_focus(new_idx);
        run(&ctx, &mut app, vec![]);
        run(&ctx, &mut app, vec![Event::Paste("2+3*4".to_owned())]);
        assert_eq!(app.cells[new_idx].doc.to_maple(), "2+3*4");
        assert_eq!(app.cells[new_idx].source, "2+3*4");

        // Copy without an explicit selection in the 2D editor still exports the formula.
        app.request_focus(1);
        run(&ctx, &mut app, vec![]);
        let out = run(&ctx, &mut app, vec![Event::Copy]);
        assert!(
            out.platform_output.commands.iter().any(
                |c| matches!(c, egui::OutputCommand::CopyText(t) if t == "2+3*4")
            ),
            "expected whole-formula copy, got {:?}",
            out.platform_output.commands
        );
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

        // Click a symbol sub-group header inside "常用符号" to collapse/expand it.
        // egui hit-tests against the previous frame's pointer position, so move
        // the pointer in its own frame before clicking.
        let sub_idx = PALETTE_GROUPS.len();
        let sub_pos = egui::pos2(40.0, 113.0);
        for (step, expected) in [false, true, false, true].into_iter().enumerate() {
            let t = 10.0 + step as f64 * 2.0;
            let mut move_input = frame_input();
            move_input.time = Some(t);
            move_input.events.push(eframe::egui::Event::PointerMoved(sub_pos));
            let _ = ctx.run(move_input, |ctx| app.draw_ui(ctx));

            let mut click_input = frame_input();
            click_input.time = Some(t + 0.1);
            click_at(&mut click_input, sub_pos);
            let _ = ctx.run(click_input, |ctx| app.draw_ui(ctx));
            assert_eq!(
                app.palette_open[sub_idx], expected,
                "sub-group header click {expected}"
            );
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

    /// The expression templates live in their own panel; the common-symbol panel
    /// holds the Maple-style symbol sub-groups, and every button inserts into the
    /// active 2D cell.
    #[test]
    fn common_symbols_and_expression_panel() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);

        assert_eq!(PALETTE_GROUPS[0].0, "常用符号");
        assert_eq!(PALETTE_GROUPS[1].0, "表达式");
        assert_eq!(PALETTE_GROUPS[2].0, "希腊字母");
        assert_eq!(COMMON_SYMBOL_GROUPS.len(), 9);
        assert_eq!(EXPRESSION_GROUPS.len(), 9);
        assert_eq!(GREEK_GROUPS.len(), 2);
        assert_eq!(
            PALETTE_HEADER_COUNT,
            PALETTE_GROUPS.len() + COMMON_SYMBOL_GROUPS.len() + EXPRESSION_GROUPS.len() + GREEK_GROUPS.len()
        );
        assert!(PALETTE_GROUPS[0].1.is_empty());
        assert!(PALETTE_GROUPS[1].1.is_empty());
        assert!(PALETTE_GROUPS[2].1.is_empty());

        // Expression sub-groups contain the 30 requested templates.
        let expr_items: Vec<_> = EXPRESSION_GROUPS.iter().flat_map(|(_, items)| *items).copied().collect();
        assert_eq!(expr_items.len(), 30);
        assert!(expr_items.iter().any(|(label, _, _)| *label == "a/b"));
        assert!(expr_items.iter().any(|(label, _, _)| *label == "a^b"));
        assert!(expr_items.iter().any(|(label, _, _)| *label == "a⋅b"));
        assert!(expr_items.iter().any(|(label, _, _)| *label == "C(a,b)"));
        assert!(expr_items.iter().any(|(label, _, _)| *label == "a_{_n}"));
        assert!(expr_items.iter().any(|(label, _, _)| *label == "a_{n}"));
        assert!(expr_items.iter().any(|(label, _, _)| *label == "f(x)|x=a"));
        assert!(!COMMON_SYMBOL_GROUPS
            .iter()
            .flat_map(|(_, items)| *items)
            .any(|(label, _, _)| *label == "a/b" || *label == "a^b"));

        // All imaginary-unit spellings normalize to uppercase `I`.
        let constants = COMMON_SYMBOL_GROUPS[0].1;
        for (label, _hint, insert) in constants {
            let (PaletteInsert::Literal('π') | PaletteInsert::Maple("I") | PaletteInsert::Maple("e")) = insert else {
                panic!("unexpected constant {label}");
            };
            app.insert_palette(*insert);
        }
        assert!(app.cells.last().unwrap().source.ends_with("pi*e*I*I*I"));

        // Expression templates build real 2D fraction and superscript boxes.
        let idx = app.append_math("");
        app.request_focus(idx);
        for (label, _hint, insert) in &expr_items {
            if *label == "a/b" || *label == "a^b" {
                app.insert_palette(*insert);
            }
        }
        assert!(matches!(app.cells[idx].doc.row.first(), Some(crate::mathdoc::MathNode::Frac { .. })));

        // Literal `/` stays a division slash rather than opening a fraction box.
        let idx = app.append_math("");
        app.request_focus(idx);
        app.insert_palette(PaletteInsert::Literal('/'));
        assert!(matches!(app.cells[idx].doc.row.first(), Some(crate::mathdoc::MathNode::Ch('/'))));
    }

    /// The Greek letter panel shows English hover hints (alpha, beta, ...) and
    /// inserts either the glyph (2D) or its engine-safe Maple name (Linear).
    #[test]
    fn greek_panel_english_hints_and_insertion() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);
        assert_eq!(app.palette_open.len(), PALETTE_HEADER_COUNT);

        let greek_items: Vec<_> = GREEK_GROUPS.iter().flat_map(|(_, items)| *items).copied().collect();
        assert_eq!(greek_items.len(), 35);
        assert_eq!(GREEK_GROUPS[0].1.len(), 24);
        assert_eq!(GREEK_GROUPS[1].1.len(), 11);
        for (label, _hint, insert) in &greek_items {
            let PaletteInsert::Named(glyph, hint) = insert else {
                panic!("Greek button {label} must be a Named symbol");
            };
            assert_eq!(label.len(), glyph.len_utf8(), "button shows glyph {glyph}");
            assert_eq!(insert.label(), *hint, "hover text for {glyph}");
            assert_eq!(
                crate::mathdoc::greek_char_to_maple_name(*glyph),
                Some(*hint),
                "English hint for {glyph}"
            );
            assert_eq!(crate::mathdoc::greek_name_to_char(hint), Some(*glyph));
        }
        assert_eq!(
            GREEK_GROUPS[0].1[0],
            ("α", "", PaletteInsert::Named('α', "alpha"))
        );
        assert_eq!(
            GREEK_GROUPS[0].1[1],
            ("β", "", PaletteInsert::Named('β', "beta"))
        );

        // 2D insertion keeps the glyph and serializes to its Maple name.
        let idx = app.append_math("");
        app.request_focus(idx);
        app.insert_palette(GREEK_GROUPS[0].1[0].2);
        app.insert_palette(GREEK_GROUPS[0].1[1].2);
        assert_eq!(app.cells[idx].source, "alpha*beta");
        assert!(matches!(
            app.cells[idx].doc.row.first(),
            Some(crate::mathdoc::MathNode::Ch('α'))
        ));

        // Linear insertion writes the English Maple name directly.
        let idx = app.append_math("");
        app.cells[idx].mode = Some(InputMode::Linear);
        app.request_focus(idx);
        app.insert_palette(GREEK_GROUPS[0].1[1].2);
        assert_eq!(app.cells[idx].source, "beta");
    }

    /// Every palette button glyph must be covered by the configured font fallback
    /// chain (CJK + STIX Two Math + default), otherwise it renders as a tofu box.
    #[test]
    fn palette_symbols_have_font_glyphs() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        let font = egui::FontId::new(PALETTE_SYMBOL_FONT_SIZE, egui::FontFamily::Proportional);
        let all_groups: Vec<PaletteItems> = COMMON_SYMBOL_GROUPS
            .iter()
            .chain(EXPRESSION_GROUPS.iter())
            .chain(GREEK_GROUPS.iter())
            .chain(PALETTE_GROUPS.iter())
            .map(|(_, items)| *items)
            .collect();
        let _ = ctx.run(frame_input(), |ctx| {
            ctx.fonts(|fonts| {
                let mut missing = Vec::new();
                let mut texts: Vec<&str> = all_groups
                    .iter()
                    .flat_map(|items| items.iter().map(|(label, _, _)| *label))
                    .collect();
                texts.extend(["Palettes", "点击插入到当前输入单元", "▶", "◀"]);
                for text in texts {
                    for ch in text.chars() {
                        if !fonts.has_glyph(&font, ch) {
                            missing.push(format!("{text:?} -> U+{:04X} '{ch}'", ch as u32));
                        }
                    }
                }
                assert!(missing.is_empty(), "missing palette glyphs:\n{}", missing.join("\n"));
            });
        });
    }

    /// Every symbol in the "常用符号" panel has a descriptive hover tooltip.
    #[test]
    fn common_symbols_hover_tooltips() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);

        let items: Vec<_> = COMMON_SYMBOL_GROUPS
            .iter()
            .flat_map(|(_, items)| *items)
            .copied()
            .collect();
        assert_eq!(items.len(), 65);
        for (label, hint, insert) in &items {
            let text = if hint.is_empty() { insert.label() } else { *hint };
            assert!(!text.is_empty(), "missing hover hint for {label}");
            assert_ne!(text, *label, "hover hint should describe {label}");
        }

        // Hovering the first "π" button paints its English tooltip.
        let mut input = frame_input();
        input.time = Some(1.0);
        let output = ctx.run(input, |ctx| app.draw_ui(ctx));
        let pi_pos = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "π" => {
                    assert!(
                        text.galley.rect.height() >= PALETTE_SYMBOL_FONT_SIZE - 2.0,
                        "palette symbol font too small: {:?}",
                        text.galley.rect
                    );
                    Some(text.pos + text.galley.rect.center().to_vec2())
                }
                _ => None,
            })
            .expect("pi button text not found in palette");

        for t in [1.1, 1.7, 2.3, 3.0] {
            let mut input = frame_input();
            input.time = Some(t);
            input.events.push(eframe::egui::Event::PointerMoved(pi_pos));
            let output = ctx.run(input, |ctx| app.draw_ui(ctx));
            let has_tooltip = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text() == "pi",
                _ => false,
            });
            if has_tooltip {
                return;
            }
        }
        panic!("hovering pi did not show the English tooltip");
    }

    /// Hovering a Greek letter button shows its English name as a tooltip.
    #[test]
    fn greek_button_hover_tooltip() {
        let ctx = Context::default();
        setup_fonts(&ctx);
        setup_visuals(&ctx);
        let mut app = WorksheetApp::new(&ctx);
        // Show only the Greek panel so its buttons are inside the visible scroll area.
        app.palette_open.fill(false);
        app.palette_open[2] = true;
        app.palette_open[PALETTE_GROUPS.len() + COMMON_SYMBOL_GROUPS.len() + EXPRESSION_GROUPS.len()] = true;

        let mut input = frame_input();
        input.time = Some(1.0);
        let output = ctx.run(input, |ctx| app.draw_ui(ctx));
        let alpha_pos = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == "α" => {
                    Some(text.pos + text.galley.rect.center().to_vec2())
                }
                _ => None,
            })
            .expect("alpha button text not found in palette");

        // Egui shows hover tooltips after the hover delay; advance simulated time.
        for t in [1.1, 1.7, 2.3, 3.0] {
            let mut input = frame_input();
            input.time = Some(t);
            input.events.push(eframe::egui::Event::PointerMoved(alpha_pos));
            let output = ctx.run(input, |ctx| app.draw_ui(ctx));
            let has_tooltip = output.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text() == "alpha",
                _ => false,
            });
            if has_tooltip {
                return;
            }
        }
        panic!("hovering alpha did not show the English tooltip");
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
