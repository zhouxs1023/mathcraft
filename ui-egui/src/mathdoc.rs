//! Self-contained 2D math document model and Maple converter (Phase 3).
//!
//! A formula is a flat `Row` (`Vec<MathNode>`) of single-character leaves,
//! multi-character names and structural boxes (fractions, radicals, scripts,
//! delimiters, functions, factorials). Nested boxes own child `Row`s addressed
//! by a `path` of `(node_index, slot_index)` pairs.

/// A sequence of math nodes at one nesting level.
pub type Row = Vec<MathNode>;

/// A 2D formula node.
#[derive(Clone, Debug, PartialEq)]
pub enum MathNode {
    /// Single character: letter, digit, Greek, operator, `;`, `:`, `,` …
    Ch(char),
    /// Multi-character identifier or word operator (`sin` name, `my_var`, `mod`).
    Sym(String),
    /// Explicit `(...)` grouping.
    Paren { open: char, close: char, body: Row },
    /// Explicit `[...]` or `{...}` grouping.
    Bracket { open: char, close: char, body: Row },
    /// Numerator over denominator.
    Frac { num: Row, den: Row },
    /// Radical with optional index (`sqrt` when `None`, `root(radicand, n)` otherwise).
    Rad { index: Option<Row>, radicand: Row },
    /// Superscript (`base^sup`).
    Sup { base: Row, sup: Row },
    /// Subscript (`base__sub` or `__sub(base, sub)`).
    Sub { base: Row, sub: Row },
    /// Indexed subscript (`base[index]`, e.g. sequence/vector element).
    Index { base: Row, index: Row },
    /// Combined sub- and superscript.
    SubSup { base: Row, sub: Row, sup: Row },
    /// Function or command call with optional index (`log[b](x)`).
    Func { name: String, sub: Option<Box<Row>>, args: Vec<Row> },
    /// Postfix factorial (`fact(body)`).
    Fact(Row),
    /// Binomial coefficient / choose (`binomial(n, k)`).
    Binom { n: Row, k: Row },
    /// Absolute value (`abs(body)`).
    Abs(Row),
    /// Piecewise / cases: rows of (condition, value). Last row may have empty condition (otherwise).
    Piecewise { rows: Vec<(Row, Row)> },
    /// Large operator with limits: sum/product.
    SumProd { op: BigOp, var: Row, lower: Row, upper: Row, body: Row },
    /// Integral (definite when lower/upper Some, otherwise indefinite).
    Integral { lower: Option<Row>, upper: Option<Row>, body: Row, var: Row },
    /// Derivative d/dx body.
    Derivative { var: Row, body: Row },
    /// Evaluation-at bar: body |_{var=value}
    EvalAt { body: Row, var: Row, value: Row },
    /// Arrow function mapping: (params) -> body
    ArrowFunc { params: Vec<Row>, body: Row },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BigOp {
    Sum,
    Product,
}

/// The 30 expression templates in the "表达式" panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateKind {
    Add,
    Sub,
    MulDot,
    Frac,
    Pow,
    Sqrt,
    NthRoot,
    Fact,
    Abs,
    ExpE,
    Ln,
    Log10,
    LogBase,
    Sin,
    Cos,
    Tan,
    Binom,
    SubLiteral, // a__n
    SubIndex,   // a[n]
    Func1,
    Func2,
    Arrow1,
    Arrow2,
    EvalAt,
    Piecewise2,
    Sum,
    Product,
    Diff,
    IntIndef,
    IntDef,
}

impl TemplateKind {
    /// Tooltip shown on the palette button.
    pub fn tip(self) -> &'static str {
        match self {
            Self::Add => "a+b",
            Self::Sub => "a-b",
            Self::MulDot => "a⋅b",
            Self::Frac => "\\dfrac{a}{b}",
            Self::Pow => "a^{b}",
            Self::Sqrt => "\\sqrt{a}",
            Self::NthRoot => "\\sqrt[n]{a}",
            Self::Fact => "a!",
            Self::Abs => "|a|",
            Self::ExpE => "\\mathrm{e}^{a}",
            Self::Ln => "\\ln(a)",
            Self::Log10 => "\\log_{10}(a)",
            Self::LogBase => "\\log_{b}(a)",
            Self::Sin => "\\sin(a)",
            Self::Cos => "\\cos(a)",
            Self::Tan => "\\tan(a)",
            Self::Binom => "\\dbinom{a}{b}",
            Self::SubLiteral => "a__n",
            Self::SubIndex => "a[n]",
            Self::Func1 => "f(a)",
            Self::Func2 => "f(a,b)",
            Self::Arrow1 => "f := a \\rightarrow y",
            Self::Arrow2 => "f := (a,b)\\rightarrow z",
            Self::EvalAt => "f(x)\\big|_{x=a}",
            Self::Piecewise2 => "\\begin{cases}-x & x<a\\\\ x & x\\ge a\\end{cases}",
            Self::Sum => "\\sum_{i=k}^{n} f",
            Self::Product => "\\prod_{i=k}^{n} f",
            Self::Diff => "\\dfrac{\\mathrm{d}}{\\mathrm{d}x}f",
            Self::IntIndef => "\\int f\\,\\mathrm{d}x",
            Self::IntDef => "\\int_{a}^{b} f\\,\\mathrm{d}x",
        }
    }
}

/// Cursor position: a `Row` addressed by `path` and a gap `index` in `0..=row.len()`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Pos {
    pub path: Vec<usize>,
    pub index: usize,
}

impl Pos {
    pub fn root(index: usize) -> Self {
        Self { path: Vec::new(), index }
    }
}

impl MathNode {
    pub fn paren(body: Row) -> Self {
        Self::Paren { open: '(', close: ')', body }
    }

    /// Builds a `Sup` merging an existing `Sub` into `SubSup` when `base` is a single `Sub`.
    pub fn make_sup(base: Row, sup: Row) -> Self {
        if base.len() == 1 {
            if let MathNode::Sub { base: b, sub } = &base[0] {
                return Self::SubSup { base: b.clone(), sub: sub.clone(), sup };
            }
        }
        Self::Sup { base, sup }
    }

    /// Builds a `Sub` merging an existing `Sup` into `SubSup` when `base` is a single `Sup`.
    pub fn make_sub(base: Row, sub: Row) -> Self {
        if base.len() == 1 {
            if let MathNode::Sup { base: b, sup } = &base[0] {
                return Self::SubSup { base: b.clone(), sub, sup: sup.clone() };
            }
        }
        Self::Sub { base, sub }
    }

    /// Child slot lookup: indices refer to slots in structural order.
    pub fn child_row(&self, slot: usize) -> Option<&Row> {
        match self {
            Self::Ch(_) | Self::Sym(_) => None,
            Self::Paren { body, .. } | Self::Bracket { body, .. } | Self::Fact(body) | Self::Abs(body) => {
                (slot == 0).then_some(body)
            }
            Self::Frac { num, den } | Self::Binom { n: num, k: den } => match slot {
                0 => Some(num),
                1 => Some(den),
                _ => None,
            },
            Self::Rad { index, radicand } => match slot {
                0 => Some(radicand),
                1 => index.as_ref(),
                _ => None,
            },
            Self::Sup { base, sup } => match slot {
                0 => Some(base),
                1 => Some(sup),
                _ => None,
            },
            Self::Sub { base, sub } | Self::Index { base, index: sub } => match slot {
                0 => Some(base),
                1 => Some(sub),
                _ => None,
            },
            Self::SubSup { base, sub, sup } => match slot {
                0 => Some(base),
                1 => Some(sub),
                2 => Some(sup),
                _ => None,
            },
            Self::Func { sub, args, .. } => {
                if let Some(row) = sub.as_deref().filter(|_| slot == args.len()) {
                    return Some(row);
                }
                args.get(slot)
            }
            Self::SumProd { var, lower, upper, body, .. } => match slot {
                0 => Some(var),
                1 => Some(lower),
                2 => Some(upper),
                3 => Some(body),
                _ => None,
            },
            Self::Integral { lower, upper, body, var } => match slot {
                0 => lower.as_ref(),
                1 => upper.as_ref(),
                2 => Some(body),
                3 => Some(var),
                _ => None,
            },
            Self::Derivative { var, body } => match slot {
                0 => Some(var),
                1 => Some(body),
                _ => None,
            },
            Self::EvalAt { body, var, value } => match slot {
                0 => Some(body),
                1 => Some(var),
                2 => Some(value),
                _ => None,
            },
            Self::Piecewise { rows } => {
                let i = slot / 2;
                let j = slot % 2;
                rows.get(i).and_then(|(c, v)| if j == 0 { Some(c) } else { Some(v) })
            }
            Self::ArrowFunc { params, body } => {
                if slot < params.len() { params.get(slot) } else if slot == params.len() { Some(body) } else { None }
            }
        }
    }

    pub fn child_row_mut(&mut self, slot: usize) -> Option<&mut Row> {
        match self {
            Self::Ch(_) | Self::Sym(_) => None,
            Self::Paren { body, .. } | Self::Bracket { body, .. } | Self::Fact(body) | Self::Abs(body) => {
                (slot == 0).then_some(body)
            }
            Self::Frac { num, den } | Self::Binom { n: num, k: den } => match slot {
                0 => Some(num),
                1 => Some(den),
                _ => None,
            },
            Self::Rad { index, radicand } => match slot {
                0 => Some(radicand),
                1 => index.as_mut(),
                _ => None,
            },
            Self::Sup { base, sup } => match slot {
                0 => Some(base),
                1 => Some(sup),
                _ => None,
            },
            Self::Sub { base, sub } | Self::Index { base, index: sub } => match slot {
                0 => Some(base),
                1 => Some(sub),
                _ => None,
            },
            Self::SubSup { base, sub, sup } => match slot {
                0 => Some(base),
                1 => Some(sub),
                2 => Some(sup),
                _ => None,
            },
            Self::Func { sub, args, .. } => {
                if sub.is_some() && slot == args.len() {
                    return sub.as_deref_mut();
                }
                args.get_mut(slot)
            }
            Self::SumProd { var, lower, upper, body, .. } => match slot {
                0 => Some(var),
                1 => Some(lower),
                2 => Some(upper),
                3 => Some(body),
                _ => None,
            },
            Self::Integral { lower, upper, body, var } => match slot {
                0 => lower.as_mut(),
                1 => upper.as_mut(),
                2 => Some(body),
                3 => Some(var),
                _ => None,
            },
            Self::Derivative { var, body } => match slot {
                0 => Some(var),
                1 => Some(body),
                _ => None,
            },
            Self::EvalAt { body, var, value } => match slot {
                0 => Some(body),
                1 => Some(var),
                2 => Some(value),
                _ => None,
            },
            Self::Piecewise { rows } => {
                let i = slot / 2;
                let j = slot % 2;
                rows.get_mut(i).and_then(|(c, v)| if j == 0 { Some(c) } else { Some(v) })
            }
            Self::ArrowFunc { params, body } => {
                if slot < params.len() { params.get_mut(slot) } else if slot == params.len() { Some(body) } else { None }
            }
        }
    }

    /// Existing child slots in visual reading order.
    pub fn visual_slots(&self) -> Vec<usize> {
        match self {
            Self::Ch(_) | Self::Sym(_) => Vec::new(),
            Self::Paren { .. } | Self::Bracket { .. } | Self::Fact(_) | Self::Abs(_) => vec![0],
            Self::Frac { .. } | Self::Binom { .. } => vec![0, 1],
            Self::Rad { index, .. } => {
                if index.is_some() {
                    vec![1, 0]
                } else {
                    vec![0]
                }
            }
            Self::Sup { .. } | Self::Sub { .. } | Self::Index { .. } => vec![0, 1],
            Self::SubSup { .. } => vec![0, 1, 2],
            Self::Func { sub, args, .. } => {
                let mut v: Vec<usize> = (0..args.len()).collect();
                if sub.is_some() {
                    v.insert(0, args.len());
                }
                v
            }
            Self::SumProd { .. } => vec![0, 1, 2, 3],
            Self::Integral { lower, upper, .. } => {
                if lower.is_some() && upper.is_some() { vec![0, 1, 2, 3] } else { vec![2, 3] }
            }
            Self::Derivative { .. } => vec![0, 1],
            Self::EvalAt { .. } => vec![0, 1, 2],
            Self::Piecewise { rows } => (0..rows.len() * 2).collect(),
            Self::ArrowFunc { params, .. } => (0..=params.len()).collect(),
        }
    }
}

