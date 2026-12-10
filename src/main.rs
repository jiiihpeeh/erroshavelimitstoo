#[cfg(not(target_arch = "wasm32"))]
use erroshavelimitstoo::app::ErrorApp;

fn main() -> eframe::Result<()> {
    // On Linux systems that offer XWayland, prefer X11 by default.  The
    // Wayland + GLX/NVIDIA combination can fail to receive frame callbacks and
    // spin at 100% CPU even while idle; XWayland is stable and visually
    // identical for this app.  Set ERRORS_FORCE_WAYLAND=1 to opt in to native
    // Wayland (Wayland-only sessions use it automatically because DISPLAY is
    // unset).
    #[cfg(target_os = "linux")]
    if std::env::var_os("ERRORS_FORCE_WAYLAND").is_none() && std::env::var_os("DISPLAY").is_some() {
        std::env::remove_var("WAYLAND_DISPLAY");
        std::env::remove_var("WAYLAND_SOCKET");
    }

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Errors Have Limits Too")
        .with_inner_size([980.0, 900.0])
        .with_min_inner_size([360.0, 520.0]);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../web/icon-192.png"))
    {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        // The math renderer emits outlined glyph meshes.  MSAA removes the
        // stair-stepping that egui's mesh path cannot feather on its own.
        multisampling: 4,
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
