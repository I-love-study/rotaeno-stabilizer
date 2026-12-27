import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'
import { buildRust } from '../scripts/build-rust.ts'

const shared = readFileSync(buildRust().shader, 'utf8')
const browser = await chromium.launch({ channel: 'chrome' })
try {
  const page = await browser.newPage()
  // Provide a secure context without starting a development server.
  await page.route('http://localhost/', route => route.fulfill({ body: '<html></html>', contentType: 'text/html' }))
  await page.goto('http://localhost/')
  const verified = await page.evaluate(async shared => {
    const adapter = await navigator.gpu?.requestAdapter()
    if (!adapter) return false
    const device = await adapter.requestDevice()
    const module = device.createShaderModule({
      code: `
      ${shared}
      @group(0) @binding(0) var<storage, read_write> results: array<vec4f>;
      var<private> marker: u32;
      fn read_marker_pixel(p: vec2i) -> vec3f {
        let shift = select(6u, 0u, p.y >= 32) + select(3u, 0u, p.x >= 32);
        let rgb = marker >> shift;
        return vec3f(vec3u(rgb >> 2u, rgb >> 1u, rgb) & vec3u(1));
      }
      @compute @workgroup_size(64)
      fn check(@builtin(global_invocation_id) id: vec3u) {
        marker = id.x;
        let code = decode_code(vec2i(64));
        let xy = rotate_offset(vec2f(1, 0), f32(code));
        results[id.x] = vec4f(f32(code), xy, 0);
      }
    ` })
    const pipeline = await device.createComputePipelineAsync({
      layout: 'auto', compute: { module, entryPoint: 'check' },
    })
    const size = 4096 * 16
    const output = device.createBuffer({ size, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC })
    const read = device.createBuffer({ size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST })
    const encoder = device.createCommandEncoder()
    const pass = encoder.beginComputePass()
    pass.setPipeline(pipeline)
    pass.setBindGroup(0, device.createBindGroup({
      layout: pipeline.getBindGroupLayout(0), entries: [{ binding: 0, resource: { buffer: output } }],
    }))
    pass.dispatchWorkgroups(64)
    pass.end()
    encoder.copyBufferToBuffer(output, 0, read, 0, size)
    device.queue.submit([encoder.finish()])
    await read.mapAsync(GPUMapMode.READ)
    const values = new Float32Array(read.getMappedRange())
    for (let code = 0; code < 4096; code++) {
      const i = code * 4
      // GPU coordinates run from destination to source.
      const angle = code * 2 * Math.PI / 4096
      const delta = Math.hypot(values[i + 1] - Math.cos(angle), values[i + 2] - Math.sin(angle))
      if (values[i] !== code || !(delta < 0.0001)) throw Error('V2 mismatch at ' + code)
    }
    read.unmap()
    device.destroy()
    return true
  }, shared)
  if (verified) console.log('WebGPU verified all 4096 V2 codes and rotations')
  else if (process.argv.includes('--if-available')) console.log('SKIP no WebGPU adapter')
  else throw Error('WebGPU unavailable')
} finally {
  await browser.close()
}
