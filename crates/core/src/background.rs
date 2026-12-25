use crate::util::{new_pixmap, pixmap_byte_len};
use anyhow::{Context, Result};
use std::path::Path;
use tiny_skia::{Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

/// Round up to nearest even integer
fn ceil_even(val: f64) -> Result<u32> {
    let rounded = (val / 2.0).ceil() * 2.0;
    anyhow::ensure!(
        rounded.is_finite() && rounded > 0.0 && rounded <= (i32::MAX / 4) as f64,
        "Image dimension is out of range: {val}"
    );
    Ok(rounded as u32)
}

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
    let mut data = output.stdout;
    anyhow::ensure!(
        data.len() == expected,
        "Incomplete cover frame: expected {expected} bytes, got {}",
        data.len()
    );
    // FFmpeg emits straight RGBA; tiny-skia stores premultiplied RGBA.
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3] as u16;
        for channel in &mut pixel[..3] {
            *channel = ((*channel as u16 * alpha + 127) / 255) as u8;
        }
    }
    let dimensions = tiny_skia::IntSize::from_wh(size, size).context("Invalid cover dimensions")?;
    Pixmap::from_vec(data, dimensions).context("Invalid cover pixel buffer")
}

/// Calculate circle and output parameters for video processing
#[derive(Debug, Clone)]
pub struct VideoGeometry {
    pub circle_crop: bool,
    pub video_resize: (u32, u32),
    pub video_crop: (u32, u32),
    pub crop_offset: (u32, u32),
    pub output_size: (u32, u32),
    pub rotation_size: u32,
    pub circle_radius: f64,
    pub circle_thickness: u32,
    /// Center crop in source display coordinates, before resizing.
    pub source_crop: (f64, f64, f64, f64),
}

impl VideoGeometry {
    pub fn background(&self, cover: Option<&Path>) -> Result<Pixmap> {
        let cover_size = (self.circle_radius * 2.0) as u32;
        let cover = cover
            .map(|path| {
                load_cover(path, cover_size)
                    .with_context(|| format!("Failed to load cover: {}", path.display()))
            })
            .transpose()?;
        generate_background(
            self.output_size,
            self.circle_radius,
            self.circle_thickness,
            cover.as_ref(),
        )
    }

    pub fn new(
        height: i32,
        width: i32,
        output_height_want: Option<i32>,
        circle_crop: bool,
        auto_crop: bool,
        display_all: bool,
    ) -> Result<Self> {
        anyhow::ensure!(
            width > 0 && height > 0,
            "Source dimensions must be positive"
        );
        anyhow::ensure!(
            output_height_want.is_none_or(|height| height > 0),
            "Output height must be positive"
        );
        let aspect_ratio = 16.0 / 9.0;
        let (w, h) = (width as f64, height as f64);

        // Calculate crop
        let (crop_w, crop_h) = if auto_crop {
            let video_ratio = w / h;
            if (video_ratio - aspect_ratio).abs() < 1e-3 {
                (w, h)
            } else if video_ratio < aspect_ratio {
                (w, w / aspect_ratio)
            } else {
                (h * aspect_ratio, h)
            }
        } else {
            (w, h)
        };

        let diagonal = crop_w.hypot(crop_h);
        let output_size = if display_all {
            let side = if circle_crop { crop_w } else { diagonal };
            (side, side)
        } else if circle_crop {
            (crop_w, crop_h)
        } else {
            (diagonal, crop_h)
        };
        let resize_ratio = output_height_want.map_or(1.0, |height| output_size.1 / height as f64);
        let video_resize = (w / resize_ratio, h / resize_ratio);
        let video_crop = (crop_w / resize_ratio, crop_h / resize_ratio);
        let output_size = (output_size.0 / resize_ratio, output_size.1 / resize_ratio);

        // Round to even
        let video_resize = (ceil_even(video_resize.0)?, ceil_even(video_resize.1)?);
        let video_crop = (ceil_even(video_crop.0)?, ceil_even(video_crop.1)?);
        let output_size = (ceil_even(output_size.0)?, ceil_even(output_size.1)?);
        let rotation_size = if circle_crop {
            video_crop.0
        } else {
            ceil_even((video_crop.0 as f64).hypot(video_crop.1 as f64))?
        };

        for (w, h) in [
            video_resize,
            video_crop,
            output_size,
            (rotation_size, rotation_size),
        ] {
            pixmap_byte_len(w, h)?;
        }
        if circle_crop {
            pixmap_byte_len(
                video_crop
                    .0
                    .checked_mul(2)
                    .context("Alpha width overflow")?,
                video_crop
                    .1
                    .checked_mul(2)
                    .context("Alpha height overflow")?,
            )?;
        }

        // Circle parameters
        let circle_radius = (1.565 * video_crop.1 as f64) / 2.0;
        let circle_thickness = ((video_crop.1 as f64) / 120.0).ceil().max(1.0) as u32;

        let crop_offset = (
            video_resize
                .0
                .checked_sub(video_crop.0)
                .context("Crop exceeds source width")?
                / 2,
            video_resize
                .1
                .checked_sub(video_crop.1)
                .context("Crop exceeds source height")?
                / 2,
        );
        let scale_x = video_resize.0 as f64 / w;
        let scale_y = video_resize.1 as f64 / h;
        let source_crop = (
            crop_offset.0 as f64 / scale_x,
            crop_offset.1 as f64 / scale_y,
            video_crop.0 as f64 / scale_x,
            video_crop.1 as f64 / scale_y,
        );
        Ok(Self {
            circle_crop,
            video_resize,
            video_crop,
            crop_offset,
            output_size,
            rotation_size,
            circle_radius,
            circle_thickness,
            source_crop,
        })
    }
}

