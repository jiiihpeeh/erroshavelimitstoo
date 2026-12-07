//! Preview backend selection.
//!
//! The default is the mature `latex-rust` renderer.  Enabling the optional
//! `typst-preview` feature adds a Typst-native renderer without changing the
//! symbolic pipeline.  Per-item failures fall back to LaTeX.

use eframe::egui;
use egui::{Response, Ui};

use crate::mathview::MathView;
#[cfg(feature = "typst-preview")]
use crate::typstview::TypstMathView;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewBackend {
    Latex,
    Typst,
}

pub struct Preview {
    latex: MathView,
    #[cfg(feature = "typst-preview")]
    typst: Option<TypstMathView>,
    backend: PreviewBackend,
    last_error: Option<String>,
}

impl Default for Preview {
    fn default() -> Self {
        Self::new()
    }
}

impl Preview {
    pub fn new() -> Self {
        #[cfg(feature = "typst-preview")]
        let typst = Some(TypstMathView::new());
        Self {
            latex: MathView::new(),
            #[cfg(feature = "typst-preview")]
            typst,
            backend: PreviewBackend::Latex,
            last_error: None,
        }
    }

    pub fn clear(&mut self) {
        self.latex.clear();
        #[cfg(feature = "typst-preview")]
        if let Some(typst) = &mut self.typst {
            typst.clear();
        }
        self.last_error = None;
    }

    pub fn backend(&self) -> PreviewBackend {
        self.backend
    }

    pub fn set_backend(&mut self, backend: PreviewBackend) {
        self.backend = backend;
        self.last_error = None;
    }

    pub fn typst_available(&self) -> bool {
        #[cfg(feature = "typst-preview")]
        {
            self.typst.as_ref().is_some_and(TypstMathView::available)
        }
        #[cfg(not(feature = "typst-preview"))]
        {
            false
        }
    }

    pub fn typst_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn show(&mut self, ui: &mut Ui, latex: &str, size: u32, display: bool) -> Response {
        #[cfg(feature = "typst-preview")]
        if self.backend == PreviewBackend::Typst {
            if let Some(typst) = &mut self.typst {
                match typst.show(ui, latex, size, display) {
                    Ok(response) => {
                        self.last_error = None;
                        return response;
                    }
                    Err(error) => self.last_error = Some(error),
                }
            } else {
                self.last_error = Some("Typst preview is not available".to_string());
            }
        }
        self.latex.show(ui, latex, size, display)
    }

    pub fn show_inline(&mut self, ui: &mut Ui, latex: &str, size: u32) -> Response {
        self.show(ui, latex, size, false)
    }

    pub fn png(&self, latex: &str, size: u32, display: bool) -> Result<Vec<u8>, String> {
        self.latex.png(latex, size, display)
    }

    pub fn svg(&mut self, latex: &str, size: u32, display: bool) -> Result<String, String> {
        #[cfg(feature = "typst-preview")]
        if self.backend == PreviewBackend::Typst {
            if let Some(typst) = &mut self.typst {
                if let Ok(svg) = typst.svg(latex, size, display) {
                    return Ok(svg);
                }
            }
        }
        self.latex.svg(latex, size, display)
    }
}
