<img src="logo.png" align="right" width="92" alt="">

# Rotaeno Stabilizer

**English** · [简体中文](README.md) · [日本語](README.ja.md)

Keep the playfield upright as you turn your phone. Rotaeno Stabilizer reads the rotation markers in a Rotaeno screen recording and rotates each frame back. Export a finished video with cover art, or take a matching mask into your video editor.

| Default output | With cover art |
| :---: | :---: |
| ![Stabilized playfield](docs_image/normal.avif) | ![Cover background](docs_image/with_background.avif) |

Animated AVIF examples from 1.x featuring [今天不是明天](https://www.bilibili.com/video/BV1pi4y1B7oz) by PIKASONIC feat. 兰音 Reine.

## Your first recording

1. **Before recording**, enable V2 recording mode in Rotaeno. Keep all four corner markers visible in the original video.
2. Install [FFmpeg](https://ffmpeg.org/download.html) and put both `ffmpeg` and `ffprobe` on your `PATH`. Check that `ffmpeg -version` and `ffprobe -version` work in a new terminal.
3. In [Releases](https://github.com/I-love-study/rotaeno-stabilizer/releases), pick the **desktop** file for your OS and CPU. Launch it without arguments. The default backend works without Vulkan.
4. Choose **Input Video**, check the **Output Video** path and click **Start**. With the defaults, the app analyzes rotation first, then encodes the video.

## Choose your output

| Goal | Command-line options |
| --- | --- |
| Use the song cover as a background | `--cover jacket.png` |
| Export a matching mask for compositing | `--mask mask.mp4` alongside `-o video.mp4` |
| Keep the corners of the playfield | `--no-circle-crop` |
| Skip the automatic 16∶9 crop | `--no-auto-crop` |
| Skip square padding | `--no-display-all` |
| Preserve the original frame timestamps | `--vfr` |
| Export only FFmpeg rotation commands | `--cmd rotation.cmd` without `-o` or `--mask` |

## Command line

The desktop build also accepts arguments. For a headless machine, pick **cli**. The examples assume the executable is named `rotaeno-stabilizer` and on your `PATH`. In PowerShell, you can use the downloaded filename directly, e.g. `.\rotaeno-stabilizer-cli-Windows-X64.exe`.

```sh
rotaeno-stabilizer -i recording.mp4 -o stable.mp4
rotaeno-stabilizer -i recording.mp4 -o edit.mp4 --mask mask.mp4
rotaeno-stabilizer -i recording.mp4 -o cover.mp4 --cover jacket.png
```

## Which mode fits my recording?

- **V2 markers** — Start with the defaults. For GPU rotation, try `--backend libplacebo` with a Vulkan device and a compatible FFmpeg build.
- **V1 markers** — Use `--rotation-version 1`.
- **No markers** — Try `--backend legacy --rotation-version visual --vfr`. Experimental tracking follows the central diamond. Keep it centered. Obscured text can cause 90° jumps.

[Advanced settings](docs/guide.md) · [Python](crates/python/README.md) · [Build & test](CONTRIBUTING.md) · [License](LICENSE)

Upgrading from [1.x](https://github.com/I-love-study/rotaeno-stabilizer/tree/v1.x)? Use `-i` for the input file and `--cover` in place of `-bg`. Need the original Python GUI? See [Python GUI v1.0.2](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.2).
