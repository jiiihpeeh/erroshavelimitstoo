//! Preview backend selection.
//!
//! Typst is the default renderer when the `typst-preview` feature is compiled
//! in (it is part of the default features). The mature `latex-rust` renderer
//! remains available as an explicit choice and as the per-item fallback. Build
//! with `--no-default-features` for a LaTeX-only binary.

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
        Self {
            latex: MathView::new(),
            #[cfg(feature = "typst-preview")]
            // Create the Typst engine lazily: on wasm it costs startup time and
            // ~8 MB of linear memory even before the first render.
            typst: None,
            backend: if cfg!(feature = "typst-preview") {
                PreviewBackend::Typst
            } else {
                PreviewBackend::Latex
            },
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
            // `None` means the compiled-in backend has not been initialized
            // yet, so it is still available on demand.
            self.typst.as_ref().is_none_or(TypstMathView::available)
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
            let typst = self.typst.get_or_insert_with(TypstMathView::new);
            match typst.show(ui, latex, size, display) {
                Ok(response) => {
                    self.last_error = None;
                    return response;
                }
                Err(error) => self.last_error = Some(error),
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
            let typst = self.typst.get_or_insert_with(TypstMathView::new);
            if let Ok(svg) = typst.svg(latex, size, display) {
                return Ok(svg);
            }
        }
        self.latex.svg(latex, size, display)
    }
}
