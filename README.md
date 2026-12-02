# Chronos
A private desktop memory for Windows. Find a previously viewed screen using an exact phrase or a description of what you remember. Chronos records only the window or display you explicitly share. Screenshots, recognized words and search vectors stay on the device.

![Synthetic observatory search in Chronos](docs/synthetic-search.png)

## Run it

Use the Windows x64 portable ZIP. Install Microsoft Edge WebView2, Tesseract 5 with English data, and the x64 Visual C++ redistributable. Extract the complete folder and launch **Chronos.exe** beside its loader DLL and semantic model directory. An existing archive opens in place. The bundled model needs no first-run download. [Detailed installation and source build](GUIDE.md)

Choose **Start capture**, acknowledge the sensitive-content notice, and pick a source. Stop when finished. Browse the dated screenshot timeline or press **Ctrl K** to search. Use **↑ / ↓** to move through results and **Enter** to inspect the original. Preferences contains the interval, duplicate sensitivity, screenshot protection and archive deletion controls.

![Search and full-size inspection of a synthetic capture](docs/workflow.gif)

## Architecture

```mermaid
flowchart LR
 A[Consented WebView2 source] --> B[Sample PNG]
 B --> C{Duplicate check}
 C -->|Changed| D[Local Tesseract OCR]
 D --> E[(SQLite and FTS5)]
 D --> F[Lossless screenshot file]
 E --> G[Background MiniLM passage encoder]
 G --> E
 Q[Local query] --> H[Keyword / semantic / hybrid ranking]
 E --> H
 H --> V[Timeline and viewer]
 F --> V
```

React and TypeScript manage source consent and the search interface. Tauri dispatches OCR, image processing and retrieval to Rust workers. Capture starts off. Pausing retains the authorized source and stops sampling. Resume continues with one click; Stop releases the media tracks. Windows must confirm capture exclusion before source selection. A generation counter discards late frames when users stop.

**Why two indexes?** BM25 rewards distinctive words such as project names. Sentence embeddings can find paraphrases. Hybrid combines their rankings. Indexing individual passages helps when a single screen contains several subjects. Search uses the strongest passage per screenshot and shows that excerpt. Original OCR stays intact for exact search.

**Why check individual pixels?** A perceptual hash catches broad visual similarity but can miss a changed digit. The final pixel comparison vetoes locally significant differences. Saved frames use the smaller of PNG and lossless WebP. Bounded result pages fetch thumbnails for at most 24 displayed captures. Full images load on demand.

## Evidence and résumé bullets

- Built an offline hybrid search pipeline that improved Recall@5 from **0.833 to 1.000** across **34 synthetic screens and 24 judged queries** using passage-level MiniLM embeddings.
- Implemented source-scoped duplicate suppression and lossless storage that reduced full-size image bytes **70.9%** in a **16-frame synthetic replay**, retaining all four labeled small edits.
- Benchmarked exact hybrid retrieval at **2,048 synthetic captures**, measuring **27.7 ms median** for passage indexing versus **9.5 ms** for one vector per document and documenting the quality–latency tradeoff.

These measurements use clean synthetic English content, Linux CPU inference and one author's relevance judgments. They exclude UI rendering and do not predict Windows latency on a personal archive. [Methodology and per-query results](benchmark/MILESTONE3.md)

## Windows 0.4 acceptance

1. Close any older Chronos instance. Open the portable build and check that your archive and thumbnails appear with **Capture off**.
2. Open the bundled synthetic observatory document. Share only that window. Capture twice without editing, then change a digit and capture again. Check the saved and skipped counters.
3. Pause, resume the same source with one click, change source using the picker, and stop. Verify the stopped-screenshot preference with Snipping Tool and confirm exclusion during recording.
4. Disconnect networking and restart. Search for **astronomy equipment**, inspect the image at actual size, filter by date, and delete only the synthetic test capture. Restart and verify its absence.
5. Test the smallest window, your normal display scale and keyboard-only navigation. The owner reports all eight final Windows capture acceptance tests passed on the verified session-fix portable build.

[Engineering details, privacy limits and prerequisites](GUIDE.md)

Chronos source code is available under the [MIT License](LICENSE). Bundled model and runtime components carry their own notices in the portable ZIP.
