//! Position translated text on an image without a browser or network access.
//!
//! Colors and the solid background are estimates, not AI inpainting. The same
//! layout can be rendered as a transparent layer for a future desktop overlay.
use crate::paddle::TextBlock;
use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
use image::{DynamicImage, ImageFormat, ImageReader, Rgba, RgbaImage};
use std::io::Cursor;

const MAX_PIXELS: u64 = 16_000_000;
const MAX_IMAGE_BYTES: usize = 24 * 1024 * 1024;
const MAX_BLOCKS: usize = 200;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_BLOCK_PIXELS: u64 = 1_000_000;

/// Output images are deliberately not logged: they may contain private data.
pub struct Rendered {
    pub image_png: Vec<u8>,
    pub overlay_png: Vec<u8>,
}

fn png(image: RgbaImage) -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| format!("Unable to encode image: {e}"))?;
    let data = cursor.into_inner();
    if data.len() > MAX_IMAGE_BYTES {
        return Err("Rendered PNG exceeds 24 MB".into());
    }
    Ok(data)
}

fn pixel(image: &RgbaImage, x: f32, y: f32) -> [u8; 3] {
    let x = (x.round() as i64).clamp(0, i64::from(image.width()) - 1) as u32;
    let y = (y.round() as i64).clamp(0, i64::from(image.height()) - 1) as u32;
    let p = image.get_pixel(x, y).0;
    [p[0], p[1], p[2]]
}

fn sample(image: &RgbaImage, quad: [[f32; 2]; 4]) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let min_x = quad.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    let max_x = quad.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
    let min_y = quad.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
    let max_y = quad.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
    let mut edge = Vec::with_capacity(24);
    for n in 0..12 {
        let x = min_x + (max_x - min_x) * (n as f32 + 0.5) / 12.0;
        edge.push(pixel(image, x, min_y - 3.0));
        edge.push(pixel(image, x, max_y + 3.0));
    }
    let mut bg = [0u8; 3];
    for c in 0..3 {
        let mut values: Vec<_> = edge.iter().map(|p| p[c]).collect();
        values.sort_unstable();
        bg[c] = values[values.len() / 2];
    }
    let mut foreground = bg;
    let mut max_distance = 0u32;
    for x in 0..14 {
        for y in 0..8 {
            let candidate = pixel(
                image,
                min_x + (max_x - min_x) * (x as f32 + 0.5) / 14.0,
                min_y + (max_y - min_y) * (y as f32 + 0.5) / 8.0,
            );
            let distance = (0..3)
                .map(|c| (i32::from(candidate[c]) - i32::from(bg[c])).pow(2) as u32)
                .sum();
            if distance > max_distance {
                max_distance = distance;
                foreground = candidate;
            }
        }
    }
    if max_distance < 900 {
        foreground = if bg[0] as u32 + bg[1] as u32 + bg[2] as u32 > 380 {
            [0; 3]
        } else {
            [255; 3]
        };
    }
    let border =
        if foreground[0] as u32 * 299 + foreground[1] as u32 * 587 + foreground[2] as u32 * 114
            > 140_000
        {
            [0; 3]
        } else {
            [255; 3]
        };
    (bg, foreground, border)
}

fn over(dst: &mut Rgba<u8>, rgb: [u8; 3], alpha: u8) {
    let a = u32::from(alpha);
    let old_a = u32::from(dst[3]);
    let out_a = a + (old_a * (255 - a) + 127) / 255;
    if out_a == 0 {
        return;
    }
    for i in 0..3 {
        let premult = u32::from(rgb[i]) * a + (u32::from(dst[i]) * old_a * (255 - a) + 127) / 255;
        dst[i] = ((premult + out_a / 2) / out_a).min(255) as u8;
    }
    dst[3] = out_a as u8;
}

/// Renders estimated background, foreground and outline for every translated
/// OCR block. Rejects malformed geometry before allocating per-block buffers.
pub fn render(
    source: &[u8],
    blocks: &[TextBlock],
    translations: &[String],
) -> Result<Rendered, String> {
    render_impl(source, None, blocks, translations)
}

/// Draw the translation over an already inpainted image, sampling text colors
/// from the original. The cleaned background must have the original dimensions.
pub fn render_on_inpainted(
    source: &[u8],
    cleaned: &[u8],
    blocks: &[TextBlock],
    translations: &[String],
) -> Result<Rendered, String> {
    render_impl(source, Some(cleaned), blocks, translations)
}

