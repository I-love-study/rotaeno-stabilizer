//! Shared utility functions for pixmap/alpha operations.

use anyhow::{Context, Result};
use tiny_skia::Pixmap;

/// Validate dimensions before allocating or passing them to an external decoder.
pub(crate) fn pixmap_byte_len(width: u32, height: u32) -> Result<usize> {
    tiny_skia::IntSize::from_wh(width, height).context("Invalid image dimensions")?;
    anyhow::ensure!(
        width <= i32::MAX as u32 / 4,
        "Image width exceeds tiny-skia's limit"
    );
    let len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|len| len.checked_mul(4))
        .context("Image size overflow")?;
    anyhow::ensure!(len <= isize::MAX as usize, "Image buffer is too large");
    Ok(len)
}

pub(crate) fn zeroed_buffer(len: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    data.try_reserve_exact(len)
        .with_context(|| format!("Cannot allocate {len} bytes"))?;
    data.resize(len, 0);
    Ok(data)
}

/// tiny-skia's new() uses infallible allocation; reserve through the standard
/// library first so allocation failures can be reported to the user.
pub(crate) fn new_pixmap(width: u32, height: u32) -> Result<Pixmap> {
    let len = pixmap_byte_len(width, height)?;
    let size = tiny_skia::IntSize::from_wh(width, height).context("Invalid image dimensions")?;
    Pixmap::from_vec(zeroed_buffer(len)?, size).context("Invalid image buffer")
}

/// Paint settings for bilinear-quality pixmap drawing (used for resize).
pub fn bilinear_paint() -> tiny_skia::PixmapPaint {
    tiny_skia::PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..tiny_skia::PixmapPaint::default()
    }
}

/// Resize a `Pixmap` using tiny_skia's built-in bilinear scaling via `draw_pixmap`.
pub fn pixmap_resize(src: &Pixmap, dst_w: u32, dst_h: u32) -> Result<Pixmap> {
    let mut dst = new_pixmap(dst_w, dst_h)?;
    let scale_x = dst_w as f32 / src.width() as f32;
    let scale_y = dst_h as f32 / src.height() as f32;
    dst.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &bilinear_paint(),
        tiny_skia::Transform::from_scale(scale_x, scale_y),
        None,
    );
    Ok(dst)
}
