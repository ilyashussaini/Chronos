# Chronos — Local-First Searchable Digital Memory

Chronos helps you find something you saw on screen. Start a session, choose a window or display, and find it later by exact words or by describing the idea you remember. Each result opens the original screenshot and shows its capture time and available source label. Chronos opens with capture off on every launch.

![Real search result from the synthetic observatory document in the Chromium integration test](docs/synthetic-search.png)

## Milestone 3 · Capture and retrieval

**Deduplication.** Each explicit source selection gets a fresh random stream ID. Chronos compares only with the last saved frame from that stream. A fresh session always saves its first frame. Equal RGB pixels skip OCR immediately. For near matches, a difference hash summarizes which of 64 neighboring brightness samples are lighter. Similar hashes can miss a changed digit, so the final check examines every color channel of every pixel. Even one channel change above the preference limit forces a save. The exact, conservative and more tolerant settings allow channel differences of 0, 1 and 4 respectively. Very faint edits within tolerance can be skipped; choose exact mode for those screens.

**Storage.** OCR reads the original PNG. Each saved image uses the smaller of that PNG and a lossless WebP encoding of its RGB pixels. Existing PNGs stay in place. Preferences reports database plus image bytes, current archive count, attempts, saves and skipped duplicates since upgrade or reset. A failed attempt may leave attempts greater than saves plus skips. Deleting all history resets these counters. Model files are outside the archive.

**Passage embeddings.** A single vector can miss a small section in a long screenshot. Chronos splits OCR on paragraph breaks and splits long paragraphs into blocks of up to 64 words. It collapses whitespace and adjacent duplicate passages. For highly fragmented OCR it groups small neighboring blocks into roughly 40 words. The original OCR remains available to FTS. The worker replaces obsolete model-version rows in the background with one packed sequence of 384-dimensional vectors per screenshot. Search compares the query with each passage, gives the screenshot its strongest score, and places that screenshot in the ranking once. Deleting the capture removes the whole vector sequence atomically.

**Try it on Windows.** Keep the bundled semantic folder beside the executable. Allow the index to finish, select a synthetic Notepad window, and leave it static for two intervals. Change one digit, stop recording, then check Preferences and open the two saved screenshots. For a long document, search by describing a topic near its end. The owner reports all eight final Windows capture acceptance tests passed on the session-fix portable build.

[Milestone 3 benchmark, limits and reproduction](benchmark/MILESTONE3.md)

## Run on Windows

Use a Windows 11 x64 PC with the current Microsoft Edge WebView2 Runtime. The portable ZIP accompanying this project contains an unsigned, cross-compiled Windows executable. Milestone 1 capture, search, the viewer and stopped-window screenshots were confirmed on Windows by the project owner. The owner also verified native launch, existing history, complete backfill and all three search modes with the Windows 0.2.0 portable build.

1. Install Tesseract 5 with English language data. A typical installation puts the executable in `C:\Program Files\Tesseract-OCR`. Chronos also checks directories on your PATH.
2. Install or update Microsoft Edge WebView2 Evergreen Runtime if needed. The ONNX Runtime DLL also uses the Microsoft Visual C++ 2015–2022 x64 Redistributable. All prerequisites are free. The following commands use Windows Package Manager.

   ```powershell
   winget install --exact --id UB-Mannheim.TesseractOCR
   winget install --exact --id Microsoft.EdgeWebView2Runtime
   winget install --exact --id Microsoft.VCRedist.2015+.x64
   ```

3. Close the old Chronos process. Extract **all** files from the new portable ZIP into a separate folder. Keep `WebView2Loader.dll` and the complete `semantic` directory beside `Chronos.exe`. Launch the new executable. It uses the existing app identifier and archive directory. No export, copy or recapture is required.
4. Open **Preferences** to see the absolute archive path and adjust the interval. The default is 30 seconds. Choose **Start capture**, review the sensitive-content notice, and choose a source in the picker.

### Search an existing archive

