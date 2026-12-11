//! Browser entry point.  Built as a `cdylib` with `wasm-bindgen`; see `web/`.

use wasm_bindgen::prelude::*;

use crate::app::ErrorApp;

/// Marker set on eframe's hidden IME `<input>` so [`set_keyboard_numeric`] can
/// find it without depending on its position in the DOM.
const TEXT_AGENT_ATTRIBUTE: &str = "data-egui-text-agent";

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
        let canvas_for_input = canvas.clone();
        self.runner
            .start(
                canvas,
                options,
                Box::new(|cc| Ok(Box::new(ErrorApp::new(cc)))),
            )
            .await?;
        configure_text_agent(&canvas_for_input);
        Ok(())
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

/// Tag eframe's hidden text input and stop it from advertising a text
/// keyboard by default.  The actual keyboard type is chosen per widget in
/// [`set_keyboard_numeric`].
fn configure_text_agent(canvas: &web_sys::HtmlCanvasElement) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(input) = canvas
        .next_element_sibling()
        .filter(|element| element.tag_name().eq_ignore_ascii_case("INPUT"))
        .or_else(|| document.query_selector("input").ok().flatten())
    else {
        return;
    };

    let _ = input.set_attribute(TEXT_AGENT_ATTRIBUTE, "");
    let _ = input.set_attribute("autocomplete", "off");
    let _ = input.set_attribute("autocorrect", "off");
    let _ = input.set_attribute("spellcheck", "false");
    set_input_mode(&input, "text", "enter");
}

/// Pick the on-screen keyboard for the focused text field.
///
/// `numeric` selects the decimal keypad (digits plus a separator), which is
/// what the value and uncertainty fields need.  The equation field keeps the
/// normal keyboard.
pub(crate) fn set_keyboard_numeric(numeric: bool) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Ok(Some(input)) = document.query_selector("input[data-egui-text-agent]") else {
        return;
    };
    let mode = if numeric { "decimal" } else { "text" };
    let hint = if numeric { "done" } else { "enter" };
    if set_input_mode(&input, mode, hint) {
        // iOS ignores inputmode changes while the keyboard is open, so make it
        // re-read the attribute.  This only runs when the field type changes.
        refresh_text_input_keyboard();
    }
}

fn set_input_mode(input: &web_sys::Element, mode: &str, hint: &str) -> bool {
    if input.get_attribute("inputmode").as_deref() == Some(mode) {
        return false;
    }
    let _ = input.set_attribute("inputmode", mode);
    let _ = input.set_attribute("enterkeyhint", hint);
    true
}

/// Ask the loader in `web/index.html` to blur and refocus eframe's text agent
/// so a changed `inputmode` is picked up by the on-screen keyboard.
fn refresh_text_input_keyboard() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(refresh) = js_sys::Reflect::get(
        &window,
        &wasm_bindgen::JsValue::from_str("__errorsRefreshTextInput"),
    ) else {
        return;
    };
    if let Some(refresh) = refresh.dyn_into::<js_sys::Function>().ok() {
        let _ = refresh.call0(&wasm_bindgen::JsValue::NULL);
    }
}
