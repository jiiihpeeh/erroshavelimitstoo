# Plan: `typst-equations-egui` experimental renderer crate

Status: the crate is now published from Git as
[`typst-equations-egui`](https://github.com/jiiihpeeh/typst-equations-egui).
This application uses release `v0.4.2` unconditionally for preview, SVG and
PNG rendering; `src/typstview.rs` is a thin adapter over `TypstRenderer`. The
crate is still not published to crates.io. This document is kept as the original
design plan; the shipped API and pipeline are summarized in the crate README.

Working title: **`typst-equations-egui`**.

## 1. Purpose

Extract the Typst-native preview code from this application into a small,
publishable, experimental crate whose only job is:

```
Typst math source
      │
      ▼
Typst compiler → SVG → vector egui meshes
      │
      ▼
RenderedMath { shapes, size, baseline }
```

This is a rendering side project. It does not include the error-propagation
calculator, Symplex, input translation, exports or the desktop/web shell.

The crate should be useful to anyone who wants Typst-quality math in an egui
application without KaTeX, a web view or an external `typst` command.

## 2. Scope

### v0.1 — math-only renderer

- Input: a Typst **math expression** such as
  `rho = m_i / V_gamma` or
  `delta rho = sqrt((delta V_gamma^2 m_i^2)/V_gamma^4 + (delta m_i^2)/V_gamma^2)`.
- Wraps the expression in a Typst math block internally.
- Renders fills, strokes, glyph outlines, groups and transforms.
- Returns egui meshes and a measured size.
- Caches compiled expressions.
- Supports caller-supplied fonts.
- Native-only at first; wasm is an explicit later experiment.

### Non-goals for v0.1

- Full Typst documents, pages, page breaks, headers/footers.
- Package/network/file access.
- Matrices, tables, images and general document layout (math may still
  contain some of these once Typst supports them, but they are not promises).
- Clip paths, masks, filters, gradients and patterns beyond a documented
  fallback.
- Interactive editing, cursor mapping or text selection.
- Replacing the main application's `Preview` abstraction immediately.

## 3. Why a separate crate

- The current `src/typstview.rs` is tightly coupled to `Preview`, `Ui`, and
  the app's theme/caching assumptions.
- A crate forces a clean API and makes the size/performance trade-off explicit.
- Typst API churn can be isolated behind a small, versioned surface.
- It can be consumed by this app, by other egui apps, or by small demos.
- It can be published independently and tested against multiple egui versions.

## 4. Proposed API

```rust
pub struct TypstRenderer { /* engine, fonts, caches */ }

pub struct RenderOptions {
    pub size_pt: f32,        // em size in egui points
    pub display: bool,       // display vs inline math
    pub color: egui::Color32,
    pub max_width: Option<f32>,
}

pub struct RenderedMath {
    pub shapes: Vec<egui::Shape>,
    pub size: egui::Vec2,
    pub baseline: f32,
}

impl TypstRenderer {
    /// `fonts` are raw OpenType/TrueType bytes. The crate does not download
    /// or read system files.
    pub fn new(fonts: impl IntoIterator<Item = &'static [u8]>) -> Result<Self, Error>;

    /// Convenience constructor with a bundled STIX Two Math face.
    #[cfg(feature = "stix")]
    pub fn with_stix() -> Result<Self, Error>;

    pub fn render(&mut self, math: &str, options: &RenderOptions)
        -> Result<RenderedMath, Error>;

    /// Parse, compile and paint into an egui `Ui`.
    pub fn paint(&mut self, ui: &mut egui::Ui, math: &str, options: &RenderOptions)
        -> Result<egui::Response, Error>;

    /// Escape hatch for consumers that want the intermediate SVG.
    pub fn render_svg(&mut self, math: &str, options: &RenderOptions)
        -> Result<String, Error>;

    pub fn clear_cache(&mut self);
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Typst compilation failed: {0}")]
    Compile(String),
    #[error("SVG conversion failed: {0}")]
    Svg(String),
    #[error("No geometry was produced")]
    Empty,
    #[error("Font error: {0}")]
    Font(String),
    #[error("Unsupported SVG feature: {0}")]
    Unsupported(String),
}
```

Design choices:

- The crate takes **raw math source**, not LaTeX. Callers do their own
  LaTeX → Typst conversion if needed.
- The renderer owns its caches; it is `&mut self` because compilation and
  caching are stateful.
- `RenderedMath` is renderer-agnostic: shapes plus measurement.
- Color is an option, not part of the compiled scene, so theme changes should
  not require recompiling Typst.
- `paint` is convenience; `render` is the core.
- Error handling is explicit and non-panicking.

## 5. Rendering pipeline

```
math string
  → wrap in #set page(width: auto, height: auto, margin: 0pt)
  → #show math.equation: set text(font: caller font)
  → typst::compile::<PagedDocument>
  → first page
  → typst_svg::svg(page)
  → usvg::Tree::from_str
  → walk paths/groups
  → lyon fill/stroke tessellation
  → egui::Mesh
  → crop + translate to (0, 0)
```

Current implementation notes that should be carried over:

- Typst emits glyphs as SVG paths, not text. No font rasterization is needed
  after compilation.
- usvg applies transforms; use `abs_transform()` on each path.
- Skip the full-page background rectangle.
- Scale SVG coordinates by 0.75 because usvg works in 96-DPI pixels while Typst
  sizes are in points.
- Reuse one egui mesh for all glyphs where possible; vertex colors handle
  opacity.
- Apply a small padding around the measured geometry.
- Fit to `max_width` by scaling the resulting mesh; do not recompile.

## 6. Crate layout

```
typst-equations-egui/
  Cargo.toml
  README.md
  LICENSE-MIT
  LICENSE-APACHE
  src/
    lib.rs          public API, TypstRenderer, options, errors
    world.rs        read-only Typst World
    compile.rs      source wrapping + Typst compilation + SVG
    svg.rs          usvg → lyon → egui meshes
    cache.rs        source/render caches
    fonts.rs        font loading helpers (STIX feature)
  examples/
    basic.rs        eframe window with an input field and rendered math
    inline.rs       inline math in a text-like layout
  tests/
    corpus.rs       representative math expressions compile to geometry
    metrics.rs      size/baseline sanity
```

Features:

```toml
[features]
default = ["stix"]
stix = []
```

Do not enable wasm by default. Document the measured size:

- current full app + Typst wasm: ~15 MB optimized, ~4.7 MB Brotli
- a standalone renderer should be smaller because Symplex and the app shell
  are not included, but that must be measured.

## 7. Dependency plan

Pin to Typst's minor version because its internal APIs move:

```toml
typst = "0.15"
typst-layout = "0.15"
typst-svg = "0.15"
usvg = { version = "0.50", default-features = false }
lyon_tessellation = "1.0"
tiny-skia-path = "0.12"
egui = "0.36"
thiserror = "2"
```

- Use `usvg` without `text`, `system-fonts`, `writer` and `svgz` features.
- Do not depend on Typst's default asset collection; accept fonts from the
  caller. `stix` can bundle one 819 KB math face for convenience.
- Keep Typst macro/runtime crates pinned together.
- Avoid `latex-rust`, Symplex, serde and the app's export code entirely.

## 8. Security and robustness

- World exposes only a detached main source.
- `source`/`file` return only the generated source; no filesystem access.
- Font list is provided by the caller.
- No Typst packages, network or `#include`.
- Compile only the wrapped math expression by default.
- Add a source length/depth limit to avoid pathological input.
- Convert all renderer panics into errors (Typst can panic on malformed
  internals; use `catch_unwind` only where it is safe and documented).

## 9. Caching and performance

- Cache key: `(math_source, size_pt, display, font_set_id)`.
- Cache the **compiled scene** (after SVG parsing and tessellation) independent
  of color; recoloring is vertex color replacement.
- Optionally cache the Typst `PagedDocument`/SVG separately.
- LRU cap by item count and approximate bytes.
- Most formulas compile in ~15–30 ms in the current spike; a cache hit should
  be under 1 ms.
- Keep compilation synchronous in v0.1. Add an async/worker API later if the
  usage demands it.
- Do not scale `size_pt` by `pixels_per_point`; the geometry is in egui points.

## 10. Testing

- **Compile corpus:** fractions, roots, Greek letters, subscripts, superscripts,
  sums/integrals, accents, operators, multi-line alignment, `text(...)`,
  colors and unusual spacing.
- **Geometry tests:** non-empty mesh, finite vertices, size > 0, baseline
  within bounds.
- **Visual tests:** use `egui_kittest` or render meshes to an image and compare
  against `typst` CLI SVG output at the same size.
- **Cache tests:** same input → cache hit, different size/display → miss,
  color change → no recompile.
- **Fallback tests:** unsupported clip/gradient/image nodes return a documented
  error or are skipped without producing broken geometry.
- **Performance tests:** p50/p95 compile and cache-hit times.

## 11. Demo application

`examples/basic.rs`:

- eframe window with a text field.
- Live Typst math preview.
- Display/inline toggle, size slider, light/dark toggle.
- A “copy Typst” button is not necessary for the renderer demo.
- This doubles as the visual test harness.

A second example can render math into a normal egui layout with surrounding
text to prove the baseline/size behavior.

## 12. Delivery phases

### Phase 0 — extract, 1–2 days

- Create the crate in a separate repo or a workspace member.
- Move `world`, SVG conversion, mesh building and typing caching out of the app.
- Keep the app's `typstview.rs` as a thin adapter during the transition.
- Establish the API sketch above.

### Phase 1 — polish, 2–3 days

- Separate compilation cache from color/tessellation.
- Add fonts API and `stix` feature.
- Add examples and basic corpus tests.
- Add clipping/unsupported-node detection and clear errors.
- Document size, performance and limitations.

### Phase 2 — fidelity, 3–5 days

- Clip paths and group opacity if needed for real formulas.
- Gradient/pattern fallback or approximation.
- Better baseline/cropping controls.
- Support multi-line equations and `cases`.
- Optional frame-walk backend to bypass SVG if fidelity or speed demands it.

### Phase 3 — publish, 1–2 days

- README with screenshots and size table.
- CI on Linux/macOS/Windows (native).
- `cargo publish --dry-run`, docs.rs metadata.
- Version 0.1.0 with an explicit “experimental, Typst API may break” note.

### Phase 4 — optional wasm experiment

- Build for `wasm32-unknown-unknown`.
- Measure standalone size (expected smaller than the full app's current
  ~15 MB optimized / ~4.7 MB Brotli Typst build).
- Document memory/compile-time results in the browser.
- Do not block the native crate on wasm.

## 13. Acceptance criteria

- A consumer can render a Typst math expression into an egui `Ui` with a few
  lines of code.
- No filesystem, network, Typst package or system font access.
- No raster intermediate for the default vector path.
- Cache hit does not recompile.
- All corpus formulas produce finite, non-empty geometry.
- The crate does not depend on Symplex, `latex-rust` or the application shell.
- Size and render-time results are documented.

## 14. Risks

| Risk | Mitigation |
|---|---|
| Typst internals/API churn | Pin minor version; wrap behind one module; release often |
| usvg feature coupling | Pin `usvg`, keep `default-features = false` |
| Clip/gradient fidelity | Document unsupported nodes; add fallback later |
| Font licensing | Ship only STIX under its OFL; allow caller fonts |
| Compile time/UI stalls | Cache compiled scenes; synchronous first; worker later |
| Large wasm if enabled | Native-first; measure separately; lazy-load in consumers |
| Renderer panics on malformed input | Catch at API boundary where feasible; return `Error` |

## 15. Open questions

1. Should the crate expose only math, or also a `render_page` API for full
   Typst snippets?
2. Should the default be “bundle STIX” or “bring your own font”?
3. Is SVG → meshes sufficient long-term, or should the crate eventually walk
   Typst frames directly?
4. Should color be applied at tessellation time or as a cheap mesh recolor?
5. Separate repository from the start, or start as a workspace member and
   split once the API stabilizes?
6. Is wasm a first-class target or only an experiment?

## 16. Recommendation

Start as a **separate repository** named `typst-equations-egui`, copy the
current `typstview.rs` pipeline, and publish `0.1.0` as an explicitly
experimental math-only renderer. Keep this application on a pinned git revision
of the crate until the API settles. Treat wasm as a measurement exercise after
the native API and test corpus are stable. This application now uses `v0.4.2`
for all preview, SVG and PNG rendering.
