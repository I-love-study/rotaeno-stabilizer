[← Rotaeno Stabilizer](../README.en.md)

# Advanced settings

| Backend | Rotation | Timing | `--cmd` |
| --- | --- | --- | --- |
| `legacy` | V1, V2, `visual` | CFR, VFR | ✓ |
| `pipeline` | V1, V2 | CFR | — |
| `libplacebo` | V2 | CFR, VFR | — |

## Backend and configuration

Experimental visual tracking uses the central diamond without corner markers. Use `--backend legacy --rotation-version visual --vfr` or Python `rotation_version="visual"`. Numeric rotation versions are limited to 1 and 2. V2 remains the default. Keep the game centered. Occlusion or hidden text can cause 90° errors. Gaps longer than 250 ms split the track and missing frames in those gaps use zero rotation.

Select `--backend legacy|pipeline|libplacebo`.
The existing `--pipeline` and `--libplacebo` aliases remain available, but cannot be combined
with each other or `--backend`.

```toml
[video]
backend = "libplacebo"
```

Older `use_pipeline = true` configurations remain supported; explicit `backend` takes precedence.
CLI options override configuration; unspecified crop, height, rotation version, and codec options
use configuration defaults. Cover decoding failures report an error. Progress distinguishes
preparation, rotation analysis (legacy), and encoding; the GUI and backend share one video probe.

## Theme

The Theme button beside the language selector opens appearance and accent color settings.
Both follow the system by default. Choose light/dark, a color preset, or custom RGB values;
changes apply immediately for the current session.

## Output timing

The GUI's Encoding Mode selector switches between bitrate and custom arguments; only the active mode is submitted.
Extra arguments accept single and double quotes, e.g. `-metadata title="My video"`; unclosed quotes are rejected.
Use single quotes for literal Windows paths, e.g. `-metadata comment='C:\Videos\demo'`.
CLI `--mask` or `--cmd` alone produces only that output; a default video is created only when no output is specified.

Output is explicitly CFR by default, using the detected source frame rate. Use `--fps 60`
to choose a rate. `--vfr` preserves source frame timestamps with legacy or libplacebo and
cannot be combined with `--fps`. The GUI's Frame timing → VFR selection and `[video] vfr = true` enable the
same mode; `--cfr` overrides the configuration. The Vello CPU pipeline supports CFR only.

```text
rotaeno-stabilizer --libplacebo --vfr -i input.mp4 -o output.mp4 --mask mask.mp4
```

Video and mask share one decode/rotation pass. Masks contain alpha coverage and use the
same dimensions and timestamps as the video.

## Requirements

For `--libplacebo`, use FFmpeg 5.0 or newer with:

- the `libplacebo` filter;
- Vulkan support;
- a shader compiler, normally `libshaderc`;
- `custom_shader_path` shown by `ffmpeg -h filter=libplacebo`.

The application checks capabilities at startup. A version number alone is not
enough because distributors can disable Vulkan or libplacebo at build time.
On Windows, put `ffmpeg.exe` and `ffprobe.exe` in `PATH`.

## Vulkan device selection

`--vulkan-device auto` is the default. It lists Vulkan devices, prefers a
likely discrete GPU, and probes the exact RGBA/libplacebo path before use. If a
device needs FFmpeg's `linear_images=1` compatibility mode, it retries with
that option.

You can explicitly select a device index or name substring:

```text
--vulkan-device 0
--vulkan-device NVIDIA
--vulkan-device Intel
```

FFmpeg accepts Vulkan devices by index or name substring; the index is
machine-dependent. See the [FFmpeg device documentation](https://www.ffmpeg.org/ffmpeg.html).

## Rotation sampling

The hook supports two modes:

```text
--rotation-filter bilinear   # default; smoother
--rotation-filter nearest    # lower sampling cost; may alias
```

The hook uses a custom pixel-space rotation. FFmpeg/libplacebo's ordinary
`upscaler` and `downscaler` options are scaling kernels, not direct filters for
an arbitrary rotated UV lookup.

## Configuration and path handling

A missing default `config.toml` uses built-in defaults. An explicitly selected `--config` must exist, be readable, and contain valid TOML. `[other] loglevel` controls logging (`RUST_LOG` takes precedence). The optional message filter after `/` matches a literal substring, as in `RUST_LOG=info/Video`. The desktop build opens the GUI by default when started without arguments. Passing arguments or setting `default_gui = false` starts the CLI. The `rotaeno-stabilizer-cli` build always starts the CLI.

Translations and the wordmark are embedded. Windows icons are generated in Cargo's `OUT_DIR`, without modifying the source tree. Input/output protection checks hard-link aliases, and FFmpeg filter paths support quotes, spaces, commas, and brackets. The Vello CPU pipeline defaults to bilinear rotation sampling; `--rotation-filter nearest` is also supported.

Extra codec arguments retain the existing Windows backslash rules, preserve single-quoted values literally, and never perform shell expansion. Rust translations support single-line messages and literal variable replacement; use `fluent-bundle` before adding other Fluent syntax.

## libplacebo hook internals

The libplacebo backend runs as an FFmpeg binary process. Rust does not process
video frames or need to load FFmpeg DLLs.

```powershell
ffmpeg -init_hw_device vulkan=vk:<device> -filter_hw_device vk `
  -i input.mp4 -i background.png `
  -filter_complex "[0:v]hwupload,libplacebo=fps=60:w=2204:h=2204:format=rgba:custom_shader_path=rotation_v2.generated.hook:upscaler=none:downscaler=none:peak_detect=false[video];[1:v]loop=loop=-1:size=1:start=0,fps=60,hwupload[background];[background][video]libplacebo=inputs=2:w=2204:h=2204:format=yuv420p:upscaler=none:downscaler=none:peak_detect=false[output]" `
  -map "[output]" -map 0:a? -c:v libx264 -c:a copy output.mp4
```

`rotation_v2.generated.hook` is a concrete hook file. The checked-in
[libplacebo_rotate_v2.hook](../crates/core/src/processing/libplacebo_rotate_v2.hook) is a template because output size,
crop rectangle, circle mode, and sampling mode depend on the input. Once those
values are filled in, FFmpeg/libplacebo can run the hook independently.

The application can prepare the hook and invoke the same FFmpeg-only path:

```powershell
rotaeno-stabilizer --libplacebo --vulkan-device auto -i input.mp4 -o output.mp4
```
