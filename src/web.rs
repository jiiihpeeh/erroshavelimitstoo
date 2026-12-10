//! Browser entry point.  Built as a `cdylib` with `wasm-bindgen`; see `web/`.

use wasm_bindgen::prelude::*;

use crate::app::ErrorApp;

/// Handle used by the JavaScript loader in `web/index.html`.
#[wasm_bindgen]
pub struct WebHandle {
    runner: eframe::WebRunner,
}

#[wasm_bindgen]
impl WebHandle {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        eframe::WebLogger::init(log::LevelFilter::Info).ok();
        Self {
            runner: eframe::WebRunner::new(),
        }
    }

    /// Start the egui app on a canvas.  Called once from JavaScript.
    pub async fn start(&self, canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
        let mut options = eframe::WebOptions::default();
        // Stay on WebGL in the browser.  WebGPU is not available everywhere,
        // and the wasm build normally excludes the native wgpu feature.
        options.renderer = eframe::Renderer::Glow;
        self.runner
            .start(
                canvas,
                options,
                Box::new(|cc| Ok(Box::new(ErrorApp::new(cc)))),
            )
            .await
    }

    pub fn destroy(&self) {
        self.runner.destroy();
    }

    pub fn has_panicked(&self) -> bool {
        self.runner.has_panicked()
    }

    pub fn panic_message(&self) -> Option<String> {
        self.runner.panic_summary().map(|s| s.message())
    }
}
