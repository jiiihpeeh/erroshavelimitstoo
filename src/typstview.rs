//! Optional Typst-native preview backend.
//!
//! Typst lays out the math, emits SVG, and the SVG is converted into the same
//! kind of egui triangle meshes that the LaTeX preview uses.  Text is already
//! outlined by Typst, so no browser or SVG rasterization is involved.

use std::collections::HashMap;

use eframe::egui;
use egui::{Color32, Pos2, Response, Sense, Shape, Ui, Vec2};
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, StrokeOptions, StrokeTessellator, VertexBuffers,
};
use tiny_skia_path::{Path as SkPath, Transform};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use crate::export;

struct MathWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    source: Source,
}

impl MathWorld {
    fn new(engine: &TypstEngine, source: Source) -> Self {
        Self {
            library: LazyHash::new(engine.library.clone()),
            book: LazyHash::new(engine.book.clone()),
            fonts: engine.fonts.clone(),
            source,
        }
    }
}

impl World for MathWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound("preview".into()))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.source(id)
            .map(|source| Bytes::from_string(source.text().to_owned()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

struct TypstEngine {
    library: Library,
    book: FontBook,
    fonts: Vec<Font>,
}

impl TypstEngine {
    fn new() -> Result<Self, String> {
        // Reuse the STIX face already embedded for the LaTeX preview.  This
        // avoids shipping a second multi-megabyte font collection (Typst's
        // default New Computer Modern/Libertinus set is ~9 MB) and keeps the
        // two preview backends visually close.
        let fonts: Vec<Font> = Font::iter(Bytes::new(latex_rust::STIX_TWO_MATH_OTF)).collect();
        if fonts.is_empty() {
            return Err("could not load the STIX math font".to_string());
        }
        let book = FontBook::from_fonts(&fonts);
        Ok(Self {
            library: Library::default(),
            book,
            fonts,
        })
    }

    fn source(&self, math: &str, size: u32, display: bool) -> Source {
        let block = if display {
            "#set math.equation(block: true)\n"
        } else {
            ""
        };
        Source::detached(format!(
            "#set page(width: auto, height: auto, margin: 0pt)\n\
             #set text(font: \"STIX Two Math\", size: {size}pt)\n\
             #show math.equation: set text(font: \"STIX Two Math\")\n\
             {block}$ {math} $"
        ))
    }

    fn svg(&self, math: &str, size: u32, display: bool) -> Result<String, String> {
        let source = self.source(math, size, display);
        let world = MathWorld::new(self, source);
        let warned = typst::compile::<PagedDocument>(&world);
        let document = warned.output.map_err(|errors| {
            let messages: Vec<String> = errors
                .iter()
                .map(|diagnostic| diagnostic.message.to_string())
                .collect();
            if messages.is_empty() {
                "Typst compilation failed".to_string()
            } else {
                messages.join("; ")
            }
        })?;
        let page = document
            .pages()
            .first()
            .ok_or_else(|| "Typst produced no pages".to_string())?;
        Ok(typst_svg::svg(page, &typst_svg::SvgOptions::default()))
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    source: String,
    color: [u8; 4],
}

struct CacheEntry {
    shapes: Vec<Shape>,
    size: Vec2,
    error: Option<String>,
}

pub struct TypstMathView {
    engine: Result<TypstEngine, String>,
    cache: HashMap<CacheKey, CacheEntry>,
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
            engine: TypstEngine::new(),
            cache: HashMap::new(),
            conversions: HashMap::new(),
        }
    }

    pub fn available(&self) -> bool {
        self.engine.is_ok()
    }

    pub fn unavailable_reason(&self) -> Option<&str> {
        self.engine.as_ref().err().map(String::as_str)
    }

    pub fn clear(&mut self) {
        self.cache.clear();
        self.conversions.clear();
    }

    fn typst_math(&mut self, latex: &str) -> Result<String, String> {
        self.conversions
            .entry(latex.to_string())
            .or_insert_with(|| export::latex_to_typst(latex))
            .clone()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        latex: &str,
        size: u32,
        display: bool,
    ) -> Result<Response, String> {
        let math = self.typst_math(latex)?;
        let engine = self.engine.as_ref().map_err(Clone::clone)?;
        let source = engine.source(&math, size, display);
        let color = ui.visuals().text_color();
        let key = CacheKey {
            source: source.text().to_owned(),
            color: [color.r(), color.g(), color.b(), color.a()],
        };
        if !self.cache.contains_key(&key) {
            let entry = match self.engine.as_ref() {
                Ok(engine) => match engine.svg(&math, size, display) {
                    Ok(svg) => match svg_to_shapes(&svg, color, 0.75) {
                        Ok((shapes, size)) => CacheEntry {
                            shapes,
                            size,
                            error: None,
                        },
                        Err(error) => CacheEntry {
                            shapes: Vec::new(),
                            size: Vec2::ZERO,
                            error: Some(error),
                        },
                    },
                    Err(error) => CacheEntry {
                        shapes: Vec::new(),
                        size: Vec2::ZERO,
                        error: Some(error),
                    },
                },
                Err(error) => CacheEntry {
                    shapes: Vec::new(),
                    size: Vec2::ZERO,
                    error: Some(error.clone()),
                },
            };
            self.cache.insert(key.clone(), entry);
        }

        let entry = self.cache.get(&key).expect("entry just inserted");
        if let Some(error) = &entry.error {
            return Err(error.clone());
        }
        let (shapes, natural) = (entry.shapes.clone(), entry.size);
        let max_width = ui.available_width().max(32.0);
        let fit = if natural.x > max_width && natural.x > 0.0 {
            max_width / natural.x
        } else {
            1.0
        };
        let shown_size = Vec2::new(natural.x * fit, natural.y * fit);
        let (rect, response) = ui.allocate_exact_size(shown_size, Sense::hover());
        let origin = Pos2::new(rect.center().x - shown_size.x / 2.0, rect.min.y);
        for mut shape in shapes {
            if fit != 1.0 {
                shape.transform(egui::emath::TSTransform::new(Vec2::ZERO, fit));
            }
            shape.translate(origin.to_vec2());
            ui.painter().add(shape);
        }
        Ok(response)
    }

    pub fn show_inline(&mut self, ui: &mut Ui, latex: &str, size: u32) -> Result<Response, String> {
        self.show(ui, latex, size, false)
    }

    pub fn svg(&mut self, latex: &str, size: u32, display: bool) -> Result<String, String> {
        let math = self.typst_math(latex)?;
        let engine = self.engine.as_ref().map_err(Clone::clone)?;
        engine.svg(&math, size, display)
    }
}

fn svg_to_shapes(svg: &str, color: Color32, scale: f32) -> Result<(Vec<Shape>, Vec2), String> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())
        .map_err(|error| format!("could not parse Typst SVG: {error}"))?;
    let page = Vec2::new(tree.size().width() * scale, tree.size().height() * scale);
    let mut mesh = MeshBuilder::new(color);
    for node in tree.root().children() {
        walk(node, 1.0, page, scale, &mut mesh);
    }
    mesh.finish()
}

