//! Typst preview and export backend.
//!
//! Typst lays out the formula and `typst-equations-egui` turns it into vector
//! egui meshes. If rendering fails, the error is reported in the UI and in the
//! input row; there is no raster or LaTeX fallback.

use eframe::egui;
use egui::{Color32, Response, RichText, Ui};

use crate::typstview::TypstMathView;

pub struct Preview {
    typst: Option<TypstMathView>,
    last_error: Option<String>,
}

impl Default for Preview {
    fn default() -> Self {
        Self::new()
    }
}

impl Preview {
    pub fn new() -> Self {
        Self {
            // Create the Typst engine lazily: on wasm it costs startup time and
            // ~8 MB of linear memory even before the first render.
            typst: None,
            last_error: None,
        }
    }

    pub fn clear(&mut self) {
        if let Some(typst) = &mut self.typst {
            typst.clear();
        }
        self.last_error = None;
    }

    pub fn error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn show(&mut self, ui: &mut Ui, latex: &str, size: u32, display: bool) -> Response {
        self.show_with_max_width(ui, latex, size, display, None)
    }

    pub fn show_with_max_width(
        &mut self,
        ui: &mut Ui,
        latex: &str,
        size: u32,
        display: bool,
        max_width: Option<f32>,
    ) -> Response {
        let typst = self.typst.get_or_insert_with(TypstMathView::new);
        match typst.show_with_max_width(ui, latex, size, display, max_width) {
            Ok(response) => {
                self.last_error = None;
                response
            }
            Err(error) => {
                self.last_error = Some(error.clone());
                ui.label(
                    RichText::new(format!("math render error: {error}"))
                        .monospace()
                        .small()
                        .color(Color32::from_rgb(190, 60, 60)),
                )
            }
        }
    }

    pub fn show_inline(&mut self, ui: &mut Ui, latex: &str, size: u32) -> Response {
        self.show(ui, latex, size, false)
    }

    pub fn png(&mut self, latex: &str, size: u32, display: bool) -> Result<Vec<u8>, String> {
        self.typst
            .get_or_insert_with(TypstMathView::new)
            .png(latex, size, display)
    }

    pub fn svg(&mut self, latex: &str, size: u32, display: bool) -> Result<String, String> {
        self.typst
            .get_or_insert_with(TypstMathView::new)
            .svg(latex, size, display)
    }
}
