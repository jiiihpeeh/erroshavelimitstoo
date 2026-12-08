# Plan: optional Typst-native preview renderer

Status: Typst is the default preview backend on native and wasm. It compiles
Typst math into egui triangle meshes and falls back to `latex-rust` for any
formula that fails. `latex-rust` remains selectable from the UI, and
LaTeX-only builds are available for size.

Run it with:

```sh
cargo run --release
./web/build.sh
```

For a LaTeX-only build:

```sh
cargo run --release --no-default-features
./web/build.sh --latex
```

The implementation is now a thin adapter over the separate
[`typst-equations-egui`](https://github.com/jiiihpeeh/typst-equations-egui)
crate (v0.2.1). That crate uses its **direct frame → egui mesh** backend
(option C in section 3): it compiles one equation, walks Typst's layout frames
and tessellates glyph outlines with lyon, with no SVG round-trip. The earlier
in-tree **SVG → usvg → lyon → egui mesh** prototype is preserved in the crate
as an opt-in `svg-backend` feature for parity tests and SVG export. A
`release-size` build of the crate's renderer-only CLI is below 10 MiB; the
application binary remains larger because it also contains the calculator and
egui shell. The crate bundles the STIX math face instead of Typst's ~9 MB New
Computer Modern font set. The default web bundle is ~19 MB wasm (~5.8 MB
Brotli); `./web/build.sh --latex` produces a ~12 MB (~3.6 MB Brotli) LaTeX-only
bundle. On wasm the renderer is created lazily on the first preview, so its
~8 MB of linear memory is not reserved until the app actually renders.

The sections below are the original design and delivery plan. They still
describe the goals and trade-offs, but recommendations such as "native-only"
are superseded by the status above.

## 1. Goal

Add a selectable **Typst-native preview** backend so that:

- Typst input can be previewed using Typst's real math layout engine.
- Generated equations (parsed equation, propagated uncertainty, parts,
  construction and result) can be rendered from their Typst source instead of
  round-tripping through LaTeX.
- The preview remains vector-crisp and matches the Typst document export.
- The existing `latex-rust` renderer remains the default and the guaranteed
  fallback.

Non-goals for the first iteration:

- Replacing SymPy-style `symplex` parsing or the symbolic pipeline.
- Making Typst the only renderer.
- Shipping the Typst compiler in the default web bundle.
- Supporting arbitrary Typst documents, packages, imports or code execution in
  the preview.

## 2. Current state

Today the pipeline is:

```
plain / Typst input
        │
        ▼
  preprocessing + translation
        │
        ▼
   symplex expression
        │
        ├── LaTeX strings (canonical display form)
        ├── Typst strings (export, tex2typst-rs)
        └── f64 evaluation
        │
        ▼
  MathView (latex-rust)
        │
        └── egui meshes from STIX outlines (vector)
```

Relevant code:

- `src/propagation.rs` — input translation, symbolic work, LaTeX output.
- `src/export.rs` — `latex_document`, `typst_document`,
  `latex_to_typst`.
- `src/mathview.rs` — `latex-rust` layout/tessellation, caching, PNG/SVG.
- `src/app.rs` — tabs, formula selection, export actions.
- `src/web.rs` and `web/` — WASM entry point and static web build.

The preview currently receives only a LaTeX string. A Typst preview needs either
the corresponding Typst source or a Typst printer for the internal expression
tree.

## 3. Options considered

### A. Keep LaTeX preview, add only Typst export

Already done. Cheapest, but does not render Typst natively.

### B. Typst-native preview, SVG-backed

Compile a Typst math snippet with the `typst` crate, export the first page with
`typst-svg`, rasterize the SVG into an egui texture at 2–3× device resolution,
and display that texture.

Pros: simplest integration, exact Typst layout, supports the full Typst math
surface. Cons: the on-screen result is rasterized at the current zoom/size; it
is not resolution-independent, and it conflicts with the project's existing
vector-preview requirement. Useful as a spike and as a temporary fallback while
the vector path is built.

### C. Typst-native preview, frame → egui vector meshes

Compile a Typst math snippet, take the first `Page`/`Frame`, walk
`FrameItem::Group`, `FrameItem::Text` and `FrameItem::Shape`, and emit egui
meshes. Glyph outlines come from the Typst font instance
(`FontInstance::ttf()`); paths and strokes come from Typst's `Shape`/`Curve`
types. This mirrors what `latex-rust` does today: vector outlines tessellated
into egui meshes, then MSAA on the GPU.

Pros: true vector preview, same architecture as the current renderer, no web
view. Cons: more implementation work and coupling to Typst layout types; clip
groups, gradients, glyph transforms and unusual shapes need careful handling.

### D. Typst → SVG + vello/vector backend

Convert Typst to SVG and feed a GPU vector renderer (vello) into an egui
texture. Production-quality anti-aliasing, but adds another large renderer and
does not directly produce egui geometry. Keep as a fallback if C gets too
complex.

### Recommendation

- Build B as a short spike to validate Typst embedding, fonts, compile time and
  visual output.
- Implement C as the real vector backend.
- Keep `latex-rust` as the default and automatic fallback.
- Make the feature native-only behind an off-by-default Cargo feature until the
  web size strategy is solved.

## 4. Proposed architecture

### 4.1 Renderer abstraction

Replace the concrete `MathView` call sites with a small abstraction:

```rust
pub enum PreviewBackend {
    LatexRust,   // current
    TypstNative, // optional feature
}

pub struct MathSource {
    pub latex: String,
    pub typst: Option<String>,
}

pub trait MathPreview {
    fn show(
        &mut self,
        ui: &mut egui::Ui,
        source: &MathSource,
        size: u32,
        display: bool,
    ) -> egui::Response;

    fn png(&self, source: &MathSource, size: u32, display: bool)
        -> Result<Vec<u8>, String>;
    fn svg(&self, source: &MathSource, size: u32, display: bool)
        -> Result<String, String>;
}
```

`MathView` remains the `LatexRust` implementation. A new
`TypstMathView` implements the same interface. Both cache by
`(source, size, display, foreground color)`.

### 4.2 Source generation

`ParsedEquation` should carry both forms for every display equation:

```rust
pub struct EquationSources {
    pub latex: String,
    pub typst: Option<String>,
}
```

Generate Typst lazily or eagerly with `tex2typst_rs::tex2typst`, applying the
known fixes (`\partial` → `partial`, etc.). A failed conversion marks the
equation as “LaTeX-only” and forces the fallback renderer for that item rather
than failing the whole page.

Later, replace `tex2typst-rs` for generated error equations with a direct
symplex → Typst printer. That removes conversion loss and should be the
long-term source of truth. Keep `tex2typst-rs` for imported LaTeX fragments if
needed.

### 4.3 Typst world

A minimal, read-only `World` is enough for math snippets:

```rust
struct MathWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    main: FileId,
    source: Source,
}
```

- `library`: `Library::build()`.
- `book`: fonts loaded from `typst-assets` plus any project-specific font.
- `main`/`source`: a detached source containing a page with
  `#set page(width: auto, height: auto, margin: 0pt)` and the math.
- `file`/`source`: only the main source; no filesystem, package or network
  access.
- `today`: fixed/None for deterministic output.

The compiler must not be allowed to read user files or fetch Typst packages.
Raw user Typst is not compiled directly in the first iteration; only the
generated/wrapped math source is compiled. This avoids arbitrary code execution
and unbounded loops.

### 4.4 Compilation and caching

- Compile with `typst::compile(&world)` into a `PagedDocument`.
- Use the first page, or crop to the content bounding box for a math-only
  snippet.
- Cache `PagedDocument`/first `Frame` by
  `(typst_source, font_size, display_style, fill, ui_scale)`.
- Invalidate on parse, tab change, theme change, and font-size changes.
- Compilation is more expensive than `latex-rust` layout. Measure it first. If
  it exceeds the frame budget, compile off the UI thread on native and in a
  worker on web; keep a placeholder until ready.
- Cap the cache (for example 256 entries or 32 MB) and evict oldest entries.

### 4.5 Vector drawing

Walk the first frame:

- `FrameItem::Group`: recurse, apply `Transform`, support `clip` if feasible
  (otherwise fall back for clipped groups).
- `FrameItem::Text`: for each glyph, obtain the outline from
  `glyph.font.ttf().outline_glyph`, scale by `size`, position with the glyph
  offsets/advances, tessellate with the same approach used by
  `latex-rust` (`earcut`/`lyon`), and emit an egui `Mesh`.
- `FrameItem::Shape`: convert lines, curves, rectangles and polygons to
  tessellated meshes, including stroke expansion and fill rules.
- `FrameItem::Image`: not expected for math; fall back to raster embedding if it
  appears.
- `FrameItem::Link`/`Tag`: ignore.

If the frame walk becomes too coupled to Typst internals, use `typst-svg` as an
intermediate scene and parse it with `usvg`; document the tradeoff and keep the
frame walk behind the feature flag.

### 4.6 Fonts

- Prefer `typst-assets` fonts (New Computer Modern family) for faithful Typst
  layout.
- Keep only the math/text faces actually needed; document licences.
- Reuse the existing STIX face only if Typst's math layout with STIX matches
  expectations; otherwise the visual result will differ from `typst compile`.
- Fonts are the main size risk for the web build.

## 5. UI and behaviour

- Add a settings entry:
  - **Preview renderer:** `Native LaTeX` (default) / `Typst (experimental)`.
- Persist the choice:
  - native: eframe storage or a small config file;
  - web: `localStorage` through `web-sys`.
- When the selected backend cannot handle a formula, render that formula with
  `latex-rust` and show a small “rendered with LaTeX fallback” note rather than
  failing the calculation.
- Optional convenience: auto-select the Typst renderer when the input syntax is
  Typst. Keep this off until visual parity is proven.
- Add a badge/tooltip showing which renderer produced the current preview.
- Keep PNG/SVG export tied to the selected backend so that “what you see” and
  “what you export” agree. If the backend is Typst, exports use
  `typst-svg`/`typst-render`; if it is LaTeX, current `latex-rust` output stays.

## 6. Delivery phases

### Phase 0 — feasibility spike (1–2 days)

- Add an isolated example or feature-gated module that depends on
  `typst = "0.15"`, `typst-svg = "0.15"`, `typst-assets = "0.15"` and compiles
  `$ rho = m_i / V_gamma $`.
- Implement the minimal `World`; confirm `Library::build()` and font loading.
- Export SVG and PNG; compare with the `typst` CLI output.
- Measure compile time, peak memory, native binary delta, and wasm delta.
- Confirm first-page/frame access and glyph outline APIs.
- Go/no-go on frame → egui vector versus SVG-backed fallback.

Estimated native size delta is unknown and must be measured; the Typst
compiler is large. Do not merge it into the default web bundle without a size
decision.

### Phase 1 — optional native backend (3–5 days)

- Add Cargo feature `typst-preview` (off by default).
- Implement `MathSource` and the renderer abstraction; refactor `MathView` into
  the LaTeX implementation.
- Build the minimal Typst world, source wrapping, cropping and cache.
- Implement the SVG-backed raster preview first to validate layout and UI.
- Add the settings toggle, persistence and fallback behaviour.
- Add a “Typst preview” visual indicator.

### Phase 2 — true vector preview (4–6 days)

- Implement the frame walk:
  - text/glyph outlines;
  - shapes, fills and strokes;
  - groups and transforms;
  - clipping where practical.
- Reuse tessellation/earcut utilities from `latex-rust` or factor a shared
  small helper.
- Compare against Typst CLI SVG output with image diffs.
- Add MSAA/DPI handling equivalent to the current `MathView`.
- Add per-item fallback for unsupported frame items.

### Phase 3 — polish and parity (2–3 days)

- Direct Typst printer from the symplex expression tree, replacing
  `tex2typst-rs` for generated display equations.
- Make Typst-native exports honour the selected backend.
- Add visual regression tests and performance benchmarks.
- Decide whether Typst becomes the default for Typst input.
- Document the feature and its limitations.

### Phase 4 — optional web delivery (3–5 days, gated)

The current web build is about 3.6 MB Brotli. The Typst compiler and fonts are
expected to add substantially more. Options, in order of preference:

1. **Keep Typst preview native-only.** The web build keeps `latex-rust` and the
   size budget.
2. **Lazy-load a second worker/module** that contains Typst and renders SVG or a
   texture, only when the user enables the feature. This isolates the size cost
   and keeps the first load small.
3. **Move Typst compilation to a server** — rejected for this app because the
   project is explicitly local/private.

Do not ship Typst in the default web bundle without measuring and accepting the
size increase.

## 7. Testing

- **Compile tests:** every example and every generated display formula must
  compile with Typst and fall back cleanly when it does not.
- **Visual tests:** golden SVG/PNG comparisons against the Typst CLI for a
  representative equation set (fractions, roots, Greek letters, subscripts,
  big operators, multi-line formulas).
- **Renderer tests:** run the same source through `latex-rust` and Typst-native;
  compare bounding boxes and dimensions within tolerance.
- **Fallback tests:** unsupported Typst constructs and failed `tex2typst`
  conversions must show the LaTeX preview, not an empty card.
- **Performance:** p50/p95 compile time and cache lookup time on native and web;
  no UI frame should exceed the frame budget after the first render.
- **Size:** native and wasm binary deltas, Brotli transfer size.
- **Security:** World has no file/package/network access; raw Typst code is not
  compiled; document what is intentionally unsupported.

## 8. Acceptance criteria

- Feature is opt-in, persisted, and reversible without losing the calculation.
- Typst-native preview matches `typst compile` visually for the test corpus.
- Preview is vector (egui meshes), not a scaled bitmap.
- Any unsupported formula falls back to `latex-rust` with a visible, non-fatal
  notice.
- No change to default binary/web size when the feature is disabled.
- Native binary size delta and web lazy-load size are measured and documented.
- Existing `cargo test`, PDF smoke test and web build continue to pass.

## 9. Risks

| Risk | Mitigation |
|---|---|
| Typst crate/API churn (`Frame`, `TextItem`, shapes) | Pin `typst = "0.15"`; isolate frame walk; keep SVG-backed fallback |
| Large native/wasm size | Off-by-default feature; measure; native-only first; lazy web module |
| Compilation stalls UI | Cache; compile off-thread; keep LaTeX fallback |
| Font licensing/bundle size | Use `typst-assets`; document licences; subset if possible |
| Generated LaTeX → Typst conversion defects | Direct symplex → Typst printer as the stable path |
| Typst code execution/security | Compile only wrapped generated math; read-only World, no files/packages |
| Typst and LaTeX previews differ | Golden tests; show active renderer; explicit fallback |
| User prefers one renderer | Settings toggle; persist; never silently switch without a badge |

## 10. Open decisions

1. Is the Typst backend native-only initially, or must it ship on web?
2. Is a true vector frame walk required for v1, or is a high-DPI SVG-backed
   preview acceptable temporarily?
3. Should Typst input automatically select Typst preview, or remain a manual
   setting until parity is proven?
4. Do we accept Type 0.15 API churn, or pin and upgrade deliberately?
5. Should exports follow the selected backend, or remain LaTeX-based to preserve
   current output?

## 11. Rough effort

- Phase 0 spike: 1–2 days
- Phase 1 native SVG-backed preview: 3–5 days
- Phase 2 vector frame rendering: 4–6 days
- Phase 3 parity/polish: 2–3 days
- Phase 4 optional web lazy loading: 3–5 days

A realistic native-only MVP is roughly 1.5–2 weeks; full parity plus web is
closer to 3–4 weeks.

## 12. References

- `typst` 0.15.1 — compiler crate.
- `typst-library` `World` trait — library, font book, main source and file
  access.
- `typst-svg` 0.15.1 — `svg(page, &SvgOptions)`.
- `typst-render` 0.15.1 — raster export.
- `typst-assets` 0.15.1 — bundled fonts/assets.
- `typst-library::layout::Frame`, `FrameItem`, `TextItem`,
  `FontInstance::ttf()` — frame and glyph outline access.
- Existing `latex-rust` egui backend — reference for outline tessellation and
  MSAA/DPI handling.
