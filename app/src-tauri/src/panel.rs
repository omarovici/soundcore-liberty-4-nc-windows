//! The small quick-controls window that opens from the tray icon.

use parking_lot::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalRect, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const LABEL: &str = "panel";
const WIDTH: f64 = 372.0;
const DEFAULT_HEIGHT: f64 = 590.0;
const MIN_HEIGHT: f64 = 200.0;
/// Gap between the panel and the edges of the usable screen area.
const MARGIN: f64 = if cfg!(target_os = "macos") { 8.0 } else { 12.0 };
/// Clicking the tray icon first takes focus away from an open panel, which hides it. A click
/// that arrives this soon afterwards means "close", not "open again".
const REOPEN_GUARD: Duration = Duration::from_millis(400);

pub struct PanelState {
    /// Height the interface asked for, in logical pixels.
    height: Mutex<f64>,
    /// Centre of the tray icon, in physical pixels.
    anchor: Mutex<Option<(f64, f64)>>,
    hidden_at: Mutex<Option<Instant>>,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            height: Mutex::new(DEFAULT_HEIGHT),
            anchor: Mutex::new(None),
            hidden_at: Mutex::new(None),
        }
    }
}

/// Usable screen area (without the taskbar), in physical pixels.
#[derive(Debug, Clone, Copy)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl From<&PhysicalRect<i32, u32>> for Area {
    fn from(r: &PhysicalRect<i32, u32>) -> Self {
        Self {
            x: f64::from(r.position.x),
            y: f64::from(r.position.y),
            width: f64::from(r.size.width),
            height: f64::from(r.size.height),
        }
    }
}

/// Places the panel next to the tray icon and keeps it inside the usable area, for a taskbar
/// on any edge of the screen.
fn place(area: Area, width: f64, height: f64, anchor: (f64, f64), margin: f64) -> (f64, f64) {
    let left = area.x + margin;
    let right = (area.x + area.width - width - margin).max(left);
    let top = area.y + margin;
    let bottom = (area.y + area.height - height - margin).max(top);

    let x = (anchor.0 - width / 2.0).clamp(left, right);
    let y = if anchor.1 < area.y + area.height / 2.0 { top } else { bottom };
    (x, y)
}

pub fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Quick controls")
        .inner_size(WIDTH, DEFAULT_HEIGHT)
        .decorations(false)
        .shadow(true)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;
    #[cfg(target_os = "macos")]
    round_corners(&win)?;
    Ok(win)
}

/// Windows without a title bar have square corners on macOS. Clip this one like a system panel, and
/// let the shadow follow the new shape. Runs on the main thread, during setup.
#[cfg(target_os = "macos")]
fn round_corners(win: &WebviewWindow) -> tauri::Result<()> {
    use objc2_app_kit::{NSColor, NSWindow};
    use objc2_quartz_core::kCACornerCurveContinuous;

    const RADIUS: f64 = 26.0;
    // SAFETY: Tauri returns the live NSWindow of this webview.
    let window = unsafe { &*win.ns_window()?.cast::<NSWindow>() };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    if let Some(view) = window.contentView() {
        view.setWantsLayer(true);
        if let Some(layer) = view.layer() {
            layer.setCornerRadius(RADIUS);
            // SAFETY: a constant string that QuartzCore provides.
            layer.setCornerCurve(unsafe { kCACornerCurveContinuous });
            layer.setMasksToBounds(true);
        }
    }
    window.invalidateShadow();
    Ok(())
}

fn layout(app: &AppHandle, win: &WebviewWindow) -> tauri::Result<()> {
    let state = app.state::<PanelState>();
    let anchor = *state.anchor.lock();
    let wanted = *state.height.lock();

    let monitor = match anchor {
        Some((x, y)) => app.monitor_from_point(x, y)?,
        None => None,
    };
    let Some(monitor) = monitor.or(app.primary_monitor()?) else {
        return Ok(());
    };

    let scale = monitor.scale_factor();
    let area = Area::from(monitor.work_area());
    let anchor = anchor.unwrap_or((area.x + area.width, area.y + area.height));
    let available = area.height / scale - 2.0 * MARGIN;
    let height = wanted.min(available).max(MIN_HEIGHT);

    let (x, y) = place(area, WIDTH * scale, height * scale, anchor, MARGIN * scale);
    let position = PhysicalPosition::new(x.round() as i32, y.round() as i32);
    // Move first: the new monitor's scale factor then applies to the logical size.
    win.set_position(position)?;
    win.set_size(LogicalSize::new(WIDTH, height))?;
    // And again: macOS keeps the bottom edge in place when a window grows.
    win.set_position(position)
}

pub fn toggle(app: &AppHandle, anchor: (f64, f64)) {
    let Some(win) = app.get_webview_window(LABEL) else {
        return;
    };
    let state = app.state::<PanelState>();
    let just_hidden = state
        .hidden_at
        .lock()
        .is_some_and(|at| at.elapsed() < REOPEN_GUARD);

    if win.is_visible().unwrap_or(false) {
        hide(app);
    } else if !just_hidden {
        *state.anchor.lock() = Some(anchor);
        let _ = layout(app, &win);
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        if win.is_visible().unwrap_or(false) {
            *app.state::<PanelState>().hidden_at.lock() = Some(Instant::now());
            let _ = win.hide();
        }
    }
}

pub fn resize(app: &AppHandle, height: f64) -> tauri::Result<()> {
    if !height.is_finite() {
        return Ok(());
    }
    *app.state::<PanelState>().height.lock() = height;
    match app.get_webview_window(LABEL) {
        Some(win) => layout(app, &win),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f64 = 372.0;
    const H: f64 = 590.0;

    fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
        Area { x, y, width, height }
    }

    #[test]
    fn sits_above_a_bottom_taskbar() {
        let (x, y) = place(area(0.0, 0.0, 1920.0, 1032.0), W, H, (1700.0, 1056.0), 12.0);
        assert_eq!((x, y), (1514.0, 430.0));
    }

    #[test]
    fn stays_on_screen_when_the_icon_is_in_the_corner() {
        let (x, _) = place(area(0.0, 0.0, 1920.0, 1032.0), W, H, (1910.0, 1056.0), 12.0);
        assert_eq!(x, 1920.0 - W - 12.0);
    }

    #[test]
    fn opens_below_a_top_taskbar() {
        let (_, y) = place(area(0.0, 48.0, 1920.0, 1032.0), W, H, (1700.0, 24.0), 12.0);
        assert_eq!(y, 60.0);
    }

    #[test]
    fn opens_beside_a_left_taskbar() {
        let (x, y) = place(area(62.0, 0.0, 1858.0, 1080.0), W, H, (31.0, 1000.0), 12.0);
        assert_eq!((x, y), (74.0, 478.0));
    }

    #[test]
    fn works_on_a_monitor_left_of_the_main_one() {
        let (x, y) = place(area(-1280.0, 0.0, 1280.0, 976.0), W, H, (-100.0, 1000.0), 12.0);
        assert_eq!((x, y), (-W - 12.0, 374.0));
    }

    #[test]
    fn does_not_panic_when_the_screen_is_smaller_than_the_panel() {
        let (x, y) = place(area(0.0, 0.0, 320.0, 400.0), W, H, (300.0, 420.0), 12.0);
        assert_eq!((x, y), (12.0, 12.0));
    }
}
