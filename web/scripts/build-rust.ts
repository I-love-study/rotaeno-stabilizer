import { execFileSync } from 'node:child_process'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

export function buildRust() {
  const output = execFileSync('cargo', [
    'build', '--locked', '--profile', 'web', '--target', 'wasm32-unknown-unknown',
    '--message-format=json-render-diagnostics', '-p', 'rotaeno-stabilizer-web',
  ], {
    cwd: fileURLToPath(new URL('../../', import.meta.url)),
    encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'],
  })
  const events = output.trim().split('\n').map(line => JSON.parse(line))
  const lib = events.find(e => e.reason === 'compiler-artifact' && e.target.name === 'rotaeno_stabilizer_web')
  const wasm: string | undefined = lib?.filenames.find((file: string) => file.endsWith('.wasm'))
  const dir: string | undefined = events.find(e =>
    e.reason === 'build-script-executed' && e.package_id === lib?.package_id)?.out_dir
  if (!wasm || !dir) throw Error('找不到 Cargo 生成的 WASM 或 WGSL')
  execFileSync('wasm-bindgen', [
    wasm, '--target', 'web', '--out-dir', fileURLToPath(new URL('../.generated/', import.meta.url)),
    '--out-name', 'stabilizer', '--remove-name-section',
  ], { stdio: 'inherit' })
  return { icon: join(dir, 'icon-512.png'), shader: join(dir, 'rotate.wgsl') }
}

if (import.meta.main) buildRust()
