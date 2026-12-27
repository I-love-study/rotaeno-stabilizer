import { createHash } from 'node:crypto'
import { copyFileSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { transformWithOxc, type Plugin } from 'vite'

// Include the final hashed Worker and WASM URLs, which aren't in index.html.
export function offlineSite(icon: string): Plugin {
  return {
    name: 'rotaeno-offline',
    apply: 'build',
    transformIndexHtml() {
      return [{ tag: 'link', attrs: { rel: 'manifest', href: './manifest.webmanifest' }, injectTo: 'head' }]
    },
    async writeBundle({ dir }) {
      if (!dir) throw Error('Missing build directory')
      copyFileSync(new URL('../../logo.png', import.meta.url), join(dir, 'icon-192.png'))
      copyFileSync(icon, join(dir, 'icon-512.png'))
      copyFileSync(new URL('../src/pwa/manifest.webmanifest', import.meta.url), join(dir, 'manifest.webmanifest'))
      const files = ['index.html', 'manifest.webmanifest', 'icon-192.png', 'icon-512.png',
        ...readdirSync(join(dir, 'assets')).sort().map(name => 'assets/' + name)]
      const serviceWorker = fileURLToPath(new URL('../src/pwa/sw.ts', import.meta.url))
      const { code } = await transformWithOxc(readFileSync(serviceWorker, 'utf8'), serviceWorker)
      const hash = createHash('sha256').update(code)
      for (const file of files) hash.update(file).update(readFileSync(join(dir, file)))
      const version = hash.digest('hex').slice(0, 16)
      writeFileSync(join(dir, 'sw.js'),
        `const version = "${version}", files = ${JSON.stringify(files)};\n${code}`)
    },
  }
}
