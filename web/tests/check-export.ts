import assert from 'node:assert/strict'
import { join } from 'node:path'
import { chromium } from 'playwright-core'
import { preview } from 'vite'

const [, , dir, ...backends] = process.argv
const server = await preview({
  configFile: false, base: '/rotaeno-stabilizer/',
  preview: { host: '127.0.0.1', port: 0 },
})
const browser = await chromium.launch({ channel: 'chrome', args: ['--enable-unsafe-swiftshader'] })
try {
  const page = await browser.newPage({ viewport: { width: 375, height: 760 } })
  page.on('pageerror', console.error)
  await page.addInitScript(() => {
    // Exercise the real file writer with a private test file instead of a native dialog.
    Object.defineProperty(window, 'showSaveFilePicker', {
      value: async () =>
        (await navigator.storage.getDirectory()).getFileHandle('direct.mp4', { create: true })
    })
  })
  await page.goto(server.resolvedUrls!.local[0])
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null)
  await page.context().setOffline(true)
  await page.reload()
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
  assert.equal(await page.locator('#backend').count(), 0)
  assert(await page.locator('#report').isHidden())
  await page.setInputFiles('#source', join(dir, 'source.mp4'))
  await page.selectOption('#side', '720')
  for (const [language, label] of Object.entries({ en: 'Export', ja: '書き出す', ko: '내보내기', zh: '开始导出' })) {
    await page.selectOption('#language', language)
    assert.equal(await page.locator('#start').innerText(), label)
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
  }
  async function complete(button: string) {
    await page.click(button)
    await page.waitForFunction(() => !document.querySelector<HTMLInputElement>('#source')!.disabled)
    const status = await page.locator('#status').innerText()
    assert(await page.locator('#report').isVisible())
    assert.match(status, /完成|已保存/)
    console.log(status, await page.locator('#info').innerText())
  }
  for (const backend of backends) {
    await page.evaluate(value => { document.body.dataset.benchmarkBackend = value }, backend)
    await complete('#start')
    assert.match(await page.locator('#info').innerText(), /临时文件/)
    const download = page.waitForEvent('download')
    await page.click('#download')
    await (await download).saveAs(join(dir, backend + '.mp4'))
  }
  await page.evaluate(() => { delete document.body.dataset.benchmarkBackend })
  await page.selectOption('#side', 'auto')
  await complete('#preview')
  assert.match(await page.locator('#info').innerText(), /320 × 320/)
  await page.selectOption('#side', 'custom')
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
  await page.fill('#customSide', '801')
  await page.click('#start')
  assert(await page.locator('#customSide:invalid').count())
  await page.fill('#customSide', '800')
  await complete('#preview')
  assert.match(await page.locator('#info').innerText(), /800 × 800/)
  await page.selectOption('#side', '720')
  await page.check('#direct')
  await complete('#start')
  const directSize = () => page.evaluate(async () => {
    const handle = await (await navigator.storage.getDirectory()).getFileHandle('direct.mp4')
    return (await handle.getFile()).size
  })
  const size = await directSize()
  assert(size > 1000)
  await page.click('#start')
  await page.getByRole('button', { name: '取消处理' }).click()
  assert.equal(await page.locator('#status').innerText(), '已取消')
  assert.equal(await directSize(), size)
  // Change only this disposable browser context's cached Worker to simulate
  // missing WebGPU while still exercising the production fallback offline.
  await page.evaluate(async () => {
    const cache = await caches.open((await caches.keys()).find(key => key.startsWith('rotaeno:'))!)
    const worker = (await cache.keys()).find(request => request.url.includes('/assets/worker-'))!
    const original = await (await cache.match(worker))!.text()
    await cache.put(worker, new Response(
      'Object.defineProperty(navigator, "gpu", { value: undefined });\n' + original,
      { headers: { 'Content-Type': 'text/javascript' } },
    ))
    Object.defineProperty(navigator.storage, 'getDirectory', {
      value: () => Promise.reject(Error('storage unavailable')),
    })
  })
  await complete('#preview')
  assert.match(await page.locator('#info').innerText(), /WebGL2.*内存模式/)
  console.log('PASS offline reload, temporary file, direct save, cancel and memory preview')
} finally {
  await browser.close()
  await server.close()
}
