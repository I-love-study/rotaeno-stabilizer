# 性能测试和发布

运行 `cargo bench --locked -p rotaeno-stabilizer-core --bench pipeline` 测量仅视频、仅蒙版及双输出。基准需要支持 libx264 的 FFmpeg 和 ffprobe。输入为 1280×720、30 fps、60 帧合成视频。每组预热一次，随后取三次端到端耗时的中位数，包含进程启动和编码时间。

`Release builds` 手动运行时默认只构建 Linux x64 的桌面版、CLI、两个 manylinux wheel 和源码包。勾选 `full` 可验证全部平台。手动运行只生成 Actions 构件，即使选择标签也不会发布。

推送与根目录 Cargo.toml 中工作区版本对应的标签（如 `v2.0.0`）会自动执行完整构建。两条发布流程独立运行，任一失败时另一条仍可发布。

- GitHub Releases 提供 Linux x64、Windows x64、macOS ARM64 的桌面版和 CLI，每个版本单独打包。Windows 使用 `.zip`，Linux 和 macOS 使用 `.tar.gz`。
- PyPI 提供 Windows、macOS、manylinux 2.28、musllinux 1.2 的 x86_64 和 ARM64 包，每个平台构建两种 ABI，共 16 个 wheel 和一个源码包。musllinux 在对应容器中验证安装和导入，其他 wheel 运行 Python API 测试。

首次发布前，在 GitHub 仓库创建 `pypi` 环境，并在 PyPI 为 `rotaeno-stabilizer` 配置 GitHub Trusted Publisher。填写仓库 `I-love-study/rotaeno-stabilizer`、工作流文件 `release.yml` 和环境 `pypi`。首次创建项目可使用 Pending Publisher。建议先手动运行完整构建，再推送新版本标签。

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
