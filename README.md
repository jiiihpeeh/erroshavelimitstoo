# Errors Have Limits Too — native Rust edition

A native Rust port of the original Tauri/React/Python/Nim error-propagation
calculator.

The whole numerical and rendering pipeline now runs in-process:

| Layer | Old app | This app |
|---|---|---|
| UI | React + Chakra + Tauri web view | `egui` / `eframe` |
| Symbolic math | SymPy in Pyodide or system Python | `symplex` |
| Math typesetting | KaTeX / MathJax | `latex-rust` (STIX Two Math, native vector shapes) |
| Image output | Nim + Pixie (SVG → PNG) | `latex-rust` (SVG / PNG) |
| Clipboard image | `wl-copy` / `xclip` shell-outs | `arboard` |
| Equation input | plain SymPy notation | plain notation **and Typst math** |
| Export | LaTeX, PDF via XeLaTeX | LaTeX, Typst, SVG, PNG, PDF via XeLaTeX/LuaLaTeX/PDFLaTeX/Typst |

There is no Python interpreter, no WASM, no web view, no Nim, and no
remote rendering service involved.

## Build and run

Requires Rust 1.99 or newer (the `latex-rust` requirement).

```sh
cargo run --release
```

For Linux desktop builds, the usual X11/Wayland development packages and an
OpenGL driver are enough. On Linux the app prefers XWayland when `DISPLAY` is
available because the Wayland/EGL path on some NVIDIA systems fails to receive
frame callbacks and spins at idle; set `ERRORS_FORCE_WAYLAND=1` to opt in to
native Wayland. Wayland-only sessions use native Wayland automatically.

PDF export picks the first available engine from XeLaTeX, LuaLaTeX, PDFLaTeX
and Typst. SVG, PNG, LaTeX and Typst export need nothing external.

For a smaller Linux download, `scripts/package-native.sh` builds a release
artifact and optionally packs it with UPX:

```sh
./scripts/package-native.sh            # default release
./scripts/package-native.sh --size     # size-optimized profile
./scripts/package-native.sh --typst    # Typst preview
./scripts/package-native.sh --typst --size
```

Measured Linux x86-64 sizes before and after UPX `--best --lzma`:

| Build | before UPX | after UPX |
|---|---:|---:|
| default (`release`) | ~27 MB | ~8.2 MB |
| `release-size` | ~16 MB | ~5.2 MB |
| Typst preview (`release`) | ~61 MB | ~17 MB |
| Typst preview (`release-size`) | ~36 MB | ~12 MB |

`release-size` uses `opt-level = "z"`, fat LTO, one codegen unit and
`panic = "abort"`. It trades some CPU speed for size; use the default release
profile when speed matters. UPX is a distribution convenience for Linux, not a
substitute for the source size: avoid it for signed Windows/macOS builds, and
expect occasional antivirus false positives. The web build does not use UPX;
its transfer size is the Brotli-compressed wasm (~3.6 MB) served by
`web/serve.py`.

## Features

- Symbolic differentiation and error propagation:
  `δf = sqrt(Σ (∂f/∂xᵢ · δxᵢ)²)`
- Plain notation: `rho=m_i/V_gamma`, `x**2`, `sqrt(x)`, `log(x)`, `pi`
- Typst math input, with or without the `$...$` delimiters:
  `$ rho = m_i / V_gamma $`
  - `frac(a, b)`, `root(n, x)`, `abs(x)`, `arcsin(x)`, `x^2`, `E_"rel"`
  - Typst-style `dot`, `times`, `div`, `infinity`
  - Typst `log(x)` / `log(x, base)` keep their base-10/general-base meaning
  - `pi` and `e` are constants
- Basic, Simplified, Parts and Construction views
- Native **vector** equation rendering in the UI (egui meshes from STIX
  outlines — equations are never rasterized for display)
- HiDPI-correct preview: the DPI is applied once and the outlined meshes are
  4× MSAA anti-aliased
