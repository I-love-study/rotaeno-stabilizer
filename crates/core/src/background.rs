use crate::util::{new_pixmap, pixmap_byte_len};
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::Arc;
use vello_cpu::{
    Image, ImageSource, PixelMetadata, Pixmap, RenderContext, Resources,
    color::palette::css,
    kurbo::{Affine, Circle, Rect, Shape, Stroke},
    peniko::ImageAlphaType,
};

pub use crate::geometry::VideoGeometry;

/// Load a cover image from path via ffmpeg (supports any format), resized to `size`.
fn load_cover(path: &Path, size: u32) -> Result<Pixmap> {
    let expected = pixmap_byte_len(size, size)?;
    let output = crate::ffmpeg::capture(
        crate::ffmpeg::command()
            .args(["-nostdin"])
            .input(path)
            .frames(1)
            .format("rawvideo")
            .pix_fmt("rgba")
            .size(size, size)
            .pipe_stdout(),
    )
    .context("Failed to decode cover")?;
    anyhow::ensure!(
        output.status.success(),
        "Cover decoder failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data = output.stdout;
    anyhow::ensure!(
        data.len() == expected,
        "Incomplete cover frame: expected {expected} bytes, got {}",
        data.len()
    );
    // FFmpeg supplies straight RGBA. Vello premultiplies it on import.
    Ok(Pixmap::from_parts(
        data.into_boxed_slice().into_vec(),
        size as u16,
        size as u16,
        PixelMetadata::new(ImageAlphaType::Alpha, true),
    ))
}

pub(crate) fn brush(image: Arc<Pixmap>) -> Image {
    Image {
        image: ImageSource::Pixmap(image),
        sampler: Default::default(),
    }
}

/// Rasterize the circle in the coordinates of the target canvas.
/// Rotation about its center leaves this mask unchanged.
pub(crate) fn circle_alpha((w, h): (u32, u32), diameter: u32) -> Result<Vec<u8>> {
    let mut surface = new_pixmap(w, h)?;
    let mut ctx = RenderContext::new(surface.width(), surface.height());
    ctx.set_paint(css::WHITE);
    ctx.fill_path(&Circle::new((w as f64 / 2., h as f64 / 2.), diameter as f64 / 2.).to_path(0.05));
    ctx.flush();
    ctx.render(&mut surface, &mut Resources::new());
    Ok(surface
        .data_as_u8_slice()
        .chunks_exact(4)
        .map(|p| p[3])
        .collect())
}

impl VideoGeometry {
    pub fn background(&self, cover: Option<&Path>) -> Result<Pixmap> {
        let (w, h) = self.output_size;
        let mut surface = new_pixmap(w, h)?;
        let mut ctx = RenderContext::new(surface.width(), surface.height());
        ctx.set_paint(css::BLACK);
        ctx.fill_rect(&Rect::new(0., 0., w as f64, h as f64));
        if let Some(path) = cover {
            let layout = self.cover_layout();
            let image = load_cover(path, layout.size)
                .with_context(|| format!("Failed to load cover: {}", path.display()))?;
            ctx.set_transform(Affine::translate((layout.x as f64, layout.y as f64)));
            ctx.set_paint(brush(Arc::new(image)).with_alpha(layout.opacity));
            ctx.fill_rect(&Rect::new(0., 0., layout.size as f64, layout.size as f64));
            ctx.reset_transform();
        }
        ctx.set_stroke(Stroke::new(self.circle_thickness as f64));
        ctx.set_paint(css::WHITE);
        ctx.stroke_path(
            &Circle::new((w as f64 / 2., h as f64 / 2.), self.circle_radius).to_path(0.05),
        );
        ctx.flush();
        ctx.render(&mut surface, &mut Resources::new());
        Ok(surface)
    }

    pub(crate) fn write_background(&self, path: &Path, cover: Option<&Path>) -> Result<()> {
        std::fs::write(path, self.background(cover)?.data_as_u8_slice())
            .context("Cannot write raw background")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_dimensions_return_errors_without_panicking() {
        for (height, width, target) in [
            (0, 96, None),
            (54, -1, None),
            (54, 96, Some(0)),
            (54, 96, Some(i32::MAX)),
        ] {
            assert!(VideoGeometry::new(height, width, target, true, true, true).is_err());
        }
        assert!(crate::util::zeroed_buffer(usize::MAX).is_err());
    }

    #[test]
    fn crop_height_and_background_match_the_requested_layout() {
        let paint = VideoGeometry::new(54, 120, Some(54), true, true, false).unwrap();
        assert_eq!(paint.video_resize, (120, 54));
        assert_eq!(paint.video_crop, (96, 54));
        assert_eq!(paint.output_size, (96, 54));
        assert!(
            paint
                .background(None)
                .unwrap()
                .data_as_u8_slice()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
        assert_eq!(circle_alpha(paint.video_crop, 96).unwrap()[0], 0);
    }

    #[test]
    fn display_all_keeps_the_full_non_circular_rotation() {
        let paint = VideoGeometry::new(54, 96, None, false, true, true).unwrap();
        assert_eq!(paint.output_size, (112, 112));
        assert_eq!(paint.rotation_size, 112);
    }
}
