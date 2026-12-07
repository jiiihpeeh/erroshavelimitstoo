//! egui widget for native math rendering, backed by `latex-rust`.
//!
//! `latex-rust` lays the formula out with STIX Two Math and emits egui meshes:
//! no web view, no KaTeX, no browser, no JavaScript.

use std::collections::HashMap;

use eframe::egui;
use egui::{Color32, Pos2, Response, Sense, Ui, Vec2};
use latex_rust::{
    latex_to_png, latex_to_shapes, latex_to_svg, Color, Dim, EguiOptions, MathFont, PngBackground,
    PngOptions, SvgOptions,
};

#[derive(Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    latex: String,
    size: u32,
    display: bool,
    color: [u8; 4],
}

struct CacheEntry {
    shapes: Vec<egui::Shape>,
    size: Vec2,
    error: Option<String>,
}

pub struct MathView {
    font: Option<MathFont>,
    font_error: Option<String>,
    cache: HashMap<CacheKey, CacheEntry>,
}

impl Default for MathView {
    fn default() -> Self {
        Self::new()
    }
}

impl MathView {
    pub fn new() -> Self {
        match MathFont::stix_two_math() {
            Ok(font) => Self {
                font: Some(font),
                font_error: None,
                cache: HashMap::new(),
            },
            Err(error) => Self {
                font: None,
                font_error: Some(format!("could not load the STIX math font: {error}")),
                cache: HashMap::new(),
            },
        }
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    fn font(&self) -> Result<&MathFont, String> {
        self.font.as_ref().ok_or_else(|| {
            self.font_error
                .clone()
                .unwrap_or_else(|| "math font unavailable".to_string())
        })
    }

    /// Draw display math, shrinking it a little when the formula would not fit.
    pub fn show(&mut self, ui: &mut Ui, latex: &str, base_size: u32, display: bool) -> Response {
        let max_width = ui.available_width().max(32.0);
        let mut size = base_size.max(10);
        loop {
            let entry = self.entry(ui, latex, size, display);
            if entry.error.is_some() || entry.size.x <= max_width || size <= 10 {
                break;
            }
            size = size.saturating_sub(2);
        }

        let (shapes, natural, error) = {
            let entry = self.entry(ui, latex, size, display);
            (entry.shapes.clone(), entry.size, entry.error.clone())
        };
        if let Some(error) = error {
            return ui.label(
                egui::RichText::new(format!("math render error: {error}\n{latex}"))
                    .monospace()
                    .small()
                    .color(Color32::from_rgb(190, 60, 60)),
            );
        }

        let allocated_width = natural.x.min(max_width).max(1.0);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(allocated_width, natural.y), Sense::hover());
        let origin = Pos2::new(
            if natural.x <= max_width {
                rect.center().x - natural.x / 2.0
            } else {
                rect.min.x
            },
            rect.min.y,
        );
        for mut shape in shapes {
            shape.translate(origin.to_vec2());
            ui.painter().add(shape);
        }
        response
    }

    /// Draw inline math at a fixed size.
    pub fn show_inline(&mut self, ui: &mut Ui, latex: &str, size: u32) -> Response {
        self.show(ui, latex, size, false)
    }

    /// Build the shapes for a formula, cached by size/colour/pixel ratio.
    fn entry(&mut self, ui: &Ui, latex: &str, size: u32, display: bool) -> &CacheEntry {
        let color = ui.visuals().text_color();
        let key = CacheKey {
            latex: latex.to_string(),
            size,
            display,
            color: [color.r(), color.g(), color.b(), color.a()],
        };
        if !self.cache.contains_key(&key) {
            // Coordinates returned by `latex_to_shapes` are in egui points
            // when ppp == 1.0.  egui itself rasterizes those vector meshes at
            // the display's actual pixel ratio, so passing the window DPI here
            // would double-scale the equation on HiDPI screens.
            let entry = self.compute(latex, size, color, display, 1.0);
            self.cache.insert(key.clone(), entry);
        }
        self.cache.get(&key).expect("cache entry was just inserted")
    }

    fn compute(
        &self,
        latex: &str,
        size: u32,
        color: Color32,
        display: bool,
        ppp: f32,
    ) -> CacheEntry {
        let Some(font) = &self.font else {
            return CacheEntry {
                shapes: Vec::new(),
                size: Vec2::ZERO,
                error: self.font_error.clone(),
            };
        };
        let mut options = EguiOptions::new();
        options.font_size_pt = Dim::from_i64(size as i64);
        options.color = Color::rgb(color.r(), color.g(), color.b());
        options.display = display;
        match latex_to_shapes(latex, font, &options, Pos2::ZERO, ppp) {
            Ok((shapes, rect)) => CacheEntry {
                shapes,
                size: Vec2::new(rect.width(), rect.height()),
                error: None,
            },
            Err(error) => CacheEntry {
                shapes: Vec::new(),
                size: Vec2::ZERO,
                error: Some(error.to_string()),
            },
        }
    }

    pub fn png(&self, latex: &str, size: u32, display: bool) -> Result<Vec<u8>, String> {
        let font = self.font()?;
        let mut options = PngOptions::new();
        options.font_size_pt = Dim::from_i64(size.max(6) as i64);
        options.dpi = Dim::from_i64(300);
        options.display = display;
        options.background = PngBackground::White;
        latex_to_png(latex, font, &options).map_err(|e| e.to_string())
    }

    pub fn svg(&self, latex: &str, size: u32, display: bool) -> Result<String, String> {
        let font = self.font()?;
        let mut options = SvgOptions::new();
        options.font_size_pt = Dim::from_i64(size.max(6) as i64);
        options.color = Color::rgb(0, 0, 0);
        options.display = display;
        latex_to_svg(latex, font, &options).map_err(|e| e.to_string())
    }
}
