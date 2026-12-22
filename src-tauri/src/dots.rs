//! The on-screen target: a small window per mouse macro that the user drags to
//! where the macro should click.

use crate::engine::Kind;
use tauri::{
    AppHandle, LogicalPosition, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

pub const SIZE: f64 = 48.0;

pub fn label(kind: Kind) -> &'static str {
    if kind == Kind::Right { "dot-right" } else { "dot-left" }
}

pub fn kind(label: &str) -> Option<Kind> {
    match label {
        "dot-left" => Some(Kind::Left),
        "dot-right" => Some(Kind::Right),
        _ => None,
    }
}

pub fn window(app: &AppHandle, kind: Kind) -> Option<WebviewWindow> {
    app.get_webview_window(label(kind))
}

/// Creates the hidden windows. Must run during setup, see `WebviewWindowBuilder`.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    for kind in [Kind::Left, Kind::Right] {
        let window = WebviewWindowBuilder::new(app, label(kind), WebviewUrl::App("dot.html".into()))
            .title("AnyKey target")
            .inner_size(SIZE, SIZE)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .skip_taskbar(true)
            .focused(false)
            .accept_first_mouse(true)
            .visible(false)
            .build()?;
        let _ = window.set_always_on_top(true);
    }
    Ok(())
}

/// The point under the middle of the window, in the units that clicks use.
pub fn center(window: &WebviewWindow) -> Option<(i32, i32)> {
    let (at, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
    // macOS places clicks in points, other systems in pixels.
    let scale = if cfg!(target_os = "macos") { window.scale_factor().ok()? } else { 1.0 };
    let middle = |start: i32, size: u32| ((f64::from(start) + f64::from(size) / 2.0) / scale).round() as i32;
    Some((middle(at.x, size.width), middle(at.y, size.height)))
}

pub fn place(window: &WebviewWindow, (x, y): (i32, i32)) {
    let _ = if cfg!(target_os = "macos") {
        window.set_position(LogicalPosition::new(f64::from(x) - SIZE / 2.0, f64::from(y) - SIZE / 2.0))
    } else {
        let half = window.outer_size().map_or(24, |s| s.width as i32 / 2);
        window.set_position(PhysicalPosition::new(x - half, y - half))
    };
}

/// A free spot next to the main window, for a target that was never placed.
pub fn default_spot(app: &AppHandle, kind: Kind) -> (i32, i32) {
    let Some(main) = app.get_webview_window("main") else { return (100, 200) };
    let Some((x, y)) = center(&main) else { return (100, 200) };
    let scale = if cfg!(target_os = "macos") { 1.0 } else { main.scale_factor().unwrap_or(1.0) };
    let shift = |points: f64| (points * scale) as i32;
    let down = if kind == Kind::Right { shift(70.0) } else { 0 };
    ((x - shift(260.0)).max(shift(40.0)), y + down)
}
