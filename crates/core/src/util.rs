//! Shared utility functions for pixmap/alpha operations.

use anyhow::{Context, Result};
#[cfg(not(target_family = "wasm"))]
use vello_cpu::Pixmap;

/// Validate dimensions before allocating or passing them to an external decoder.
pub(crate) fn pixmap_byte_len(width: u32, height: u32) -> Result<usize> {
    anyhow::ensure!(width > 0 && height > 0, "Invalid image dimensions");
    anyhow::ensure!(
        width <= u16::MAX as u32 && height <= u16::MAX as u32,
        "Image dimensions exceed the Vello CPU limit"
    );
    let len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|len| len.checked_mul(4))
        .context("Image size overflow")?;
    anyhow::ensure!(len <= isize::MAX as usize, "Image buffer is too large");
    Ok(len)
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn zeroed_buffer(len: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    data.try_reserve_exact(len)
        .with_context(|| format!("Cannot allocate {len} bytes"))?;
    data.resize(len, 0);
    Ok(data)
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn new_pixmap(width: u32, height: u32) -> Result<Pixmap> {
    let data = zeroed_buffer(pixmap_byte_len(width, height)?)?;
    Ok(Pixmap::from_parts(
        data,
        width as u16,
        height as u16,
        Default::default(),
    ))
}
