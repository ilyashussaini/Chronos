// Linux Chromium smoke test adapter. Never linked into the desktop application.
use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use chronos_core::{check_ocr, recognize, Archive};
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
    let result =
        match message["cmd"].as_str() {
            Some("location") => json!(root),
            Some("ready") => {
                check_ocr()?;
                Value::Null
            }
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
            Some("search") => json!(archive.search(
                arg("query")?,
                args["start"].as_i64(),
                args["end"].as_i64(),
                args["offset"].as_u64().context("offset")? as u32
            )?),
            Some("image") => json!(STANDARD
                .encode(archive.image(arg("id")?, args["small"].as_bool().context("small")?)?)),
            Some("erase") => {
                archive.delete(args["id"].as_str())?;
                Value::Null
            }
            _ => anyhow::bail!("unknown test command"),
        };
    println!("{result}");
    Ok(())
}
