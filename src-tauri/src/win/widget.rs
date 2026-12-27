use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};

use super::error::{AppError, AppResult};
use super::i18n::tr;

pub const WIDGET_LABEL: &str = "taskbar-widget";
const DEFAULT_WIDTH: u32 = 320;

#[derive(Clone, Debug)]
pub struct WidgetCfg {
    pub enabled: bool,
    pub align: String,
    pub overlay: bool,
}

impl Default for WidgetCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            align: "center".to_string(),
            overlay: true,
        }
    }
}

/// Returns (monitor_left, monitor_right, monitor_bottom, work_left, work_right, work_bottom)
/// of the primary monitor in physical pixels.
fn screen_metrics() -> (i32, i32, i32, i32, i32, i32) {
    unsafe {
        let pt = POINT { x: 0, y: 0 };
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) != 0 {
            (
                mi.rcMonitor.left,
                mi.rcMonitor.right,
                mi.rcMonitor.bottom,
                mi.rcWork.left,
                mi.rcWork.right,
                mi.rcWork.bottom,
            )
        } else {
            (0, 1920, 1080, 0, 1920, 1040)
        }
    }
}

/// Computes (x, y, width, height) in physical pixels for the widget window.
pub fn layout(cfg: &WidgetCfg, width: u32) -> (i32, i32, u32, u32) {
    let (_ml, _mr, mb, wl, wr, wb) = screen_metrics();
    let taskbar_h = (mb - wb).clamp(0, 120);
    let h = if cfg.overlay {
        if taskbar_h >= 24 {
            taskbar_h as u32
        } else {
            48
        }
    } else {
        44
    };
    let y = if cfg.overlay {
        mb - h as i32
    } else {
        wb - h as i32 - 4
    };
    let margin = 10;
    let x = match cfg.align.as_str() {
        "left" => wl + margin,
        "right" => wr - width as i32 - margin,
        _ => wl + (wr - wl - width as i32) / 2,
    };
    (x, y, width, h)
}

pub fn apply(app: &AppHandle, cfg: &WidgetCfg, width: u32) -> AppResult<()> {
    if !cfg.enabled {
        if let Some(w) = app.get_webview_window(WIDGET_LABEL) {
            let _ = w.close();
        }
        return Ok(());
    }
    let width_logical = if width == 0 {
        DEFAULT_WIDTH
    } else {
        width.clamp(120, 1600)
    };
    // Width comes from the widget's CSS pixels (logical); convert to physical pixels
    // using the window's actual DPI scale factor when the window already exists.
    let scale = app
        .get_webview_window(WIDGET_LABEL)
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.0);
    let width_phys = ((width_logical as f64) * scale).round() as u32;
    let (x, y, w, h) = layout(cfg, width_phys);

    if let Some(win) = app.get_webview_window(WIDGET_LABEL) {
        let _ = win.set_size(PhysicalSize::new(w, h));
        let _ = win.set_position(PhysicalPosition::new(x, y));
        let _ = win.set_ignore_cursor_events(true);
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(app, WIDGET_LABEL, WebviewUrl::App("?view=taskbar".into()))
        .title("TaskPilot Widget")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .shadow(false)
        .visible(false)
        .inner_size(w as f64, h as f64)
        .build()
        .map_err(|e| {
            AppError::internal(tr(
                &format!("Не удалось создать окно виджета: {}", e),
                &format!("Failed to create the widget window: {}", e),
            ))
        })?;
    let _ = win.set_size(PhysicalSize::new(w, h));
    let _ = win.set_position(PhysicalPosition::new(x, y));
    let _ = win.set_ignore_cursor_events(true);
    let _ = win.show();
    Ok(())
}
