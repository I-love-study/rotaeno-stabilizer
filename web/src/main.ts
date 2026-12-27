import { t, translatePage } from './i18n.ts'
import { canSaveDirectly, cleanOldExports, Destination } from './output.ts'
import logo from '../../logo.png'

import type { Job, Update } from './worker/messages.ts'

function $<T extends HTMLElement = HTMLElement>(selector: string) {
  const element = document.querySelector<T>(selector)
  if (!element) throw Error('找不到页面元素 ' + selector)
  return element
}

$<HTMLLinkElement>('link[rel="icon"]').href = logo
const input = $<HTMLInputElement>('#source')
const cover = $<HTMLInputElement>('#cover')
const clear = $<HTMLButtonElement>('#clear')
const button = $<HTMLButtonElement>('#start')
const video = $<HTMLVideoElement>('video')
const link = $<HTMLAnchorElement>('#download')
const progress = $<HTMLProgressElement>('progress')
const preview = $<HTMLButtonElement>('#preview')
const direct = $<HTMLInputElement>('#direct')
const seconds = $<HTMLSelectElement>('#seconds')
const side = $<HTMLSelectElement>('#side')
const custom = $<HTMLInputElement>('#customSide')
function outputSide() {
  return side.value === 'custom' ? custom.valueAsNumber : Number(side.value) || 0
}
const bitrate = $<HTMLSelectElement>('#bitrate')
const controls = document.querySelectorAll<HTMLInputElement | HTMLSelectElement | HTMLButtonElement>('select,input,#clear,#preview')
const status = $('#status')
const pick = $('.pick')
$('#directRow').hidden = !canSaveDirectly
cover.onchange = () => {
  clear.hidden = !cover.files?.length
  $('#coverName').textContent = cover.files?.[0]?.name || ''
}
clear.onclick = () => { cover.value = ''; cover.dispatchEvent(new Event('change')) }
let active: Worker | undefined
let result: Destination | undefined
let url: string | undefined
let duration = 0

void cleanOldExports().catch(() => {})

function discardResult() {
  video.hidden = link.hidden = true
  video.removeAttribute('src')
  link.removeAttribute('href')
  video.load()
  if (url) URL.revokeObjectURL(url)
  url = undefined
  void result?.dispose()
  result = undefined
}
window.addEventListener('pagehide', event => {
  if (!event.persisted) {
    active?.terminate()
    discardResult()
  }
})

function reset() {
  discardResult()
  $('#report').hidden = true
  $('#info').textContent = ''
  status.textContent = ''
  progress.value = 0
  for (const metric of document.querySelectorAll('b')) metric.textContent = '—'
}

function mbps() {
  const size = outputSide() || Infinity
  return Number(bitrate.value) || (size <= 720 ? 5 : size <= 1080 ? 10 : 24)
}

function estimate() {
  const length = Math.min(duration || Infinity, Number(seconds.value) || Infinity)
  const size = Number.isFinite(length) ? `${(length * (mbps() + 0.16) / 8).toFixed(1)} MB` : t('时长未知')
  $('#estimate').textContent = input.files?.length ? `${t('预计输出')} ${size} · ${mbps()} Mbps` : ''
}
for (const control of [seconds, bitrate]) control.onchange = estimate
side.onchange = () => {
  $('#customRow').hidden = side.value !== 'custom'
  estimate()
}
custom.oninput = estimate

input.onchange = () => {
  reset()
  const file = input.files?.[0]
  $('#name').textContent = file?.name || t('选择或拖入 MP4 / MOV')
  button.disabled = preview.disabled = !file
  pick.classList.toggle('selected', !!file)
  duration = 0
  estimate()
  if (!file) return
  const probe = document.createElement('video')
  probe.preload = 'metadata'
  const src = URL.createObjectURL(file)
  probe.onloadedmetadata = probe.onerror = () => {
    if (input.files?.[0] === file) {
      duration = probe.duration
      estimate()
    }
    probe.onloadedmetadata = probe.onerror = null
    probe.removeAttribute('src')
    probe.load()
    URL.revokeObjectURL(src)
  }
  probe.src = src
}
pick.ondragover = event => {
  event.preventDefault()
  if (!input.disabled) pick.classList.add('drag')
}
pick.ondragleave = () => pick.classList.remove('drag')
pick.ondrop = event => {
  event.preventDefault()
  pick.classList.remove('drag')
  const files = event.dataTransfer?.files
  if (input.disabled || !files?.length) return
  if (files.length !== 1 || !/[.](mp4|mov)$/i.test(files[0].name)) {
    status.textContent = t('请拖入一个 MP4 或 MOV 文件。')
    return
  }
  input.files = files
  input.dispatchEvent(new Event('change'))
}

