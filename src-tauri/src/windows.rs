use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{AppHandle, LogicalPosition, LogicalSize, WebviewBuilder, WebviewUrl, WindowBuilder};

static NEXT_WINDOW: AtomicU32 = AtomicU32::new(1);

/// Creates a Coldfox window (frameless) holding the UI webview `ui-<window>`.
pub fn open_window(app: &AppHandle, private: bool) -> tauri::Result<String> {
    let label = format!("w{}", NEXT_WINDOW.fetch_add(1, Ordering::SeqCst));
    let window = WindowBuilder::new(app, &label)
        .title(if private { "Coldfox — Private" } else { "Coldfox" })
        .inner_size(1280.0, 800.0)
        .min_inner_size(640.0, 400.0)
        .decorations(false)
        .build()?;
    let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
    let ui = WebviewBuilder::new(
        format!("ui-{label}"),
        WebviewUrl::App(format!("index.html?window={label}&private={private}").into()),
    )
    .auto_resize();
    window.add_child(ui, LogicalPosition::new(0.0, 0.0), LogicalSize::new(size.width, size.height))?;
    Ok(label)
}