/// Finds a nested `Row` by `(node_index, slot_index)` pairs in `path`.
pub fn row_at<'a>(root: &'a Row, path: &[usize]) -> Option<&'a Row> {
    let mut row = root;
    for pair in path.chunks_exact(2) {
        row = row.get(pair[0])?.child_row(pair[1])?;
    }
    Some(row)
}

/// Mutable variant of [`row_at`].
pub fn row_at_mut<'a>(root: &'a mut Row, path: &[usize]) -> Option<&'a mut Row> {
    if path.is_empty() {
        return Some(root);
    }
    if path.len() < 2 {
        return None;
    }
    let child = root.get_mut(path[0])?.child_row_mut(path[1])?;
    row_at_mut(child, &path[2..])
}

/// All cursor stops in visual reading order, without duplicates.
pub fn cursor_stops(row: &Row) -> Vec<Pos> {
    let mut out = Vec::new();
    collect_stops(row, &[], &mut out);
    out
}

fn collect_stops(row: &Row, path: &[usize], out: &mut Vec<Pos>) {
    out.push(Pos { path: path.to_vec(), index: 0 });
    for (i, node) in row.iter().enumerate() {
        for slot in node.visual_slots() {
            if let Some(child) = node.child_row(slot) {
                let mut cp = path.to_vec();
                cp.push(i);
                cp.push(slot);
                collect_stops(child, &cp, out);
            }
        }
        out.push(Pos { path: path.to_vec(), index: i + 1 });
    }
}

/// Clamps `pos` to an existing row path (even length) and valid `index`.
pub fn normalize_pos(root: &Row, pos: &Pos) -> Pos {
    let mut path = pos.path.clone();
    if path.len() % 2 != 0 {
        path.pop();
    }
    while !path.is_empty() && row_at(root, &path).is_none() {
        path.truncate(path.len() - 2);
    }
    let len = row_at(root, &path).map_or(root.len(), |r| r.len());
    Pos { path, index: pos.index.min(len) }
}

/// Word operators parsed infix by Maple/mathcraft; emitted with spaces.
pub fn is_word_op_name(s: &str) -> bool {
    s.eq_ignore_ascii_case("mod")
        || s.eq_ignore_ascii_case("assuming")
        || s.eq_ignore_ascii_case("and")
        || s.eq_ignore_ascii_case("or")
}

pub fn word_op_prec(s: &str) -> u8 {
    match s.to_ascii_lowercase().as_str() {
        "assuming" => 0,
        "or" => 1,
        "and" => 2,
        "mod" => 6,
        _ => 9,
    }
}

pub fn is_greek_char(c: char) -> bool {
    let u = u32::from(c);
    (0x0391..=0x03A9).contains(&u) && u != 0x03A2 || (0x03B1..=0x03C9).contains(&u)
}

/// Unicode math symbol inserted directly from a palette into a 2D document.
///
/// `glyph` is displayed verbatim (upright, not math-italic), and `maple` is the
/// engine-safe ASCII spelling produced by `to_maple`. Keeping the mapping here
/// means a symbol shown in the 2D editor evaluates to the same thing in the
/// Linear input mode.
struct SymbolSpec {
    glyph: char,
    maple: &'static str,
    /// True for binary/spaced operators that get padding around them in 2D.
    spaced: bool,
}

const fn sym(glyph: char, maple: &'static str, spaced: bool) -> SymbolSpec {
    SymbolSpec { glyph, maple, spaced }
}

/// Palette symbols beyond the Greek alphabet, all verified present in STIX Two Math.
const PALETTE_SYMBOLS: &[SymbolSpec] = &[
    sym('∑', "sum", false),
    sym('∏', "product", false),
    sym('∫', "int", false),
    sym('≡', "equiv", true),
    sym('≢', "nequiv", true),
    sym('≈', "approxeq", true),
    sym('∼', "sim", true),
    sym('≯', "not>", true),
    sym('≮', "not<", true),
    sym('≰', "not<=", true),
    sym('≱', "not>=", true),
    sym('∩', "intersect", true),
    sym('∪', "union", true),
    sym('∖', "minus", true),
    sym('∅', "emptyset", false),
    sym('∈', "in", true),
    sym('∉', "notin", true),
    sym('⊆', "subset", true),
    sym('¬', "not", true),
    sym('∧', "and", true),
    sym('∨', "or", true),
    sym('⊽', "nor", true),
    sym('⇒', "implies", true),
    sym('∃', "exists", false),
    sym('∀', "forall", false),
    sym('ℂ', "C", false),
    sym('ℝ', "R", false),
    sym('ℕ', "N", false),
    sym('ℚ', "Q", false),
    sym('ℤ', "Z", false),
    sym('ℜ', "Re", false),
    sym('ℑ', "Im", false),
    sym('∥', "norm", false),
    sym('⊥', "perp", true),
    sym('±', "pm", true),
    sym('∓', "mp", true),
    sym('∘', "compose", true),
    sym('∗', "star", true),
    sym('∙', "bullet", true),
    sym('∇', "nabla", false),
    sym('′', "prime", false),
    sym('∠', "angle", false),
    sym('ℵ', "aleph", false),
    sym('ℏ', "hbar", false),
    sym('ℓ', "ell", false),
];

fn symbol_spec(c: char) -> Option<&'static SymbolSpec> {
    PALETTE_SYMBOLS.iter().find(|s| s.glyph == c)
}

/// True for a Unicode symbol inserted from the Palettes sidebar (rendered upright).
pub fn is_palette_symbol(c: char) -> bool {
    symbol_spec(c).is_some()
}

/// Engine-safe Maple spelling of a Unicode symbol (`None` if not a known symbol).
pub fn symbol_to_maple(c: char) -> Option<&'static str> {
    symbol_spec(c).map(|s| s.maple)
}

/// True when a Unicode symbol should get operator padding in the 2D editor.
pub fn is_spaced_symbol(c: char) -> bool {
    symbol_spec(c).is_some_and(|s| s.spaced)
}

/// `(maple_name, char, latex_command)` — canonical lowercase names and verified STIX glyphs.
const GREEK: &[(&str, char, &str)] = &[
    ("alpha", 'α', "alpha"),
    ("beta", 'β', "beta"),
    ("gamma", 'γ', "gamma"),
    ("delta", 'δ', "delta"),
    ("epsilon", 'ε', "varepsilon"),
    ("zeta", 'ζ', "zeta"),
    ("eta", 'η', "eta"),
    ("theta", 'θ', "theta"),
    ("iota", 'ι', "iota"),
    ("kappa", 'κ', "kappa"),
    ("lambda", 'λ', "lambda"),
    ("mu", 'μ', "mu"),
    ("nu", 'ν', "nu"),
    ("xi", 'ξ', "xi"),
    ("omicron", 'ο', "omicron"),
    ("pi", 'π', "pi"),
    ("rho", 'ρ', "rho"),
    ("sigma", 'σ', "sigma"),
    ("tau", 'τ', "tau"),
    ("upsilon", 'υ', "upsilon"),
    ("phi", 'φ', "varphi"),
    ("chi", 'χ', "chi"),
    ("psi", 'ψ', "psi"),
    ("omega", 'ω', "omega"),
    ("Gamma", 'Γ', "Gamma"),
    ("Delta", 'Δ', "Delta"),
    ("Theta", 'Θ', "Theta"),
    ("Lambda", 'Λ', "Lambda"),
    ("Xi", 'Ξ', "Xi"),
    ("Pi", 'Π', "Pi"),
    ("Sigma", 'Σ', "Sigma"),
    ("Upsilon", 'Υ', "Upsilon"),
    ("Phi", 'Φ', "Phi"),
    ("Psi", 'Ψ', "Psi"),
    ("Omega", 'Ω', "Omega"),
];

pub fn greek_name_to_char(name: &str) -> Option<char> {
    GREEK.iter().find(|(n, _, _)| *n == name).map(|(_, c, _)| *c)
}

/// Maple source spelling for a Unicode Greek letter (ASCII-only so the engine parses it).
pub fn greek_char_to_maple_name(c: char) -> Option<&'static str> {
    GREEK.iter()
        .find(|(_, ch, _)| *ch == c)
        .map(|(n, _, _)| *n)
}

/// LaTeX command for a Maple Greek identifier like `alpha` or `Delta`.
pub fn greek_name_to_latex_cmd(name: &str) -> Option<&'static str> {
    GREEK.iter().find(|(n, _, _)| *n == name).map(|(_, _, l)| *l)
}

// ---------------------------------------------------------------------------
// Maple serialization
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Num,
    Ident,
    Open,
    Close,
    Op,
    Sep,
    Colon,
    Dot,
    WordOp,
    SpaceOp,
}

fn maple_char_text(c: char) -> String {
    match c {
        'π' => "pi".to_owned(),
        '∞' => "infinity".to_owned(),
        '≤' => "<=".to_owned(),
        '≥' => ">=".to_owned(),
        '≠' => "<>".to_owned(),
        '−' => "-".to_owned(),
        '⋅' | '×' | '·' => "*".to_owned(),
        '÷' => "/".to_owned(),
        other => {
            if let Some(maple) = symbol_to_maple(other) {
                maple.to_owned()
            } else if let Some(name) = greek_char_to_maple_name(other) {
                name.to_owned()
            } else {
                other.to_string()
            }
        }
    }
}

/// Serializes a 2D document row into Maple source compatible with `mathcraft`.
pub fn to_maple(row: &Row) -> String {
    let mut out = String::new();
    let mut prev_last: Option<Tag> = None;
    for node in row {
        let (first_tag, last_tag, s) = serialize_node(node);
        if s.is_empty() {
            continue;
        }
        if let Some(pt) = prev_last {
            out.push_str(between(pt, first_tag));
        }
        out.push_str(&s);
        prev_last = Some(last_tag);
    }
    out
}

fn between(left: Tag, right: Tag) -> &'static str {
    use Tag::*;
    if matches!(left, WordOp | SpaceOp) || matches!(right, WordOp | SpaceOp) {
        return " ";
    }
    if left == Sep {
        return " ";
    }
    if matches!(
        (left, right),
        (Num, Num) | (Num, Dot) | (Dot, Num) | (Dot, Dot) | (Dot, Ident)
    ) {
        return "";
    }
    let left_value_end = matches!(left, Num | Ident | Close);
    let right_value_start = matches!(right, Num | Ident);
    if left_value_end && right_value_start {
        return "*";
    }
    // `2(x+1)` and `(x+1)(x+2)` need `*`; `f(x)` is a function call.
    if matches!(left, Num | Close) && right == Open {
        return "*";
    }
    if left == Op && right == Op {
        return " ";
    }
    ""
}

