# 性能测试和发布

运行 `cargo bench --locked -p rotaeno-stabilizer-core --bench pipeline` 测量仅视频、仅蒙版及双输出。基准需要支持 libx264 的 FFmpeg 和 ffprobe。输入为 1280×720、30 fps、60 帧合成视频。每组预热一次，随后取三次端到端耗时的中位数，包含进程启动和编码时间。

`Release builds` 工作流可手动触发，也可推送 `v*` 标签触发。两种方式都会生成 Windows、Linux、macOS 的桌面版、命令行版和 Python wheel。推送标签还会发布到 GitHub Releases，不会自动上传 PyPI。

本地构建请使用 Maturin 1.17 或更高的 1.x 版本。激活对应 Python 环境后，在仓库根目录选择一条命令。普通版和自由线程版的稳定 ABI 需分开构建。

```powershell
# CPython 3.12，生成适用于普通版 3.12+ 的 abi3 wheel
maturin build --locked --release -m crates/python/Cargo.toml -i python --out dist
# CPython 3.14t，生成该版本专用的 wheel
maturin build --locked --release -m crates/python/Cargo.toml -i python --out dist --no-default-features
# CPython 3.15t，生成适用于普通版和自由线程版 3.15+ 的 abi3t wheel
maturin build --locked --release -m crates/python/Cargo.toml -i python --out dist --no-default-features --features abi3t
```

Rust 调用方请将 `ProcessingOptions` 的 `fps`、`vfr` 改为 `frame_rate: FrameRate`，并使用 `RotationVersion::V1`、`RotationVersion::V2` 或 `RotationVersion::Visual`。可通过 `process_cancellable` 和每个任务独立的 `CancellationToken` 取消任务。