function stop(message: string, keep = false) {
  active?.terminate()
  active = undefined
  if (!keep) reset()
  for (const el of controls) el.disabled = false
  button.disabled = false
  button.textContent = t('开始导出')
  status.textContent = t(message)
}

function failure(error: unknown) {
  if (error instanceof DOMException) {
    if (error.name === 'AbortError') return t('已取消')
    if (error.name === 'QuotaExceededError') return t('存储空间不足，请直接保存到磁盘或降低码率。')
  }
  return error instanceof Error ? error.message : String(error)
}

async function run(isPreview: boolean) {
  const file = input.files?.[0]
  if (!file || active) return
  if (side.value === 'custom' && !custom.reportValidity()) return
  // Only the benchmark and regression runners override automatic selection.
  const backend = document.body.dataset.benchmarkBackend ?? 'auto'
  if (backend !== 'gl' && backend !== 'gpu' && backend !== 'auto') throw Error('Invalid benchmark backend')
  reset()
  for (const el of controls) el.disabled = true
  button.disabled = true
  const name = file.name.replace(/\.[^.]*$/, '') + (isPreview ? '-preview.mp4' : '-stable.mp4')
  try {
    const dest = await Destination.open(!isPreview && direct.checked, name, file)
    result = dest
    const start = performance.now()
    const worker = new Worker(new URL('./worker/worker.ts', import.meta.url), { type: 'module' })
    active = worker
    button.disabled = false
    button.textContent = t('取消处理')
    const mode = dest.mode === '内存' ? t('内存模式，长视频可能耗尽内存') : t(dest.mode)
    $('#report').hidden = false
    status.textContent = `${mode} · ${t('正在读取录屏…')}`
    worker.onerror = event => { if (active === worker) stop(event.message || t('无法启动处理线程')) }
    worker.onmessage = async ({ data }: MessageEvent<Update>) => {
      if (active !== worker) return
      try {
        if ('error' in data) return stop(data.error.split(' | ').map(t).join(' · '))
        if ('chunk' in data) {
          await dest.write(data.chunk)
          data.ack.postMessage(true)
          data.ack.close()
          return
        }
        if ('info' in data) {
          $('#info').textContent = data.info + ' · ' + mode
          return
        }
        if ('progress' in data) {
          progress.value = data.progress
          return
        }
        let blob: Blob | undefined
        if (data.done) {
          button.disabled = true
          blob = await dest.finish(data.buffer)
        }
        const elapsed = (performance.now() - start) / 1000
        $('#speed').textContent = (data.duration / elapsed).toFixed(2) + '×'
        $('#fps').textContent = (data.frames / elapsed).toFixed(1)
        $('#time').textContent = elapsed.toFixed(2) + ' s'
        const stats = data.frames + ' ' + t('帧') + ' · ' + data.duration.toFixed(2) + ' s'
        const left = progress.value > 0 ? Math.ceil(elapsed * (1 - progress.value) / progress.value) : 0
        status.textContent = t('已处理') + ' ' + stats + (left ? ` · ${t('预计剩余')} ${left} s` : '')
        if (!blob) return
        url = URL.createObjectURL(blob)
        video.src = link.href = url
        link.download = name
        video.hidden = false
        link.hidden = dest.mode === '磁盘'
        progress.value = 1
        const label = isPreview ? t('预览完成') : dest.mode === '磁盘' ? t('已保存到磁盘') : t('导出完成')
        stop(`${label} · ${stats} · ${(blob.size / 1e6).toFixed(1)} MB`, true)
      } catch (error) {
        if (active === worker) stop(failure(error))
      }
    }
    worker.postMessage({
      file, cover: cover.files?.[0], backend, stream: dest.mode !== '内存',
      outputCodec: $<HTMLSelectElement>('#codec').value === 'hevc' ? 'hevc' : 'avc',
      side: outputSide(), seconds: isPreview ? 5 : Number(seconds.value), bitrate: mbps() * 1e6,
    } satisfies Job)
  } catch (error) {
    stop(failure(error))
  }
}

button.onclick = () => active ? stop(t('已取消')) : void run(false)
preview.onclick = () => void run(true)

let offline = ''
function setOffline(message: string) {
  offline = message
  $('#offline').textContent = t(message)
}
translatePage(() => {
  setOffline(offline)
  estimate()
  if (!input.files?.length) $('#name').textContent = t('选择或拖入 MP4 / MOV')
  button.textContent = t('开始导出')
})

if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  navigator.serviceWorker.register('./sw.js')
    .then(() => navigator.serviceWorker.ready)
    .then(() => { setOffline('已可离线使用') })
    .catch(() => { setOffline('离线缓存不可用') })
}
