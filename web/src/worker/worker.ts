import type { Job, Update } from './messages.ts'
import type { Geometry } from './geometry.ts'
import type { Rotation } from 'mediabunny'
import { Input, BlobSource, MP4, QTFF, Conversion, Output, Mp4OutputFormat, BufferTarget, StreamTarget, canEncodeVideo } from 'mediabunny'
import { createRenderer } from './webgl.ts'
import { createGpuRenderer } from './webgpu.ts'
import { loadGeometry } from './geometry.ts'

function send(update: Update) {
  const transfer = 'buffer' in update && update.buffer ? [update.buffer] : []
  self.postMessage(update, { transfer })
}

// Wait for each positional write before accepting the next chunk. MP4
// finalization can seek backwards to patch headers.
function streamingTarget() {
  return new StreamTarget(new WritableStream({
    write(chunk) {
      return new Promise<void>(resolve => {
        const { port1, port2 } = new MessageChannel()
        port1.onmessage = () => { port1.close(); resolve() }
        // Several non-contiguous sections may share one backing buffer.
        if (chunk.data.byteLength !== chunk.data.buffer.byteLength) chunk = { ...chunk, data: chunk.data.slice() }
        self.postMessage({ chunk, ack: port2 } satisfies Update, { transfer: [port2, chunk.data.buffer] })
      })
    },
  }), { chunked: true, chunkSize: 2 * 1024 * 1024 })
}

async function prepareCover(file: File | undefined, side: number, layout: Geometry['cover']) {
  if (!file) return null
  const image = await createImageBitmap(file)
  const canvas = new OffscreenCanvas(side, side)
  const ctx = canvas.getContext('2d', { alpha: false })
  if (!ctx) throw Error('无法创建曲绘画布')
  const { left, top, size, opacity } = layout
  ctx.globalAlpha = opacity
  ctx.imageSmoothingQuality = 'high'
  ctx.drawImage(image, left, top, size, size)
  image.close()
  return canvas
}

self.onmessage = async ({ data: { file, cover, side, seconds, backend, stream, bitrate, outputCodec } }: MessageEvent<Job>) => {
  const input = new Input({ source: new BlobSource(file), formats: [MP4, QTFF] })
  try {
    if (!self.VideoDecoder || !self.VideoEncoder || !self.OffscreenCanvas)
      throw Error('需要支持 WebCodecs 和 OffscreenCanvas 的浏览器，请使用 HTTPS 或 localhost。')
    const track = await input.getPrimaryVideoTrack()
    if (!track) throw Error('没有找到视频轨道。')
    const codec = await track.getCodec()
    const width = await track.getDisplayWidth()
    const height = await track.getDisplayHeight()
    const geometry = await loadGeometry(width, height, side)
    side = geometry.OUTPUT_W
    const label = outputCodec === 'hevc' ? 'H.265 (HEVC)' : 'H.264'
    const hardwareEncoder = await canEncodeVideo(outputCodec, {
      width: side, height: side, bitrate, hardwareAcceleration: 'prefer-hardware',
    })
    if (outputCodec === 'hevc' && !hardwareEncoder)
      throw Error('当前设备不支持此尺寸的 HEVC 编码，请降低尺寸或选择 H.264。')
    const info = `${codec} · ${width} × ${height} → ${label} · ${side} × ${side}`
    if (!await track.canDecode()) throw Error('无法解码，请尝试 H.264 录屏。 | ' + codec)
    // Conversion applies one acceleration preference to both decoder and encoder.
    const decoder = await track.getDecoderConfig()
    const hardwareDecoder = decoder && hardwareEncoder && (await VideoDecoder.isConfigSupported({
      ...decoder, hardwareAcceleration: 'prefer-hardware',
    })).supported

    // Cancel the track rotation in Conversion to avoid its intermediate canvas.
    // Mirrored tracks still use the library's full transform.
    const rotation = await track.getFlip() ? 0 : await track.getRotation()
    const background = await prepareCover(cover, side, geometry.cover)
    const webgl = () => createRenderer(side, rotation, background, geometry)
    let render: ReturnType<typeof webgl>
    let usingGpu = false
    if (backend === 'auto' || backend === 'gpu') {
      try {
        render = await createGpuRenderer(width, height, side, rotation, background, geometry)
        usingGpu = true
      } catch (error) {
        if (backend === 'gpu') throw error
        console.warn('WebGPU unavailable', error)
        render = webgl()
      }
    } else {
      render = webgl()
    }
    send({ info: info + (usingGpu ? ' · WebGPU' : ' · WebGL2') })
    const target = stream ? streamingTarget() : new BufferTarget()
    let running = false
    let frames = 0, duration = 0, first: number | undefined, lastReport = 0
    const conversion = await Conversion.init({
      input, tracks: 'primary',
      output: new Output({ format: new Mp4OutputFormat({ fastStart: false }), target }),
      trim: seconds ? { end: seconds } : undefined,
      video: {
        codec: outputCodec, bitrate, allowTransformationMetadata: false,
        rotate: ((360 - rotation) % 360) as Rotation,
        hardwareAcceleration: hardwareDecoder ? 'prefer-hardware' : 'no-preference',
        processedWidth: side, processedHeight: side,
        process(sample) {
          let canvas: OffscreenCanvas
          try {
            canvas = render(sample)
          } catch (error) {
            if (!usingGpu || backend !== 'auto') throw error
            console.warn('Switching to WebGL2', error)
            render = webgl()
            usingGpu = false
            send({ info: info + ' · WebGPU → WebGL2' })
            canvas = render(sample)
          }
          // Conversion.init probes the encoder with one frame before execute.
          if (!running) return canvas
          first ??= sample.timestamp
          duration = sample.timestamp + sample.duration - first
          frames++
          if (performance.now() - lastReport > 200) {
            lastReport = performance.now()
            send({ frames, duration })
          }
          return canvas
        },
      },
    })
    if (!conversion.isValid || !conversion.utilizedTracks.includes(track) || conversion.discardedTracks.length)
      throw Error('无法转换视频或音频轨道，请试试更低分辨率或 H.264 + AAC。 | ' +
        conversion.discardedTracks.map(t => t.reason).join(', '))
    let lastProgress = -1
    conversion.onProgress = progress => {
      const step = Math.floor(progress * 500)
      if (step !== lastProgress) send({ progress })
      lastProgress = step
    }
    running = true
    await conversion.execute()
    if (!frames) throw Error('没有解码出视频帧。')
    send({ frames, duration, done: true, buffer: target instanceof BufferTarget ? target.buffer ?? undefined : undefined })
  } catch (err) {
    send({ error: err instanceof Error ? err.message : String(err) })
  } finally {
    input.dispose()
  }
}
