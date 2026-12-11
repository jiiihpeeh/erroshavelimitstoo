// Typst is the rendering backend on both native and wasm.

pub mod app;
pub mod export;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod preview;
pub mod propagation;
pub mod typstview;

#[cfg(target_arch = "wasm32")]
pub(crate) mod web;