fn walk(node: &usvg::Node, opacity: f32, page: Vec2, scale: f32, mesh: &mut MeshBuilder) {
    match node {
        usvg::Node::Group(group) => {
            let opacity = opacity * group.opacity().get();
            for child in group.children() {
                walk(child, opacity, page, scale, mesh);
            }
        }
        usvg::Node::Path(path) => {
            if !path.is_visible() {
                return;
            }
            let transform = path.abs_transform();
            let Some(data) = path.data().clone().transform(scaled(transform, scale)) else {
                return;
            };
            let bounds = data.bounds();
            let fill = path.fill();
            let stroke = path.stroke();
            if fill.is_some()
                && stroke.is_none()
                && bounds.width() >= page.x * 0.995
                && bounds.height() >= page.y * 0.995
            {
                // Typst's page background rectangle.
                return;
            }
            if let Some(fill) = fill {
                let alpha = fill.opacity().get() * opacity;
                let fill_color = with_alpha(mesh.color, alpha);
                let rule = match fill.rule() {
                    usvg::FillRule::NonZero => lyon_tessellation::FillRule::NonZero,
                    usvg::FillRule::EvenOdd => lyon_tessellation::FillRule::EvenOdd,
                };
                mesh.fill(&data, rule, fill_color);
            }
            if let Some(stroke) = stroke {
                let sx = (transform.sx * transform.sx + transform.ky * transform.ky).sqrt();
                let sy = (transform.kx * transform.kx + transform.sy * transform.sy).sqrt();
                let width = stroke.width().get() * scale * (sx + sy) * 0.5;
                let alpha = stroke.opacity().get() * opacity;
                mesh.stroke(
                    &data,
                    width,
                    with_alpha(mesh.color, alpha),
                    stroke.linecap(),
                    stroke.linejoin(),
                    stroke.miterlimit().get(),
                );
            }
        }
        usvg::Node::Text(_) | usvg::Node::Image(_) => {}
    }
}

