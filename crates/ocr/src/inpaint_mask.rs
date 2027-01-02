//! Create an inpainting mask from translated OCR regions, without writing image data to disk.
use crate::paddle::TextBlock;
use image::{DynamicImage, GrayImage, ImageFormat, ImageReader, Luma};
use std::io::Cursor;

const MAX_IMAGE_BYTES: usize = 24 * 1024 * 1024;
const MAX_PIXELS: u64 = 16_000_000;
const MAX_BLOCKS: usize = 200;
const MAX_SCAN_PIXELS: u64 = 32_000_000;
// The original editor used a 4px stroke, i.e. a 2px expansion of each region.
const MARGIN: f32 = 2.0;

fn cross(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn segment_distance_squared(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dy).powi(2)
}

/// Generate a grayscale PNG: white marks translated regions to inpaint, black preserves pixels.
/// Regions without a translation are ignored; malformed geometry and oversized inputs are rejected.
pub fn create(
    source: &[u8],
    blocks: &[TextBlock],
    translations: &[String],
) -> Result<Vec<u8>, String> {
    if source.is_empty() || source.len() > MAX_IMAGE_BYTES {
        return Err("Image is empty or exceeds 24 MB".into());
    }
    if blocks.len() != translations.len() || blocks.len() > MAX_BLOCKS {
        return Err("Translation count does not match OCR blocks, or exceeds 200 blocks".into());
    }
    let reader = ImageReader::new(Cursor::new(source))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| format!("Invalid image: {e}"))?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Image exceeds 16 megapixels".into());
    }
    // Dimensions alone do not validate a truncated image.
    image::load_from_memory(source).map_err(|e| format!("Invalid image: {e}"))?;
    let mut mask = GrayImage::new(width, height);
    let mut selected = 0usize;
    let mut scan_pixels = 0u64;
    for (block, translation) in blocks.iter().zip(translations) {
        if translation.len() > 4096 {
            return Err("Translation exceeds 4096 bytes".into());
        }
        if translation.trim().is_empty() {
            continue;
        }
        let q = block.quad;
        if q.iter().any(|p| {
            !p[0].is_finite()
                || !p[1].is_finite()
                || p[0] < -1.0
                || p[1] < -1.0
                || p[0] > width as f32 + 1.0
                || p[1] > height as f32 + 1.0
        }) {
            return Err("Invalid OCR block coordinates".into());
        }
        // OCR regions are convex ordered quadrilaterals. Reject degenerate or crossed polygons.
        let turns = std::array::from_fn::<_, 4, _>(|i| cross(q[i], q[(i + 1) % 4], q[(i + 2) % 4]));
        if turns.iter().any(|v| v.abs() < 0.01)
            || !(turns.iter().all(|v| *v > 0.0) || turns.iter().all(|v| *v < 0.0))
        {
            return Err("Invalid OCR text region".into());
        }
        let left = (q.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min) - MARGIN)
            .floor()
            .max(0.0) as u32;
        let top = (q.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min) - MARGIN)
            .floor()
            .max(0.0) as u32;
        let right = (q.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max) + MARGIN)
            .ceil()
            .clamp(0.0, width as f32) as u32;
        let bottom = (q.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max) + MARGIN)
            .ceil()
            .clamp(0.0, height as f32) as u32;
        scan_pixels +=
            u64::from(right.saturating_sub(left)) * u64::from(bottom.saturating_sub(top));
        if scan_pixels > MAX_SCAN_PIXELS {
            return Err("OCR text regions exceed the mask limit".into());
        }
        for y in top..bottom {
            for x in left..right {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let sides = std::array::from_fn::<_, 4, _>(|i| cross(q[i], q[(i + 1) % 4], p));
                let inside = sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0);
                let near = (0..4)
                    .any(|i| segment_distance_squared(q[i], q[(i + 1) % 4], p) <= MARGIN * MARGIN);
                if inside || near {
                    mask.put_pixel(x, y, Luma([255]));
                }
            }
        }
        selected += 1;
    }
    if selected == 0 || !mask.pixels().any(|p| p[0] != 0) {
        return Err("No translated text regions to inpaint".into());
    }
    let mut output = Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(mask)
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|e| format!("Unable to encode mask: {e}"))?;
    if output.get_ref().len() > MAX_IMAGE_BYTES {
        return Err("Inpainting mask exceeds 24 MB".into());
    }
    Ok(output.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn image() -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageLuma8(GrayImage::new(80, 60))
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }
    fn block(quad: [[f32; 2]; 4]) -> TextBlock {
        TextBlock {
            quad,
            text: "source".into(),
            confidence: 1.0,
        }
    }
    #[test]
    fn rotated_regions_expand_and_empty_translations_remain_untouched() {
        let rotated = block([[20., 10.], [50., 20.], [45., 35.], [15., 25.]]);
        let skipped = block([[60., 45.], [70., 45.], [70., 55.], [60., 55.]]);
        let mask = image::load_from_memory(
            &create(
                &image(),
                &[rotated, skipped],
                &["translated".into(), " ".into()],
            )
            .unwrap(),
        )
        .unwrap()
        .into_luma8();
        assert_eq!(mask.dimensions(), (80, 60));
        assert_eq!(mask.get_pixel(30, 22)[0], 255);
        assert_eq!(mask.get_pixel(20, 8)[0], 255);
        assert_eq!(mask.get_pixel(0, 0)[0], 0);
        assert_eq!(mask.get_pixel(65, 50)[0], 0);
    }
    #[test]
    fn rejects_missing_translation_invalid_images_and_geometry() {
        let block = block([[10., 10.], [30., 10.], [30., 30.], [10., 30.]]);
        assert!(create(&image(), std::slice::from_ref(&block), &[]).is_err());
        assert!(create(&image(), std::slice::from_ref(&block), &[" ".into()]).is_err());
        assert!(create(b"invalid", std::slice::from_ref(&block), &["x".into()]).is_err());
        let mut broken = block.clone();
        broken.quad[0][0] = f32::NAN;
        assert!(create(&image(), &[broken], &["x".into()]).is_err());
        let crossed = super::tests::block([[10., 10.], [30., 30.], [30., 10.], [10., 30.]]);
        assert!(create(&image(), &[crossed], &["x".into()]).is_err());
    }
}
