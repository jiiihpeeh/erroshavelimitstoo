# Errors Have Limits Too — native Rust edition

A native Rust port of the original Tauri/React/Python/Nim error-propagation
calculator.

**Try it in the browser:** <https://jiiihpeeh.github.io/erroshavelimitstoo/>

Status: **0.6.5** — pre-1.0. The core calculation, LaTeX/Typst input, native
rendering and exports are usable; the UI and behavior may still change.

The whole numerical and rendering pipeline now runs in-process:

| Layer | Old app | This app |
|---|---|---|
| UI | React + Chakra + Tauri web view | `egui` / `eframe` |
| Symbolic math | SymPy in Pyodide or system Python | `symplex` |
| Math typesetting | KaTeX / MathJax | Typst via `typst-equations-egui` (vector egui meshes) |
| Image output | Nim + Pixie (SVG → PNG) | Typst SVG, with built-in PNG rasterization |
| Clipboard image | `wl-copy` / `xclip` shell-outs | `arboard` |
| Equation input | plain SymPy notation | plain notation, **LaTeX math** and **Typst math** |
| Export | LaTeX, PDF via XeLaTeX | LaTeX, Typst, SVG, PNG, PDF via XeLaTeX/LuaLaTeX/PDFLaTeX/Typst |

There is no Python interpreter, no JavaScript math renderer, no web view, no
Nim, and no remote rendering service involved. The optional web build compiles
the same Rust pipeline to WebAssembly; the native app itself does not embed a
browser.

## Build and run

Requires Rust 1.99 or newer.

```sh
cargo run --release
```

For Linux desktop builds, the usual X11/Wayland development packages and a
Vulkan or OpenGL driver are enough. On Linux the app uses the session's native
Wayland compositor when available and falls back to X11/XWayland automatically.
Native builds use the wgpu/Vulkan renderer by default. This matters on NVIDIA
Wayland systems where the GL/EGL path can silently fall back to Mesa's
software renderer (llvmpipe), making every mouse movement and resize expensive.
Set `ERRORS_FORCE_GLOW=1` to use the old OpenGL renderer instead. If a broken
Wayland driver prevents the app from starting or idling correctly, set
`ERRORS_FORCE_X11=1` to force XWayland.

PDF export picks the first available engine from XeLaTeX, LuaLaTeX, PDFLaTeX
and Typst. SVG, PNG, LaTeX and Typst export need nothing external.

For a smaller Linux download, `scripts/package-native.sh` builds a release
artifact and optionally packs it with UPX:

```sh
./scripts/package-native.sh            # default release
./scripts/package-native.sh --size     # size-optimized profile
```

Measured Linux x86-64 sizes before and after UPX `--best --lzma`:

| Build | before UPX | after UPX |
|---|---:|---:|
| default (`release`) | ~36 MB | ~10.5 MB |
| `release-size` | ~20 MB | ~6.7 MB |

The renderer uses `typst-equations-egui` v0.4.2 for Typst layout,
SVG output and PNG export. `release-size` uses `opt-level = "z"`, fat LTO, one
codegen unit and `panic = "abort"`. It trades some CPU speed for size; use the
default release profile when speed matters. UPX is a distribution convenience
for Linux, not a substitute for the source size: avoid it for signed
Windows/macOS builds, and expect occasional antivirus false positives. The web
build does not use UPX; its transfer size is the Brotli-compressed wasm
(~4.7 MB) served by `web/serve.py`.

## Releases

Pushing a `v*` tag triggers `.github/workflows/release.yml`:

```sh
git tag v0.6.5
git push origin v0.6.5
```

The workflow builds and publishes:

- Linux x86-64 `.tar.gz`
- Linux x86-64 `.AppImage`
- Windows x86-64 `.zip`

The AppImage uses the system X11/Wayland/OpenGL libraries; the tarball is the
most portable Linux artifact. The workflow can also be run manually to produce
artifacts without publishing a release.

On Wayland the compositor does not take a window icon from the application;
it looks up the icon through the `.desktop` file matching the window's
`app_id` (`erroshavelimitstoo`). The tarball includes
`erroshavelimitstoo.desktop`, `erroshavelimitstoo.png` and an `install.sh`
helper. Run `./install.sh` to install them into `~/.local`. The script points
the desktop entry at the installed icon with an absolute path, which KDE
Wayland needs when a newly installed user icon is not yet in its icon-theme
cache. The AppImage bundles the same desktop entry and icon.

## Features

- Symbolic differentiation and error propagation:
  `δf = sqrt(Σ (∂f/∂xᵢ · δxᵢ)²)`
- Plain notation: `rho=m_i/V_gamma`, `x**2`, `sqrt(x)`, `log(x)`, `pi`
- LaTeX math input, with or without `$...$`, `\[...\]` or an equation environment:
  `\rho = \frac{m_i}{V_\gamma}`
- Typst math input, with or without the `$...$` delimiters:
  `$ rho = m_i / V_gamma $`
  - `frac(a, b)`, `root(n, x)`, `abs(x)`, `arcsin(x)`, `x^2`, `E_"rel"`
  - Typst-style `dot`, `times`, `div`, `infinity`
  - Typst `log(x)` / `log(x, base)` keep their base-10/general-base meaning
  - `pi` and `e` are constants
- Input syntax switch with automatic detection of pasted LaTeX and Typst;
  delimiters are optional when LaTeX or Typst is selected
