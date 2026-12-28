//! LaTeX → SVG → texture pipeline for worksheet output.
//!
//! `latex-rust` lays out LaTeX math with TeX metrics against the embedded
//! STIX Two Math font and emits self-contained path-only SVG (the same role ReX
//! plays). `resvg` rasterizes that SVG once per unique formula and egui caches
//! the resulting texture. No WebView, no JS runtime, no system TeX install.

use std::collections::HashMap;

use egui::{Color32, Context, TextureHandle, TextureOptions, Vec2};
use latex_rust::{Color, Dim, MathFont, SvgOptions};

#[derive(Clone)]
pub struct FormulaTexture {
    pub handle: TextureHandle,
    /// Logical size in points at the requested font size.
    pub size: Vec2,
}

/// Hack (`TextStyle::Monospace` default face) digit/cap height over em:
/// `sCapHeight = 1493`, `unitsPerEm = 2048`.
const INPUT_DIGIT_HEIGHT_RATIO: f32 = 1493.0 / 2048.0;
/// STIX Two Math digit `2` ink height over em (`7.728 / 12`, from layout box).
const MATH_DIGIT_HEIGHT_RATIO: f32 = 0.644;

/// Converts the worksheet input font size (in egui logical points) to the
/// LaTeX `font_size_pt` (em size) that makes STIX digits/capital letters have
/// the same visual ink height as the input's Hack digits.
pub fn em_size_for_input_font(input_font_pt: f32) -> f32 {
    input_font_pt * (INPUT_DIGIT_HEIGHT_RATIO / MATH_DIGIT_HEIGHT_RATIO)
}

pub struct FormulaRenderer {
    font: MathFont,
    svg_cache: HashMap<String, Result<String, String>>,
    textures: HashMap<String, FormulaTexture>,
    next_id: usize,
}

impl FormulaRenderer {
    pub fn new() -> Self {
        let font = MathFont::stix_two_math().expect("embedded STIX Two Math font");
        Self {
            font,
            svg_cache: HashMap::new(),
            textures: HashMap::new(),
            next_id: 0,
        }
    }

    /// Renders LaTeX math to a standalone SVG document.
    pub fn latex_to_svg(&mut self, latex: &str, color: Color32, font_size_pt: f32) -> Result<String, String> {
        let key = format!("{font_size_pt:.4}|{:?}|{latex}", color.to_array());
        if let Some(cached) = self.svg_cache.get(&key) {
            return cached.clone();
        }
        let mut options = SvgOptions::new();
        let size_pt = if font_size_pt.is_finite() { font_size_pt.max(4.0) } else { 12.0 };
        options.font_size_pt = Dim::from_ieee32_bits(size_pt.to_bits());
        options.color = Color::rgb(color.r(), color.g(), color.b());
        options.display = true;
        let result = latex_rust::latex_to_svg(latex, &self.font, &options).map_err(|err| err.to_string());
        self.svg_cache.insert(key, result.clone());
        result
    }

