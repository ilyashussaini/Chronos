# Chronos — Local-First Searchable Digital Memory

Chronos helps you find something you saw on screen. Start a session, choose a window or display, and search its visible text later. Each result opens the original screenshot and shows its capture time and available source label. Chronos opens with capture off on every launch.

![Real keyword result from the synthetic observatory document in the Chromium integration test](docs/synthetic-search.png)

## Run on Windows

Use a Windows 11 x64 PC with the current Microsoft Edge WebView2 Runtime. The portable ZIP accompanying this project contains an unsigned, cross-compiled Windows executable. Its first launch and native picker still need verification on Windows.

1. Install Tesseract 5 with English language data. A typical installation puts the executable in `C:\Program Files\Tesseract-OCR`. Chronos also checks directories on your PATH.
2. Install or update Microsoft Edge WebView2 Evergreen Runtime if needed. Both prerequisites are free. The following commands use Windows Package Manager.

   ```powershell
   winget install --exact --id UB-Mannheim.TesseractOCR
   winget install --exact --id Microsoft.EdgeWebView2Runtime
   ```

3. Extract **all** files from `Chronos-Windows-x64.zip` into a folder. Keep `WebView2Loader.dll` beside `Chronos.exe`. Double-click `Chronos.exe`.
4. Open **Preferences** to see the absolute archive path and adjust the interval. The default is 30 seconds. Choose **Start capture**, review the sensitive-content notice, and choose a source in the picker.

### Build from source

Install current Rust stable with the MSVC toolchain, Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK, Node.js 22.13+ (or Node 24 LTS), and the runtime prerequisites above. From the directory containing `package.json` run the following.

```powershell
npm ci
npm run tauri dev
```

To produce an NSIS installer on Windows, run `npm run tauri build`. Tauri places it under `src-tauri/target/release/bundle/nsis/`. Dependency installation and initial compilation require internet access. The installed application performs capture, OCR and search locally. The Windows installer build has not been exercised here.

## Try the complete workflow on Windows

1. Launch Chronos. Confirm **Capture off**. Open `examples/observatory.html` in a separate browser window with only the synthetic page visible. The same sample ships in the portable ZIP.
2. Click **Start capture**, acknowledge the notice, and explicitly select that window. Bring the document into view. The first frame is sampled immediately after the source is ready.
3. Confirm **Recording**, then wait for a thumbnail and capture timestamp. Click **Stop**. Leave the document visible for another interval and confirm the count stays fixed. A frame already submitted to OCR can finish after stopping.
4. Search for **marigold telescope**. Open the matching result, choose **Actual size**, and read **Juniper Meridian** in the image. Check the local date filter against the capture date.
5. Close Chronos completely and relaunch it. Confirm capture is off. Search for **Juniper Meridian** and reopen the same screenshot.
6. Choose **Delete capture** and confirm. The result should disappear. Check the `captures` folder under the path shown in Preferences. If several frames were saved, each is a separate capture. Delete the others or use **Delete all history** in a disposable archive.
7. Separately exercise picker cancellation, **Pause**, **Resume capture**, and the source window closing. Pause releases the source. Resume requires a fresh selection. Test display capture with only synthetic content visible to verify how the installed Windows/WebView2 versions handle Chronos window exclusion.

### Take a screenshot of Chronos on Windows

With **Capture off**, open **Preferences → Window screenshots** and enable **Allow screenshots of Chronos while capture is stopped**. Wait for **Chronos is visible in screenshots**, then press **Win+Shift+S**. Anything visible in Chronos, including a viewed screenshot, can now appear in a snip or screen share. The setting is saved locally and defaults to off.

For a native check, use a synthetic document and take the same snip with the setting off, on, during a display capture, while paused, and after Stop. Chronos should appear only in the two stopped cases with the setting on. During display capture, keep part of the Chronos window over the document, wait for indexing, then inspect the saved frame for exclusion of that window. Close the consent dialog without sharing and verify that the stopped preference also returns.

## Architecture and data flow

| Component | Responsibility |
| --- | --- |
| React and TypeScript in `src/` | Consent, source selection, capture lifecycle, timeline, search, date filtering, viewer and deletion |
| WebView2 and Canvas | A user gesture invokes `getDisplayMedia` with audio disabled. Canvas samples the granted video track and asynchronously encodes an original-resolution PNG and a small JPEG thumbnail. |
| Tauri commands in `src-tauri/src/main.rs` | Local IPC, app-data directory discovery, Windows window protection and dispatch to blocking workers |
| Rust in `core/src/lib.rs` | Local Tesseract process, PNG file storage, metadata, thumbnail storage, SQLite transactions and FTS5 queries |

The session sends at most one frame through encoding and OCR at a time. A worker supplies the image to Tesseract through an anonymous temporary file attached to standard input. English sparse-text recognition produces the text stored with the capture. The next interval begins after indexing finishes. This caps backlog on a slow machine. Search and image reads can run while OCR is working.

Each capture has a UUID, a millisecond Unix timestamp, a relative PNG path, available source metadata, recognized text and a JPEG thumbnail. A SQLite trigger updates the external-content FTS5 index in the same transaction as the capture row. Keyword searches quote each term, combine terms with AND, rank by BM25, and return an excerpt. Browsing without keywords uses a descending timestamp index. A local calendar date maps to a half-open time range between successive local midnights. The UI requests 24 results and one lookahead row per page.

## Privacy and deletion

