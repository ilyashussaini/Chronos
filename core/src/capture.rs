use anyhow::Result;
use image::{DynamicImage, ImageFormat, RgbImage};
use std::io::Cursor;

pub fn decode(bytes: &[u8]) -> Result<RgbImage> {
    Ok(image::load_from_memory(bytes)?.into_rgb8())
}

// Adjacent sample brightness comparisons form a 64-bit difference hash.
fn dhash(img: &RgbImage) -> u64 {
    let small = image::imageops::resize(img, 9, 8, image::imageops::FilterType::Triangle);
    let light = |x, y| {
        small
            .get_pixel(x, y)
            .0
            .iter()
            .map(|&v| u16::from(v))
            .sum::<u16>()
    };
    let mut hash = 0;
    for y in 0..8 {
        for x in 0..8 {
            hash = (hash << 1) | u64::from(light(x, y) > light(x + 1, y));
        }
    }
    hash
}

pub fn duplicate(previous: &RgbImage, current: &RgbImage, tolerance: u8) -> bool {
    if previous.dimensions() != current.dimensions() {
        return false;
    }
    if previous == current {
        return true;
    }
    if tolerance == 0 || (dhash(previous) ^ dhash(current)).count_ones() > 4 {
        return false;
    }
    // A global distance can hide a changed digit. Veto even one high-contrast pixel.
    previous
        .as_raw()
        .iter()
        .zip(current.as_raw())
        .all(|(a, b)| a.abs_diff(*b) <= tolerance.min(4))
}
pub fn compress(png: &[u8], pixels: RgbImage) -> Result<Vec<u8>> {
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(pixels).write_to(&mut output, ImageFormat::WebP)?;
    let webp = output.into_inner();
    Ok(if webp.len() < png.len() {
        webp
    } else {
        png.to_vec()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_small_edits_and_roundtrip() {
        let png = include_bytes!("../tests/fixtures/document.png");
        let a = decode(png).unwrap();
        let mut b = a.clone();
        assert!(duplicate(&a, &b, 0));
        b.get_pixel_mut(0, 0).0[0] ^= 1;
        assert!(!duplicate(&a, &b, 0));
        assert!(duplicate(&a, &b, 1));
        b.get_pixel_mut(0, 0).0[1] ^= 128;
        assert!(!duplicate(&a, &b, 4));
        assert_eq!(decode(&compress(png, a.clone()).unwrap()).unwrap(), a);
    }
}
