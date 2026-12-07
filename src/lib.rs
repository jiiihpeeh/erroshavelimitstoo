#[cfg(all(target_arch = "wasm32", feature = "typst-preview"))]
compile_error!(
    "typst-preview is currently a native-only feature; the web build keeps the LaTeX preview"
);

pub mod app;
pub mod export;
pub mod mathview;
pub mod preview;
pub mod propagation;

#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(feature = "typst-preview")]
pub mod typstview;