- The source picker grants access for the current session. Pause and stop release the video tracks immediately. A generation counter discards a late picker result or a frame still being encoded. A frame already handed to the OCR worker may complete.
- Before a session, users must acknowledge that passwords, private conversations, other people's activity and sensitive information should be kept out of the selected source.
- Chronos sets display affinity only on its own main window. By default Windows receives WDA_EXCLUDEFROMCAPTURE. The stopped screenshot preference requests WDA_NONE. Before the source picker opens, Chronos requests exclusion and checks it with GetWindowDisplayAffinity. Failure blocks capture. The exclusion stays in effect during selection, recording and pause. After stop or picker cancellation the stopped preference applies again. Capture respects what the OS and sharing runtime make available. Protected content may appear blank.
- Preferences shows the actual local data directory, typically `%LOCALAPPDATA%\dev.chronos.memory`. It contains `archive.sqlite3`, an archive lock, and UUID-named PNGs under `captures\`. The index and thumbnails live in SQLite. The local WebView preference stores the interval.
- Deletion stops sampling, waits for any submitted frame, removes database and FTS entries, and reconciles image files. SQLite and FTS secure deletion are enabled. A single-process archive lock prevents overlapping file reconciliation. Startup removes orphaned UUID images left after an interrupted save or deletion.
- The archive is readable by processes with access to your Windows account. Use normal account and device protections. Deletion applies to the live archive. Backups, filesystem snapshots, swap and independent copies have their own retention.
- Chronos has no capture upload, cloud OCR, analytics, telemetry, account system, clipboard, microphone, keyboard monitoring or startup recorder. The app bundles its frontend assets. Repository ignore rules exclude runtime history, databases, images, secret files and build products. Only the explicitly named synthetic test image, synthetic demo screenshot and app icon are allowed image assets.

## Verification performed

| Check | Observed result |
| --- | --- |
| TypeScript and Vite production build | Passed |
| Session lifecycle tests | 4 passed. Covered explicit start, pause releasing the stream, stop during source selection or encoding, picker denial and OCR failure. |
| Rust integration tests with Tesseract 5.5.0 and bundled SQLite | 4 passed. Covered actual OCR, snippet retrieval, BM25 ordering, quoted input, date boundaries, pagination, reopened storage, original image bytes, individual deletion, all-history deletion, orphan cleanup and archive locking. |
| Chromium workflow on Linux | Passed. Launched the production UI, acknowledged consent, automatically selected a named synthetic browser tab, captured it through a real media track, ran OCR, stopped, searched, opened the full image, restarted the browser, searched again and deleted the result and PNG. |
| Windows x64 release build | Cross-compiled successfully. Inspected the PE executable, WebView2 loader dependency and embedded frontend asset names. |
| Screenshot preference on Linux | Passed with simulated Win32 affinity calls. Checked default exclusion, opt-in and reload, disabling the preference, failure blocking the picker, consent cancellation, protected selection and recording, pause, and restoration on stop. |
| Native Windows acceptance | Pending. Check first launch, WebView2 picker and OS indicators, window/display selection, protected content, window exclusion and NSIS installation on Windows. |

The Chromium workflow uses a test-only local bridge in place of Tauri IPC. It invokes the production Rust OCR and archive implementation on a temporary directory. The bridge and automatic tab selection are confined to tests. The screenshot above was taken during that run.

Run the core checks from the repository root with Rust, Node and Tesseract English data installed.

```sh
npm ci
npm run build
npm test
cargo test --locked --manifest-path core/Cargo.toml
```

To repeat the Linux workflow, install Python Playwright and Chromium. The script uses a system `chromium`, an executable specified by `CHROMIUM`, or Playwright's installed Chromium. It serves only the frontend build on a temporary loopback port.

```sh
cargo build --locked --manifest-path core/Cargo.toml --example smoke_bridge
python tests/workflow.py
```

## Engineering decisions for interviews

- **Consent is a resource lifetime.** The only way to acquire a track is the system-mediated picker after a click. Releasing the track and invalidating pending asynchronous work makes pause and stop meaningful at different stages of the pipeline.
- **Backpressure is part of capture design.** Serializing frame processing bounds memory and OCR concurrency. The tradeoff is a longer effective interval for complex screens. PNG preserves small text, while thumbnails and pagination keep full-resolution images out of timeline queries.
- **FTS5 fits the retrieval problem.** Text already extracted from a screenshot can be located cheaply with a local inverted index. BM25 ranks keyword matches. The source, timestamp and image give a user context to judge a result.
- **A database transaction cannot atomically commit an image file.** Chronos writes the PNG before committing its row. Deletion commits the row removal before removing orphaned files. A single owner and startup reconciliation handle interruptions at those boundaries.
- **Keep the installation small in moving parts.** Tauri connects the system webview to Rust. Tesseract supplies the processing engine as an installed executable, so users do not need a Python runtime or a background service. The test adapter lets the Linux suite exercise those same storage and OCR functions.

## Current limits

Windows x64 is the target. English OCR quality depends on text size, contrast, language and layout. Source labels depend on the picker and may identify only a window, tab or display type. Minimized, restricted or closed sources can stop producing usable frames. Display capture includes the visible content of that display.

Full-resolution PNGs can consume substantial disk space over long sessions. The MVP has manual deletion and configurable sampling. It does not deduplicate frames, enforce a storage quota, encrypt its own database or perform semantic search. Base64 IPC makes large frames more memory-intensive. No throughput, storage-saving or latency benchmarks have been measured.
