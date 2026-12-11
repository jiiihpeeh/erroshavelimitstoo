//! Browser entry point.  Built as a `cdylib` with `wasm-bindgen`; see `web/`.

use std::cell::{Cell, RefCell};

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
/// normal keyboard.  The attribute must be set before eframe focuses its hidden
/// input; blurring and refocusing it to apply a change can leave mobile
/// keyboards closed.
pub(crate) fn set_keyboard_numeric(numeric: bool) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Ok(Some(input)) = document.query_selector("input[data-egui-text-agent]") else {
        return;
    };
    let mode = if numeric { "decimal" } else { "text" };
    let hint = if numeric { "done" } else { "enter" };
    set_input_mode(&input, mode, hint);
}

fn set_input_mode(input: &web_sys::Element, mode: &str, hint: &str) {
    if input.get_attribute("inputmode").as_deref() == Some(mode) {
        return;
    }
    let _ = input.set_attribute("inputmode", mode);
    let _ = input.set_attribute("enterkeyhint", hint);
}

// ---------------------------------------------------------------------------
// Native mobile text editor
//
// eframe's hidden `<input>` is unreliable on mobile browsers (especially
// Firefox for Android): it cannot delete text that already existed before
// editing started, and its focus juggling makes the keyboard flicker or stay
// closed.  On touch devices the app therefore draws read-only fields and opens
// a real, visible `<input>` over the field that is being edited.  Native text
// editing then handles focus, the keyboard layout, selection and Backspace.
// ---------------------------------------------------------------------------

thread_local! {
    static EGUI_CONTEXT: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    static MOBILE_EDITOR_AVAILABLE: Cell<Option<bool>> = const { Cell::new(None) };
}

pub(crate) fn set_egui_context(ctx: egui::Context) {
    EGUI_CONTEXT.with(|slot| *slot.borrow_mut() = Some(ctx));
}

/// Called by the JavaScript editor whenever its text or state changes, so the
/// egui frame is scheduled even though egui itself does not own the keyboard.
#[wasm_bindgen]
pub fn editor_changed() {
    EGUI_CONTEXT.with(|slot| {
        if let Some(ctx) = slot.borrow().as_ref() {
            ctx.request_repaint();
        }
    });
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = __errorsOpenEditor)]
    fn js_open_editor(
        id: &str,
        value: &str,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        numeric: bool,
        background: &str,
        text: &str,
        border: &str,
        focus: &str,
    );

    #[wasm_bindgen(js_name = __errorsMoveEditor)]
    fn js_move_editor(x: f64, y: f64, width: f64, height: f64);

    #[wasm_bindgen(js_name = __errorsCloseEditor)]
    fn js_close_editor();

    #[wasm_bindgen(js_name = __errorsAcknowledgeEditor)]
    fn js_acknowledge_editor();
}

/// Whether `web/index.html` enabled the native editor (touch devices).
pub(crate) fn mobile_editor_available() -> bool {
    MOBILE_EDITOR_AVAILABLE.with(|slot| {
        if let Some(available) = slot.get() {
            return available;
        }
        let available = web_sys::window()
            .and_then(|window| {
                js_sys::Reflect::get(&window, &JsValue::from_str("__errorsMobileEditorAvailable"))
                    .ok()
            })
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        slot.set(Some(available));
        available
    })
}

pub(crate) struct EditorUpdate {
    pub id: String,
    pub value: String,
    pub done: bool,
    pub submit: bool,
    pub cancel: bool,
}

pub(crate) fn poll_editor() -> Option<EditorUpdate> {
    let window = web_sys::window()?;
    let state = js_sys::Reflect::get(&window, &JsValue::from_str("__errorsEditorState")).ok()?;
    if !state.is_object() {
        return None;
    }

    let field = |name: &str| js_sys::Reflect::get(&state, &JsValue::from_str(name)).ok();

    let id = field("id")?.as_string()?;
    if id.is_empty() {
        return None;
    }
    Some(EditorUpdate {
        id,
        value: field("value")
            .and_then(|value| value.as_string())
            .unwrap_or_default(),
        done: field("done")
            .and_then(|value| value.as_bool())
            .unwrap_or(false),
        submit: field("submit")
            .and_then(|value| value.as_bool())
            .unwrap_or(false),
        cancel: field("cancel")
            .and_then(|value| value.as_bool())
            .unwrap_or(false),
    })
}

pub(crate) fn acknowledge_editor() {
    js_acknowledge_editor();
}

pub(crate) fn close_editor() {
    js_close_editor();
}

/// Open the native editor over an egui field.  `rect` is in egui points; the
/// JavaScript side converts it to CSS pixels using the canvas zoom.
#[allow(clippy::too_many_arguments)]
pub(crate) fn open_editor(
    id: &str,
    value: &str,
    rect: egui::Rect,
    zoom: f32,
    numeric: bool,
    background: &str,
    text: &str,
    border: &str,
    focus: &str,
) {
    js_open_editor(
        id,
        value,
        f64::from(rect.min.x * zoom),
        f64::from(rect.min.y * zoom),
        f64::from(rect.width() * zoom),
        f64::from(rect.height() * zoom),
        numeric,
        background,
        text,
        border,
        focus,
    );
}

pub(crate) fn move_editor(rect: egui::Rect, zoom: f32) {
    js_move_editor(
        f64::from(rect.min.x * zoom),
        f64::from(rect.min.y * zoom),
        f64::from(rect.width() * zoom),
        f64::from(rect.height() * zoom),
    );
}