- Inline clear button in the equation field and right-click context menus for
  equations, formulas, results and symbol values
- Examples menu follows the selected input syntax and inserts the translated form
- Theme, input syntax and the last equation are remembered between sessions
- Basic, Simplified, Parts and Construction views
- Native **vector** equation rendering in the UI (Typst layout → egui meshes —
  equations are never rasterized for display)
- HiDPI-correct preview: the DPI is applied once and the vector meshes are
  4× MSAA anti-aliased
- SVG export is a true vector document from Typst (`<path>` outlines, no
  embedded raster image)
- PNG export at 300 dpi from the same vector scene
- Values and uncertainties are treated as non-negative physical quantities,
  matching the positive-symbol assumptions used by the symbolic engine
- Copy/save a full LaTeX document, a full Typst document, or the current
  equation as PNG
- PNG image copy to the system clipboard
- Light/dark theme, live resizing, formulas shrink to fit
- Responsive compact layout for phone-sized windows and mobile browsers

## Input examples

LaTeX:

```latex
\rho = \frac{m_i}{V_\gamma}
E_{\mathrm{rel}} = \sqrt{(m_0 c^2)^2 + (p c)^2}
s = \frac{\sqrt{k_\lambda} + \exp(-p) + \ln(6)}{\pi} + 8.09 \cdot 10^{32}
```

Typst:

```typst
$ rho = m_i / V_gamma $
$ E_"rel" = sqrt((m_0 c^2)^2 + (p c)^2) $
$ s = (sqrt(k_lambda) + exp(-p) + ln(6)) / pi + 8.09e32 $
```

Both sources are translated to the symbolic engine's notation. The preview is
typeset with Typst, so it remains vector and crisp at any zoom level.

## Typst-native rendering

The preview and image exports use Typst's own layout engine on native and in
WebAssembly builds:

```sh
cargo run --release
./web/build.sh
```

The backend is a thin adapter over
[`typst-equations-egui`](https://github.com/jiiihpeeh/typst-equations-egui)
v0.4.2. The crate compiles one Typst equation and walks the resulting layout
into egui triangle meshes directly, using its bundled STIX math face. SVG
exports write those same vector paths; PNG exports rasterize the scene at
300 dpi. No browser, external Typst binary or raster preview is involved.

The old `latex-rust` renderer has been removed. If a formula cannot be
converted or compiled, the error is shown in the input row and in place of the
formula. LaTeX and Typst document exports are still available as text formats.

The wasm module is ~15 MB uncompressed and ~4.7 MB over Brotli. The renderer is
created lazily on the first render, so its runtime memory cost is paid only when
the app actually renders. See
[`docs/typst-native-preview.md`](docs/typst-native-preview.md) for the design
and risks, and
[`docs/typst-egui-crate-plan.md`](docs/typst-egui-crate-plan.md) for the
standalone renderer crate plan.

## Web build

The same app compiles to WebAssembly with the `glow`/WebGL backend.

```sh
./web/build.sh            # Typst preview + SVG/PNG export; ~4.7 MB Brotli
python3 web/serve.py
# open http://localhost:8080
```

The release profile is tuned for size (`opt-level = "z"`, fat LTO, one codegen
unit), the wasm is optimized with Binaryen, and the local server serves a
Brotli-compressed module. SEO metadata, Open Graph, JSON-LD, a sitemap,
robots.txt, a manifest and icons live in `web/`.

### GitHub Pages

The web build is published to
<https://jiiihpeeh.github.io/erroshavelimitstoo/> by
[`.github/workflows/pages.yml`](.github/workflows/pages.yml) on every push to
`main`, or from the Actions tab with **Run workflow**. Enable Pages once under
**Settings → Pages → Build and deployment → Source: GitHub Actions**; no branch
or build command needs to be configured.

The workflow builds the wasm bundle on the runner (`web/pkg/` stays generated
and uncommitted), stages the files from `web/`, and deploys them with the
official Pages actions. GitHub Pages serves the site from the
`/erroshavelimitstoo/` subpath; all runtime asset links are relative, and the
canonical, Open Graph, sitemap and robots URLs already use that address.

GitHub Pages only negotiates gzip for `application/wasm` and has no custom
response headers, so the pre-compressed `.wasm.br` file cannot be used directly.
Instead, every web build publishes a versioned wasm file
(`erroshavelimitstoo-v<version>-<hash>.wasm`) to a single-commit `web-assets`
branch, and the loader on `*.github.io` tries that immutable jsDelivr URL
(Brotli, about 4.7 MB) before falling back to the local gzip-served module
(about 6.1 MB). The branch is force-pushed and is not part of `main`'s history.

PDF export is deliberately omitted from the web build because it relies on an
external TeX or Typst command-line tool. The embedded Typst renderer produces
egui geometry and SVG, not PDF pages. LaTeX, Typst, SVG and PNG exports download
through the browser. Text clipboard copying works through the browser clipboard API;
copying an image to the clipboard is native-only.

## Project layout

```
src/
  main.rs          eframe entry point
  app.rs           egui UI, state, interaction
  propagation.rs   Typst/plain preprocessing + symplex pipeline
  export.rs        LaTeX/Typst documents, SVG/PNG/PDF export
  preview.rs       Typst preview rendering and error reporting
  typstview.rs     adapter for `typst-equations-egui` (preview, SVG, PNG)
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
