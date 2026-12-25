# Changelog

## 2.0.0

The original Python desktop app has been rewritten in Rust. Version 2 includes a desktop app, a CLI and Python bindings.

- Stabilize V1 and V2 recordings, or try experimental visual tracking without corner markers.
- Export video with optional cover art, a matching mask, or FFmpeg rotation commands.
- Choose between FFmpeg, the Rust pipeline and Vulkan acceleration via libplacebo.
- Download the desktop app and CLI separately. Windows x64 uses ZIP, and Linux x64 and macOS ARM64 use `.tar.gz`.
- Use the processing engine from Python 3.12 or later through the `rotaeno-stabilizer` package.

When upgrading scripts from 1.x, pass the input file with `-i` and replace `-bg` or `--background-path` with `--cover`. The final 1.x desktop release is [1.0.3](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.3).