The portable download includes the quantized model, tokenizer and CPU runtime. First launch works offline. A background worker reads existing OCR text and adds a packed sequence of passage vectors per nonempty capture to a new SQLite table. Original screenshots, timestamps, OCR, thumbnails and FTS rows stay in place. Fresh captures appear in Keyword as soon as OCR commits. Semantic indexing follows independently. After interruption, the worker resumes from missing vectors.

**Hybrid** becomes the default when at least one vector is ready. **Keyword** searches all indexed OCR and source labels, including captures still awaiting an embedding. **Semantic** finds nearby text meanings. For the synthetic observatory document, try **marigold telescope** in Keyword and **astronomy equipment** in Semantic. The date filter works in every mode. The status beside the mode selector shows indexed captures out of captures with recognized text. An empty query always browses the timeline.

If semantic initialization fails, Keyword remains available. Extract the full ZIP, check the x64 Visual C++ runtime, and restart. The application does not fetch model files, send queries, or download replacements. ONNX Runtime telemetry is explicitly disabled at initialization. Queries and query vectors are transient. Capture vectors remain local and are deleted with their capture, including when deletion races with background inference.

### Verify the original Windows 0.2.0 portable build

Source commit `dc2efaf373177e812502db6d2bfc76db8e3a515a`. Run the following in the download folder and compare the SHA-256 digest with `07236c5c8356aa913153ee363ef8ba34df565e78548a609c7f0da51b617dde04`.

```powershell
Get-FileHash .\Chronos-0.2.0-Windows-x64.zip -Algorithm SHA256
```

The ZIP contains the CPU runtime DLL, MiniLM weights, tokenizer, Apache 2.0 model license and attribution, MIT runtime license and third-party notices under `semantic/`. The package includes only the synthetic demo and benchmark material alongside the application and documentation. The encoder opens local files with ONNX Runtime telemetry disabled. Capture still requires consent, source selection and confirmed window exclusion.

**Offline Windows acceptance**. Install the prerequisites and extract the verified ZIP first. Close Chronos completely, disconnect Wi-Fi and Ethernet, then launch Chronos. Open the included `examples/observatory.html` in a separate window. Start capture, select only that window, wait for its thumbnail, then stop. Wait for Semantic mode to become selectable. In Semantic mode search for **astronomy equipment** and open the observatory screenshot. In Keyword mode check **marigold telescope**. Close and relaunch while still disconnected and repeat the semantic query. Record pass/fail locally, then reconnect. Use only the synthetic document for this check.

### Build from source

Install current Rust stable with the MSVC toolchain, Visual Studio 2022 Build Tools with **Desktop development with C++** and a Windows SDK, Node.js 22.13+ (or Node 24 LTS), Python 3 for the one-time asset preparation script, and the runtime prerequisites above. From the directory containing `package.json` run the following.

```powershell
python scripts/prepare_model.py
npm ci
npm run tauri dev
```

To produce an NSIS installer on Windows, run `npm run tauri build`. Tauri places it under `src-tauri/target/release/bundle/nsis/`. Dependency installation and initial compilation require internet access. The preparation script retrieves two hash-pinned build inputs, a vendored Xenova all-MiniLM-L6-v2 archive from the npm registry and the official ONNX Runtime 1.22.1 wheel from PyPI. It extracts only model data, native runtime and licenses. End users do not need Python. Tauri copies these resources for dev and installer builds. The Windows installer build has not been exercised here.

## Try the complete workflow on Windows

