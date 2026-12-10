# Errors Have Limits Too

**Symbolic error propagation at native speed — with LaTeX/Typst input, vector math typesetting, and publication-ready exports.**

Type an equation in plain notation, LaTeX, or Typst. Get the propagated
uncertainty, the derivative breakdown, and output you can put straight into a
paper — without Python, a browser runtime, or a pile of services.

<p align="center">
  <a href="https://jiiihpeeh.github.io/erroshavelimitstoo/"><strong>Try the web app</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/jiiihpeeh/erroshavelimitstoo/releases/latest"><strong>Download the latest release</strong></a>
</p>

<p align="center">
  <a href="https://github.com/jiiihpeeh/erroshavelimitstoo/actions/workflows/pages.yml"><img src="https://github.com/jiiihpeeh/erroshavelimitstoo/actions/workflows/pages.yml/badge.svg" alt="Deploy web app"></a>
  <a href="https://github.com/jiiihpeeh/erroshavelimitstoo/actions/workflows/release.yml"><img src="https://github.com/jiiihpeeh/erroshavelimitstoo/actions/workflows/release.yml/badge.svg" alt="Release"></a>
  <a href="https://github.com/jiiihpeeh/erroshavelimitstoo/releases/latest"><img src="https://img.shields.io/github/v/release/jiiihpeeh/erroshavelimitstoo?label=release&amp;color=2f855a" alt="Latest release"></a>
  <a href="https://github.com/jiiihpeeh/erroshavelimitstoo/blob/main/LICENSE"><img src="https://img.shields.io/github/license/jiiihpeeh/erroshavelimitstoo?color=2f855a" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/rust-1.99%2B-orange" alt="Rust 1.99+">
</p>

<p align="center">
  <img src="docs/screenshots/native-dark.png" width="49%" alt="Errors Have Limits Too, dark theme, showing a parsed equation, propagated uncertainty, and result">
  <img src="docs/screenshots/native-light.png" width="49%" alt="Errors Have Limits Too, light theme, showing a parsed equation, propagated uncertainty, and result">
</p>

> Status: **0.6.6** (pre-1.0). The core calculation, rendering, and exports are
> ready; UI details may still change.

## Why it exists

Most uncertainty calculators are wrappers around SymPy, a JavaScript math
renderer, or a TeX installation. Errors Have Limits Too is a single native
binary: symbolic differentiation, uncertainty propagation, Typst layout,
vector previews, and exports all happen in-process.

- **One native pipeline.** Rust + `egui`/`eframe`. No Python, Pyodide, Electron,
  Tauri web view, Nim helper, or remote rendering service.
- **Math that stays sharp.** Typst lays out every formula, and equations become
  vector `egui` meshes for the UI. Previews are never rasterized.
- **Three input syntaxes.** Plain notation, LaTeX, and Typst — with automatic
  detection when you paste.
- **Four ways to inspect a result.** Basic, Simplified, Parts, and Construction
  views expose the derivative breakdown from different angles.
- **Exports that are actually usable.** LaTeX, Typst, SVG, PNG at 300 dpi, and
  PDF through a local TeX engine.
- **Made for real desktops.** Native Wayland (wgpu/Vulkan) and X11, Windows,
  HiDPI, light/dark themes, and a compact layout for phone-sized windows.

## Try it

