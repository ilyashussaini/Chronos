// For each desktop: initial frame, exact repeat, sub-visible color drift, changed counter.
use anyhow::Result;
use chronos_core::{
    capture::{compress, decode, duplicate},
    recognize,
    semantic::passages,
};
use image::{DynamicImage, ImageFormat, Rgb};
use std::{fs, io::Cursor, path::PathBuf};
fn main() -> Result<()> {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let (mut png_bytes, mut stored, mut skipped, mut false_skip, mut embeds) = (0, 0, 0, 0, 0);
    for key in ["editor", "site", "document", "operations"] {
        let pixels = decode(&fs::read(dir.join(format!("{key}.png")))?)?;
        let mut last = None;
        for step in 0..4 {
            let mut frame = pixels.clone();
            if step == 2 {
                frame.get_pixel_mut(30, 30).0[0] += 1;
            }
            // Append a tiny, high-contrast status mark in a text field.
            if step == 3 {
                for y in 971..981 {
                    frame.put_pixel(220, y, Rgb([0, 0, 0]));
                }
            }
            let mut png = Cursor::new(Vec::new());
            DynamicImage::ImageRgb8(frame.clone()).write_to(&mut png, ImageFormat::Png)?;
            png_bytes += png.get_ref().len();
            if last.as_ref().is_some_and(|p| duplicate(p, &frame, 1)) {
                skipped += 1;
                if step == 3 {
                    false_skip += 1;
                }
                embeds += passages(&recognize(png.get_ref())?).len();
            } else {
                let bytes = compress(png.get_ref(), frame.clone())?;
                assert_eq!(decode(&bytes)?, frame);
                stored += bytes.len();
                last = Some(frame);
            }
        }
    }
    println!("16 attempts, {skipped} duplicates skipped, {false_skip} meaningful edits skipped, {embeds} passage encodings avoided; PNG bytes {png_bytes}, stored bytes {stored}");
    Ok(())
}
