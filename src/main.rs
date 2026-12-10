#[cfg(not(target_arch = "wasm32"))]
use erroshavelimitstoo::app::ErrorApp;

fn main() -> eframe::Result<()> {
    // Use the session's native Wayland compositor when one is available and
    // fall back to X11/XWayland automatically.  A few broken Wayland/EGL
    // drivers exist; ERRORS_FORCE_X11=1 keeps the old XWayland workaround.
    #[cfg(target_os = "linux")]
    if std::env::var_os("ERRORS_FORCE_X11").is_some() {
        std::env::remove_var("WAYLAND_DISPLAY");
        std::env::remove_var("WAYLAND_SOCKET");
    }

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Errors Have Limits Too")
        .with_app_id("erroshavelimitstoo")
        .with_inner_size([980.0, 900.0])
        .with_min_inner_size([480.0, 640.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../web/icon-192.png")) {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        // The math renderer emits outlined glyph meshes.  MSAA removes the
        // stair-stepping that egui's mesh path cannot feather on its own.
        multisampling: 4,
        // A restored window size can be below the minimum; start from the
        // requested size instead.  The equation/theme settings are still
        // persisted by the app itself.
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "Errors Have Limits Too",
        options,
        Box::new(|cc| Ok(Box::new(ErrorApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
