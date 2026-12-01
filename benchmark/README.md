# Chronos retrieval benchmark

Thirty synthetic screenshots cover transport, lending, recovery, gardening, recipes, returns, astronomy, scheduling and other subjects. Each has a title and a short paragraph. The renderer uses three colors/layout variants. All modes search text extracted from the rendered PNGs by Tesseract. The encoder, SQLite queries, filters, cosine cutoff and fusion implementation are shared with the desktop app.

The corpus includes 10 literal queries and 10 paraphrases. Relevant screenshot IDs were assigned manually before running retrieval. Several queries have two relevant documents. Near misses include a mortgage versus library lending, password recovery versus file recovery, and a rechargeable cell versus laptop battery life. [Corpus and judgments](corpus.json)

## Measured results

| Mode | Recall@5 | MRR | Literal Recall@5 / MRR | Conceptual Recall@5 / MRR | Median search | p95 search |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Keyword | 0.500 | 0.500 | 1.00 / 1.00 | 0.00 / 0.00 | 0.063 ms | 0.106 ms |
| Semantic | 1.000 | 0.975 | 1.00 / 1.00 | 1.00 / 0.95 | 0.902 ms | 5.618 ms |
| Hybrid | 1.000 | 0.975 | 1.00 / 1.00 | 1.00 / 0.95 | 1.046 ms | 1.557 ms |

Recall@5 is the fraction of a query's labeled relevant documents present in its first five hits, averaged across queries. Mean reciprocal rank averages 1 divided by the position of the first relevant result. A query with no relevant hit contributes zero.

For **money back for a faulty product**, Keyword returned zero hits. Hybrid retrieved both the damaged-merchandise return and the reimbursement instructions. For **making a computer run longer away from a wall outlet**, both vector-based modes ranked a general rechargeable-cell document ahead of the desired laptop guide. Semantic and Hybrid had identical aggregate quality on this set. The literal baseline was already strong. [Ranked IDs, per-query scores and measurements](results.json)

| Resource measurement | Observed value |
| --- | ---: |
| Quantized ONNX weights | 22,972,370 bytes (21.91 MiB) |
| Model and tokenizer initialization | 100.88 ms |
| Document embedding, median / p95 | 2.01 / 2.67 ms |
| Embedding all 30 OCR texts, summed inference time | 62.24 ms |
| Benchmark process RSS immediately before loading model | 5.13 MiB |
| RSS after searches | 69.16 MiB |
| Peak process RSS | 75.15 MiB |

## Method and scope

The measurement used an x86-64 Linux cloud host reporting AMD EPYC 9V74, a two-CPU cgroup quota, Rust release optimization, Tesseract 5.5.0, and ONNX Runtime CPU 1.22.1 with two intra-op threads. Each mode ran each query four times. The first run supplied quality results and warmed the query path. The next three supplied 60 first-page timings per mode. Each semantic or hybrid measurement includes fresh query tokenization, inference, SQLite vector scan and ranking. The benchmark requests another page for quality evaluation when needed.

Timing excludes screenshot rendering, OCR, desktop IPC, thumbnail transfer, UI debounce and painting. Document embedding measurements exclude SQLite writes. Memory comes from the benchmark process's Linux VmRSS and VmHWM, including runtime and SQLite allocations. It excludes the desktop webview and Tesseract subprocess. The small number of timing samples makes tail latency sensitive to scheduling jitter.

All screenshots use clean, short English text in document-style layouts. Manual judgments come from one author. The conceptual prompts deliberately use different vocabulary, which strongly challenges an all-terms keyword search. The benchmark contains no private history, noisy live desktops, multi-page documents, negative relevance judgments or independent held-out corpus. It does not establish production accuracy, Windows resource consumption or a scaling curve for large archives.

## Reproduce on x86-64 Linux

Install Rust, Tesseract with English data, Python 3, Pillow and the DejaVu Sans fonts. Run from the repository root. The first command downloads the two pinned archives. Rendering, inference and search then run offline.

```sh
python scripts/prepare_model.py --platform linux --output /tmp/chronos-model
python benchmark/render.py /tmp/chronos-synthetic-pages
cargo run --locked --release --manifest-path core/Cargo.toml --example benchmark -- \
  /tmp/chronos-model /tmp/chronos-synthetic-pages benchmark/corpus.json > /tmp/chronos-results.json
```

Each run creates and drops a temporary archive. Quality ties can vary with generated capture UUIDs. Machine, build and OCR differences also influence measurements.