1. Launch Chronos. Confirm **Capture off**. Open `examples/observatory.html` in a separate browser window with only the synthetic page visible. The same sample ships in the portable ZIP.
2. Click **Start capture**, acknowledge the notice, and explicitly select that window. Bring the document into view. The first frame is sampled immediately after the source is ready.
3. Confirm **Recording**, then wait for a thumbnail and capture timestamp. Click **Stop**. Leave the document visible for another interval and confirm the count stays fixed. A frame already submitted to OCR can finish after stopping.
4. Search for **marigold telescope**. Open the matching result, choose **Actual size**, and read **Juniper Meridian** in the image. Check the local date filter against the capture date.
5. Close Chronos completely and relaunch it. Confirm capture is off. Search for **Juniper Meridian** and reopen the same screenshot.
6. Choose **Delete capture** and confirm. The result should disappear. Check the `captures` folder under the path shown in Preferences. If several frames were saved, each is a separate capture. Delete the others or use **Delete all history** in a disposable archive.
7. Separately exercise picker cancellation, **Pause**, **Resume capture**, and the source window closing. Pause disables sampling and retains the authorized source. Resume continues with one click. Change source opens the picker. Stop or source loss ends authorization. Test display capture with only synthetic content visible to verify how the installed Windows/WebView2 versions handle Chronos window exclusion.

### Take a screenshot of Chronos on Windows

With **Capture off**, open **Preferences → Privacy** and enable **Allow screenshots of Chronos while capture is stopped**. Wait for **Chronos is visible in screenshots**, then press **Win+Shift+S**. Anything visible in Chronos, including a viewed screenshot, can now appear in a snip or screen share. The setting is saved locally and defaults to off.

For a native check, use a synthetic document and take the same snip with the setting off, on, during a display capture, while paused, and after Stop. Chronos should appear only in the two stopped cases with the setting on. During display capture, keep part of the Chronos window over the document, wait for indexing, then inspect the saved frame for exclusion of that window. Close the consent dialog without sharing and verify that the stopped preference also returns.

## Architecture and data flow

| Component | Responsibility |
| --- | --- |
| React and TypeScript in `src/` | Consent, source selection, capture lifecycle, timeline, search, date filtering, viewer and deletion |
| WebView2 and Canvas | A user gesture invokes `getDisplayMedia` with audio disabled. Canvas samples the granted video track and asynchronously encodes an original-resolution PNG and a small JPEG thumbnail. |
| Tauri commands in `src-tauri/src/main.rs` | Local IPC, app-data directory discovery, Windows window protection and dispatch to blocking workers |
| Rust in `core/src/lib.rs` | Local Tesseract process, lossless image storage, metadata, thumbnail storage, SQLite transactions and FTS5 queries |

The session sends at most one frame through encoding and OCR at a time. A worker supplies the image to Tesseract through an anonymous temporary file attached to standard input. English sparse-text recognition produces the text stored with the capture. The next interval begins after OCR and the capture write finish. This caps backlog on a slow machine. Search and image reads can run while OCR is working.

Each capture has a UUID, a millisecond Unix timestamp, a relative image path, available source metadata, recognized text and a JPEG thumbnail. A SQLite trigger updates the external-content FTS5 index in the same transaction as the capture row. Keyword searches quote each term, combine terms with AND, rank by BM25, and return an excerpt. Browsing without keywords uses a descending timestamp index. A local calendar date maps to a half-open time range between successive local midnights. The UI requests 24 results and one lookahead row per page.

### How the rankings work

- **Embeddings** are numerical coordinates learned from examples of related sentences. Chronos tokenizes each OCR passage up to 256 WordPiece tokens, runs a quantized six-layer English MiniLM sentence transformer on CPU, averages the token representations and normalizes the resulting 384 numbers. A query goes through the same steps. Quantization reduces the weights download to about 23 MB and avoids a Python or GPU dependency.
- **Cosine similarity** measures how closely two vectors point in the same direction. With unit-length vectors it is their dot product. Higher values indicate more similar text. The displayed number is a similarity score with a range of −1 to 1. It has no probability interpretation.
- **BM25** uses term frequency, term rarity across the archive and document length. This makes distinctive identifiers or short exact phrases particularly useful. Chronos requires all the literal query terms in keyword mode. FTS5 also selects an excerpt near the matches.
- **Reciprocal rank fusion** combines positions in two lists whose raw scores use different scales. At one-based rank *r*, a keyword hit contributes `1.25 / (20 + r)` and a semantic hit contributes `1 / (20 + r)`. A capture found by both receives both contributions. The modest lexical weight favors exact vocabulary. The benchmark below did not establish an advantage over semantic alone on its small corpus.