fn render_impl(
    source: &[u8],
    cleaned: Option<&[u8]>,
    blocks: &[TextBlock],
    translations: &[String],
) -> Result<Rendered, String> {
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
    let image = image::load_from_memory(source)
        .map_err(|e| format!("Invalid image: {e}"))?
        .into_rgba8();
    let mut output = if let Some(cleaned) = cleaned {
        if cleaned.is_empty() || cleaned.len() > MAX_IMAGE_BYTES {
            return Err("Inpainted image is empty or exceeds 24 MB".into());
        }
        let reader = ImageReader::new(Cursor::new(cleaned))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let dimensions = reader
            .into_dimensions()
            .map_err(|e| format!("Invalid inpainted image: {e}"))?;
        if dimensions != (width, height) {
            return Err("Inpainted image dimensions differ from the original".into());
        }
        image::load_from_memory(cleaned)
            .map_err(|e| format!("Invalid inpainted image: {e}"))?
            .into_rgba8()
    } else {
        image.clone()
    };
    let mut overlay = RgbaImage::new(width, height);
    let mut font_system = FontSystem::new();
    let mut cache = SwashCache::new();
    let mut total_pixels = 0u64;
    for (block, translation) in blocks.iter().zip(translations) {
        if translation.len() > MAX_TEXT_BYTES {
            return Err("Translation exceeds 4096 bytes".into());
        }
        if translation.trim().is_empty() {
            continue;
        }
        if block.quad.iter().any(|p| {
            !p[0].is_finite()
                || !p[1].is_finite()
                || p[0] < -1.0
                || p[1] < -1.0
                || p[0] > width as f32 + 1.0
                || p[1] > height as f32 + 1.0
        }) {
            return Err("Invalid OCR block coordinates".into());
        }
        let [tl, tr, br, bl] = block.quad;
        let w = (tr[0] - tl[0]).hypot(tr[1] - tl[1]);
        let h = ((bl[0] - tl[0]).hypot(bl[1] - tl[1]) + (br[0] - tr[0]).hypot(br[1] - tr[1])) / 2.0;
        if w < 1.0
            || h < 1.0
            || w.ceil() as u64 * h.ceil() as u64 > MAX_BLOCK_PIXELS
            || w > 8192.0
            || h > 8192.0
        {
            return Err("Invalid or oversized OCR text region".into());
        }
        total_pixels += w.ceil() as u64 * h.ceil() as u64;
        if total_pixels > 8_000_000 {
            return Err("OCR text regions exceed the rendering limit".into());
        }
        let mw = w.ceil() as usize;
        let mh = h.ceil() as usize;
        let angle = (tr[1] - tl[1]).atan2(tr[0] - tl[0]);
        let (sin, cos) = angle.sin_cos();
        let (bg, fg, border) = sample(&image, block.quad);
        let font_size = (h * 0.8).clamp(5.0, 512.0);
        let attrs = Attrs::new().family(Family::Name("Tahoma"));
        let mut buffer = Buffer::new(&mut font_system, Metrics::new(font_size, h.max(font_size)));
        {
            let mut b = buffer.borrow_with(&mut font_system);
            b.set_size(None, Some(h));
            b.set_text(translation, &attrs, Shaping::Advanced, None);
            b.shape_until_scroll(true);
            let measured = b.layout_runs().map(|r| r.line_w).fold(0.0_f32, f32::max);
            if measured > w {
                let scaled = (font_size * w / measured).max(5.0);
                b.set_metrics(Metrics::new(scaled, h.max(scaled)));
            }
            b.set_size(Some(w), Some(h));
            b.shape_until_scroll(true);
        }
        let mut mask = vec![0u8; mw * mh];
        buffer.borrow_with(&mut font_system).draw(
            &mut cache,
            Color::rgb(255, 255, 255),
            |x, y, ww, hh, color| {
                let alpha = color.a();
                for dy in 0..hh {
                    for dx in 0..ww {
                        let px = i64::from(x) + i64::from(dx);
                        let py = i64::from(y) + i64::from(dy);
                        if px >= 0 && py >= 0 && px < mw as i64 && py < mh as i64 {
                            let i = py as usize * mw + px as usize;
                            mask[i] = mask[i].max(alpha);
                        }
                    }
                }
            },
        );
        // Inverse-map destination pixels to avoid holes when the text is rotated.
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
            .map(|(x, y)| (tl[0] + x * cos - y * sin, tl[1] + x * sin + y * cos));
        let left = corners
            .iter()
            .map(|v| v.0)
            .fold(f32::INFINITY, f32::min)
            .floor()
            .max(0.0) as u32;
        let top = corners
            .iter()
            .map(|v| v.1)
            .fold(f32::INFINITY, f32::min)
            .floor()
            .max(0.0) as u32;
        let right = corners
            .iter()
            .map(|v| v.0)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil()
            .min(width as f32) as u32;
        let bottom = corners
            .iter()
            .map(|v| v.1)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil()
            .min(height as f32) as u32;
        for dy in top..bottom {
            for dx in left..right {
                let vx = dx as f32 + 0.5 - tl[0];
                let vy = dy as f32 + 0.5 - tl[1];
                let lx = vx * cos + vy * sin;
                let ly = -vx * sin + vy * cos;
                if lx < 0.0 || ly < 0.0 || lx >= w || ly >= h {
                    continue;
                }
                let x = (lx as usize).min(mw - 1);
                let y = (ly as usize).min(mh - 1);
                let mut outline = 0u8;
                for oy in -1i32..=1 {
                    for ox in -1i32..=1 {
                        let nx = x as i32 + ox;
                        let ny = y as i32 + oy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < mw && (ny as usize) < mh {
                            outline = outline.max(mask[ny as usize * mw + nx as usize]);
                        }
                    }
                }
                let mut p = if cleaned.is_some() {
                    *output.get_pixel(dx, dy)
                } else {
                    Rgba([bg[0], bg[1], bg[2], 255])
                };
                over(&mut p, border, outline);
                over(&mut p, fg, mask[y * mw + x]);
                output.put_pixel(dx, dy, p);
                if cleaned.is_some() {
                    let mut glyph = Rgba([0, 0, 0, 0]);
                    over(&mut glyph, border, outline);
                    over(&mut glyph, fg, mask[y * mw + x]);
                    overlay.put_pixel(dx, dy, glyph);
                } else {
                    overlay.put_pixel(dx, dy, p);
                }
            }
        }
    }
    Ok(Rendered {
        image_png: png(output)?,
        overlay_png: png(overlay)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<u8> {
        png(RgbaImage::from_pixel(128, 64, Rgba([200, 200, 200, 255]))).unwrap()
    }
    fn block() -> TextBlock {
        TextBlock {
            quad: [[10., 10.], [100., 10.], [100., 35.], [10., 35.]],
            text: "private".into(),
            confidence: 1.0,
        }
    }
    #[test]
    fn output_preserves_dimensions_and_transparent_layer() {
        let result = render(&fixture(), &[block()], &["Hello".into()]).unwrap();
        let flat = image::load_from_memory(&result.image_png)
            .unwrap()
            .into_rgba8();
        let layer = image::load_from_memory(&result.overlay_png)
            .unwrap()
            .into_rgba8();
        assert_eq!(flat.dimensions(), (128, 64));
        assert_eq!(layer.get_pixel(0, 0)[3], 0);
        assert_eq!(layer.get_pixel(20, 20)[3], 255);
        assert!(
            layer
                .pixels()
                .any(|p| p[3] != 0 && (p[0] != 200 || p[1] != 200 || p[2] != 200)),
            "text glyphs should be visible"
        );
    }
    #[test]
    fn inpainted_background_is_preserved_while_text_is_drawn() {
        let cleaned = png(RgbaImage::from_pixel(128, 64, Rgba([30, 60, 90, 255]))).unwrap();
        let result =
            render_on_inpainted(&fixture(), &cleaned, &[block()], &["Hello".into()]).unwrap();
        let flat = image::load_from_memory(&result.image_png)
            .unwrap()
            .into_rgba8();
        let layer = image::load_from_memory(&result.overlay_png)
            .unwrap()
            .into_rgba8();
        assert_eq!(flat.get_pixel(0, 0).0, [30, 60, 90, 255]);
        assert_eq!(layer.get_pixel(0, 0)[3], 0);
        assert!(flat.pixels().any(|p| p.0 != [30, 60, 90, 255]));
        assert!(flat.pixels().filter(|p| p.0 == [30, 60, 90, 255]).count() > 6000);
        let wrong_size = png(RgbaImage::new(2, 2)).unwrap();
        assert!(
            render_on_inpainted(&fixture(), &wrong_size, &[block()], &["Hello".into()]).is_err()
        );
        assert!(render_on_inpainted(&fixture(), b"bad", &[block()], &["Hello".into()]).is_err());
    }
    #[test]
    fn rejects_invalid_input_and_geometry() {
        assert!(render(&fixture(), &[block()], &[]).is_err());
        let mut b = block();
        b.quad[0][0] = f32::NAN;
        assert!(render(&fixture(), &[b], &["x".into()]).is_err());
        assert!(render(b"not an image", &[], &[]).is_err());
    }
    #[test]
    fn rotated_block_renders_without_touching_unrelated_pixels() {
        let mut b = block();
        b.quad = [[20., 5.], [95., 20.], [90., 40.], [15., 25.]];
        let r = render(&fixture(), &[b], &["Thai ภาษาไทย".into()]).unwrap();
        let layer = image::load_from_memory(&r.overlay_png)
            .unwrap()
            .into_rgba8();
        assert_eq!(layer.get_pixel(0, 0)[3], 0);
        assert_eq!(layer.get_pixel(20, 5)[3], 255);
    }
}
