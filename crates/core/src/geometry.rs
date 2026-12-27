use crate::util::pixmap_byte_len;
use anyhow::{Context, Result};

/// Round up to nearest even integer
fn ceil_even(val: f64) -> Result<u32> {
    let rounded = (val / 2.0).ceil() * 2.0;
    anyhow::ensure!(
        rounded.is_finite() && rounded > 0.0 && rounded <= (i32::MAX / 4) as f64,
        "Image dimension is out of range: {val}"
    );
    Ok(rounded as u32)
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

pub struct CoverLayout {
    pub size: u32,
    pub x: i32,
    pub y: i32,
    pub opacity: f32,
}

impl VideoGeometry {
    pub fn cover_layout(&self) -> CoverLayout {
        let (w, h) = self.output_size;
        let diameter = self.circle_radius * 2.0;
        CoverLayout {
            size: diameter as u32,
            x: ((w as f64 - diameter) / 2.0) as i32,
            y: ((h as f64 - diameter) / 2.0) as i32,
            opacity: 0.2,
        }
    }

    /// Crop origin and extent in normalized texture coordinates.
    pub fn normalized_crop(&self, width: i32, height: i32) -> (f64, f64, f64, f64) {
        let (x, y, w, h) = self.source_crop;
        let (width, height) = (width as f64, height as f64);
        (x / width, y / height, w / width, h / height)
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