- SVG export is a true vector document (`<path>` outlines, no embedded raster
  image)
- PNG export at 300 dpi for pasting into ordinary documents
- Values and uncertainties are treated as non-negative physical quantities,
  matching the positive-symbol assumptions used by the symbolic engine
- Copy/save a full LaTeX document, a full Typst document, or the current
  equation as PNG
- PNG image copy to the system clipboard
- Light/dark theme, live resizing, formulas shrink to fit

## Typst examples

```typst
$ rho = m_i / V_gamma $
$ E_"rel" = sqrt((m_0 c^2)^2 + (p c)^2) $
$ s = (sqrt(k_lambda) + exp(-p) + ln(6)) / pi + 8.09e32 $
```

The Typst source is translated to the symbolic engine's notation. The rendered
output is still typeset natively by `latex-rust`, so it remains vector and
crisp at any zoom level.

## Optional Typst-native preview

A native-only experimental backend can render the preview with Typst's own
layout engine instead of translating to LaTeX and using `latex-rust`:

```sh
cargo run --release --features typst-preview
```

Use the **Typst preview** checkbox next to the syntax selector. If a formula
cannot be converted or compiled, that formula falls back to the LaTeX renderer
and the reason is shown in the input row.

The feature is off by default because the Typst compiler and its fonts add a
large native binary (roughly 61 MB release versus 27 MB without it). It is
not part of the web build; the WebAssembly bundle keeps the smaller
`latex-rust` preview. See
[`docs/typst-native-preview.md`](docs/typst-native-preview.md) for the design,
risks and the plan for a lazy-loaded web module.

## Web build

The same app compiles to WebAssembly with the `glow`/WebGL backend.

```sh
./web/build.sh
python3 web/serve.py
# open http://localhost:8080
```

The release profile is tuned for size (`opt-level = "z"`, fat LTO, one codegen
unit), the wasm is optimized with Binaryen, and the local server serves a
Brotli-compressed module (~3.6 MB over the wire). SEO metadata, Open Graph,
JSON-LD, a sitemap, robots.txt, a manifest and icons live in `web/`.

PDF export is deliberately omitted from the web build because the browser has
no native TeX or Typst compiler. LaTeX, Typst, SVG and PNG exports download
through the browser. Text clipboard copying works through the browser clipboard
API; copying an image to the clipboard is native-only.

## Project layout

```
src/
  main.rs          eframe entry point
  app.rs           egui UI, state, interaction
  propagation.rs   Typst/plain preprocessing + symplex pipeline
  mathview.rs      native vector math widget and image exports
  export.rs        LaTeX/Typst documents, SVG/PNG/PDF export
  preview.rs       renderer selection (LaTeX by default, Typst opt-in)
  typstview.rs     Typst-native vector preview (feature `typst-preview`)
  web.rs           wasm-bindgen entry point (browser only)
web/               index.html, wasm build script and static server instructions
```

## Tests

```sh
cargo test
# PDF smoke test (needs XeLaTeX):
cargo test pdf_export_smoke -- --ignored
```

The screenshot example from the original app is covered by a regression test:
`rho=m_i/V_gamma` with `V_gamma=1e-3, δV_gamma=5e-5, m_i=20, δm_i=0.1`
must produce `20000 ± 1004.987562…`.

## Not ported (deliberately)

- The "System Python / WASM Python" switch. There is only one native path now.
- The remote WebSocket LaTeX rendering service.
- The settings dialog. The only setting left is the theme toggle.

A future option is a Typst-native renderer for the preview; today Typst input
is parsed by the same CAS and rendered through `latex-rust`, which keeps the
preview fully vector without pulling the Typst compiler into the UI loop.
See [`docs/typst-native-preview.md`](docs/typst-native-preview.md) for the
design and delivery plan, and
[`docs/typst-egui-crate-plan.md`](docs/typst-egui-crate-plan.md) for the
plan behind the standalone experimental
[`typst-egui`](https://github.com/jiiihpeeh/typst-egui) renderer crate.