Semantic ranking scans normalized SQLite vectors for captures satisfying the date filter. Only neighbors with cosine at least 0.26 enter the top 200. Hybrid fuses these with up to 200 lexical candidates. Keyword pagination remains uncapped. Displayed cosine always comes from a measured neighbor. The cutoff and fusion weights are heuristics. Snippets use FTS excerpts for lexical candidates and the highest-scoring passage for semantic-only hits. Source names come from the granted track. An opaque identifier such as `screen:0:0` is displayed as **Selected display**. Chronos cannot infer the application filling a shared monitor.

## Privacy and deletion

- The source picker grants access for the current session. Pause disables the track and cancels sampling. Stop releases the tracks immediately. A generation counter discards a late picker result or a frame still being encoded. A frame already handed to the OCR worker may complete.
- Before a session, users must acknowledge that passwords, private conversations, other people's activity and sensitive information should be kept out of the selected source.
- Chronos sets display affinity only on its own main window. By default Windows receives WDA_EXCLUDEFROMCAPTURE. The stopped screenshot preference requests WDA_NONE. Before the source picker opens, Chronos requests exclusion and checks it with GetWindowDisplayAffinity. Failure blocks capture. The exclusion stays in effect during selection, recording and pause. After stop or picker cancellation the stopped preference applies again. Capture respects what the OS and sharing runtime make available. Protected content may appear blank.
- Preferences shows the actual local data directory, typically `%LOCALAPPDATA%\dev.chronos.memory`. It contains `archive.sqlite3`, an archive lock, and UUID-named PNG or WebP images under `captures\`. The text index, versioned embedding rows and thumbnails live in SQLite. The local WebView preference stores the interval.
- Deletion stops sampling, waits for any submitted frame, removes capture, embedding and FTS entries, and reconciles image files. SQLite and FTS secure deletion are enabled. A single-process archive lock prevents overlapping file reconciliation. Startup removes orphaned UUID images left after an interrupted save or deletion.
- The archive is readable by processes with access to your Windows account. Use normal account and device protections. Deletion applies to the live archive. Backups, filesystem snapshots, swap and independent copies have their own retention.
- Chronos has no capture upload, cloud OCR, analytics, telemetry, account system, clipboard, microphone, keyboard monitoring or startup recorder. The app bundles its frontend assets. Repository ignore rules exclude runtime history, databases, images, secret files and build products. Only the explicitly named synthetic test image, synthetic demo screenshot and app icon are allowed image assets.

## Verification performed

| Check | Observed result |
| --- | --- |
| TypeScript and Vite production build | Passed |
| TypeScript behavior tests | 10 passed. Covered source labels and safe text highlights. Covered explicit start, pause retaining the stream, stop during source selection or encoding, picker denial and OCR failure. |
| Rust integration tests with Tesseract 5.5.0, bundled SQLite and real MiniLM | 11 passed, including lossless encoding, source-scoped deduplication and WebP deletion/restart cleanup. Covered a populated Milestone 1 migration, vector deletion during indexing, missing-model fallback, asynchronous backfill, new capture indexing and vocabulary-independent retrieval. Covered actual OCR, snippet retrieval, BM25 ordering, quoted input, date boundaries, pagination, reopened storage, original image bytes, individual deletion, all-history deletion, orphan cleanup and archive locking. |
| Chromium workflow on Linux | Passed. Launched the production UI, acknowledged consent, automatically selected a named synthetic browser tab, captured it through a real media track, ran OCR, stopped, switched between all three modes, retrieved a paraphrase with real embeddings, checked highlights, opened the full image, restarted the browser, searched again and deleted the result and PNG. |
| Windows x64 release build | Cross-compiled successfully. Inspected the PE executable, WebView2 loader dependency and embedded frontend asset names. |
| Screenshot preference on Linux | Passed with simulated Win32 affinity calls. Checked default exclusion, opt-in and reload, disabling the preference, failure blocking the picker, consent cancellation, protected selection and recording, pause, and restoration on stop. |
| Native Windows acceptance | Owner confirmed 0.2.0 launch, existing captures, complete backfill, keyword and hybrid retrieval, and semantic retrieval of two electric-vehicle Notepad captures for “battery-powered transportation”. The owner also confirmed offline semantic retrieval. The owner reports all eight final Windows capture acceptance tests passed on the session-fix portable build. The individual results were not supplied for independent documentation. NSIS installation remains unverified. |

The Chromium workflow uses a test-only local bridge in place of Tauri IPC. It invokes the production Rust OCR and archive implementation on a temporary directory. The bridge and automatic tab selection are confined to tests. The bridge and production service call the same encoder and ranking code. Native background indexing is also exercised separately by the Rust tests.

Run the complete suite on Linux from the repository root with Rust, Node, Python 3 and Tesseract English data installed.

```sh
npm ci
npm run build
npm test
python scripts/prepare_model.py --platform linux --output /tmp/chronos-model
export CHRONOS_TEST_MODEL=/tmp/chronos-model
cargo test --locked --release --manifest-path core/Cargo.toml -- --include-ignored
```

To repeat the Linux workflow, install Python Playwright and Chromium. The script uses a system `chromium`, an executable specified by `CHROMIUM`, or Playwright's installed Chromium. It serves only the frontend build on a temporary loopback port.

```sh
cargo build --locked --manifest-path core/Cargo.toml --example smoke_bridge
python tests/workflow.py
```

## Retrieval benchmark

The reproducible evaluation includes 30 rendered synthetic screenshots, actual OCR, 20 manually labeled queries, per-query ranked IDs, quality, latency and memory measurements. [Results and reproduction instructions](benchmark/README.md)

## Engineering decisions for interviews

- **Consent is a resource lifetime.** The only way to acquire a track is the system-mediated picker after a click. Pause disables the authorized track and invalidates pending sampling. Resume enables that track when it remains live. Stop releases it.
- **Backpressure is part of capture design.** Serializing frame processing bounds memory and OCR concurrency. The tradeoff is a longer effective interval for complex screens. PNG preserves small text, while thumbnails and pagination keep full-resolution images out of timeline queries.
- **FTS5 fits the retrieval problem.** Text already extracted from a screenshot can be located cheaply with a local inverted index. BM25 ranks keyword matches. The source, timestamp and image give a user context to judge a result.
- **A database transaction cannot atomically commit an image file.** Chronos writes the image before committing its row. Deletion commits the row removal before removing orphaned files. A single owner and startup reconciliation handle interruptions at those boundaries.
- **Keep the installation small in moving parts.** Tauri connects the system webview to Rust. Tesseract supplies the processing engine as an installed executable, so users do not need a Python runtime or a background service. The test adapter lets the Linux suite exercise those same storage and OCR functions.

## Current limits

Windows x64 is the target. English OCR quality depends on text size, contrast, language and layout. Source labels depend on the picker and may identify only a window, tab or display type. Minimized, restricted or closed sources can stop producing usable frames. Display capture includes the visible content of that display.

Full-resolution captures can consume substantial disk space over long sessions, even with lossless WebP compression. The MVP has manual deletion and configurable sampling. Disk quotas and application-level encryption remain outside this milestone. Semantic retrieval uses OCR text alone. Relevant content after the model token limit remains keyword-searchable. Exact vector scans grow linearly with the number of eligible captures. Base64 IPC makes large frames more memory-intensive. Linux retrieval was also measured at 128 and 2,048 synthetic captures. Windows desktop latency remains unmeasured. See [Milestone 3 results](benchmark/MILESTONE3.md).