fn serialize_node(node: &MathNode) -> (Tag, Tag, String) {
    match node {
        MathNode::Ch('.') => (Tag::Dot, Tag::Dot, ".".to_owned()),
        MathNode::Ch(c) if c.is_ascii_digit() => (Tag::Num, Tag::Num, c.to_string()),
        MathNode::Ch(c) if matches!(c, ',' | ';') => (Tag::Sep, Tag::Sep, c.to_string()),
        MathNode::Ch(':') => (Tag::Colon, Tag::Colon, ":".to_owned()),
        MathNode::Ch(c) if matches!(c, '(' | '[' | '{') => (Tag::Open, Tag::Open, c.to_string()),
        MathNode::Ch(c) if matches!(c, ')' | ']' | '}') => {
            (Tag::Close, Tag::Close, c.to_string())
        }
        MathNode::Ch(c) if is_spaced_symbol(*c) => {
            // Pad with spaces so alphabetic Maple names (`and`, `equiv`, `in`,
            // `not>` …) never merge into adjacent identifiers.
            (Tag::SpaceOp, Tag::SpaceOp, maple_char_text(*c))
        }
        MathNode::Ch(c) if c.is_alphabetic() || *c == 'π' || *c == '∞' => {
            let s = maple_char_text(*c);
            (Tag::Ident, Tag::Ident, s)
        }
        MathNode::Ch(c) => {
            let s = maple_char_text(*c);
            let t = if s.starts_with(|ch: char| ch.is_ascii_alphabetic()) {
                Tag::Ident
            } else {
                Tag::Op
            };
            (t, t, s)
        }
        MathNode::Sym(s) if is_word_op_name(s) => {
            let low = s.to_ascii_lowercase();
            (Tag::WordOp, Tag::WordOp, low)
        }
        MathNode::Sym(s) if s == ".." => (Tag::Op, Tag::Op, s.clone()),
        MathNode::Sym(s) if s == ":=" || s == "::" || s == "&^" => {
            (Tag::SpaceOp, Tag::SpaceOp, s.clone())
        }
        MathNode::Sym(s) => {
            let text = if is_plain_ident(s) { s.clone() } else { format!("`{s}`") };
            (Tag::Ident, Tag::Ident, text)
        }
        MathNode::Paren { open, close, body } | MathNode::Bracket { open, close, body } => (
            Tag::Open,
            Tag::Close,
            format!("{}{}{}", open, to_maple(body), close),
        ),
        MathNode::Frac { num, den } => {
            let n = to_maple(num);
            let d = to_maple(den);
            let np = if !n.is_empty() && row_min_prec(num) < 6 {
                format!("({n})")
            } else {
                n
            };
            let dp = if !d.is_empty() && row_min_prec(den) < 7 {
                format!("({d})")
            } else {
                d
            };
            (Tag::Ident, Tag::Ident, format!("{np}/{dp}"))
        }
        MathNode::Rad { index, radicand } => {
            let body = to_maple(radicand);
            match index {
                None => (Tag::Ident, Tag::Ident, format!("sqrt({body})")),
                Some(idx) => (
                    Tag::Ident,
                    Tag::Ident,
                    format!("root({body}, {})", to_maple(idx)),
                ),
            }
        }
        MathNode::Sup { base, sup } => (Tag::Ident, Tag::Ident, sup_text(base, sup)),
        MathNode::Sub { base, sub } => (Tag::Ident, Tag::Ident, sub_text(base, sub)),
        MathNode::Index { base, index } => {
            let b = to_maple(base);
            let bp = if !b.is_empty() && needs_script_base_parens(base) { format!("({b})") } else { b };
            (Tag::Ident, Tag::Close, format!("{bp}[{}]", to_maple(index)))
        }
        MathNode::SubSup { base, sub, sup } => (
            Tag::Ident,
            Tag::Ident,
            format!("{}{}", sub_text(base, sub), sup_suffix(sup)),
        ),
        MathNode::Func { name, sub, args } => {
            let args_s = args.iter().map(to_maple).collect::<Vec<_>>().join(", ");
            match sub {
                // Display `log_b(a)` but serialize engine-safe `log(b, a)`.
                Some(s) if name == "log" && args.len() == 1 => (
                    Tag::Ident,
                    Tag::Close,
                    format!("log({}, {args_s})", to_maple(s)),
                ),
                Some(s) => (
                    Tag::Ident,
                    Tag::Close,
                    format!("{name}[{}]({args_s})", to_maple(s)),
                ),
                None => (
                    Tag::Ident,
                    Tag::Close,
                    format!("{name}({args_s})"),
                ),
            }
        }
        MathNode::Fact(body) => (Tag::Ident, Tag::Close, format!("fact({})", to_maple(body))),
        MathNode::Binom { n, k } => (
            Tag::Ident,
            Tag::Close,
            format!("binomial({}, {})", to_maple(n), to_maple(k)),
        ),
        MathNode::Abs(body) => (Tag::Ident, Tag::Close, format!("abs({})", to_maple(body))),
        MathNode::Piecewise { rows } => {
            let mut parts = Vec::new();
            for (cond, val) in rows {
                let c = to_maple(cond);
                let v = to_maple(val);
                if c.trim().is_empty() {
                    parts.push(v);
                } else {
                    parts.push(c);
                    parts.push(v);
                }
            }
            (Tag::Ident, Tag::Close, format!("piecewise({})", parts.join(", ")))
        }
        MathNode::SumProd { op, var, lower, upper, body } => {
            let name = match op { BigOp::Sum => "sum", BigOp::Product => "product" };
            let v = to_maple(var);
            let lo = to_maple(lower);
            let hi = to_maple(upper);
            let b = to_maple(body);
            (Tag::Ident, Tag::Close, format!("{name}({b}, {v}={lo}..{hi})"))
        }
        MathNode::Integral { lower, upper, body, var } => {
            let b = to_maple(body);
            let v = to_maple(var);
            match (lower, upper) {
                (Some(lo), Some(hi)) if !to_maple(lo).trim().is_empty() || !to_maple(hi).trim().is_empty() => {
                    (Tag::Ident, Tag::Close, format!("int({b}, {v}={}..{})", to_maple(lo), to_maple(hi)))
                }
                _ => (Tag::Ident, Tag::Close, format!("int({b}, {v})")),
            }
        }
        MathNode::Derivative { var, body } => {
            (Tag::Ident, Tag::Close, format!("diff({}, {})", to_maple(body), to_maple(var)))
        }
        MathNode::EvalAt { body, var, value } => {
            let b = to_maple(body);
            let v = to_maple(var);
            let val = to_maple(value);
            // engine-safe: eval(expr, var=value)
            (Tag::Ident, Tag::Close, format!("eval({b}, {v}={val})"))
        }
        MathNode::ArrowFunc { params, body } => {
            // No arrow syntax in parser; serialize as a readable Maple-like form.
            // Use proc-like textual form isn't parsed either; keep as `(<params>) -> body` for display/roundtrip only.
            // But better use `__arrow(params..., body)`? No. Instead emit `(<p>) -> body` and handle parsing specially.
            let ps = if params.len() == 1 { to_maple(&params[0]) } else { format!("({})", params.iter().map(to_maple).collect::<Vec<_>>().join(", ")) };
            let b = to_maple(body);
            (Tag::SpaceOp, Tag::SpaceOp, format!("{ps} -> {b}"))
        }
    }
}

fn sup_suffix(sup: &Row) -> String {
    let s = to_maple(sup);
    if s.is_empty() {
        s
    } else if needs_script_parens(sup) {
        format!("({s})")
    } else {
        s
    }
}

fn sup_text(base: &Row, sup: &Row) -> String {
    let b = to_maple(base);
    let bp = if !b.is_empty() && needs_script_base_parens(base) {
        format!("({b})")
    } else {
        b
    };
    format!("{bp}^{}", sup_suffix(sup))
}

fn sub_text(base: &Row, sub: &Row) -> String {
    let raw_b = to_maple(base);
    let s = to_maple(sub);
    if let Some(b_ident) = simple_ident_atom(base) {
        if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric()) {
            return format!("{b_ident}__{s}");
        }
    }
    format!("__sub({raw_b}, {s})")
}

fn is_plain_ident(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn simple_ident_atom(row: &Row) -> Option<String> {
    if row.len() != 1 {
        return None;
    }
    match &row[0] {
        MathNode::Ch(c) if c.is_alphabetic() || *c == 'π' => Some(maple_char_text(*c)),
        MathNode::Sym(s)
            if !is_word_op_name(s)
                && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !s.ends_with('_') =>
        {
            Some(s.clone())
        }
        _ => None,
    }
}

fn is_simple_atom_row(row: &Row) -> bool {
    if row.is_empty() {
        return false;
    }
    if row.iter().all(|n| matches!(n, MathNode::Ch(c) if c.is_ascii_digit() || *c == '.')) {
        return true;
    }
    if row.len() != 1 {
        return false;
    }
    match &row[0] {
        MathNode::Ch(c) if c.is_alphanumeric() || *c == 'π' || *c == '∞' => true,
        MathNode::Sym(s) => !is_word_op_name(s),
        MathNode::Paren { .. }
        | MathNode::Bracket { .. }
        | MathNode::Func { .. }
        | MathNode::Fact(_)
        | MathNode::Rad { .. }
        | MathNode::Binom { .. }
        | MathNode::Abs(_)
        | MathNode::Piecewise { .. }
        | MathNode::SumProd { .. }
        | MathNode::Integral { .. }
        | MathNode::Derivative { .. }
        | MathNode::EvalAt { .. } => true,
        _ => false,
    }
}

fn needs_script_base_parens(base: &Row) -> bool {
    if base.is_empty() || is_simple_atom_row(base) {
        return false;
    }
    if base.len() == 1 && matches!(base[0], MathNode::Sub { .. }) {
        return false;
    }
    true
}

fn needs_script_parens(sup: &Row) -> bool {
    if sup.is_empty() || is_simple_atom_row(sup) {
        return false;
    }
    if sup.len() == 1 && matches!(sup[0], MathNode::Paren { .. } | MathNode::Bracket { .. }) {
        return false;
    }
    true
}

/// Minimum top-level operator precedence present in `row` (9 = atomic).
pub fn row_min_prec(row: &Row) -> u8 {
    if row.is_empty() {
        return 0;
    }
    let mut min_p = 9u8;
    for (i, node) in row.iter().enumerate() {
        let unary_sign = i == 0
            || matches!(row[i - 1], MathNode::Ch(c) if matches!(c, '+' | '-' | '*' | '/' | '^' | '(' | '[' | '{' | ',' | ';' | ':' | '=' | '<' | '>'));
        if unary_sign && matches!(node, MathNode::Ch('+' | '-')) {
            continue;
        }
        min_p = min_p.min(node_min_prec(node));
    }
    // Juxtaposition that `to_maple` joins with `*` acts like `*` (prec 6).
    for pair in row.windows(2) {
        let (_, left_last, _) = serialize_node(&pair[0]);
        let (right_first, _, _) = serialize_node(&pair[1]);
        if between(left_last, right_first) == "*" {
            min_p = min_p.min(6);
        }
    }
    min_p
}

fn node_min_prec(node: &MathNode) -> u8 {
    match node {
        MathNode::Frac { .. } => 6,
        MathNode::Sup { .. } => 7,
        MathNode::Sym(s) if s == ":=" => 0,
        MathNode::Sym(s) if s == ".." || s == "::" => 4,
        MathNode::Sym(s) if s == "&^" => 7,
        MathNode::SubSup { .. } => 7,
        MathNode::Ch(c) => match c {
            ';' | ',' | ':' => 0,
            '+' | '-' | '−' => 5,
            '*' | '⋅' => 6,
            '^' => 7,
            '=' | '<' | '>' | '≤' | '≥' | '≠' => 4,
            _ => 9,
        },
        MathNode::Sym(s) if is_word_op_name(s) => word_op_prec(s),
        MathNode::Sub { .. } | MathNode::Index { .. } => 9,
        MathNode::ArrowFunc { .. } => 0,
        _ => 9,
    }
}

// ---------------------------------------------------------------------------
// Maple parsing (`from_maple`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(String),
    Ident(String),
    WordOp(String),
    Op(String),
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Semi,
    Colon,
    Assign,
    Range,
    DoubleColon,
    Arrow,
    Root(char),
}

impl Tok {
    fn literal_char(&self) -> Option<char> {
        match self {
            Self::LParen => Some('('),
            Self::RParen => Some(')'),
            Self::LBracket => Some('['),
            Self::RBracket => Some(']'),
            Self::LBrace => Some('{'),
            Self::RBrace => Some('}'),
            Self::Comma => Some(','),
            Self::Semi => Some(';'),
            Self::Colon => Some(':'),
            _ => None,
        }
    }

    fn starts_atom(&self) -> bool {
        match self {
            Self::Num(_) | Self::Ident(_) | Self::Root(_) | Self::LParen | Self::LBracket | Self::LBrace => true,
            Self::Op(s) if s == "-" || s == "+" => true,
            _ => false,
        }
    }
}

