// Timing-only corpus: repeat eight two-topic screens to stress the exact scan.
use anyhow::Result;
use chronos_core::{
    semantic::{Encoder, Mode},
    Archive,
};
use std::{path::PathBuf, time::Instant};
fn main() -> Result<()> {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let mut encoder = Encoder::open(&dir)?;
    let topics = [
        "Paint a landscape with watercolor pigments",
        "Measure the acidity of the soil",
        "Tune the strings of a violin",
        "Record payroll expenses for the month",
        "Navigate a yacht using a compass",
        "Stitch the torn cotton sleeve",
        "Repair a leaking kitchen faucet",
        "Inspect the insulation around electrical wiring",
    ];
    let questions = [
        "painting a picture",
        "garden pH",
        "musical instrument tuning",
        "employee salaries",
        "sailing directions",
        "mending a shirt",
        "plumbing repair",
        "electrical safety",
    ];
    let mut scores = Vec::new();
    for (i, q) in questions.iter().enumerate() {
        let a = encoder.encode(q)?;
        for (j, t) in topics.iter().enumerate() {
            let b = encoder.encode(t)?;
            let s = a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
            scores.push((i == j, s));
        }
    }
    for threshold in [0.22, 0.26, 0.30] {
        println!(
            "cutoff {threshold}: positives {}/8; unrelated {}/56",
            scores.iter().filter(|(p, s)| *p && *s >= threshold).count(),
            scores
                .iter()
                .filter(|(p, s)| !*p && *s >= threshold)
                .count()
        );
    }
    let root = tempfile::tempdir()?;
    let mut db = Archive::open(root.path())?;
    let mut samples = Vec::new();
    for topic in topics {
        let text = format!("Workspace summary\n\n{topic}");
        samples.push((text.clone(), encoder.encode_document(&text)?));
    }
    for i in 1..=2048 {
        let (body, v) = &samples[i % 8];
        let id = db.save(b"", b"", i as i64, "Synthetic", body)?;
        db.put_embedding(&id, v)?;
        if [128, 2048].contains(&i) {
            for mode in [Mode::Keyword, Mode::Semantic, Mode::Hybrid] {
                let mut times = Vec::new();
                for _ in 0..4 {
                    for q in questions {
                        let t = Instant::now();
                        let v = if mode == Mode::Keyword {
                            vec![]
                        } else {
                            encoder.encode(q)?
                        };
                        db.ranked(q, mode, &v, None, None, 0)?;
                        times.push(t.elapsed().as_secs_f64() * 1000.);
                    }
                }
                times.sort_by(f64::total_cmp);
                println!(
                    "{i} {mode:?} median {:.3} p95 {:.3} ms",
                    (times[15] + times[16]) / 2.,
                    times[30]
                );
            }
        }
    }
    Ok(())
}
