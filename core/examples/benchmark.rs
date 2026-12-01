// Usage: benchmark MODEL_DIR RENDERED_PNG_DIR CORPUS_JSON
use anyhow::{Context, Result};
use chronos_core::{
    recognize,
    semantic::{Encoder, Mode},
    Archive,
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::PathBuf, time::Instant};
#[derive(Deserialize)]
struct Corpus {
    documents: BTreeMap<String, String>,
    queries: Vec<(String, String, Vec<String>)>,
}
fn rss(key: &str) -> Option<u64> {
    fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find(|l| l.starts_with(key))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}
fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
fn summary(mut values: Vec<f64>) -> serde_json::Value {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    json!({"median_ms":(values[(n-1)/2]+values[n/2])/2.0,"p95_ms":values[(n*95).div_ceil(100)-1]})
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    anyhow::ensure!(args.len() == 3, "benchmark MODEL_DIR PNG_DIR CORPUS_JSON");
    let corpus: Corpus = serde_json::from_slice(&fs::read(&args[2])?)?;
    let tmp = tempfile::tempdir()?;
    let mut db = Archive::open(tmp.path())?;
    let mut names = BTreeMap::new();
    for (i, key) in corpus.documents.keys().enumerate() {
        let png = fs::read(args[1].join(format!("{key}.png")))?;
        let body = recognize(&png)?;
        anyhow::ensure!(!body.is_empty(), "No OCR for {key}");
        let id = db.save(&png, b"", i as i64, "Selected window", &body)?;
        names.insert(id, key.clone());
    }
    let baseline = rss("VmRSS:");
    let t = Instant::now();
    let mut model = Encoder::open(&args[0])?;
    let init = ms(t);
    let mut timings = Vec::new();
    while let Some((id, text)) = db.next_embedding()? {
        let t = Instant::now();
        let vector = model.encode_document(&text)?;
        timings.push(ms(t));
        db.put_embedding(&id, &vector)?;
    }
    let mut results = Vec::new();
    for mode in [Mode::Keyword, Mode::Semantic, Mode::Hybrid] {
        let mut times = Vec::new();
        let mut queries = Vec::new();
        for (kind, q, relevant) in &corpus.queries {
            let mut ids = Vec::new();
            for repeat in 0..4 {
                let t = Instant::now();
                let v = if mode == Mode::Keyword {
                    Vec::new()
                } else {
                    model.encode(q)?
                };
                let first = db.ranked(q, mode, &v, None, None, 0)?;
                if repeat > 0 {
                    times.push(ms(t));
                }
                if repeat == 0 {
                    ids = first.iter().map(|h| names[&h.id].clone()).collect();
                    if ids.len() == 25 {
                        ids.extend(
                            db.ranked(q, mode, &v, None, None, 25)?
                                .iter()
                                .map(|h| names[&h.id].clone()),
                        );
                    }
                }
            }
            let recall = ids
                .iter()
                .take(5)
                .filter(|id| relevant.contains(id))
                .count() as f64
                / relevant.len() as f64;
            let rr = ids
                .iter()
                .position(|id| relevant.contains(id))
                .map_or(0., |r| 1. / (1 + r) as f64);
            queries.push(json!({"kind":kind,"query":q,"top5":ids.iter().take(5).collect::<Vec<_>>(),"recall5":recall,"rr":rr}));
        }
        let mut metrics = BTreeMap::new();
        for group in ["all", "literal", "concept"] {
            let selected: Vec<_> = queries
                .iter()
                .filter(|r| group == "all" || r["kind"] == group)
                .collect();
            let mean = |k: &str| {
                selected.iter().map(|r| r[k].as_f64().unwrap()).sum::<f64>() / selected.len() as f64
            };
            metrics.insert(group, json!({"recall5":mean("recall5"),"mrr":mean("rr")}));
        }
        results.push(
            json!({"mode":mode,"quality":metrics,"latency":summary(times),"queries":queries}),
        );
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"documents":names.len(),"init_ms":init,"embedding":summary(timings.clone()),"embedding_total_ms":timings.iter().sum::<f64>(),"rss_before_model_kib":baseline,"rss_after_search_kib":rss("VmRSS:"),"peak_rss_kib":rss("VmHWM:"),"model_bytes":fs::metadata(args[0].join("model.onnx")).context("model")?.len(),"results":results})
        )?
    );
    Ok(())
}
