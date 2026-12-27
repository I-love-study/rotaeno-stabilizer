import { chromium } from 'playwright-core'
import { resolve } from 'node:path'
import { createServer, preview } from 'vite'

const backend = process.argv[5] || 'auto'
if (!['auto', 'gl', 'gpu'].includes(backend)) throw Error('Expected backend: auto, gl or gpu')
const address = { port: 0, host: '127.0.0.1' }
const server = process.env.BENCH_DIST === '1'
  ? await preview({ configFile: false, preview: address })
  : await (await createServer({ server: address })).listen()
let browser
try {
  const args = process.env.HIGH_GPU === '1'
    ? ['--force_high_performance_gpu', '--force-high-performance-gpu', '--use-angle=d3d11'] : []
  browser = await chromium.launch({ channel: 'chrome', headless: true, args })
  const page = await browser.newPage()
  page.on('pageerror', console.error)
  page.on('console', msg => { if (msg.type() !== 'debug') console.log(msg.text()) })
  await page.goto(server.resolvedUrls!.local[0])
  console.log(browser.version(), await page.evaluate(() => {
    const gl = document.createElement('canvas').getContext('webgl2')
    const debug = gl?.getExtension('WEBGL_debug_renderer_info')
    return gl && debug ? gl.getParameter(debug.UNMASKED_RENDERER_WEBGL) : 'Unknown renderer'
  }))
  await page.setInputFiles('#source', resolve(process.argv[2] || '../test/test_5s.mp4'))
  if (process.argv[6]) await page.setInputFiles('#cover', resolve(process.argv[6]))
  const size = process.argv[3] || '1080'
  if (['720', '1080', '1920', 'auto'].includes(size)) {
    await page.selectOption('#side', size)
  } else {
    await page.selectOption('#side', 'custom')
    await page.fill('#customSide', size)
    if (!await page.locator('#customSide').evaluate((el: HTMLInputElement) => el.checkValidity()))
      throw Error('Expected an even output size')
  }
  await page.selectOption('#seconds', process.argv[4] || '5')
  await page.locator('details').evaluate(el => el.setAttribute('open', ''))
  await page.evaluate(value => { document.body.dataset.benchmarkBackend = value }, backend)
  if (process.env.BENCH_CODEC) await page.selectOption('#codec', process.env.BENCH_CODEC)
  if (process.env.BENCH_MBPS) await page.selectOption('#bitrate', process.env.BENCH_MBPS)
  const start = performance.now()
  await page.click('#start')
  await page.waitForFunction(() => !document.querySelector<HTMLInputElement>('#source')!.disabled, null, { timeout: 1800000 })
  console.log('Elapsed seconds:', (performance.now() - start) / 1000)
  console.log(await page.locator('section').innerText())
  if (await page.locator('#download').isHidden()) throw Error('No output')
  const download = page.waitForEvent('download')
  await page.click('#download')
  await (await download).saveAs(resolve(process.env.BENCH_OUTPUT || '../target/web-' + backend + (process.argv[6] ? '-cover' : '') + '.mp4'))
} finally {
  await browser?.close()
  await server.close()
}
