use rotaeno_stabilizer_core::geometry::VideoGeometry;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Geometry {
    #[wasm_bindgen(readonly)]
    pub video_w: u32,
    #[wasm_bindgen(readonly)]
    pub video_h: u32,
    #[wasm_bindgen(readonly)]
    pub crop_x: f64,
    #[wasm_bindgen(readonly)]
    pub crop_y: f64,
    #[wasm_bindgen(readonly)]
    pub crop_w: f64,
    #[wasm_bindgen(readonly)]
    pub crop_h: f64,
    #[wasm_bindgen(readonly)]
    pub ring_radius: f64,
    #[wasm_bindgen(readonly)]
    pub ring_width: u32,
    #[wasm_bindgen(readonly)]
    pub cover_size: u32,
    #[wasm_bindgen(readonly)]
    pub cover_left: i32,
    #[wasm_bindgen(readonly)]
    pub cover_top: i32,
    #[wasm_bindgen(readonly)]
    pub cover_opacity: f64,
}

#[wasm_bindgen]
pub fn video_geometry(width: i32, height: i32, side: i32) -> Option<Geometry> {
    let height_override = (side != 0).then_some(side);
    let geometry = VideoGeometry::new(height, width, height_override, true, true, true).ok()?;
    let (crop_x, crop_y, crop_w, crop_h) = geometry.normalized_crop(width, height);
    let cover = geometry.cover_layout();
    Some(Geometry {
        video_w: geometry.video_crop.0,
        video_h: geometry.video_crop.1,
        crop_x,
        crop_y,
        crop_w,
        crop_h,
        ring_radius: geometry.circle_radius,
        ring_width: geometry.circle_thickness,
        cover_size: cover.size,
        cover_left: cover.x,
        cover_top: cover.y,
        cover_opacity: f64::from(cover.opacity),
    })
}
