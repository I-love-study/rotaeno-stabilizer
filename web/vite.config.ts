import { defineConfig, normalizePath } from 'vite'
import { buildRust } from './scripts/build-rust.ts'
import { offlineSite } from './scripts/offline-site.ts'

export default defineConfig(() => {
  const { shader, icon } = buildRust()
  return {
    plugins: [offlineSite(icon)],
    resolve: { alias: [
      { find: /^rotate[.]wgsl(?=[?])/, replacement: normalizePath(shader) },
    ] },
    optimizeDeps: { include: ['mediabunny'] },
    server: { fs: { allow: [
      '.', '../logo.png', '../crates/app/ui/wordmark-black.png', '../crates/core/src/processing/libplacebo_rotate_v2.hook',
      shader,
    ] } },
  }
})