Open the [web app](https://jiiihpeeh.github.io/erroshavelimitstoo/), paste this
equation, and press **Calculate**:

```text
rho=m_i/V_gamma
```

Use these values to reproduce the classic example:

| Variable | Value | Uncertainty |
|---|---:|---:|
| `m_i` | `20` | `0.1` |
| `V_gamma` | `1e-3` | `5e-5` |

The result is:

```text
rho = 20000 ± 1004.987562…
```

The same expression is accepted directly as LaTeX:

```latex
\rho = \frac{m_i}{V_\gamma}
```

or as Typst:

```typst
$ rho = m_i / V_gamma $
```

## Screenshots

The same app, in a phone-sized compact layout:

<p align="center">
  <img src="docs/screenshots/compact-light.png" width="300" alt="Compact responsive layout of Errors Have Limits Too">
</p>

## Install

| Platform | Download | Notes |
|---|---|---|
| **Web** | [jiiihpeeh.github.io/erroshavelimitstoo](https://jiiihpeeh.github.io/erroshavelimitstoo/) | Runs the same Rust pipeline as WebAssembly. No install. |
| **Linux** | [`.AppImage`](https://github.com/jiiihpeeh/erroshavelimitstoo/releases/latest) | Single file; uses the system Wayland/X11 and Vulkan/OpenGL libraries. |
| **Linux** | [`.tar.gz`](https://github.com/jiiihpeeh/erroshavelimitstoo/releases/latest) | Includes `install.sh`, desktop entry, and icon. |
| **Windows** | [`.zip`](https://github.com/jiiihpeeh/erroshavelimitstoo/releases/latest) | Unzip and run `erroshavelimitstoo.exe`. |

If you use the Linux tarball, install the desktop entry and Wayland icon with:

```sh
tar -xzf erroshavelimitstoo-<version>-linux-x86_64.tar.gz
cd erroshavelimitstoo-<version>-linux-x86_64
./install.sh
```

### Build from source

Requires Rust 1.99 or newer.

```sh
cargo run --release
```

For Linux desktop builds you need the usual X11/Wayland development packages
and a Vulkan or OpenGL driver. Native builds use wgpu/Vulkan by default. On some
NVIDIA Wayland systems the old GL/EGL path silently falls back to Mesa's
software renderer (`llvmpipe`), making every mouse movement and resize
expensive; wgpu avoids that fallback. If you need the old renderer, set
`ERRORS_FORCE_GLOW=1`. If Wayland itself is the problem, `ERRORS_FORCE_X11=1`
forces XWayland.

PDF export picks the first available engine from XeLaTeX, LuaLaTeX, PDFLaTeX,
and Typst. SVG, PNG, LaTeX, and Typst exports need nothing external.

For a smaller Linux artifact, `scripts/package-native.sh` can optionally pack a
release build with UPX:

```sh
./scripts/package-native.sh            # default release
./scripts/package-native.sh --size     # size-optimized profile
```

| Build | Before UPX | After UPX |
|---|---:|---:|
| default (`release`) | ~46 MB | ~13 MB |
| `release-size` | ~24 MB | ~7.8 MB |

`release-size` trades some speed for a smaller artifact; use
`scripts/package-native.sh --size` if download size matters more than runtime
speed.

UPX is a distribution convenience, not a substitute for source size: avoid it
for signed Windows/macOS builds and expect occasional antivirus false positives.
The web build does not use UPX; its transfer size is the Brotli-compressed wasm
(~4.7 MB).

## Features

- Symbolic differentiation and error propagation:
  `δf = sqrt(Σ (∂f/∂xᵢ · δxᵢ)²)`
- Plain notation: `rho=m_i/V_gamma`, `x**2`, `sqrt(x)`, `log(x)`, `pi`
- LaTeX math input, with or without `$...$`, `\[...\]`, or an equation environment
- Typst math input, with or without `$...$` delimiters
- Input syntax switch with automatic detection of pasted LaTeX and Typst
- Examples menu that follows the selected syntax
- Inline clear button and right-click menus for equations, formulas, results,
  and symbol values
- Basic, Simplified, Parts, and Construction views
- Native **vector** equation rendering — Typst layout directly to `egui` meshes
- HiDPI-correct preview with 4× MSAA anti-aliasing
- SVG export with true vector `<path>` outlines, no embedded raster image
- PNG export at 300 dpi from the same vector scene
- Light/dark theme, live resizing, formulas that shrink to fit, and a compact
  layout for mobile-sized windows and browsers
- Installable PWA with an offline app shell after the first load
- Theme, input syntax, and the last equation are remembered between sessions
- **Local MCP control** for desktop builds: drive the open app with `--mcp`, or
  run a windowless MCP server with `--mcp-headless`

## Under the hood

The whole pipeline is in-process:

```text
plain / LaTeX / Typst source
        │
        ▼
syntax detection + preprocessing
        │
        ▼
symplex: symbolic differentiation and uncertainty propagation
        │
        ▼
Typst: equation layout
        │
        ├── egui vector meshes (screen preview)
        ├── SVG paths (vector export)
        └── PNG rasterization at 300 dpi
```

The original project used React, a Python/SymPy backend, and a Tauri web view.
This rewrite replaces that stack with one Rust binary:

| Layer | Old app | This app |
|---|---|---|
| UI | React + Chakra + Tauri web view | `egui` / `eframe` |
| Symbolic math | SymPy in Pyodide or system Python | `symplex` |
| Math typesetting | KaTeX / MathJax | Typst via `typst-equations-egui` |
| Image output | Nim + Pixie (SVG → PNG) | Typst SVG, built-in PNG rasterization |
| Clipboard image | `wl-copy` / `xclip` shell-outs | `arboard` |
| Equation input | plain SymPy notation | plain notation, **LaTeX math**, and **Typst math** |
| Export | LaTeX, PDF via XeLaTeX | LaTeX, Typst, SVG, PNG, PDF |

## MCP control

Desktop builds include a local MCP server. It can drive the open app window, or
run without a GUI at all.

```sh
# GUI + MCP
cargo run --release -- --mcp

# headless MCP, no window or display required
cargo run --release -- --mcp-headless
```

The environment equivalents are `ERRORS_MCP=1` and `ERRORS_MCP_HEADLESS=1`.
The Streamable HTTP endpoint is:

```text
http://127.0.0.1:8765/mcp
```

Override the address with `ERRORS_MCP_ADDR=127.0.0.1:9000`. The server is
opt-in, binds to loopback only, and is not included in the web build. Headless
mode uses the same calculator core and tool set without initializing eframe,
wgpu, or a window, so it works over SSH and in CI. Point any Streamable HTTP MCP
client at the endpoint above; no adapter process is needed.

**Tools**

| Tool | What it does |
|---|---|
| `get_state` | Current equation, syntax, symbols, tab, theme, formulas, and result |
| `set_equation` | Set and parse plain, LaTeX, or Typst input |
| `set_symbol` | Set a symbol's value and/or uncertainty |
| `parse` | Reparse the current equation |
| `calculate` | Compute the propagated value and uncertainty |
| `set_tab` | Switch between Basic, Simplified, Parts, and Construction |
| `set_theme` | Switch dark/light mode |
| `list_examples` | List the built-in examples |
| `load_example` | Load a built-in example by index |
| `export` | Return a complete LaTeX or Typst document, or SVG source |

Typical agent flow:

```text
set_equation  {"equation":"rho=m_i/V_gamma","syntax":"plain"}
set_symbol    {"name":"m_i","value":"20","uncertainty":"0.1"}
set_symbol    {"name":"V_gamma","value":"1e-3","uncertainty":"5e-5"}
calculate
```

## History

This repository is the third generation of the project — and the one that
ships.

| Year | Project | Stack | Status |
|---|---|---|---|
| 2022 | [`errorsHaveLimitsToo`](https://github.com/jiiihpeeh/errorsHaveLimitsToo) | React + Chakra, Python/SymPy over WebSockets, KaTeX/MathJax, Nim/Node helpers | archived |
| 2025 | [`erroshavelimitstoo-Tauri`](https://github.com/jiiihpeeh/erroshavelimitstoo-Tauri) | Tauri + React/TypeScript, Pyodide/system Python, Nim + Pixie | archived |
| 2026 | **`erroshavelimitstoo`** — this repository | Rust + egui/eframe, symplex, Typst vector rendering, WebAssembly web build | **current** |

Both earlier repositories are archived and their READMEs redirect here. The
current app keeps the same calculation model and classic examples, but removes
the Python runtime, web view, WebSocket services, and external rendering
helpers.

## Technical details

<details>
<summary><strong>Typst-native rendering</strong></summary>

The preview and image exports use Typst's own layout engine on native and in
WebAssembly builds:

```sh
cargo run --release
./web/build.sh
```

The backend is a thin adapter over
[`typst-equations-egui`](https://github.com/jiiihpeeh/typst-equations-egui)
v0.4.2. The crate compiles one Typst equation and walks the resulting layout
into `egui` triangle meshes directly, using its bundled STIX math face. SVG
exports write those same vector paths; PNG exports rasterize the scene at
300 dpi. No browser, external Typst binary, or raster preview is involved.

If a formula cannot be converted or compiled, the error is shown in the input
row and in place of the formula. LaTeX and Typst document exports remain
available as text formats. See
[`docs/typst-native-preview.md`](docs/typst-native-preview.md) for the design
and risks, and
[`docs/typst-egui-crate-plan.md`](docs/typst-egui-crate-plan.md) for the
standalone renderer crate plan.

</details>

<details>
<summary><strong>Web build and GitHub Pages</strong></summary>

The same app compiles to WebAssembly with the `glow`/WebGL backend:

```sh
./web/build.sh            # Typst preview + SVG/PNG export; ~4.7 MB Brotli
python3 web/serve.py
# open http://localhost:8080
```

The wasm release profile is tuned for size (`opt-level = "z"`, fat LTO, one
codegen unit), the module is optimized with Binaryen, and the local server
serves a Brotli-compressed module. SEO metadata, Open Graph, JSON-LD, a
sitemap, `robots.txt`, a manifest, and icons live in `web/`.

The build is also an installable PWA. `web/build.sh` generates a versioned
service worker that precaches the app shell, icons, JS glue, and local wasm.
After the first load the app opens offline, including from a home-screen or
desktop install. A new deployment changes the cache name and removes the old
cache on activation.

The site is published by
[`.github/workflows/pages.yml`](.github/workflows/pages.yml) on every push to
`main`, or from the Actions tab with **Run workflow**. GitHub Pages serves the
site from `/erroshavelimitstoo/`; runtime asset links are relative, and the
canonical, Open Graph, sitemap, and robots URLs use that address.

GitHub Pages only negotiates gzip for `application/wasm` and has no custom
response headers, so the pre-compressed `.wasm.br` file cannot be used directly.
Instead, every web build publishes a versioned wasm file
(`erroshavelimitstoo-v<version>-<hash>.wasm`) to a single-commit `web-assets`
branch. The loader tries that immutable jsDelivr URL (Brotli, ~4.7 MB) before
falling back to the local gzip-served module (~6.1 MB). The branch is
force-pushed and is not part of `main`'s history.

PDF export is omitted from the web build because it relies on an external TeX
or Typst command-line tool. LaTeX, Typst, SVG, and PNG exports download through
the browser. Text clipboard copying uses the browser clipboard API; copying an
image to the clipboard is native-only.

</details>

<details>
<summary><strong>Project layout and tests</strong></summary>

```text
src/
  main.rs          eframe entry point
  app.rs           egui UI, state, interaction
  propagation.rs   Typst/plain preprocessing + symplex pipeline
  export.rs        LaTeX/Typst documents, SVG/PNG/PDF export
  preview.rs       Typst preview rendering and error reporting
  typstview.rs     adapter for `typst-equations-egui` (preview, SVG, PNG)
  mcp.rs           local MCP server and GUI command bridge
  mcp/headless.rs  windowless MCP calculator state
  web.rs           wasm-bindgen entry point (browser only)
docs/
  screenshots/     README screenshots
web/               index.html, wasm build script and static server
```

Run the tests with:

```sh
cargo test
# PDF smoke test (needs XeLaTeX):
cargo test pdf_export_smoke -- --ignored
```

The classic screenshot example is covered by a regression test:
`rho=m_i/V_gamma` with `V_gamma=1e-3, δV_gamma=5e-5, m_i=20, δm_i=0.1`
must produce `20000 ± 1004.987562…`.

</details>

<details>
<summary><strong>Releasing and Linux desktop integration</strong></summary>

Pushing a `v*` tag triggers `.github/workflows/release.yml`:

```sh
git tag v0.6.6
git push origin v0.6.6
```

The workflow builds and publishes:

- Linux x86-64 `.tar.gz`
- Linux x86-64 `.AppImage`
- Windows x86-64 `.zip`

The AppImage uses the system X11/Wayland and Vulkan/OpenGL libraries; the
tarball is the most portable Linux artifact. The workflow can also be run
manually to produce artifacts without publishing a release.

On Wayland the compositor does not take a window icon from the application; it
looks up the icon through the `.desktop` file matching the window's `app_id`
(`erroshavelimitstoo`). The tarball includes `erroshavelimitstoo.desktop`,
`erroshavelimitstoo.png`, and an `install.sh` helper. The script installs them
into `~/.local` and points the desktop entry at the installed icon with an
absolute path, which KDE Wayland needs when a newly installed user icon is not
yet in its icon-theme cache. The AppImage bundles the same desktop entry and
icon.

</details>

<details>
<summary><strong>Not ported (deliberately)</strong></summary>

- The "System Python / WASM Python" switch. There is only one native path now.
- The remote WebSocket LaTeX rendering service.
- The settings dialog. The only setting left is the theme toggle.

</details>

## License

MIT. See [`LICENSE`](LICENSE).