fn lex_maple(src: &str) -> Vec<Tok> {
    let chars: Vec<char> = src.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '`' {
            let start = i + 1;
            let mut j = start;
            while j < chars.len() && chars[j] != '`' {
                j += 1;
            }
            let name: String = chars[start..j].iter().collect();
            toks.push(Tok::Ident(name));
            i = if j < chars.len() { j + 1 } else { j };
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            let mut saw_dot = false;
            while i < chars.len() {
                let cc = chars[i];
                if cc.is_ascii_digit() {
                    i += 1;
                } else if cc == '.' && !saw_dot && chars.get(i + 1).is_some_and(|&c2| c2 != '.') {
                    saw_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            toks.push(Tok::Num(chars[start..i].iter().collect()));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            // Unicode Greek and ∞ map to ASCII identifier names for uniform handling.
            if let Some(name) = greek_char_to_maple_name(c).filter(|_| is_greek_char(c)) {
                toks.push(Tok::Ident(name.to_owned()));
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            if is_word_op_name(&name) {
                toks.push(Tok::WordOp(name.to_ascii_lowercase()));
            } else {
                toks.push(Tok::Ident(name));
            }
            continue;
        }
        match c {
            '(' => {
                toks.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                toks.push(Tok::RParen);
                i += 1;
            }
            '[' => {
                toks.push(Tok::LBracket);
                i += 1;
            }
            ']' => {
                toks.push(Tok::RBracket);
                i += 1;
            }
            '{' => {
                toks.push(Tok::LBrace);
                i += 1;
            }
            '}' => {
                toks.push(Tok::RBrace);
                i += 1;
            }
            ',' => {
                toks.push(Tok::Comma);
                i += 1;
            }
            ';' => {
                toks.push(Tok::Semi);
                i += 1;
            }
            '-' if chars.get(i + 1) == Some(&'>') => {
                toks.push(Tok::Arrow);
                i += 2;
            }
            ':' if chars.get(i + 1) == Some(&'=') => {
                toks.push(Tok::Assign);
                i += 2;
            }
            ':' if chars.get(i + 1) == Some(&':') => {
                toks.push(Tok::DoubleColon);
                i += 2;
            }
            ':' => {
                toks.push(Tok::Colon);
                i += 1;
            }
            '.' if chars.get(i + 1) == Some(&'.') => {
                toks.push(Tok::Range);
                i += 2;
            }
            '*' if chars.get(i + 1) == Some(&'*') => {
                toks.push(Tok::Op("^".to_owned()));
                i += 2;
            }
            '&' if chars.get(i + 1) == Some(&'^') => {
                toks.push(Tok::Op("&^".to_owned()));
                i += 2;
            }
            '<' if chars.get(i + 1) == Some(&'=') => {
                toks.push(Tok::Op("<=".to_owned()));
                i += 2;
            }
            '>' if chars.get(i + 1) == Some(&'=') => {
                toks.push(Tok::Op(">=".to_owned()));
                i += 2;
            }
            '<' if chars.get(i + 1) == Some(&'>') => {
                toks.push(Tok::Op("<>".to_owned()));
                i += 2;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                toks.push(Tok::Op("<>".to_owned()));
                i += 2;
            }
            '≤' => {
                toks.push(Tok::Op("<=".to_owned()));
                i += 1;
            }
            '≥' => {
                toks.push(Tok::Op(">=".to_owned()));
                i += 1;
            }
            '≠' => {
                toks.push(Tok::Op("<>".to_owned()));
                i += 1;
            }
            '−' => {
                toks.push(Tok::Op("-".to_owned()));
                i += 1;
            }
            '×' | '·' | '⋅' => {
                toks.push(Tok::Op("*".to_owned()));
                i += 1;
            }
            '÷' => {
                toks.push(Tok::Op("/".to_owned()));
                i += 1;
            }
            '√' | '∛' => {
                toks.push(Tok::Root(c));
                i += 1;
            }
            '+' | '-' | '*' | '/' | '^' | '%' | '=' | '<' | '>' | '!' | '$' | '@' | '&' => {
                toks.push(Tok::Op(c.to_string()));
                i += 1;
            }
            other => {
                // Fallback single character kept as identifier-ish atom text.
                toks.push(Tok::Ident(other.to_string()));
                i += 1;
            }
        }
    }
    toks
}

#[derive(Clone, Debug)]
enum PExpr {
    Nodes(Row),
    Unary { op: char, rhs: Box<PExpr> },
    Bin { op: String, lhs: Box<PExpr>, rhs: Box<PExpr>, prec: u8, right_assoc: bool },
}

impl PExpr {
    fn prec(&self) -> u8 {
        match self {
            Self::Nodes(r) => row_min_prec(r),
            Self::Unary { .. } => 7,
            Self::Bin { prec, .. } => *prec,
        }
    }
}

fn unparen_row(row: Row) -> Row {
    if row.len() == 1 {
        if let MathNode::Paren { open: '(', body, .. } = &row[0] {
            return body.clone();
        }
    }
    row
}

fn lower_pexpr(pe: PExpr) -> Row {
    match pe {
        PExpr::Nodes(r) => r,
        PExpr::Unary { op, rhs } => {
            let wrap = rhs.prec() < 7;
            let mut inner = lower_pexpr(*rhs);
            if wrap {
                inner = vec![MathNode::paren(inner)];
            }
            let mut out = vec![MathNode::Ch(op)];
            out.extend(inner);
            out
        }
        PExpr::Bin { op, lhs, rhs, prec, right_assoc } => {
            if op == "/" {
                let num = unparen_row(lower_pexpr(*lhs));
                let den = unparen_row(lower_pexpr(*rhs));
                return vec![MathNode::Frac { num, den }];
            }
            if op == "^" {
                let base = lower_pexpr(*lhs);
                let sup = unparen_row(lower_pexpr(*rhs));
                return vec![MathNode::make_sup(base, sup)];
            }
            let mut lrow = lower_pexpr(*lhs);
            if row_min_prec(&lrow) < prec {
                lrow = vec![MathNode::paren(lrow)];
            }
            let mut rrow = lower_pexpr(*rhs);
            let rp = row_min_prec(&rrow);
            let need_rparen = rp < prec
                || (!right_assoc && rp == prec && matches!(op.as_str(), "-" | "/" | "<" | ">" | "<=" | ">=" | "<>" | "^"));
            if need_rparen {
                rrow = vec![MathNode::paren(rrow)];
            }
            let op_node = match op.as_str() {
                "<=" => MathNode::Ch('≤'),
                ">=" => MathNode::Ch('≥'),
                "<>" => MathNode::Ch('≠'),
                ":=" | "::" | ".." | "&^" => MathNode::Sym(op.clone()),
                _ if is_word_op_name(&op) => MathNode::Sym(op.to_ascii_lowercase()),
                _ if op.chars().count() == 1 => MathNode::Ch(op.chars().next().unwrap_or('*')),
                _ => MathNode::Sym(op.clone()),
            };
            let mut out = lrow;
            out.push(op_node);
            out.extend(rrow);
            out
        }
    }
}

fn op_info(s: &str) -> Option<(u8, bool)> {
    Some(match s {
        "assuming" => (0, false),
        "or" => (1, false),
        "and" => (2, false),
        "=" => (3, false),
        "<" | ">" | "<=" | ">=" | "<>" | "::" => (4, false),
        "+" | "-" => (5, false),
        "*" | "/" | "%" | "mod" => (6, false),
        "^" => (7, true),
        "&^" => (7, false),
        "$" => (8, false),
        _ => return None,
    })
}

struct MapleParser {
    toks: Vec<Tok>,
    pos: usize,
}

impl MapleParser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn parse_expr(&mut self, min_prec: u8) -> Option<PExpr> {
        let mut lhs = self.parse_prefix()?;
        loop {
            let Some(tok) = self.peek() else { break };
            // Postfix factorial binds tightest.
            if matches!(tok, Tok::Op(s) if s == "!") {
                if 9 < min_prec {
                    break;
                }
                self.next();
                let body = lower_pexpr(lhs);
                lhs = PExpr::Nodes(vec![MathNode::Fact(body)]);
                continue;
            }

            if matches!(tok, Tok::Arrow) {
                self.next();
                let lhs_row = lower_pexpr(lhs);
                let params = arrow_params(lhs_row);
                match self.parse_expr(1) {
                    Some(rhs) => {
                        lhs = PExpr::Nodes(vec![MathNode::ArrowFunc { params, body: lower_pexpr(rhs) }]);
                    }
                    None => {
                        let mut row = params.into_iter().flatten().collect::<Row>();
                        row.push(MathNode::Sym("->".to_owned()));
                        return Some(PExpr::Nodes(row));
                    }
                }
                continue;
            }

            let bin: Option<(String, u8, bool)> = match tok {
                Tok::Assign => Some((":=".to_owned(), 0, false)),
                Tok::Range => Some(("..".to_owned(), 4, false)),
                Tok::DoubleColon => Some(("::".to_owned(), 4, false)),
                Tok::WordOp(w) => {
                    let prec = word_op_prec(w);
                    if w == "mod" { Some(("mod".to_owned(), 6, false)) } else { Some((w.clone(), prec, false)) }
                }
                Tok::Op(s) if s != "!" => op_info(s).map(|(p, r)| (s.clone(), p, r)),
                _ => None,
            };
            if let Some((op, prec, right_assoc)) = bin {
                if prec < min_prec {
                    break;
                }
                self.next();
                let next_min = if right_assoc { prec } else { prec.saturating_add(1) };
                match self.parse_expr(next_min) {
                    Some(rhs) => {
                        lhs = PExpr::Bin {
                            op,
                            lhs: Box::new(lhs),
                            rhs: Box::new(rhs),
                            prec,
                            right_assoc,
                        };
                    }
                    None => {
                        // Trailing operator (user still typing): keep it verbatim.
                        let mut row = lower_pexpr(lhs);
                        row.push(op_to_node(&op));
                        return Some(PExpr::Nodes(row));
                    }
                }
                continue;
            }

            // Implicit multiplication (`2x`, `2(x+1)`, `(a+b)(c+d)`, `x sin(x)`).
            if 6 >= min_prec && tok.starts_atom() {
                // Avoid stealing `(` that belongs to nothing else — implicit product is intended.
                if let Some(rhs) = self.parse_expr(7) {
                    lhs = PExpr::Bin {
                        op: "*".to_owned(),
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                        prec: 6,
                        right_assoc: false,
                    };
                    continue;
                }
            }
            break;
        }
        Some(lhs)
    }

    fn parse_prefix(&mut self) -> Option<PExpr> {
        let tok = self.peek()?.clone();
        match &tok {
            Tok::Op(s) if s == "-" || s == "+" => {
                self.next();
                let ch = if s == "-" { '-' } else { '+' };
                match self.parse_expr(7) {
                    Some(rhs) if ch == '-' => Some(PExpr::Unary { op: '-', rhs: Box::new(rhs) }),
                    Some(rhs) => Some(rhs),
                    None => Some(PExpr::Nodes(vec![MathNode::Ch(ch)])),
                }
            }
            Tok::Root(c) => {
                self.next();
                let idx = if *c == '∛' { Some(vec![MathNode::Ch('3')]) } else { None };
                match self.parse_expr(9) {
                    Some(rhs) => Some(PExpr::Nodes(vec![MathNode::Rad {
                        index: idx,
                        radicand: unparen_row(lower_pexpr(rhs)),
                    }])),
                    None => Some(PExpr::Nodes(vec![MathNode::Rad { index: idx, radicand: Vec::new() }])),
                }
            }
            Tok::Num(s) => {
                self.next();
                Some(PExpr::Nodes(s.chars().map(MathNode::Ch).collect()))
            }
            Tok::WordOp(w) => {
                self.next();
                Some(PExpr::Nodes(vec![MathNode::Sym(w.clone())]))
            }
            Tok::Ident(name) => {
                self.next();
                Some(self.parse_ident_rest(name.clone()))
            }
            Tok::LParen => {
                self.next();
                let body = self.parse_brace_body(Tok::RParen);
                Some(PExpr::Nodes(vec![MathNode::Paren { open: '(', close: ')', body }]))
            }
            Tok::LBracket => {
                self.next();
                let body = self.parse_brace_body(Tok::RBracket);
                Some(PExpr::Nodes(vec![MathNode::Bracket { open: '[', close: ']', body }]))
            }
            Tok::LBrace => {
                self.next();
                let body = self.parse_brace_body(Tok::RBrace);
                Some(PExpr::Nodes(vec![MathNode::Bracket { open: '{', close: '}', body }]))
            }
            _ => None,
        }
    }

    fn parse_ident_rest(&mut self, name: String) -> PExpr {
        // Special literal wrappers (`__dec(1.5)`, `__sub(b, s)`).
        if name == "__dec" && matches!(self.peek(), Some(Tok::LParen)) {
            let args = self.parse_arg_list();
            if args.len() == 1 {
                if let Some(first) = args.into_iter().next() {
                    return PExpr::Nodes(first);
                }
            }
            return PExpr::Nodes(vec![MathNode::Func { name, sub: None, args: vec![Vec::new()] }]);
        }

        // Optional `[index]` (for `log[b](x)` or subscripting).
        let mut sub_row: Option<Row> = None;
        if matches!(self.peek(), Some(Tok::LBracket)) {
            self.next();
            let body = self.parse_brace_body(Tok::RBracket);
            sub_row = Some(body);
        }

        let args_opt: Option<Vec<Row>> = if matches!(self.peek(), Some(Tok::LParen)) {
            Some(self.parse_arg_list())
        } else {
            None
        };

        if name == "__sub" {
            if sub_row.is_none() {
                if let Some(args) = &args_opt {
                    if args.len() == 2 {
                        return PExpr::Nodes(vec![MathNode::make_sub(args[0].clone(), args[1].clone())]);
                    }
                }
            }
        }

        if let Some(args) = args_opt {
            // Radicals and factorials normalize into structural boxes.
            match (name.as_str(), sub_row.as_ref(), args.as_slice()) {
                ("sqrt", None, [a]) => {
                    return PExpr::Nodes(vec![MathNode::Rad { index: None, radicand: a.clone() }]);
                }
                ("cbrt", None, [a]) => {
                    return PExpr::Nodes(vec![MathNode::Rad {
                        index: Some(vec![MathNode::Ch('3')]),
                        radicand: a.clone(),
                    }]);
                }
                ("root" | "surd" | "nroot", None, [a, n]) => {
                    return PExpr::Nodes(vec![MathNode::Rad {
                        index: Some(n.clone()),
                        radicand: a.clone(),
                    }]);
                }
                ("fact" | "factorial", None, [a]) => {
                    return PExpr::Nodes(vec![MathNode::Fact(a.clone())]);
                }
                ("log", Some(b), [x]) => {
                    return PExpr::Nodes(vec![MathNode::Func {
                        name: "log".to_owned(),
                        sub: Some(Box::new(b.clone())),
                        args: vec![x.clone()],
                    }]);
                }
                ("log", None, [b, x]) => {
                    return PExpr::Nodes(vec![MathNode::Func {
                        name: "log".to_owned(),
                        sub: Some(Box::new(b.clone())),
                        args: vec![x.clone()],
                    }]);
                }
                ("list", None, _) => {
                    return PExpr::Nodes(vec![MathNode::Bracket {
                        open: '[',
                        close: ']',
                        body: join_rows(args, ','),
                    }]);
                }
                ("set", None, _) => {
                    return PExpr::Nodes(vec![MathNode::Bracket {
                        open: '{',
                        close: '}',
                        body: join_rows(args, ','),
                    }]);
                }
                _ => {
                    return PExpr::Nodes(vec![MathNode::Func {
                        name,
                        sub: sub_row.map(Box::new),
                        args,
                    }]);
                }
            }
        }

        if let Some(index) = sub_row {
            let base = ident_row(&name);
            return PExpr::Nodes(vec![MathNode::Index { base, index }]);
        }

        // Bare function-like name that normally takes an argument (e.g. user pasted `sin` alone):
        // keep as `Func` with one empty argument? Keep `Sym`/`Ch` so text round-trips.
        PExpr::Nodes(ident_row(&name))
    }

    fn parse_brace_body(&mut self, close: Tok) -> Row {
        let mut body = Vec::new();
        loop {
            match self.peek() {
                None => break,
                Some(t) if *t == close => {
                    self.next();
                    break;
                }
                Some(Tok::Comma) => {
                    self.next();
                    body.push(MathNode::Ch(','));
                }
                Some(Tok::Semi) => {
                    self.next();
                    body.push(MathNode::Ch(';'));
                }
                Some(Tok::Colon) => {
                    self.next();
                    body.push(MathNode::Ch(':'));
                }
                Some(Tok::RParen) | Some(Tok::RBracket) | Some(Tok::RBrace) => {
                    // Mismatched closer: stop without consuming so outer parser can recover.
                    break;
                }
                Some(_) => {
                    let before = self.pos;
                    if let Some(pe) = self.parse_expr(0) {
                        body.extend(lower_pexpr(pe));
                    }
                    if self.pos == before {
                        if let Some(t) = self.next() {
                            push_tok_literal(&mut body, &t);
                        }
                    }
                }
            }
        }
        body
    }

    fn parse_arg_list(&mut self) -> Vec<Row> {
        // Assumes `peek() == Some(LParen)`.
        self.next();
        let mut args: Vec<Row> = Vec::new();
        let mut saw_arg = false;
        loop {
            match self.peek() {
                None => break,
                Some(Tok::RParen) => {
                    self.next();
                    break;
                }
                Some(Tok::Comma) => {
                    self.next();
                    if !saw_arg {
                        args.push(Vec::new());
                    }
                    saw_arg = false;
                }
                Some(Tok::RBracket) | Some(Tok::RBrace) | Some(Tok::Semi) => {
                    break;
                }
                Some(_) => {
                    let before = self.pos;
                    if let Some(pe) = self.parse_expr(0) {
                        args.push(lower_pexpr(pe));
                        saw_arg = true;
                    }
                    if self.pos == before {
                        if let Some(t) = self.next() {
                            let mut r = Vec::new();
                            push_tok_literal(&mut r, &t);
                            args.push(r);
                            saw_arg = true;
                        } else {
                            break;
                        }
                    }
                }
            }
        }
        args
    }
}

fn op_to_node(op: &str) -> MathNode {
    match op {
        "<=" => MathNode::Ch('≤'),
        ">=" => MathNode::Ch('≥'),
        "<>" => MathNode::Ch('≠'),
        ":=" | "::" | ".." | "&^" => MathNode::Sym(op.to_owned()),
        _ if is_word_op_name(op) => MathNode::Sym(op.to_ascii_lowercase()),
        _ if op.chars().count() == 1 => MathNode::Ch(op.chars().next().unwrap_or('+')),
        _ => MathNode::Sym(op.to_owned()),
    }
}

fn push_tok_literal(row: &mut Row, t: &Tok) {
    match t {
        Tok::Num(s) | Tok::Ident(s) => {
            for c in s.chars() {
                row.push(MathNode::Ch(c));
            }
        }
        Tok::WordOp(w) => row.push(MathNode::Sym(w.clone())),
        Tok::Op(s) => row.push(op_to_node(s)),
        Tok::Assign => row.push(MathNode::Sym(":=".to_owned())),
        Tok::Range => row.push(MathNode::Sym("..".to_owned())),
        Tok::DoubleColon => row.push(MathNode::Sym("::".to_owned())),
        Tok::Root(c) => row.push(MathNode::Ch(*c)),
        other => {
            if let Some(c) = other.literal_char() {
                row.push(MathNode::Ch(c));
            }
        }
    }
}

fn arrow_params(row: Row) -> Vec<Row> {
    if row.len() == 1 {
        let inner = match &row[0] {
            MathNode::Paren { body, .. } | MathNode::Bracket { open: '[', body, .. } => Some(body),
            _ => None,
        };
        if let Some(body) = inner {
            let mut out = Vec::new();
            let mut cur = Vec::new();
            for node in body {
                if matches!(node, MathNode::Ch(',')) {
                    out.push(std::mem::take(&mut cur));
                } else {
                    cur.push(node.clone());
                }
            }
            out.push(cur);
            return out;
        }
    }
    vec![row]
}

fn join_rows(rows: Vec<Row>, sep: char) -> Row {
    let mut out = Vec::new();
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            out.push(MathNode::Ch(sep));
        }
        out.extend(r);
    }
    out
}

