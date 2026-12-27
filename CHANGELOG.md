# Changelog

## 2.1.0

You can now stabilize V2 recordings in your browser. Desktop exports are faster with both Legacy and Pipeline. See the [per-recording benchmarks](docs/version-benchmark.zh-CN.md).

### Web app

- Open an MP4 or MOV with V2 corner markers and preview the first five seconds. Processing stays on your device. No upload or local FFmpeg installation is required.
- Export the full recording or the first 5 or 30 seconds as MP4 with the main audio track. H.264 is the default. Choose H.265 (HEVC) on devices that support encoding it.
- Match the cropped source width, choose a 720, 1080 or 1920 pixel square, or enter a custom even side length. You can also adjust the bitrate and add cover art.
- Switch between English, Simplified Chinese, Japanese and Korean. The app shares the desktop version’s styling and follows your system’s light or dark theme.
- Automatic rendering tries WebGPU first and falls back to WebGL2. Input and output codec support depends on your browser and device.
- Save directly to disk in supported browsers or download the finished file. The app uses temporary browser storage when available to keep long exports out of memory.
- Reopen the app offline after the first successful cache update. See the [Web guide](web/README.md) for setup and browser requirements.

### Desktop, CLI and Python

- Legacy now composites the background and video in one pass when frame timing permits. Compared with 2.0.0, export time fell by 45.2% on our H.264 recording and 36.7% on our HEVC recording.
- Fixed automatic Vulkan device selection for libplacebo when FFmpeg includes log levels in its device list. On dual-GPU systems, this could silently select the integrated GPU even when a discrete GPU was available.
- The Pipeline backend now uses Vello CPU in place of tiny-skia. Existing `--pipeline` and `--backend pipeline` commands still work. Pipeline continues to require constant frame rate output.
- Native and Web renderers now share calculations for cropping, ring placement and cover layout. WebGL2 and libplacebo also share V2 marker decoding and rotation shader code.
- In the desktop app and CLI, the optional message filter after `/` in `RUST_LOG` now matches a literal substring. For example, `RUST_LOG=info/Video` selects messages containing `Video`. Update filters that used regular expressions.

## 2.0.0

The original Python desktop app has been rewritten in Rust. Version 2 includes a desktop app, a CLI and Python bindings.

- Stabilize V1 and V2 recordings, or try experimental visual tracking without corner markers.
- Export video with optional cover art, a matching mask, or FFmpeg rotation commands.
- Choose between FFmpeg, the Rust pipeline and Vulkan acceleration via libplacebo.
- Download the desktop app and CLI separately. Windows x64 uses ZIP, and Linux x64 and macOS ARM64 use `.tar.gz`.
- Use the processing engine from Python 3.12 or later through the `rotaeno-stabilizer` package.

When upgrading scripts from 1.x, pass the input file with `-i` and replace `-bg` or `--background-path` with `--cover`. The final 1.x desktop release is [1.0.3](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.3).