    /// Rasterizes a formula SVG via `resvg` and caches the egui texture.
    ///
    /// `font_size_pt` is the em size in egui logical points, matching the input
    /// `Monospace` font size. The SVG is emitted in `pt`, which `usvg` converts
    /// to user units at 96 DPI (`pt * 96 / 72`), so we convert back to logical
    /// points (`* 72 / 96`) and rasterize at the window's `pixels_per_point`.
    pub fn texture(
        &mut self,
        ctx: &Context,
        latex: &str,
        color: Color32,
        font_size_pt: f32,
    ) -> Result<FormulaTexture, String> {
        let ppp = ctx.pixels_per_point().max(0.25);
        let key = format!(
            "{font_size_pt:.4}|{ppp:.2}|{:?}|{latex}",
            color.to_array()
        );
        if let Some(cached) = self.textures.get(&key) {
            return Ok(cached.clone());
        }

        let svg = self.latex_to_svg(latex, color, font_size_pt)?;
        let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
            .map_err(|err| format!("SVG parse failed: {err}"))?;
        let size = tree.size();
        const PT_PER_USVG_PX: f32 = 72.0 / 96.0;
        let logical = Vec2::new(size.width() * PT_PER_USVG_PX, size.height() * PT_PER_USVG_PX);
        // Render at 2x device pixels and let egui's linear filter downsample,
        // which stays crisp even when logical size is fractional.
        let scale = PT_PER_USVG_PX * ppp * 2.0;
        let width = ((size.width() * scale).ceil() as u32).max(1);
        let height = ((size.height() * scale).ceil() as u32).max(1);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| "failed to allocate formula bitmap".to_owned())?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            pixmap.data(),
        );
        self.next_id += 1;
        let handle = ctx.load_texture(
            format!("mathcraft_formula_{}", self.next_id),
            image,
            TextureOptions::LINEAR,
        );
        let texture = FormulaTexture {
            handle,
            size: logical,
        };
        self.textures.insert(key, texture.clone());
        Ok(texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Session, eval_rich_on_big_stack};

    fn assert_renders_to_pixels(renderer: &mut FormulaRenderer, label: &str, latex: &str) {
        let svg = renderer
            .latex_to_svg(latex, Color32::from_rgb(20, 58, 138), 16.0)
            .unwrap_or_else(|err| panic!("{label} -> {latex}: {err}"));
        assert!(svg.contains("<svg"), "{label} -> {latex}");
        let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
            .unwrap_or_else(|err| panic!("resvg {label} -> {latex}: {err}"));
        assert!(tree.size().width() > 0.0, "{label} -> {latex}");
        assert!(tree.size().height() > 0.0, "{label} -> {latex}");

        let mut pixmap = resvg::tiny_skia::Pixmap::new(600, 240).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(1.0, 1.0),
            &mut pixmap.as_mut(),
        );
        let inked = pixmap
            .data()
            .chunks_exact(4)
            .filter(|px| px[3] != 0)
            .count();
        assert!(inked > 0, "blank render for {label} -> {latex}");
    }

    #[test]
    fn formula_digits_match_input_digit_ink_height() {
        let mut renderer = FormulaRenderer::new();
        let input_pt = 12.0_f32;
        let em = em_size_for_input_font(input_pt);
        let svg = renderer.latex_to_svg("2", Color32::BLACK, em).unwrap();
        let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
        let digit_h_logical_pt = tree.size().height() * (72.0 / 96.0);
        let expected_input_digit_h = input_pt * INPUT_DIGIT_HEIGHT_RATIO;
        assert!(
            (digit_h_logical_pt - expected_input_digit_h).abs() < 0.05,
            "digit_h={digit_h_logical_pt}, expected={expected_input_digit_h}, em={em}"
        );
    }

    #[test]
    fn svg_logical_size_matches_requested_point_size() {
        let mut renderer = FormulaRenderer::new();
        let height_for = |renderer: &mut FormulaRenderer, pt: f32| {
            let svg = renderer.latex_to_svg("x", Color32::BLACK, pt).unwrap();
            let tree =
                resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).unwrap();
            tree.size().height() * (72.0 / 96.0)
        };
        let h12 = height_for(&mut renderer, 12.0);
        let h24 = height_for(&mut renderer, 24.0);
        let h125 = height_for(&mut renderer, 12.5);
        // A single lowercase `x` is x-height tall (< 1 em), and must not carry
        // the usvg pt->px 4/3 inflation once converted back to logical points.
        assert!(h12 > 3.0 && h12 < 12.0, "unexpected 12pt x-height: {h12}");
        assert!((h24 - 2.0 * h12).abs() < 0.01, "h12={h12}, h24={h24}");
        assert!(h125 > h12 && h125 < h24, "fractional pt failed: {h125}");
    }

    #[test]
    fn maple_session_outputs_render_to_svg() {
        let mut renderer = FormulaRenderer::new();
        let session = Session::new();
        let inputs = [
            "2+3*4",
            "1/3 + 1/6",
            "Digits := 20",
            "sqrt(2) + 1/3",
            "a := 5",
            "a^2 + 2*a + 1",
            "x^2 + 2*x + 1",
            "(x+y)^2",
            "expand((x+1)^3)",
            "factor(x^2 - 1)",
            "diff(x*sin(x), x)",
            "int(x^2, x)",
            "int(x^2, x=0..1)",
            "limit(sin(x)/x, x=0)",
            "sum(k, k=1..n)",
            "sqrt(2) + sqrt(3)",
            "sin(pi/6)",
            "abs(x) + floor(y) + ceil(z)",
            "binomial(n, 2)",
            "solve(x^2 - 4 = 0, x)",
            "1.2345e-7 + 0.0",
            "my_var + alpha_1",
            "5 mod 3",
            "x <> 0",
        ];
        let mut s = session;
        for src in inputs {
            let (returned, result) = eval_rich_on_big_stack(s, format!("{src};"));
            s = returned;
            let lines = result.unwrap_or_else(|err| panic!("{src}: {err}"));
            assert!(!lines.is_empty(), "no output for {src}");
            for line in &lines {
                assert!(!line.latex.is_empty(), "empty latex for {src}");
                assert_renders_to_pixels(&mut renderer, src, &line.latex);
            }
        }
    }

    #[test]
    fn latex_constructs_supported_by_renderer() {
        let mut renderer = FormulaRenderer::new();
        let samples = [
            r"\frac{-b \pm \sqrt{b^2-4ac}}{2a}",
            r"\sum_{k=1}^{n} k = \frac{n(n+1)}{2}",
            r"\prod_{i=1}^{m} x_i",
            r"\int_{0}^{1} x^2 \, dx",
            r"\lim_{x \to 0} \frac{\sin(x)}{x}",
            r"\frac{d}{dx} \left( x\sin(x) \right)",
            r"\binom{n}{2}",
            r"a \operatorname{mod} b",
            r"\left\lfloor x \right\rfloor + \left\lceil y \right\rceil",
            r"\left| x \right| + \left\{ a, b \right\}",
            r"\operatorname{erf}(x) + \operatorname{sign}(x)",
            r"\log_{10}\left(100\right) + \Gamma(x) + \pi + \infty",
            r"x \land y \lor \lnot z",
            r"x \le y \quad y \ge z \quad a \ne b",
            r"\mathrm{Digits}:=20",
            r"\mathrm{my\_var}",
            r"\text{Error: division by zero}",
            r"1.23 \times 10^{-4}",
        ];
        for latex in samples {
            assert_renders_to_pixels(&mut renderer, latex, latex);
        }
    }
}
