import type { StreamTargetChunk } from 'mediabunny'

export interface Job {
  file: File
  cover?: File
  side: number
  seconds: number
  bitrate: number
  outputCodec: 'avc' | 'hevc'
  backend: 'auto' | 'gl' | 'gpu'
  stream: boolean
}

export type Update =
  | { error: string }
  | { info: string }
  | { progress: number }
  | { chunk: StreamTargetChunk, ack: MessagePort }
  | { frames: number, duration: number, done?: boolean, buffer?: ArrayBuffer }
