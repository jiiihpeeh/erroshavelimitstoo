//! Typst-native preview and export backend.
//!
//! This is a thin adapter around the [`typst_equations_egui`] crate. Typst
//! lays out the math and the crate converts the result into vector egui
//! meshes, so no browser, SVG rasterization or external Typst binary is
//! involved in the preview. SVG and PNG exports come from the same vector
//! scene; the crate rasterizes PNG at 300 dpi.

use std::collections::HashMap;

use eframe::egui;
use egui::{Color32, Response, Ui};
use typst_equations_egui::{PngOptions, RenderOptions, RenderedMath, TypstRenderer};

use crate::export;

/// PNG export resolution.
const PNG_DPI: f32 = 300.0;
/// egui points are 1/72 inch.
const POINTS_PER_INCH: f32 = 72.0;

pub struct TypstMathView {
    renderer: Result<TypstRenderer, String>,
    conversions: HashMap<String, Result<String, String>>,
}

impl Default for TypstMathView {
    fn default() -> Self {
        Self::new()
    }
}

impl TypstMathView {
    pub fn new() -> Self {
        Self {
            renderer: TypstRenderer::with_stix().map_err(|error| error.to_string()),
            conversions: HashMap::new(),
        }
    }

    pub fn available(&self) -> bool {
        self.renderer.is_ok()
    }

    pub fn unavailable_reason(&self) -> Option<&str> {
        self.renderer.as_ref().err().map(String::as_str)
    }

    pub fn clear(&mut self) {
        if let Ok(renderer) = &mut self.renderer {
            renderer.clear_cache();
        }
        self.conversions.clear();
        // Also release Typst's process-wide memoization entries. The compiled
        // scene cache is gone, so keeping these only retains memory across
        // equations and theme changes.
        comemo::evict(0);
    }

    fn typst_math(&mut self, latex: &str) -> Result<String, String> {
        self.conversions
            .entry(latex.to_string())
            .or_insert_with(|| export::latex_to_typst(latex))
            .clone()
    }

    fn options(size: u32, display: bool) -> RenderOptions {
        RenderOptions {
            size_pt: size as f32,
            display,
            ..RenderOptions::default()
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        latex: &str,
        size: u32,
        display: bool,
    ) -> Result<Response, String> {
        self.show_with_max_width(ui, latex, size, display, None)
    }

    pub fn show_with_max_width(
        &mut self,
        ui: &mut Ui,
        latex: &str,
        size: u32,
        display: bool,
        max_width: Option<f32>,
    ) -> Result<Response, String> {
        let math = self.typst_math(latex)?;
        let renderer = self.renderer.as_mut().map_err(|error| error.clone())?;
        let Some(max_width) = max_width.filter(|w| w.is_finite() && *w > 0.0) else {
            return renderer
                .paint(ui, &math, &Self::options(size, display))
                .map_err(|error| error.to_string());
        };

        // Lay out at the natural size and fit the actual painted bounds.  The
        // renderer's own max_width uses its scene size, which can understate
        // the ink extent of fraction-heavy formulas and let them overflow the
        // layout (and feed back into the width on the next frame).
        let mut options = Self::options(size, display);
        options.color = Some(ui.visuals().text_color());
        let rendered = renderer
            .render(&math, &options)
            .map_err(|error| error.to_string())?;
        let bounds = rendered
            .shapes
            .iter()
            .fold(egui::Rect::NOTHING, |rect, shape| {
                rect.union(shape.visual_bounding_rect())
            });
        if !bounds.is_finite() || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return renderer
                .paint(ui, &math, &Self::options(size, display))
                .map_err(|error| error.to_string());
        }

        let padding = 2.0;
        let usable = (max_width - padding * 2.0).max(1.0);
        let factor = if bounds.width() > usable {
            usable / bounds.width()
        } else {
            1.0
        };
        let size = bounds.size() * factor + egui::Vec2::splat(padding * 2.0);
        let mut shapes = rendered.shapes;
        for shape in &mut shapes {
            if factor < 1.0 {
                shape.transform(egui::emath::TSTransform::new(egui::Vec2::ZERO, factor));
            }
            shape.translate(-bounds.min.to_vec2() * factor + egui::Vec2::splat(padding));
        }
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        for mut shape in shapes {
            shape.translate(rect.min.to_vec2());
            ui.painter().add(shape);
        }
        Ok(response)
    }