fn split_subscript_name(name: &str) -> Option<(&str, &str)> {
    let (prefix, suffix) = name.split_once("__")?;
    if prefix.is_empty()
        || prefix.starts_with('_')
        || prefix.contains("__")
        || suffix.is_empty()
        || suffix.contains("__")
        || !suffix.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }
    if !is_plain_ident(prefix) {
        return None;
    }
    Some((prefix, suffix))
}

fn ident_row(name: &str) -> Row {
    if name == "pi" {
        return vec![MathNode::Ch('π')];
    }
    if name == "infinity" || name == "inf" {
        return vec![MathNode::Ch('∞')];
    }
    if let Some(g) = greek_name_to_char(name) {
        return vec![MathNode::Ch(g)];
    }
    if let Some((prefix, suffix)) = split_subscript_name(name) {
        let base = ident_row(prefix);
        let sub: Row = suffix.chars().map(MathNode::Ch).collect();
        return vec![MathNode::make_sub(base, sub)];
    }
    let mut chars = name.chars();
    if let (Some(only), None) = (chars.next(), chars.next()) {
        return vec![MathNode::Ch(only)];
    }
    vec![MathNode::Sym(name.to_owned())]
}

/// Parses Maple source text into a 2D document row without evaluating it.
///
/// Unknown or partially-typed syntax is preserved as literal `Ch`/`Sym` nodes
/// rather than dropped, so every keystroke state round-trips through `to_maple`.
pub fn from_maple(src: &str) -> Row {
    let toks = lex_maple(src);
    let mut parser = MapleParser { toks, pos: 0 };
    let mut out = Vec::new();
    loop {
        let Some(tok) = parser.peek().cloned() else { break };
        match tok {
            Tok::Comma | Tok::Semi | Tok::Colon | Tok::RParen | Tok::RBracket | Tok::RBrace => {
                parser.next();
                push_tok_literal(&mut out, &tok);
                continue;
            }
            _ => {}
        }
        let before = parser.pos;
        if let Some(pe) = parser.parse_expr(0) {
            out.extend(lower_pexpr(pe));
        }
        if parser.pos == before {
            if let Some(t) = parser.next() {
                push_tok_literal(&mut out, &t);
            } else {
                break;
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Cursor/editing model
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct MathDoc {
    pub row: Row,
    pub cursor: Pos,
    pub anchor: Option<Pos>,
}

impl Default for MathDoc {
    fn default() -> Self {
        Self::new()
    }
}

impl MathDoc {
    pub fn new() -> Self {
        Self {
            row: Vec::new(),
            cursor: Pos::root(0),
            anchor: None,
        }
    }

    pub fn from_text(src: &str) -> Self {
        let row = from_maple(src);
        let cursor = Pos::root(row.len());
        Self { row, cursor, anchor: None }
    }

    pub fn to_maple(&self) -> String {
        to_maple(&self.row)
    }

    pub fn set_from_maple(&mut self, src: &str) {
        self.row = from_maple(src);
        self.cursor = Pos::root(self.row.len());
        self.anchor = None;
    }

    pub fn cursor_row_len(&self) -> usize {
        row_at(&self.row, &self.cursor.path).map_or(0, |r| r.len())
    }

    pub fn clamp(&mut self) {
        self.cursor = normalize_pos(&self.row, &self.cursor);
        self.anchor = self.anchor.as_ref().map(|p| normalize_pos(&self.row, p));
    }

    pub fn has_selection(&self) -> bool {
        self.anchor.as_ref().is_some_and(|a| a != &self.cursor)
    }

    fn current_row(&self) -> Option<&Row> {
        row_at(&self.row, &self.cursor.path)
    }

    pub fn move_left(&mut self, extend: bool) {
        self.clamp();
        if !extend {
            if let Some((from, to)) = self.selection_range() {
                self.cursor = from;
                self.anchor = None;
                let _ = to;
                return;
            }
        } else if self.anchor.is_none() {
            self.anchor = Some(self.cursor.clone());
        }
        let stops = cursor_stops(&self.row);
        if let Some(i) = stops.iter().position(|p| p == &self.cursor) {
            if i > 0 {
                self.cursor = stops[i - 1].clone();
            }
        }
        if !extend {
            self.anchor = None;
        }
    }

    pub fn move_right(&mut self, extend: bool) {
        self.clamp();
        if !extend {
            if let Some((_from, to)) = self.selection_range() {
                self.cursor = to;
                self.anchor = None;
                return;
            }
        } else if self.anchor.is_none() {
            self.anchor = Some(self.cursor.clone());
        }
        let stops = cursor_stops(&self.row);
        if let Some(i) = stops.iter().position(|p| p == &self.cursor) {
            if i + 1 < stops.len() {
                self.cursor = stops[i + 1].clone();
            }
        }
        if !extend {
            self.anchor = None;
        }
    }

    pub fn move_home(&mut self, extend: bool) {
        if extend && self.anchor.is_none() { self.anchor = Some(self.cursor.clone()); }
        self.cursor.index = 0;
        if !extend { self.anchor = None; }
    }

    pub fn move_end(&mut self, extend: bool) {
        if extend && self.anchor.is_none() { self.anchor = Some(self.cursor.clone()); }
        let len = self.cursor_row_len();
        self.cursor.index = len;
        if !extend { self.anchor = None; }
    }

    pub fn select_all(&mut self) {
        self.cursor = Pos::root(self.row.len());
        self.anchor = Some(Pos::root(0));
    }

    fn selection_range(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor.as_ref()?;
        if a.path != self.cursor.path { return None; }
        let (lo, hi) = if a.index <= self.cursor.index { (a.clone(), self.cursor.clone()) } else { (self.cursor.clone(), a.clone()) };
        if lo == hi { None } else { Some((lo, hi)) }
    }

    fn delete_selection(&mut self) -> bool {
        let Some((lo, hi)) = self.selection_range() else { return false; };
        if let Some(row) = row_at_mut(&mut self.row, &lo.path) {
            let hi = hi.index.min(row.len());
            let lo_i = lo.index.min(hi);
            row.drain(lo_i..hi);
            self.cursor = Pos { path: lo.path, index: lo_i };
            self.anchor = None;
            return true;
        }
        false
    }

    pub fn insert_char(&mut self, c: char) {
        self.delete_selection();
        match c {
            '/' => self.insert_fraction(),
            '^' => self.insert_superscript(),
            '_' => self.insert_subscript(),
            '(' => self.insert_paren(),
            ')' => self.try_step_out_paren(),
            ' ' => self.handle_space(),
            _ => self.insert_plain_char(c),
        }
        self.clamp();
    }

    pub fn insert_text(&mut self, text: &str) {
        if text.is_empty() { return; }
        if text.contains('\n') || text.contains('\r') {
            return;
        }
        // Multi-char template or Maple snippet.
        if text.chars().count() > 1 {
            self.delete_selection();
            let nodes = from_maple(text);
            self.insert_nodes(nodes);
            self.apply_auto_conversions();
            return;
        }
        if let Some(c) = text.chars().next() {
            self.insert_char(c);
        }
    }

    pub fn insert_maple(&mut self, text: &str) {
        self.insert_text(text);
    }

    pub fn insert_plain_char(&mut self, c: char) {
        let path = self.cursor.path.clone();
        let idx = self.cursor.index;
        let Some(row) = row_at_mut(&mut self.row, &path) else { return; };
        let idx = idx.min(row.len());
        row.insert(idx, MathNode::Ch(c));
        self.cursor.index = idx + 1;
        self.apply_auto_conversions();
    }

    /// Inserts a single character verbatim, bypassing 2D shortcuts such as
    /// `/` → fraction. Used by palette buttons for literal arithmetic symbols.
    pub fn insert_literal_char(&mut self, c: char) {
        self.delete_selection();
        self.insert_plain_char(c);
    }

    /// Inserts an upright multi-character symbol (`Sym` node), e.g. the
    /// differential `d`, which must not be math-italic like a variable.
    pub fn insert_upright(&mut self, text: &str) {
        if text.is_empty() { return; }
        self.delete_selection();
        self.insert_nodes(vec![MathNode::Sym(text.to_owned())]);
    }

    fn ch(c: char) -> Row { vec![MathNode::Ch(c)] }

    pub fn insert_template(&mut self, kind: TemplateKind) {
        self.delete_selection();
        let node = match kind {
            TemplateKind::Add => {
                self.insert_nodes(vec![MathNode::Ch('a'), MathNode::Ch('+'), MathNode::Ch('b')]);
                return;
            }
            TemplateKind::Sub => {
                self.insert_nodes(vec![MathNode::Ch('a'), MathNode::Ch('-'), MathNode::Ch('b')]);
                return;
            }
            TemplateKind::MulDot => {
                self.insert_nodes(vec![MathNode::Ch('a'), MathNode::Ch('⋅'), MathNode::Ch('b')]);
                return;
            }
            TemplateKind::Frac => MathNode::Frac { num: Self::ch('a'), den: Self::ch('b') },
            TemplateKind::Pow => MathNode::Sup { base: Self::ch('a'), sup: Self::ch('b') },
            TemplateKind::Sqrt => MathNode::Rad { index: None, radicand: Self::ch('a') },
            TemplateKind::Fact => MathNode::Fact(Self::ch('a')),
            TemplateKind::Binom => MathNode::Binom { n: Self::ch('a'), k: Self::ch('b') },
            TemplateKind::Abs => MathNode::Abs(vec![MathNode::Ch('a')]),
            TemplateKind::NthRoot => MathNode::Rad { index: Some(vec![MathNode::Ch('n')]), radicand: vec![MathNode::Ch('a')] },
            TemplateKind::ExpE => MathNode::Sup { base: vec![MathNode::Sym("e".to_owned())], sup: vec![MathNode::Ch('a')] },
            TemplateKind::Ln => MathNode::Func { name: "ln".to_owned(), sub: None, args: vec![vec![MathNode::Ch('a')]] },
            TemplateKind::Log10 => MathNode::Func { name: "log".to_owned(), sub: Some(Box::new(vec![MathNode::Ch('1'), MathNode::Ch('0')])), args: vec![Self::ch('a')] },
            TemplateKind::LogBase => MathNode::Func { name: "log".to_owned(), sub: Some(Box::new(Self::ch('b'))), args: vec![Self::ch('a')] },
            TemplateKind::Sin => MathNode::Func { name: "sin".to_owned(), sub: None, args: vec![vec![MathNode::Ch('a')]] },
            TemplateKind::Cos => MathNode::Func { name: "cos".to_owned(), sub: None, args: vec![vec![MathNode::Ch('a')]] },
            TemplateKind::Tan => MathNode::Func { name: "tan".to_owned(), sub: None, args: vec![vec![MathNode::Ch('a')]] },
            TemplateKind::Sum => MathNode::SumProd { op: BigOp::Sum, var: vec![MathNode::Ch('i')], lower: vec![MathNode::Ch('k')], upper: vec![MathNode::Ch('n')], body: vec![MathNode::Ch('f')] },
            TemplateKind::Product => MathNode::SumProd { op: BigOp::Product, var: vec![MathNode::Ch('i')], lower: vec![MathNode::Ch('k')], upper: vec![MathNode::Ch('n')], body: vec![MathNode::Ch('f')] },
            TemplateKind::Diff => MathNode::Derivative { var: vec![MathNode::Ch('x')], body: vec![MathNode::Ch('f')] },
            TemplateKind::IntIndef => MathNode::Integral { lower: None, upper: None, body: vec![MathNode::Ch('f')], var: vec![MathNode::Ch('x')] },
            TemplateKind::IntDef => MathNode::Integral { lower: Some(vec![MathNode::Ch('a')]), upper: Some(vec![MathNode::Ch('b')]), body: vec![MathNode::Ch('f')], var: vec![MathNode::Ch('x')] },
            TemplateKind::Piecewise2 => MathNode::Piecewise { rows: vec![
                (vec![MathNode::Ch('x'), MathNode::Ch('<'), MathNode::Ch('a')], vec![MathNode::Ch('-'), MathNode::Ch('x')]),
                (vec![MathNode::Ch('x'), MathNode::Ch('≥'), MathNode::Ch('a')], vec![MathNode::Ch('x')]),
            ] },
            TemplateKind::EvalAt => MathNode::EvalAt { body: vec![MathNode::Func { name: "f".to_owned(), sub: None, args: vec![vec![MathNode::Ch('x')]] }], var: vec![MathNode::Ch('x')], value: vec![MathNode::Ch('a')] },
            TemplateKind::Arrow1 => {
                self.insert_nodes(vec![
                    MathNode::Ch('f'),
                    MathNode::Sym(":=".to_owned()),
                    MathNode::ArrowFunc { params: vec![Self::ch('a')], body: Self::ch('y') },
                ]);
                return;
            }
            TemplateKind::Arrow2 => {
                self.insert_nodes(vec![
                    MathNode::Ch('f'),
                    MathNode::Sym(":=".to_owned()),
                    MathNode::ArrowFunc { params: vec![Self::ch('a'), Self::ch('b')], body: Self::ch('z') },
                ]);
                return;
            }
            TemplateKind::Func1 => MathNode::Func { name: "f".to_owned(), sub: None, args: vec![vec![MathNode::Ch('a')]] },
            TemplateKind::Func2 => MathNode::Func { name: "f".to_owned(), sub: None, args: vec![vec![MathNode::Ch('a')], vec![MathNode::Ch('b')]] },
            TemplateKind::SubLiteral => MathNode::Sub { base: vec![MathNode::Ch('a')], sub: vec![MathNode::Ch('n')] },
            TemplateKind::SubIndex => MathNode::Index { base: Self::ch('a'), index: Self::ch('n') },
        };
        self.insert_nodes(vec![node]);
    }

    fn insert_nodes(&mut self, nodes: Vec<MathNode>) {
        let path = self.cursor.path.clone();
        let idx = self.cursor.index;
        let Some(row) = row_at_mut(&mut self.row, &path) else { return; };
        let idx = idx.min(row.len());
        let n = nodes.len();
        row.splice(idx..idx, nodes);
        self.cursor.index = idx + n;
    }

    fn prev_atom_range(&self, index: usize) -> Option<(usize, usize)> {
        let row = self.current_row()?;
        if index == 0 || index > row.len() {
            return None;
        }
        let mut i = index;
        let node = row.get(i - 1)?;
        match node {
            MathNode::Ch(c) if c.is_ascii_digit() || *c == '.' => {
                while i > 0 {
                    if let Some(MathNode::Ch(ch)) = row.get(i - 1) {
                        if ch.is_ascii_digit() || *ch == '.' {
                            i -= 1;
                            continue;
                        }
                    }
                    break;
                }
                Some((i, index))
            }
            MathNode::Ch(c) if c.is_alphabetic() || *c == '_' || is_greek_char(*c) => {
                while i > 0 {
                    if let Some(MathNode::Ch(ch)) = row.get(i - 1) {
                        if ch.is_alphabetic() || *ch == '_' {
                            i -= 1;
                            continue;
                        }
                    }
                    break;
                }
                Some((i, index))
            }
            _ => Some((index - 1, index)),
        }
    }

    fn take_prev_atom(&mut self) -> Row {
        if let Some((lo, hi)) = self.prev_atom_range(self.cursor.index) {
            let path = self.cursor.path.clone();
            if let Some(row) = row_at_mut(&mut self.row, &path) {
                let taken: Row = row.drain(lo..hi).collect();
                self.cursor.index = lo;
                return taken;
            }
        }
        Vec::new()
    }

    fn insert_fraction(&mut self) {
        let num = if self.has_selection() {
            self.take_selection()
        } else {
            let path = self.cursor.path.clone();
            let idx = self.cursor.index;
            let row = row_at(&self.row, &path).cloned().unwrap_or_default();
            if idx == 0 || idx > row.len() {
                Vec::new()
            } else {
                match &row[idx - 1] {
                    MathNode::Paren { .. }
                    | MathNode::Bracket { .. }
                    | MathNode::Sup { .. }
                    | MathNode::Sub { .. }
                    | MathNode::Index { .. }
                    | MathNode::SubSup { .. }
                    | MathNode::Func { .. }
                    | MathNode::Fact(_)
                    | MathNode::Rad { .. }
                    | MathNode::Sym(_) => self.take_prev_atom(),
                    MathNode::Ch(c) if c.is_ascii_digit() || *c == '.' => self.take_prev_atom(),
                    MathNode::Ch(c) if c.is_alphabetic() || is_greek_char(*c) => self.take_prev_atom(),
                    _ => Vec::new(),
                }
            }
        };
        let node_index = self.cursor.index;
        let path = self.cursor.path.clone();
        let Some(row) = row_at_mut(&mut self.row, &path) else {
            return;
        };
        row.insert(node_index, MathNode::Frac { num, den: Vec::new() });
        let mut cpath = path;
        cpath.push(node_index);
        cpath.push(1);
        self.cursor = Pos { path: cpath, index: 0 };
        self.anchor = None;
    }

    fn insert_superscript(&mut self) {
        let base = if self.has_selection() {
            self.take_selection()
        } else {
            self.take_prev_atom()
        };
        let merges_into_subsup = base.len() == 1 && matches!(base.first(), Some(MathNode::Sub { .. }));
        let node_index = self.cursor.index;
        let path = self.cursor.path.clone();
        let Some(row) = row_at_mut(&mut self.row, &path) else {
            return;
        };
        row.insert(node_index, MathNode::make_sup(base, Vec::new()));
        let mut cpath = path;
        cpath.push(node_index);
        cpath.push(if merges_into_subsup { 2 } else { 1 });
        self.cursor = Pos { path: cpath, index: 0 };
        self.anchor = None;
    }

    fn insert_subscript(&mut self) {
        let base = if self.has_selection() {
            self.take_selection()
        } else {
            self.take_prev_atom()
        };
        let node_index = self.cursor.index;
        let path = self.cursor.path.clone();
        let Some(row) = row_at_mut(&mut self.row, &path) else {
            return;
        };
        row.insert(node_index, MathNode::make_sub(base, Vec::new()));
        let mut cpath = path;
        cpath.push(node_index);
        cpath.push(1);
        self.cursor = Pos { path: cpath, index: 0 };
        self.anchor = None;
    }

    fn insert_paren(&mut self) {
        let body = if self.has_selection() { self.take_selection() } else { Vec::new() };
        let body_len = body.len();
        let node_index = self.cursor.index;
        let path = self.cursor.path.clone();
        let Some(row) = row_at_mut(&mut self.row, &path) else {
            return;
        };
        row.insert(node_index, MathNode::Paren { open: '(', close: ')', body });
        let mut cpath = path;
        cpath.push(node_index);
        cpath.push(0);
        self.cursor = Pos {
            path: cpath,
            index: body_len,
        };
        self.anchor = None;
    }

    fn try_step_out_paren(&mut self) {
        // If inside a Paren body, step to after the Paren node.
        let mut path = self.cursor.path.clone();
        while path.len() >= 2 {
            let slot = *path.last().unwrap();
            let node_idx = path[path.len() - 2];
            let parent = &path[..path.len() - 2];
            if let Some(parent_row) = row_at(&self.row, parent) {
                if let Some(MathNode::Paren { .. }) = parent_row.get(node_idx) {
                    if slot == 0 {
                        self.cursor = Pos { path: parent.to_vec(), index: node_idx + 1 };
                        self.anchor = None;
                        return;
                    }
                }
            }
            path.truncate(path.len() - 2);
        }
        self.insert_plain_char(')');
    }

    pub fn handle_space(&mut self) {
        // Step out of common script/fraction slots.
        if self.cursor.path.len() >= 2 {
            let node_idx = self.cursor.path[self.cursor.path.len() - 2];
            let parent = self.cursor.path[..self.cursor.path.len() - 2].to_vec();
            if let Some(parent_row) = row_at(&self.row, &parent) {
                if let Some(node) = parent_row.get(node_idx) {
                    let should_step = matches!(
                        node,
                        MathNode::Sup { .. }
                            | MathNode::Sub { .. }
                            | MathNode::SubSup { .. }
                            | MathNode::Frac { .. }
                            | MathNode::Rad { .. }
                    );
                    if should_step {
                        self.cursor = Pos { path: parent, index: node_idx + 1 };
                        self.anchor = None;
                        return;
                    }
                }
            }
        }
        // Otherwise ignore spaces (Maple ignores them).
    }

    fn take_selection(&mut self) -> Row {
        let Some((lo, hi)) = self.selection_range() else { return Vec::new(); };
        if let Some(row) = row_at_mut(&mut self.row, &lo.path) {
            let hi = hi.index.min(row.len());
            let lo_i = lo.index.min(hi);
            let taken = row.drain(lo_i..hi).collect();
            self.cursor = Pos { path: lo.path, index: lo_i };
            self.anchor = None;
            return taken;
        }
        Vec::new()
    }

    pub fn backspace(&mut self) {
        if self.delete_selection() { return; }
        let row_len = self.cursor_row_len();
        if self.cursor.index > 0 {
            let idx = self.cursor.index - 1;
            let path = self.cursor.path.clone();
            // If previous node is a structural box, enter/unwrap it rather than deleting blindly.
            let node = row_at(&self.row, &path).and_then(|r| r.get(idx)).cloned();
            match node {
                Some(MathNode::Sup { base, .. }) | Some(MathNode::Sub { base, .. }) | Some(MathNode::Index { base, .. }) | Some(MathNode::SubSup { base, .. }) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = base.len();
                        row.splice(idx..idx, base);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Frac { num, den }) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let mut merged = num;
                        merged.extend(den);
                        let n = merged.len();
                        row.splice(idx..idx, merged);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Rad { radicand, .. }) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = radicand.len();
                        row.splice(idx..idx, radicand);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Fact(body)) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = body.len();
                        row.splice(idx..idx, body);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Paren { body, .. }) | Some(MathNode::Bracket { body, .. }) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = body.len();
                        row.splice(idx..idx, body);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Func { name: _, sub: _, mut args }) => {
                    let body = args.pop().unwrap_or_default();
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = body.len();
                        row.splice(idx..idx, body);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Binom { n, k }) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let mut merged = n; merged.extend(k);
                        let nlen = merged.len();
                        row.splice(idx..idx, merged);
                        self.cursor.index = idx + nlen;
                    }
                    return;
                }
                Some(MathNode::Abs(body)) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = body.len();
                        row.splice(idx..idx, body);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Piecewise { rows }) => {
                    let mut merged = Vec::new();
                    for (c, v) in rows { merged.extend(c); merged.extend(v); }
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = merged.len();
                        row.splice(idx..idx, merged);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::SumProd { body, .. }) | Some(MathNode::Derivative { body, .. }) | Some(MathNode::Integral { body, .. }) | Some(MathNode::EvalAt { body, .. }) | Some(MathNode::ArrowFunc { body, .. }) => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        row.remove(idx);
                        let n = body.len();
                        row.splice(idx..idx, body);
                        self.cursor.index = idx + n;
                    }
                    return;
                }
                Some(MathNode::Ch(_)) | Some(MathNode::Sym(_)) | None => {
                    if let Some(row) = row_at_mut(&mut self.row, &path) {
                        if idx < row.len() {
                            row.remove(idx);
                            self.cursor.index = idx;
                        }
                    }
                }
            }
            return;
        }
        // At start of slot: step out / unwrap empty slot.
        if self.cursor.path.len() >= 2 {
            let slot = *self.cursor.path.last().unwrap();
            let node_idx = self.cursor.path[self.cursor.path.len() - 2];
            let parent = self.cursor.path[..self.cursor.path.len() - 2].to_vec();
            let node = row_at(&self.row, &parent).and_then(|r| r.get(node_idx)).cloned();
            if let Some(node) = node {
                // If current slot empty, remove whole template keeping the other useful content.
                let current_empty = row_at(&self.row, &self.cursor.path).is_some_and(|r| r.is_empty());
                if current_empty {
                    let replacement: Option<Row> = match node {
                        MathNode::Sup { base, sup } => if slot == 1 { Some(base) } else if sup.is_empty() { Some(base) } else { None },
                        MathNode::Sub { base, sub } | MathNode::Index { base, index: sub } => if slot == 1 { Some(base) } else if sub.is_empty() { Some(base) } else { None },
                        MathNode::SubSup { base, sub, sup } => {
                            match slot {
                                1 if sup.is_empty() => Some(base),
                                2 if sub.is_empty() => Some(base),
                                1 => Some(vec![MathNode::Sup { base, sup }]),
                                2 => Some(vec![MathNode::Sub { base, sub }]),
                                _ => Some(base),
                            }
                        }
                        MathNode::Frac { num, den } => match slot { 1 if num.is_empty() => Some(Vec::new()), 0 if den.is_empty() => Some(Vec::new()), _ => None },
                        MathNode::Rad { radicand, .. } => Some(radicand),
                        MathNode::Func { args, .. } => args.into_iter().next(),
                        MathNode::Paren { body, .. } | MathNode::Bracket { body, .. } | MathNode::Fact(body) => Some(body),
                        _ => None,
                    };
                    if let Some(rep) = replacement {
                        if let Some(parent_row) = row_at_mut(&mut self.row, &parent) {
                            parent_row.remove(node_idx);
                            let n = rep.len();
                            parent_row.splice(node_idx..node_idx, rep);
                            self.cursor = Pos { path: parent, index: node_idx + n };
                            self.anchor = None;
                            return;
                        }
                    }
                }
            }
            // Default: move to before node.
            self.cursor = Pos { path: parent, index: node_idx };
            self.anchor = None;
        }
        let _ = row_len;
    }

    pub fn delete(&mut self) {
        if self.delete_selection() { return; }
        let len = self.cursor_row_len();
        if self.cursor.index < len {
            // delete node to the right by moving cursor right then backspace-like removal
            let idx = self.cursor.index;
            let path = self.cursor.path.clone();
            if let Some(row) = row_at_mut(&mut self.row, &path) {
                row.remove(idx);
            }
            return;
        }
        // at end of slot: step out
        if self.cursor.path.len() >= 2 {
            let node_idx = self.cursor.path[self.cursor.path.len() - 2];
            let parent = self.cursor.path[..self.cursor.path.len() - 2].to_vec();
            self.cursor = Pos { path: parent, index: node_idx + 1 };
        }
    }

    fn apply_auto_conversions(&mut self) {
        // Converts trailing operator/text patterns in the current row:
        // `sqrt`/`sin`/`alpha`/`<=`/`>=`/`!=` etc.
        let path = self.cursor.path.clone();
        let Some(row) = row_at(&self.row, &path).cloned() else { return; };
        let idx = self.cursor.index.min(row.len());
        let left: String = row[..idx]
            .iter()
            .filter_map(|n| match n { MathNode::Ch(c) => Some(*c), _ => None })
            .collect();
        // Multi-char operator/text conversions.
        let patterns: &[(&str, &str)] = &[
            ("<=", "≤"), (">=", "≥"), ("!=", "≠"), ("<>", "≠"),
        ];
        for (pat, rep) in patterns {
            if left.ends_with(pat) {
                let plen = pat.chars().count();
                if idx >= plen && row[idx - plen..idx].iter().all(|n| matches!(n, MathNode::Ch(_))) {
                    let repl: Vec<MathNode> = rep.chars().map(MathNode::Ch).collect();
                    if let Some(r) = row_at_mut(&mut self.row, &path) {
                        r.splice(idx - plen..idx, repl.clone());
                        self.cursor.index = idx - plen + repl.len();
                    }
                    return;
                }
            }
        }
        // Word templates
        let words: &[(&str, &str)] = &[
            ("sqrt", "__RAD__"),
            ("alpha","α"),("beta","β"),("gamma","γ"),("delta","δ"),("epsilon","ε"),
            ("zeta","ζ"),("eta","η"),("theta","θ"),("iota","ι"),("kappa","κ"),
            ("lambda","λ"),("mu","μ"),("nu","ν"),("xi","ξ"),("omicron","ο"),
            ("pi","π"),("rho","ρ"),("sigma","σ"),("tau","τ"),("upsilon","υ"),
            ("phi","φ"),("chi","χ"),("psi","ψ"),("omega","ω"),
            ("infinity","∞"),("inf","∞"),
        ];
        // check longer words first
        let mut sorted = words.to_vec();
        sorted.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
        for (w, rep) in sorted {
            if left.ends_with(w) {
                // ensure boundary: char before word is not a letter/digit/_ (except start)
                let wlen = w.chars().count();
                let start = idx - wlen;
                let boundary_ok = start == 0 || !row[start - 1..start].iter().any(|n| matches!(n, MathNode::Ch(c) if c.is_alphanumeric() || *c == '_'));
                let all_chars = row[start..idx].iter().all(|n| matches!(n, MathNode::Ch(_)));
                if boundary_ok && all_chars {
                    if rep == "__RAD__" {
                        if let Some(r) = row_at_mut(&mut self.row, &path) {
                            r.splice(start..idx, [MathNode::Rad { index: None, radicand: Vec::new() }]);
                        }
                        let mut p = path.clone();
                        p.push(start);
                        p.push(0);
                        self.cursor = Pos { path: p, index: 0 };
                        self.anchor = None;
                        return;
                    }
                    let repl: Vec<MathNode> = rep.chars().map(MathNode::Ch).collect();
                    if let Some(r) = row_at_mut(&mut self.row, &path) {
                        r.splice(start..idx, repl.clone());
                        self.cursor.index = start + repl.len();
                    }
                    return;
                }
            }
        }
        // Function names followed by `(` are converted to Func nodes.
        // Detect pattern: Sym/letters "sin" immediately before an inserted '(' char was already handled by paren.
        // Also convert when user types e.g. `sin` then `(` via insert_char.
    }

    pub fn copy_maple(&self) -> String {
        if let Some((lo, hi)) = self.selection_range() {
            if let Some(row) = row_at(&self.row, &lo.path) {
                let hi = hi.index.min(row.len());
                let lo_i = lo.index.min(hi);
                return to_maple(&row[lo_i..hi].to_vec());
            }
        }
        // Cross-path selection (e.g. across a fraction/script boundary) is not
        // represented as a single row range; fall back to the full formula so copy
        // still returns useful content instead of nothing.
        if self.anchor.is_some() && self.anchor.as_ref() != Some(&self.cursor) {
            return to_maple(&self.row);
        }
        String::new()
    }

    pub fn cut_maple(&mut self) -> String {
        let s = self.copy_maple();
        if s.is_empty() {
            return s;
        }
        if !self.delete_selection() {
            // Cross-path selection fallback: replace the whole row.
            self.row.clear();
            self.cursor = Pos::root(0);
            self.anchor = None;
        }
        s
    }

    pub fn paste_maple(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        if !self.delete_selection()
            && self.anchor.is_some()
            && self.anchor.as_ref() != Some(&self.cursor)
        {
            // Cross-path selection fallback: replace the whole row.
            self.row.clear();
            self.cursor = Pos::root(0);
            self.anchor = None;
        }
        let nodes = from_maple(text.trim());
        if nodes.is_empty() {
            // Fallback for plain text that the math parser does not recognize.
            for ch in text.trim().chars() {
                if !ch.is_control() {
                    self.insert_plain_char(ch);
                }
            }
            self.apply_auto_conversions();
            return;
        }
        self.insert_nodes(nodes);
        self.apply_auto_conversions();
    }

    pub fn move_up(&mut self, extend: bool) {
        if extend && self.anchor.is_none() { self.anchor = Some(self.cursor.clone()); }
        if self.cursor.path.len() >= 2 {
            let slot = *self.cursor.path.last().unwrap();
            let node_idx = self.cursor.path[self.cursor.path.len() - 2];
            let parent = self.cursor.path[..self.cursor.path.len() - 2].to_vec();
            if let Some(row) = row_at(&self.row, &parent) {
                if let Some(node) = row.get(node_idx) {
                    match node {
                        MathNode::Frac { .. } if slot == 1 => {
                            let mut p = parent.clone();
                            p.push(node_idx); p.push(0);
                            let len = row_at(&self.row, &p).map_or(0, |r| r.len());
                            self.cursor = Pos { path: p, index: len.min(self.cursor.index) };
                            if !extend { self.anchor = None; }
                            return;
                        }
                        MathNode::Sup { .. } | MathNode::Sub { .. } | MathNode::Index { .. } | MathNode::SubSup { .. } | MathNode::Rad { .. } => {
                            self.cursor = Pos { path: parent, index: node_idx };
                            if !extend { self.anchor = None; }
                            return;
                        }
                        _ => {}
                    }
                }
            }
            self.cursor = Pos { path: parent, index: node_idx };
        }
        if !extend { self.anchor = None; }
    }

    pub fn move_down(&mut self, extend: bool) {
        if extend && self.anchor.is_none() { self.anchor = Some(self.cursor.clone()); }
        if self.cursor.path.len() >= 2 {
            let slot = *self.cursor.path.last().unwrap();
            let node_idx = self.cursor.path[self.cursor.path.len() - 2];
            let parent = self.cursor.path[..self.cursor.path.len() - 2].to_vec();
            if let Some(row) = row_at(&self.row, &parent) {
                if let Some(node) = row.get(node_idx) {
                    match node {
                        MathNode::Frac { .. } if slot == 0 => {
                            let mut p = parent.clone();
                            p.push(node_idx); p.push(1);
                            let len = row_at(&self.row, &p).map_or(0, |r| r.len());
                            self.cursor = Pos { path: p, index: len.min(self.cursor.index) };
                            if !extend { self.anchor = None; }
                            return;
                        }
                        MathNode::Rad { index: Some(_), .. } if slot == 1 => {
                            let mut p = parent.clone();
                            p.push(node_idx); p.push(0);
                            let len = row_at(&self.row, &p).map_or(0, |r| r.len());
                            self.cursor = Pos { path: p, index: len.min(self.cursor.index) };
                            if !extend { self.anchor = None; }
                            return;
                        }
                        MathNode::Sup { .. } | MathNode::Sub { .. } | MathNode::Index { .. } | MathNode::SubSup { .. } => {
                            self.cursor = Pos { path: parent, index: node_idx + 1 };
                            if !extend { self.anchor = None; }
                            return;
                        }
                        _ => {}
                    }
                }
            }
            self.cursor = Pos { path: parent, index: node_idx + 1 };
        }
        if !extend { self.anchor = None; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Session, eval_rich_on_big_stack};

    fn eval(src: &str) -> Result<String, String> {
        let (_s, r) = eval_rich_on_big_stack(Session::new(), src.to_owned());
        r.map(|lines| lines.into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n"))
    }

    #[test]
    fn round_trip_basic() {
        for src in ["1/3+1/6", "a := 5", "x__1 := 5", "sqrt(2)+1", "(a+b)/c", "x^2 + 2*x + 1"] {
            let row = from_maple(src);
            let out = to_maple(&row);
            let row2 = from_maple(&out);
            let out2 = to_maple(&row2);
            assert_eq!(out, out2, "round trip unstable for {src} => {out}");
        }
    }

    #[test]
    fn subscript_serialization() {
        let row = from_maple("x__1");
        assert_eq!(to_maple(&row), "x__1");
        let row = from_maple("__sub(x, i+1)");
        assert!(to_maple(&row).contains("__sub(x,"));
        assert!(!to_maple(&row).contains("x__("));
    }

    #[test]
    fn expression_templates_structure_and_maple() {
        let cases: &[(TemplateKind, &str, &str)] = &[
            (TemplateKind::Add, "a+b", "a+b"),
            (TemplateKind::Sub, "a-b", "a-b"),
            (TemplateKind::MulDot, "a⋅b", "a*b"),
            (TemplateKind::Frac, "\\dfrac{a}{b}", "a/b"),
            (TemplateKind::Pow, "a^{b}", "a^b"),
            (TemplateKind::Sqrt, "\\sqrt{a}", "sqrt(a)"),
            (TemplateKind::NthRoot, "\\sqrt[n]{a}", "root(a, n)"),
            (TemplateKind::Fact, "a!", "fact(a)"),
            (TemplateKind::Abs, "|a|", "abs(a)"),
            (TemplateKind::ExpE, "\\mathrm{e}^{a}", "e^a"),
            (TemplateKind::Ln, "\\ln(a)", "ln(a)"),
            (TemplateKind::Log10, "\\log_{10}(a)", "log(10, a)"),
            (TemplateKind::LogBase, "\\log_{b}(a)", "log(b, a)"),
            (TemplateKind::Sin, "\\sin(a)", "sin(a)"),
            (TemplateKind::Cos, "\\cos(a)", "cos(a)"),
            (TemplateKind::Tan, "\\tan(a)", "tan(a)"),
            (TemplateKind::Binom, "\\dbinom{a}{b}", "binomial(a, b)"),
            (TemplateKind::SubLiteral, "a__n", "a__n"),
            (TemplateKind::SubIndex, "a[n]", "a[n]"),
            (TemplateKind::Func1, "f(a)", "f(a)"),
            (TemplateKind::Func2, "f(a,b)", "f(a, b)"),
            (TemplateKind::Arrow1, "f := a \\rightarrow y", "f := a -> y"),
            (TemplateKind::Arrow2, "f := (a,b)\\rightarrow z", "f := (a, b) -> z"),
            (TemplateKind::EvalAt, "f(x)\\big|_{x=a}", "eval(f(x), x=a)"),
            (TemplateKind::Piecewise2, "\\begin{cases}-x & x<a\\\\ x & x\\ge a\\end{cases}", "piecewise(x<a, -x, x>=a, x)"),
            (TemplateKind::Sum, "\\sum_{i=k}^{n} f", "sum(f, i=k..n)"),
            (TemplateKind::Product, "\\prod_{i=k}^{n} f", "product(f, i=k..n)"),
            (TemplateKind::Diff, "\\dfrac{\\mathrm{d}}{\\mathrm{d}x}f", "diff(f, x)"),
            (TemplateKind::IntIndef, "\\int f\\,\\mathrm{d}x", "int(f, x)"),
            (TemplateKind::IntDef, "\\int_{a}^{b} f\\,\\mathrm{d}x", "int(f, x=a..b)"),
        ];
        assert_eq!(cases.len(), 30);
        for (kind, expected_tip, expected_maple) in cases {
            assert_eq!(kind.tip(), *expected_tip, "tooltip for {kind:?}");
            let mut doc = MathDoc::new();
            doc.insert_template(*kind);
            assert_eq!(doc.to_maple(), *expected_maple, "maple for {kind:?}");
            // Re-parsing the emitted Maple source must be stable.
            let round = to_maple(&from_maple(&doc.to_maple()));
            assert_eq!(round, *expected_maple, "round trip for {kind:?}");
        }
    }

    #[test]
    fn eval_fraction_and_assignment() {
        assert_eq!(eval("1/3 + 1/6").unwrap(), "1/2");
        assert_eq!(eval("a := 5:\na^2 + 2*a + 1").unwrap(), "36");
    }

    #[test]
    fn eval_subscript_assignment() {
        assert_eq!(eval("x__1 := 5:\nx__1^2").unwrap(), "25");
    }

    #[test]
    fn sub_complex_not_apply() {
        // Must not become multiplication/call error.
        let row = from_maple("x__i+1"); // not a simple suffix, should parse as x__i + 1
        let s = to_maple(&row);
        assert!(s.contains("x__i") || s.contains("__sub"));
    }

    #[test]
    fn fact_and_root() {
        let r = from_maple("fact(5)");
        assert!(matches!(r.first(), Some(MathNode::Fact(_))));
        assert_eq!(to_maple(&r), "fact(5)");
        let root = from_maple("root(x, 3)");
        assert!(matches!(root.first(), Some(MathNode::Rad { index: Some(_), .. })));
    }

    #[test]
    fn suppress_output_marker_round_trip() {
        let row = from_maple("a := 5:");
        assert_eq!(to_maple(&row), "a := 5:");
    }

    #[test]
    fn interactive_fraction_cursor_editing() {
        let mut doc = MathDoc::new();
        for c in "1/3".chars() {
            doc.insert_char(c);
        }
        assert!(matches!(doc.row.first(), Some(MathNode::Frac { .. })));
        assert_eq!(eval(&doc.to_maple()).unwrap(), "1/3");
        doc.handle_space();
        assert!(doc.cursor.path.is_empty());
        assert_eq!(doc.cursor.index, 1);
        doc.insert_char('+');
        for c in "1/6".chars() {
            doc.insert_char(c);
        }
        assert_eq!(eval(&doc.to_maple()).unwrap(), "1/2");
    }

    #[test]
    fn interactive_scripts_and_radical() {
        let mut doc = MathDoc::new();
        for c in "x^2".chars() {
            doc.insert_char(c);
        }
        assert!(matches!(doc.row.first(), Some(MathNode::Sup { .. })));
        assert_eq!(eval(&doc.to_maple()).unwrap(), eval("x^2").unwrap());
        doc.handle_space();
        doc.insert_char('_');
        for c in "3".chars() {
            doc.insert_char(c);
        }
        assert!(matches!(doc.row.first(), Some(MathNode::SubSup { .. })));

        let mut doc = MathDoc::new();
        for c in "sqrt".chars() {
            doc.insert_char(c);
        }
        assert!(matches!(doc.row.first(), Some(MathNode::Rad { .. })));
        for c in "2".chars() {
            doc.insert_char(c);
        }
        doc.handle_space();
        for c in "+1".chars() {
            doc.insert_char(c);
        }
        assert_eq!(eval(&doc.to_maple()).unwrap(), eval("sqrt(2)+1").unwrap());
    }

    #[test]
    fn palette_symbols_serialize_to_maple() {
        for spec in PALETTE_SYMBOLS {
            let mut doc = MathDoc::new();
            doc.insert_literal_char(spec.glyph);
            assert_eq!(doc.to_maple(), spec.maple, "glyph {}", spec.glyph);
            let out = to_maple(&from_maple(spec.maple));
            assert_eq!(to_maple(&from_maple(&out)), out, "round trip {}", spec.glyph);
        }
    }

    #[test]
    fn literal_and_upright_palette_insertion() {
        let mut doc = MathDoc::new();
        doc.insert_literal_char('/');
        assert!(matches!(doc.row.first(), Some(MathNode::Ch('/'))));
        assert_eq!(doc.to_maple(), "/");

        let mut doc = MathDoc::new();
        doc.insert_upright("d");
        assert!(matches!(doc.row.first(), Some(MathNode::Sym(s)) if s == "d"));
        assert_eq!(doc.to_maple(), "d");
    }

    #[test]
    fn spaced_symbols_do_not_glue_to_identifiers() {
        let mut doc = MathDoc::new();
        for c in "x∈y".chars() {
            if c == '∈' {
                doc.insert_literal_char(c);
            } else {
                doc.insert_plain_char(c);
            }
        }
        let src = doc.to_maple();
        assert!(src.contains(' '), "missing operator padding: {src}");
        assert!(src.contains("in"), "missing maple spelling: {src}");
        assert!(!src.contains("xin"), "glued identifier: {src}");
    }
}