#[derive(Debug, Clone)]
pub struct PaintMsg {
    pub geometry: VideoGeometry,
    pub background: Pixmap,
    pub image_alpha: Pixmap,
}

impl PaintMsg {
    pub fn from_video_info(
        height: i32,
        width: i32,
        output_height_want: Option<i32>,
        cover: Option<&Path>,
        circle_crop: bool,
        auto_crop: bool,
        display_all: bool,
    ) -> Result<Self> {
        Self::new(
            VideoGeometry::new(
                height,
                width,
                output_height_want,
                circle_crop,
                auto_crop,
                display_all,
            )?,
            cover,
        )
    }

    pub fn new(geometry: VideoGeometry, cover: Option<&Path>) -> Result<Self> {
        let background = geometry.background(cover)?;
        let alpha = generate_alpha(geometry.video_crop, geometry.circle_crop)?;
        Ok(Self {
            geometry,
            background,
            image_alpha: alpha,
        })
    }
}

/// Generate alpha mask image (white circle on black) using tiny-skia.
///
/// Draws at 2x resolution for smoother anti-aliasing, then resizes down.
/// Returns a white `Pixmap` whose alpha channel holds mask coverage.
fn generate_alpha(video_crop: (u32, u32), circle_crop: bool) -> Result<Pixmap> {
    let (w, h) = (video_crop.0, video_crop.1);
    if !circle_crop {
        let mut pixmap = new_pixmap(w, h)?;
        pixmap.fill(tiny_skia::Color::WHITE);
        return Ok(pixmap);
    }
    let mut pixmap = new_pixmap(
        w.checked_mul(2).context("Alpha width overflow")?,
        h.checked_mul(2).context("Alpha height overflow")?,
    )?;

    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;

    let mut path_builder = PathBuilder::new();
    path_builder.push_circle(w as f32, h as f32, w as f32);
    if let Some(path) = path_builder.finish() {
        pixmap.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    // Scale down from 2x to target size using bilinear resize
    crate::util::pixmap_resize(&pixmap, w, h)
}

/// Generate background image with circle border and optional cover, using tiny-skia.
fn generate_background(
    output_size: (u32, u32),
    circle_radius: f64,
    circle_thickness: u32,
    cover: Option<&Pixmap>,
) -> Result<Pixmap> {
    let (width, height) = output_size;
    let mut pixmap = new_pixmap(width, height)?;
    // All backends encode/composite this background as an opaque surface.
    pixmap.fill(tiny_skia::Color::BLACK);

    // If cover exists, draw it dimmed onto the background
    if let Some(cover_pixmap) = cover {
        let offset_x = ((width as f64 - circle_radius * 2.0) / 2.0) as i32;
        let offset_y = ((height as f64 - circle_radius * 2.0) / 2.0) as i32;

        // Draw with reduced opacity (brightness = 0.2)
        let px_paint = PixmapPaint {
            opacity: 0.2,
            ..PixmapPaint::default()
        };
        pixmap.draw_pixmap(
            offset_x,
            offset_y,
            cover_pixmap.as_ref(),
            &px_paint,
            Transform::identity(),
            None,
        );
    }

    // Draw circle outline using stroke
    let cx = width as f64 / 2.0;
    let cy = height as f64 / 2.0;

    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;

    let mut path_builder = PathBuilder::new();
    path_builder.push_circle(cx as f32, cy as f32, circle_radius as f32);
    if let Some(path) = path_builder.finish() {
        let stroke = Stroke {
            width: circle_thickness as f32,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }

    Ok(pixmap)
}

#[cfg(test)]
mod tests {
    use super::PaintMsg;

    #[test]
    fn invalid_dimensions_return_errors_without_panicking() {
        use super::VideoGeometry;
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
        let paint = PaintMsg::from_video_info(54, 120, Some(54), None, true, true, false).unwrap();
        assert_eq!(paint.geometry.video_resize, (120, 54));
        assert_eq!(paint.geometry.video_crop, (96, 54));
        assert_eq!(paint.geometry.output_size, (96, 54));
        assert!(
            paint
                .background
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
        assert_eq!(paint.image_alpha.data()[3], 0);
    }

    #[test]
    fn display_all_keeps_the_full_non_circular_rotation() {
        let paint = PaintMsg::from_video_info(54, 96, None, None, false, true, true).unwrap();
        assert_eq!(paint.geometry.output_size, (112, 112));
        assert_eq!(paint.geometry.rotation_size, 112);
    }
}
