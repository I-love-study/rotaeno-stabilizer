import type { Rotation, VideoSample } from 'mediabunny'
import type { Geometry } from './geometry.ts'
import hook from '../../../crates/core/src/processing/libplacebo_rotate_v2.hook?raw'

// Adapt the two libplacebo passes to one fullscreen triangle. Each vertex
// computes the same angle, so no readback or intermediate texture is needed.
const [, decode, rotate] = hook.split('//!HOOK MAIN')
// Map upright display coordinates back to the undecorated decoder frame.
export function sourceUV(rotation: Rotation, x: string, y: string) {
  switch (rotation) {
    case 90: return [y, '1.0 - ' + x]
    case 180: return ['1.0 - ' + x, '1.0 - ' + y]
    case 270: return ['1.0 - ' + y, x]
    default: return [x, y]
  }
}

function common(rotation: Rotation) {
  return `#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D HOOKED_raw;
#define ROTAENO_WEBGL
#define HOOKED_size vec2(textureSize(HOOKED_raw, 0)).${rotation % 180 ? 'yx' : 'xy'}
#define HOOKED_mul 1.0
vec2 sourceUV(vec2 p) { return vec2(${sourceUV(rotation, 'p.x', 'p.y')}); }
#define HOOKED_tex(p) texture(HOOKED_raw, sourceUV(p))
vec3 read_marker_pixel(ivec2 p) {
    vec2 uv = sourceUV((vec2(p) + 0.5) / HOOKED_size);
    return texelFetch(HOOKED_raw, ivec2(uv * vec2(textureSize(HOOKED_raw, 0))), 0).rgb;
}
`
}
const vertex = decode + `
out vec2 uv;
flat out vec4 bits;
void main() {
    uv = vec2(gl_VertexID == 1 ? 2 : 0, gl_VertexID == 2 ? 2 : 0);
    gl_Position = vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0, 1);
    bits = hook();
}`

function fragment({ cover, ...values }: Geometry, background: OffscreenCanvas | null) {
  return `
uniform highp sampler2D cover;
in vec2 uv;
flat in vec4 bits;
out vec4 pixel;
vec3 cover_color() { return ${background ? 'texture(cover, uv).rgb' : 'vec3(0.0)'}; }
#define HOOKED_pos uv
#define ROTATION_ANGLE_tex(p) bits
` + rotate.replace(/@(\w+)@/g, (_, name: string) => {
    if (!Object.hasOwn(values, name)) throw Error('缺少着色器参数 ' + name)
    return String(values[name as keyof typeof values])
  }) + `
void main() {
    pixel = hook();
}`
}

export function createRenderer(side: number, rotation: Rotation, background: OffscreenCanvas | null, geometry: Geometry) {
  const canvas = new OffscreenCanvas(side, side)
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'high-performance' })
  if (!gl) throw Error('无法启动 WebGL2，请检查浏览器图形加速设置。')
  const program = gl.createProgram()
  const debug = gl.getExtension('WEBGL_debug_renderer_info')
  if (debug) console.log('Worker WebGL2', gl.getParameter(debug.UNMASKED_RENDERER_WEBGL))
  const frag = fragment(geometry, background)
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, frag]] as const) {
    const shader = gl.createShader(type)
    if (!shader) throw Error('无法创建着色器')
    gl.shaderSource(shader, common(rotation) + source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
    gl.deleteShader(shader)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    throw Error((gl.getAttachedShaders(program) ?? []).map(s => gl.getShaderInfoLog(s)).join(' ') + gl.getProgramInfoLog(program))
  }
  gl.useProgram(program)
  if (background) {
    gl.activeTexture(gl.TEXTURE1)
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture())
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, background)
    gl.uniform1i(gl.getUniformLocation(program, 'cover'), 1)
    gl.activeTexture(gl.TEXTURE0)
  }
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture())
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  return (sample: VideoSample) => {
    if (gl.isContextLost()) throw Error('GPU 上下文已丢失，请降低分辨率后重试。')
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, sample.toCanvasImageSource())
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    return canvas
  }
}