    pub fn show_inline(&mut self, ui: &mut Ui, latex: &str, size: u32) -> Result<Response, String> {
        self.show(ui, latex, size, false)
    }

    /// Render to geometry without painting. This is mainly useful for tests
    /// and for consumers that want to place the shapes themselves.
    pub fn render(
        &mut self,
        latex: &str,
        size: u32,
        display: bool,
    ) -> Result<RenderedMath, String> {
        let math = self.typst_math(latex)?;
        let renderer = self.renderer.as_mut().map_err(|error| error.clone())?;
        renderer
            .render(&math, &Self::options(size, display))
            .map_err(|error| error.to_string())
    }

    /// Return the Typst-generated SVG for a formula.
    pub fn svg(&mut self, latex: &str, size: u32, display: bool) -> Result<String, String> {
        let math = self.typst_math(latex)?;
        let renderer = self.renderer.as_ref().map_err(Clone::clone)?;
        renderer
            .render_svg(&math, &Self::options(size, display))
            .map_err(|error| error.to_string())
    }

    /// Render a formula to a white-background PNG at 300 dpi.
    pub fn png(&mut self, latex: &str, size: u32, display: bool) -> Result<Vec<u8>, String> {
        let math = self.typst_math(latex)?;
        let renderer = self.renderer.as_ref().map_err(Clone::clone)?;
        let png = PngOptions {
            scale: PNG_DPI / POINTS_PER_INCH,
            background: Some(Color32::WHITE),
        };
        renderer
            .render_png(&math, &Self::options(size, display), &png)
            .map(|image| image.data)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::propagation::{parse, InputSyntax};

    #[test]
    fn renders_all_examples_as_vector_geometry() {
        let mut view = TypstMathView::new();
        assert!(view.available(), "{:?}", view.unavailable_reason());
        let cases = [
            ("rho=m_i/V_gamma", InputSyntax::Plain),
            ("y=x**2+l_mu", InputSyntax::Plain),
            ("E_rel=sqrt((m_0 *c**2)**2+(p*c)**2)", InputSyntax::Plain),
            ("nu=beta/(m_alpha -r)", InputSyntax::Plain),
            (
                "s=(sqrt(k_lambda) +exp(-p)+log(6))/(pi) + 8.09e32",
                InputSyntax::Plain,
            ),
            (r"\rho = \frac{m_i}{V_\gamma}", InputSyntax::Latex),
            (
                r"E_{\mathrm{rel}} = \sqrt{(m_0 c^2)^2 + (p c)^2}",
                InputSyntax::Latex,
            ),
            ("$ rho = m_i / V_gamma $", InputSyntax::Typst),
            (
                "$ E_\"rel\" = sqrt((m_0 c^2)^2 + (p c)^2) $",
                InputSyntax::Typst,
            ),
        ];
        for (input, syntax) in cases {
            let parsed = parse(input, syntax).unwrap_or_else(|e| panic!("{input}: {e}"));
            let prefix = parsed.error_prefix_latex();
            let formulas = [
                parsed.equation_latex.clone(),
                format!("{prefix}{}", parsed.error_basic_latex),
                format!("{prefix}{}", parsed.error_simplified_latex),
                format!("{prefix}{}", parsed.error_construction_latex),
            ];
            for formula in formulas {
                let rendered = view
                    .render(&formula, 24, true)
                    .unwrap_or_else(|e| panic!("{input}: {e}\n{formula}"));
                assert!(!rendered.shapes.is_empty());
                assert!(rendered.size.x > 0.0 && rendered.size.y > 0.0);
                assert!(rendered.baseline.is_finite());
            }
        }
    }

    #[test]
    fn exports_svg_and_png() {
        let parsed = parse("rho=m_i/V_gamma", InputSyntax::Plain).unwrap();
        let mut view = TypstMathView::new();
        let svg = view
            .svg(&parsed.error_basic_latex, 24, true)
            .expect("Typst SVG export");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("<path"));
        assert!(!svg.contains("<image"));

        let png = view
            .png(&parsed.error_basic_latex, 24, true)
            .expect("Typst PNG export");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}
