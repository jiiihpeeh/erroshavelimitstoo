//! Optional Typst-native preview backend.
//!
//! This is a thin adapter around the [`typst_equations_egui`] crate. Typst
//! lays out the math and the crate converts the result into vector egui
//! meshes, so no browser, SVG rasterization or external Typst binary is
//! involved in the preview.

use std::collections::HashMap;

use eframe::egui;
use egui::{Response, Ui};
use typst_equations_egui::{RenderOptions, RenderedMath, TypstRenderer};

use crate::export;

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
        let math = self.typst_math(latex)?;
        let renderer = self.renderer.as_mut().map_err(|error| error.clone())?;
        renderer
            .paint(ui, &math, &Self::options(size, display))
            .map_err(|error| error.to_string())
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

    /// Return the intermediate SVG when the backend supports it.
    ///
    /// The crate is built with its minimal equation backend here, which does
    /// not ship the SVG round-trip; callers should treat an error as "use the
    /// LaTeX SVG renderer instead".
    pub fn svg(&mut self, latex: &str, size: u32, display: bool) -> Result<String, String> {
        let math = self.typst_math(latex)?;
        let renderer = self.renderer.as_ref().map_err(Clone::clone)?;
        renderer
            .render_svg(&math, &Self::options(size, display))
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
}
