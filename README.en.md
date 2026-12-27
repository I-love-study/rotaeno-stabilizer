<img src="logo.png" align="right" width="92" alt="">

# Rotaeno Stabilizer

[简体中文](README.md) · **English** · [日本語](README.ja.md) · [한국어](README.ko.md)

When you turn your phone to play Rotaeno, the playfield rotates in the screen recording too. Rotaeno Stabilizer reads the rotation markers in the four corners of the original recording and rotates each frame to keep the playfield upright.

[Download the desktop app](https://github.com/I-love-study/rotaeno-stabilizer/releases) · [Web app (local V2 processing)](https://i-love-study.github.io/rotaeno-stabilizer/) · [Advanced settings](docs/guide.md) · [Upgrade from 1.x](#upgrade-from-1x)

## Output examples

| Default output | With cover art as the background |
| :---: | :---: |
| ![Stabilized playfield with a circular crop](docs_image/normal.avif) | ![Stabilized playfield with cover art in the background](docs_image/with_background.avif) |

These previews use the 1.x demo clip featuring [今天不是明天](https://www.bilibili.com/video/BV1pi4y1B7oz) by [PIKASONIC](https://space.bilibili.com/262995951) feat. [兰音 Reine](https://space.bilibili.com/698029620). Your browser needs animated AVIF support to play the previews. The controls below are for the 2.x desktop app and CLI.

| What you want | Desktop app | Command line |
| --- | --- | --- |
| Use cover art as the background | Choose a **Cover Image** | `--cover jacket.png` |
| [Keep the area outside the circle](docs_image/no_circle_crop.avif) | Turn off **Circle Crop** | `--no-circle-crop` |
| [Skip the 16∶9 crop](docs_image/no_auto_crop.avif) | Turn off **Auto Crop (16:9)** | `--no-auto-crop` |
| [Skip square padding](docs_image/no_display_all.avif) | Turn off **Display All** | `--no-display-all` |
| Export a mask to replace the background in Premiere Pro or DaVinci Resolve | Set both **Output Video** and **Mask Video** | `-o video.mp4 --mask mask.mp4` |

Look for cover art on each song's page in the [Rotaeno Chinese Wiki](https://wiki.rotaeno.cn/).

## Getting started

1. **Before recording**, enable V2 recording mode in Rotaeno. Use the original recording with all four corner markers intact.
2. Install [FFmpeg](https://ffmpeg.org/download.html) and add the directory containing `ffmpeg` and `ffprobe` to `PATH`. Open a new terminal and run `ffmpeg -version` and `ffprobe -version` to check the installation.
3. In [Releases](https://github.com/I-love-study/rotaeno-stabilizer/releases), download and extract the 2.x archive with **desktop** in its name that matches your OS and CPU architecture. Choose `.zip` on Windows or `.tar.gz` on Linux and macOS. The desktop app runs without Python. The default **Legacy** backend runs without Vulkan.
4. Open the app, select **Input Video**, and check where **Output Video** will be saved. To add cover art, choose a **Cover Image**.
5. Click **Start**. The Legacy backend analyzes the rotation angles first, then encodes the video. If processing fails, click **Show log** to see the FFmpeg error.

### Which mode fits my recording?

- **V2 corner markers** work with the default settings. To rotate frames on the GPU, choose **Libplacebo** under **Processing backend**. This requires Vulkan and an FFmpeg build with the `libplacebo` filter.
- **V1 recordings** use option **1** under **Rotation**. On the command line, use `--rotation-version 1`.
- **Recordings without corner markers** can use **Visual tracking (experimental)** with the **Legacy** backend. It tracks the diamond in the middle of the playfield, so keep the game centered in the frame. Obscured text can cause sudden 90° jumps.

## Command line

The desktop build also runs as a CLI when launched with arguments. On a machine without a desktop environment, download and extract the **cli** archive. The examples assume the executable is named `rotaeno-stabilizer` and is on your `PATH`. In PowerShell, you can also run the extracted executable directly, such as `.\rotaeno-stabilizer-cli-Windows-X64.exe`.

```sh
# Export a stabilized video
rotaeno-stabilizer -i recording.mp4 -o stable.mp4

# Export a video and its matching mask
rotaeno-stabilizer -i recording.mp4 -o edit.mp4 --mask mask.mp4

# Add cover art as the background and preserve the original frame timestamps
rotaeno-stabilizer -i recording.mp4 -o cover.mp4 --cover jacket.png --vfr
```

To export only the FFmpeg rotation commands, use `--cmd rotation.cmd` and omit `-o` and `--mask`. For recordings without corner markers, try `--backend legacy --rotation-version visual --vfr`.

## Upgrade from 1.x

Version 2.0 rewrites the desktop and command-line tools in Rust. The original Python desktop app is available on the [v1.x branch](https://github.com/I-love-study/rotaeno-stabilizer/tree/v1.x) and as a [1.0.3 download](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.3).

If you process recordings in a batch script, pass the input file with `-i` and replace `-bg` or `--background-path` with `--cover`. To call the new processing engine directly from Python, see the [Python bindings](crates/python/README.md).

## Development and related projects

[Build and test](CONTRIBUTING.md) · [Changelog](CHANGELOG.md) · [License](LICENSE)

- [Lawrenceeeeeeee/python_rotaeno_stabilizer](https://github.com/Lawrenceeeeeeee/python_rotaeno_stabilizer)
- [linnaea/obs-rotaeno-stabilizer](https://github.com/linnaea/obs-rotaeno-stabilizer)
