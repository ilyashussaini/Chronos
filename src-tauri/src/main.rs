#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use base64::{engine::general_purpose::STANDARD, Engine};
use chronos_core::{
    indexer::{IndexStatus, Indexer},
    semantic::Mode,
    Archive, Hit,
};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

struct AppState {
    archive: Arc<Mutex<Archive>>,
    path: String,
    previous: Arc<Mutex<Option<(String, String)>>>,
    indexer: Indexer,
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
    stream_id: String,
    tolerance: u8,
) -> Reply<String> {
    let previous = state.previous.clone();
    let indexer = state.indexer.clone();
    let archive = state.archive.clone();
    worker(move || {
        let from_base64 = |s: String| STANDARD.decode(s).map_err(|e| e.to_string());
        let png = from_base64(png)?;
        let thumb = from_base64(thumb)?;
        let mut last = previous.lock().map_err(|_| "Capture state unavailable")?;
        let reference = {
            let db = archive.lock().map_err(|_| "Archive unavailable")?;
            db.attempt().map_err(|e| e.to_string())?;
            db.reference_frame(last.as_ref(), &stream_id)
        };
        use chronos_core::capture::{compress, decode, duplicate};
        let pixels = decode(&png).map_err(|e| e.to_string())?;
        if let Some(old) = reference {
            if duplicate(
                &decode(&old).map_err(|e| e.to_string())?,
                &pixels,
                tolerance,
            ) {
                archive
                    .lock()
                    .map_err(|_| "Archive unavailable")?
                    .skip()
                    .map_err(|e| e.to_string())?;
                return Ok(String::new());
            }
        }
        let stored = compress(&png, pixels).map_err(|e| e.to_string())?;
        let text = chronos_core::recognize(&png).map_err(|e| format!("{e:#}"))?;
        let mut db = archive.lock().map_err(|_| "Archive is unavailable")?;
        let id = db
            .save(&stored, &thumb, stamp, &source, &text)
            .map_err(|e| e.to_string())?;
        *last = Some((stream_id, id.clone()));
        indexer.notify();
        Ok(id)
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
    mode: Option<Mode>,
) -> Reply<Vec<Hit>> {
    let archive = state.archive.clone();
    let indexer = state.indexer.clone();
    worker(move || {
        indexer
            .search(
                &archive,
                &query,
                mode.unwrap_or(Mode::Hybrid),
                start,
                end,
                offset,
            )
            .map_err(|e| format!("{e:#}"))
    })
    .await
}
#[tauri::command]
async fn index_status(state: State<'_, AppState>) -> Reply<IndexStatus> {
    let indexer = state.indexer.clone();
    access(state, move |db| indexer.status(db)).await
}
#[tauri::command]
async fn storage_stats(state: State<'_, AppState>) -> Reply<(u64, u64, u64, u64)> {
    access(state, |db| db.storage_stats()).await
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
fn set_window_protection(window: tauri::WebviewWindow, exclude: bool) -> Reply<Option<String>> {
    apply_window_protection(&window, exclude)?;
    // Chromium can expose the decimal HWND in a window:<id>:<flags> label.
    #[cfg(windows)]
    return Ok(Some((window.hwnd().map_err(|e| e.to_string())?.0 as usize).to_string()));
    #[cfg(not(windows))]
    Ok(None)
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
            let archive=Arc::new(Mutex::new(archive));
            let indexer=Indexer::start(archive.clone(),app.path().resource_dir()?.join("semantic"));
            app.manage(AppState {
                indexer, archive, previous:Default::default(),
                path: path.display().to_string(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![storage_stats,index_status, location, set_window_protection, ready, store, search, count, image, erase])
        .run(tauri::generate_context!())
        .expect("Could not start Chronos. Check the archive directory and close any other Chronos instance.");
}
