import init, { video_geometry } from '../../.generated/stabilizer.js'

export type Geometry = Awaited<ReturnType<typeof loadGeometry>>

export async function loadGeometry(width: number, height: number, side: number) {
  await init()
  const geometry = video_geometry(width, height, side)
  if (!geometry) throw Error('视频或输出尺寸超出支持范围')
  try {
    // With circle crop and full display the square spans the cropped width.
    if (!side) side = geometry.video_w
    return {
      VIDEO_W: geometry.video_w, VIDEO_H: geometry.video_h,
      CROP_X: geometry.crop_x, CROP_Y: geometry.crop_y,
      CROP_W: geometry.crop_w, CROP_H: geometry.crop_h,
      cover: {
        size: geometry.cover_size, left: geometry.cover_left,
        top: geometry.cover_top, opacity: geometry.cover_opacity,
      },
      OUTPUT_W: side, OUTPUT_H: side,
      CIRCLE_CROP: true, ROTATION_FILTER: 1, DRAW_BACKGROUND: true,
      RING_RADIUS: geometry.ring_radius.toFixed(10), RING_WIDTH: geometry.ring_width.toFixed(1),
    }
  } finally {
    geometry.free()
  }
}
