import type { StreamTargetChunk } from 'mediabunny'

type Picker = (options: {
  suggestedName: string
  types: { description: string, accept: Record<string, string[]> }[]
}) => Promise<FileSystemFileHandle>

const picker = (window as Window & { showSaveFilePicker?: Picker }).showSaveFilePicker
export const canSaveDirectly = !!picker

async function directory() {
  const root = await navigator.storage.getDirectory()
  return root.getDirectoryHandle('rotaeno-exports', { create: true })
}

// A closed tab may not have time to unlink its temporary export.
export async function cleanOldExports() {
  const dir = await directory()
  for await (const [name, handle] of dir.entries()) {
    const stamp = /^job-(\d+)-[a-f0-9-]+[.]mp4$/.exec(name)
    if (handle.kind === 'file' && stamp && Date.now() - Number(stamp[1]) > 86400000)
      await dir.removeEntry(name).catch(() => {})
  }
}

export class Destination {
  private constructor(
    readonly mode: '磁盘' | '临时文件' | '内存',
    private handle?: FileSystemFileHandle,
    private writer?: FileSystemWritableFileStream,
    private temp?: FileSystemDirectoryHandle,
  ) {}

  static async open(direct: boolean, name: string, source: File) {
    if (direct && picker) {
      const handle = await picker.call(window, {
        suggestedName: name,
        types: [{ description: 'MP4', accept: { 'video/mp4': ['.mp4'] } }],
      })
      if (handle.name.toLowerCase() === source.name.toLowerCase()) throw Error('请使用不同的文件名，避免覆盖原始录屏。')
      return new Destination('磁盘', handle, await handle.createWritable())
    }
    try {
      const dir = await directory()
      const name = `job-${Date.now()}-${crypto.randomUUID()}.mp4`
      const handle = await dir.getFileHandle(name, { create: true })
      try {
        return new Destination('临时文件', handle, await handle.createWritable(), dir)
      } catch (error) {
        await dir.removeEntry(name)
        throw error
      }
    } catch {
      return new Destination('内存')
    }
  }

  async write(chunk: StreamTargetChunk) {
    if (!this.writer) throw Error('输出文件不可写')
    await this.writer.write(chunk)
  }

  async finish(buffer?: ArrayBuffer): Promise<Blob> {
    if (this.writer && this.handle) {
      await this.writer.close()
      this.writer = undefined
      return this.handle.getFile()
    }
    if (!buffer?.byteLength) throw Error('没有生成输出文件')
    return new Blob([buffer], { type: 'video/mp4' })
  }

  async dispose() {
    await this.writer?.abort().catch(() => {})
    if (this.temp && this.handle) await this.temp.removeEntry(this.handle.name).catch(() => {})
  }
}
