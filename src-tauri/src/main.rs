#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use base64::{engine::general_purpose::STANDARD, Engine};
use chronos_core::{Archive, Hit};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

struct AppState {
    archive: Arc<Mutex<Archive>>,
    path: String,
}
type Reply<T> = Result<T, String>;
async fn worker<T: Send + 'static>(job: impl FnOnce() -> Reply<T> + Send + 'static) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
}
async fn access<T: Send + 'static>(
    state: State<'_, AppState>,
    job: impl FnOnce(&mut Archive) -> anyhow::Result<T> + Send + 'static,
) -> Reply<T> {
    let archive = state.archive.clone();
    worker(move || {
        let mut guard = archive
            .lock()
            .map_err(|_| "Archive is unavailable. Restart Chronos.")?;
        job(&mut guard).map_err(|e| format!("{e:#}"))
    })
    .await
}

#[tauri::command]
fn location(state: State<AppState>) -> String {
    state.path.clone()
}
#[tauri::command]
async fn ready() -> Reply<()> {
    worker(|| chronos_core::check_ocr().map_err(|e| format!("{e:#}"))).await
}
#[tauri::command]
async fn store(
    state: State<'_, AppState>,
    png: String,
    thumb: String,
    stamp: i64,
    source: String,
) -> Reply<String> {
    let archive = state.archive.clone();
    worker(move || {
        let decode = |s: String| STANDARD.decode(s).map_err(|e| e.to_string());
        let png = decode(png)?;
        let thumb = decode(thumb)?;
        let text = chronos_core::recognize(&png).map_err(|e| format!("{e:#}"))?;
        let mut db = archive.lock().map_err(|_| "Archive is unavailable")?;
        db.save(&png, &thumb, stamp, &source, &text)
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn search(
    state: State<'_, AppState>,
    query: String,
    start: Option<i64>,
    end: Option<i64>,
    offset: u32,
) -> Reply<Vec<Hit>> {
    access(state, move |db| db.search(&query, start, end, offset)).await
}
#[tauri::command]
async fn count(state: State<'_, AppState>) -> Reply<u64> {
    access(state, |db| db.count()).await
}
#[tauri::command]
async fn image(state: State<'_, AppState>, id: String, small: bool) -> Reply<String> {
    access(state, move |db| Ok(STANDARD.encode(db.image(&id, small)?))).await
}
#[tauri::command]
async fn erase(state: State<'_, AppState>, id: Option<String>) -> Reply<()> {
    access(state, move |db| db.delete(id.as_deref())).await
}

#[tauri::command]
fn set_window_protection(window: tauri::WebviewWindow, exclude: bool) -> Reply<()> {
    apply_window_protection(&window, exclude)
}

#[cfg(windows)]
fn apply_window_protection(window: &tauri::WebviewWindow, exclude: bool) -> Reply<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowDisplayAffinity, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let handle = window.hwnd().map_err(|e| e.to_string())?;
    let requested = if exclude {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    let mut affinity = 0;
    // Both calls target only the top-level window belonging to this webview.
    unsafe {
        if SetWindowDisplayAffinity(handle.0, requested) == 0
            || GetWindowDisplayAffinity(handle.0, &mut affinity) == 0
        {
            return Err(format!(
                "Windows could not confirm screenshot protection: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    if affinity != requested {
        return Err("Windows did not confirm the requested screenshot setting.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn apply_window_protection(_: &tauri::WebviewWindow, _: bool) -> Reply<()> {
    Err("Window capture protection requires Windows.".into())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let path = app.path().app_local_data_dir()?;
            let archive = Archive::open(&path)?;
            let window = app.get_webview_window("main").expect("configured main window");
            // Start private before the webview loads its saved idle preference.
            let _ = apply_window_protection(&window, true);
            app.manage(AppState {
                archive: Arc::new(Mutex::new(archive)),
                path: path.display().to_string(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![location, set_window_protection, ready, store, search, count, image, erase])
        .run(tauri::generate_context!())
        .expect("Could not start Chronos. Check the archive directory and close any other Chronos instance.");
}
