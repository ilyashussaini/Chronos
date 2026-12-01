// Linux Chromium smoke test adapter. Never linked into the desktop application.
use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use chronos_core::{
    check_ocr, recognize,
    semantic::{Encoder, Mode},
    Archive,
};
use serde_json::{json, Value};
use std::path::PathBuf;

fn main() -> Result<()> {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .context("test archive required")?,
    );
    let message: Value = serde_json::from_reader(std::io::stdin())?;
    let args = &message["args"];
    let arg = |k: &str| args[k].as_str().context("missing string argument");
    let mut archive = Archive::open(&root)?;
    let model_dir = std::env::var_os("CHRONOS_TEST_MODEL").map(PathBuf::from);
    let result = match message["cmd"].as_str() {
        Some("location") => json!(root),
        Some("ready") => {
            check_ocr()?;
            Value::Null
        }
        Some("storage_stats") => json!(archive.storage_stats()?),
        Some("count") => json!(archive.count()?),
        Some("store") => {
            let png = STANDARD.decode(arg("png")?)?;
            let thumb = STANDARD.decode(arg("thumb")?)?;
            let text = recognize(&png)?;
            json!(archive.save(
                &png,
                &thumb,
                args["stamp"].as_i64().context("stamp")?,
                arg("source")?,
                &text
            )?)
        }
        Some("index_status") => {
            if let Some(path) = &model_dir {
                if archive.next_embedding()?.is_some() {
                    let mut model = Encoder::open(path)?;
                    while let Some((id, text)) = archive.next_embedding()? {
                        archive.put_embedding(&id, &model.encode_document(&text)?)?;
                    }
                }
            }
            let (indexed, total) = archive.index_counts()?;
            json!({"ready":model_dir.is_some(),"indexed":indexed,"total":total,"error":if model_dir.is_some(){None}else{Some("No test model configured")}})
        }
        Some("search") => {
            let mode: Mode = serde_json::from_value(args["mode"].clone())?;
            let q = arg("query")?;
            let v = if mode != Mode::Keyword && !q.trim().is_empty() {
                Encoder::open(model_dir.as_ref().context("test model required")?)?.encode(q)?
            } else {
                Vec::new()
            };
            json!(archive.ranked(
                q,
                mode,
                &v,
                args["start"].as_i64(),
                args["end"].as_i64(),
                args["offset"].as_u64().context("offset")? as u32
            )?)
        }
        Some("image") => {
            json!(STANDARD
                .encode(archive.image(arg("id")?, args["small"].as_bool().context("small")?)?))
        }
        Some("erase") => {
            archive.delete(args["id"].as_str())?;
            Value::Null
        }
        _ => anyhow::bail!("unknown test command"),
    };
    println!("{result}");
    Ok(())
}