fn scaled(transform: Transform, scale: f32) -> Transform {
    Transform {
        sx: transform.sx * scale,
        ky: transform.ky * scale,
        kx: transform.kx * scale,
        sy: transform.sy * scale,
        tx: transform.tx * scale,
        ty: transform.ty * scale,
    }
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    let a = (color.a() as f32 * alpha.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

struct MeshBuilder {
    color: Color32,
    vertices: Vec<egui::epaint::Vertex>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn new(color: Color32) -> Self {
        Self {
            color,
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    fn fill(&mut self, path: &SkPath, rule: lyon_tessellation::FillRule, color: Color32) {
        let Some(path) = to_lyon(path) else {
            return;
        };
        let mut buffers = VertexBuffers::<Pos2, u32>::new();
        let mut tessellator = FillTessellator::new();
        let options = FillOptions::default().with_fill_rule(rule);
        let built = tessellator.tessellate_path(
            &path,
            &options,
            &mut BuffersBuilder::new(&mut buffers, |vertex: lyon_tessellation::FillVertex| {
                Pos2::new(vertex.position().x, vertex.position().y)
            }),
        );
        if built.is_ok() {
            self.append(buffers, color);
        }
    }

    fn stroke(
        &mut self,
        path: &SkPath,
        width: f32,
        color: Color32,
        cap: usvg::LineCap,
        join: usvg::LineJoin,
        miter: f32,
    ) {
        let Some(path) = to_lyon(path) else {
            return;
        };
        let mut buffers = VertexBuffers::<Pos2, u32>::new();
        let mut tessellator = StrokeTessellator::new();
        let cap = match cap {
            usvg::LineCap::Butt => lyon_tessellation::LineCap::Butt,
            usvg::LineCap::Round => lyon_tessellation::LineCap::Round,
            usvg::LineCap::Square => lyon_tessellation::LineCap::Square,
        };
        let join = match join {
            usvg::LineJoin::Miter => lyon_tessellation::LineJoin::Miter,
            usvg::LineJoin::MiterClip => lyon_tessellation::LineJoin::MiterClip,
            usvg::LineJoin::Round => lyon_tessellation::LineJoin::Round,
            usvg::LineJoin::Bevel => lyon_tessellation::LineJoin::Bevel,
        };
        let options = StrokeOptions::default()
            .with_line_width(width.max(0.1))
            .with_line_cap(cap)
            .with_line_join(join)
            .with_miter_limit(miter.max(1.0));
        let built = tessellator.tessellate_path(
            &path,
            &options,
            &mut BuffersBuilder::new(&mut buffers, |vertex: lyon_tessellation::StrokeVertex| {
                Pos2::new(vertex.position().x, vertex.position().y)
            }),
        );
        if built.is_ok() {
            self.append(buffers, color);
        }
    }

    fn append(&mut self, buffers: VertexBuffers<Pos2, u32>, color: Color32) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(
            buffers
                .vertices
                .into_iter()
                .map(|pos| egui::epaint::Vertex {
                    pos,
                    uv: egui::epaint::WHITE_UV,
                    color,
                }),
        );
        self.indices
            .extend(buffers.indices.into_iter().map(|index| index + base));
    }

    fn finish(mut self) -> Result<(Vec<Shape>, Vec2), String> {
        if self.vertices.is_empty() || self.indices.is_empty() {
            return Err("Typst preview produced no geometry".to_string());
        }
        let mut min = Pos2::new(f32::INFINITY, f32::INFINITY);
        let mut max = Pos2::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        for vertex in &self.vertices {
            min.x = min.x.min(vertex.pos.x);
            min.y = min.y.min(vertex.pos.y);
            max.x = max.x.max(vertex.pos.x);
            max.y = max.y.max(vertex.pos.y);
        }
        let padding = 2.0;
        let offset = Vec2::new(-min.x + padding, -min.y + padding);
        for vertex in &mut self.vertices {
            vertex.pos += offset;
        }
        let size = Vec2::new(max.x - min.x + padding * 2.0, max.y - min.y + padding * 2.0);
        let mesh = egui::Mesh {
            indices: self.indices,
            vertices: self.vertices,
            texture_id: egui::TextureId::default(),
        };
        Ok((vec![Shape::mesh(mesh)], size))
    }
}

fn to_lyon(path: &SkPath) -> Option<lyon_tessellation::path::Path> {
    let mut builder = lyon_tessellation::path::Path::builder();
    let mut open = false;
    for segment in path.segments() {
        match segment {
            tiny_skia_path::PathSegment::MoveTo(point) => {
                if open {
                    builder.end(false);
                }
                builder.begin(lyon_tessellation::math::point(point.x, point.y));
                open = true;
            }
            tiny_skia_path::PathSegment::LineTo(point) => {
                if open {
                    builder.line_to(lyon_tessellation::math::point(point.x, point.y));
                }
            }
            tiny_skia_path::PathSegment::QuadTo(control, point) => {
                if open {
                    builder.quadratic_bezier_to(
                        lyon_tessellation::math::point(control.x, control.y),
                        lyon_tessellation::math::point(point.x, point.y),
                    );
                }
            }
            tiny_skia_path::PathSegment::CubicTo(a, b, point) => {
                if open {
                    builder.cubic_bezier_to(
                        lyon_tessellation::math::point(a.x, a.y),
                        lyon_tessellation::math::point(b.x, b.y),
                        lyon_tessellation::math::point(point.x, point.y),
                    );
                }
            }
            tiny_skia_path::PathSegment::Close => {
                if open {
                    builder.end(true);
                    open = false;
                }
            }
        }
    }
    if open {
        builder.end(false);
    }
    Some(builder.build())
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
                let svg = view
                    .svg(&formula, 24, true)
                    .unwrap_or_else(|e| panic!("{input}: {e}\n{formula}"));
                let (shapes, size) = svg_to_shapes(&svg, Color32::WHITE, 0.75)
                    .unwrap_or_else(|e| panic!("{input}: {e}\n{formula}"));
                assert!(!shapes.is_empty());
                assert!(size.x > 0.0 && size.y > 0.0);
            }
        }
    }
}
