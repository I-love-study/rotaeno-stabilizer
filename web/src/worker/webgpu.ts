import type { Rotation, VideoSample } from 'mediabunny'
import type { Geometry } from './geometry.ts'
import shared from 'rotate.wgsl?raw'
import { sourceUV } from './webgl.ts'

// External textures sample the visible rectangle of a VideoFrame, including
// the browser's YUV conversion. No intermediate RGBA upload is required.
function shader(width: number, height: number, side: number, rotation: Rotation, background: OffscreenCanvas | null, g: Geometry) {
  return `
@group(0) @binding(0) var video: texture_external;
@group(0) @binding(1) var linear: sampler;
${background ? '@group(0) @binding(2) var cover: texture_2d<f32>;' : ''}
const size = vec2f(${width}, ${height});
const outputSize = ${side}.0;
fn raw(p: vec2f) -> vec2f {
  return vec2f(${sourceUV(rotation, 'p.x', 'p.y')});
}
fn read_marker_pixel(p: vec2i) -> vec3f {
  let uv = raw((vec2f(p) + 0.5) / size);
  return textureLoad(video, vec2i(uv * vec2f(textureDimensions(video)))).rgb;
}
${shared}
struct Vertex {
  @builtin(position) pos: vec4f,
  @location(0) offset: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> Vertex {
  let xy = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 0.5;
  let code = decode_code(vec2i(size));
  return Vertex(vec4f(xy * vec2f(2,-2), 0, 1), rotate_offset(xy * outputSize, f32(code)));
}
@fragment fn fs(v: Vertex) -> @location(0) vec4f {
  let dist = length(v.pos.xy - outputSize * 0.5);
  let coord = source_coordinates(v.offset, vec2f(${g.VIDEO_W}, ${g.VIDEO_H}),
    vec2f(${g.CROP_X}, ${g.CROP_Y}), vec2f(${g.CROP_W}, ${g.CROP_H}), ${g.CIRCLE_CROP}, dist);
  let base = ${background ? 'textureLoad(cover, vec2i(v.pos.xy), 0).rgb' : 'vec3f(0)'};
  let bg = ring_background(dist, ${g.RING_RADIUS}, ${g.RING_WIDTH}, base);
  if (coord.z == 0.0) { return vec4f(bg, 1); }
  let rgb = textureSampleBaseClampToEdge(video, linear, raw(coord.xy)).rgb;
  return composite(vec4f(rgb, coord.z), bg);
}`
}

export async function createGpuRenderer(width: number, height: number, side: number, rotation: Rotation, background: OffscreenCanvas | null, geometry: Geometry) {
  const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' })
  if (!adapter) throw Error('此浏览器无法使用 WebGPU，请选择 WebGL2。')
  console.log('Worker WebGPU', adapter.info?.vendor, adapter.info?.architecture)
  const device = await adapter.requestDevice()
  let failure: string | undefined
  device.lost.then(info => { failure = info.message || 'GPU 设备已断开' })
  device.onuncapturederror = event => { failure = event.error.message }
  const canvas = new OffscreenCanvas(side, side)
  const context = canvas.getContext('webgpu')
  if (!context) throw Error('无法创建 WebGPU 画布')
  const format = navigator.gpu.getPreferredCanvasFormat()
  context.configure({ device, format, alphaMode: 'opaque' })
  const module = device.createShaderModule({ code: shader(width, height, side, rotation, background, geometry) })
  const pipeline = await device.createRenderPipelineAsync({
    layout: 'auto',
    vertex: { module, entryPoint: 'vs' },
    fragment: { module, entryPoint: 'fs', targets: [{ format }] },
  })
  const layout = pipeline.getBindGroupLayout(0)
  const sampler = device.createSampler({ minFilter: 'linear', magFilter: 'linear' })
  const bindings: GPUBindGroupEntry[] = [{ binding: 1, resource: sampler }]
  if (background) {
    const texture = device.createTexture({
      size: [side, side], format: 'rgba8unorm',
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT,
    })
    device.queue.copyExternalImageToTexture({ source: background }, { texture }, [side, side])
    bindings.push({ binding: 2, resource: texture.createView() })
  }
  return (sample: VideoSample) => {
    if (failure) throw Error(failure)
    const source = sample.toCanvasImageSource()
    if (!(source instanceof VideoFrame)) throw Error('需要直接解码的视频帧，请切换 WebGL2。')
    const group = device.createBindGroup({
      layout, entries: [
        { binding: 0, resource: device.importExternalTexture({ source }) },
        ...bindings,
      ]
    })
    const encoder = device.createCommandEncoder()
    const pass = encoder.beginRenderPass({
      colorAttachments: [{
        view: context.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store',
      }]
    })
    pass.setPipeline(pipeline)
    pass.setBindGroup(0, group)
    pass.draw(3)
    pass.end()
    device.queue.submit([encoder.finish()])
    return canvas
  }
}
