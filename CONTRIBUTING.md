# Building Rotaeno Stabilizer

[Project overview](README.en.md) · [性能测试、发布与 Python wheel](docs/development.zh-CN.md)

## Workspace

| Directory | Contents |
| --- | --- |
| [crates/app](crates/app) | Desktop UI, CLI, configuration and translations |
| [crates/core](crates/core) | Rotation detection, rendering and FFmpeg integration |
| [crates/python](crates/python/README.md) | Python bindings, type hints and API tests |
| [tests](tests) | Processing regression and benchmark scripts |

## Build from source

Install stable Rust with Cargo. For video processing, put `ffmpeg` and `ffprobe` on your PATH.
On Ubuntu, see the [CI workflow](.github/workflows/ci.yml) for the native desktop dependencies.

Run either command from the repository root.

```sh
cargo build --locked --release -p rotaeno-stabilizer
cargo build --locked --release -p rotaeno-stabilizer --no-default-features --target-dir target/cli
```

The first command builds the desktop app in `target/release`. The second builds a CLI-only executable in `target/cli/release`. Both are called `rotaeno-stabilizer` (`.exe` on Windows). The [app build workflow](.github/workflows/build-app.yml) packages each variant separately and includes the OS and architecture in the download names. Windows uses `.zip`, while Linux and macOS use `.tar.gz`.

## Check a change

```sh
cargo fmt --all -- --check
cargo test --locked --workspace
```

For Python changes, [install the extension and run the API tests](crates/python/README.md).
For rendering changes, compare video-only, mask-only and combined output with the pipeline benchmark. It needs an FFmpeg build with libx264.

```sh
cargo bench --locked -p rotaeno-stabilizer-core --bench pipeline
```
