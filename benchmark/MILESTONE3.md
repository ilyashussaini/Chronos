# Milestone 3 evaluation

Thirty original synthetic documents plus four synthetic desktop layouts (editor, website, document and operational log) were rendered to PNG and read by Tesseract. Each new desktop has repeated controls, a sidebar and an independently labeled topic at the bottom. The 24 queries consist of ten literal and fourteen conceptual prompts. Both releases processed the same images. Recall@5 averages the fraction of relevant screens in the first five. MRR averages the reciprocal rank of the first relevant screen.

| Release | Mode | Recall@5 | MRR | Median ms | p95 ms |
|---|---|---:|---:|---:|---:|
| M2 | keyword | 0.417 | 0.417 | 0.051 | 0.097 |
| M2 | semantic | 0.833 | 0.812 | 1.524 | 10.819 |
| M2 | hybrid | 0.833 | 0.812 | 1.745 | 7.612 |
| M3 | keyword | 0.417 | 0.417 | 0.041 | 0.072 |
| M3 | semantic | 1.000 | 0.972 | 0.874 | 1.217 |
| M3 | hybrid | 1.000 | 0.972 | 0.959 | 1.294 |

Timings include fresh query encoding for vector modes and first-page retrieval. Each query has one warm-up and three measured calls. Raw scores and top-five IDs are in [M2 results](m2-desktop.json) and [M3 results](m3-desktop.json).

## Capture replay

The replay presented the initial image, an exact repeat, a one-channel drift of one unit, and an added ten-pixel vertical text-field stroke for each of the four desktop layouts. With conservative sensitivity M3 skipped **8 of 8** labeled duplicate frames and **0 of 4** meaningful edits. M2 would save all 16. Eight OCR calls were avoided. Running OCR on the skipped frames for instrumentation counted 70 would-be passage encodings. This is a comparison against M3 indexing without suppression; M2 uses one encoding per frame.

Full-size screenshot bytes fell from **8,618,416 to 2,508,738** (70.9% reduction) through suppression and choosing the smaller lossless representation. The replay checks that every stored image decodes to the original RGB pixels. Size excludes thumbnails, vectors and SQLite overhead; the capture-side PNG comparator uses Rust encoding. Browser PNG sizes may differ. The single-stroke edits test local contrast, not every possible low-contrast text edit.

## Scale and calibration

A separate timing-only run repeated eight two-topic text screens at 128 and 2,048 capture IDs. M2 encodes one document vector, M3 two passage vectors. Each mode ran 32 first-page searches with fresh query inference. This stresses exact scanning and sorting; it does not measure the quality of a natural large archive. See [M2 timings](m2-scale.txt) and [M3 timings](m3-scale.txt).

Eight independent topical prompts and eight descriptions provided eight intended and 56 mismatched pairs. A 0.22 threshold admitted eight intended and three mismatched pairs; 0.26 admitted eight and one. We use the smaller of the two tested cutoffs with that latter result. This small calibration is separate from the desktop evaluation queries.

## Reproduce

On x86-64 Linux prepare the pinned Linux runtime as described in the benchmark README. Use Pillow, DejaVu Sans and Tesseract English. Run from the repository root:

```sh
python benchmark/render.py /tmp/chronos-pages
python benchmark/desktop.py /tmp/chronos-pages
cargo run --locked --release --manifest-path core/Cargo.toml --example capture_benchmark -- /tmp/chronos-pages
cargo run --locked --release --manifest-path core/Cargo.toml --example benchmark -- /tmp/chronos-model /tmp/chronos-pages /tmp/chronos-pages/desktop.json
cargo run --locked --release --manifest-path core/Cargo.toml --example scale -- /tmp/chronos-model
```

For M2 repeat the benchmark command from a checkout of 1e02f14 with the same pages. Copy the scale example there and replace its document encoder call with M2's single-vector `encode` method. Measurements used an AMD EPYC Linux cloud host with a two-CPU quota, optimized Rust and ONNX CPU inference. Shared CPU contention makes tail timings particularly variable. These are small synthetic datasets with clean fonts and one author's judgments. Protected-window capture, interactive WebView latency and Windows performance were outside the measurement.
