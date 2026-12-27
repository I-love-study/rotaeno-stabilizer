<img src="logo.png" align="right" width="92" alt="">

# Rotaeno Stabilizer · Rotaeno 录屏稳定器

**简体中文** · [English](README.en.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

玩 Rotaeno 时，手机跟着谱面转，录屏里的判定区也会转。把原始录屏放进来，程序会读取四角的旋转标记，逐帧转回画面，让判定区始终朝上。

[下载桌面版](https://github.com/I-love-study/rotaeno-stabilizer/releases) · [Web 版（V2 本地处理）](https://i-love-study.github.io/rotaeno-stabilizer/) · [进阶设置](docs/guide.zh-CN.md) · [从 1.x 升级](#从-1x-升级)

## 输出效果

| 默认输出 | 用曲绘做背景 |
| :---: | :---: |
| ![圆形裁切后的稳定画面](docs_image/normal.avif) | ![加入曲绘背景的稳定画面](docs_image/with_background.avif) |

沿用 1.x 的《[今天不是明天](https://www.bilibili.com/video/BV1pi4y1B7oz)》演示片段，音乐由 [PIKASONIC](https://space.bilibili.com/262995951) feat. [兰音 Reine](https://space.bilibili.com/698029620) 创作。预览需要浏览器支持 AVIF 动图。下表适用于 2.x 桌面版和命令行。

| 想要的效果 | 桌面版 | 命令行 |
| --- | --- | --- |
| 加上曲绘 | 选择「封面图片」 | `--cover jacket.png` |
| [保留圆形区域外的画面](docs_image/no_circle_crop.avif) | 关闭「圆形裁切」 | `--no-circle-crop` |
| [跳过 16∶9 裁切](docs_image/no_auto_crop.avif) | 关闭「自动裁切」 | `--no-auto-crop` |
| [不补成正方形](docs_image/no_display_all.avif) | 关闭「全部显示」 | `--no-display-all` |
| 导出遮罩，方便在 Premiere Pro 或达芬奇里换背景 | 同时填写「输出视频」和「遮罩视频」 | `-o video.mp4 --mask mask.mp4` |

曲绘可以在 [Rotaeno 中文维基](https://wiki.rotaeno.cn/) 的歌曲页面查找。

## 第一次使用

1. **录屏前**，在 Rotaeno 里开启 V2 直播录像。保留原始录屏，别裁掉画面四角的标记。
2. 安装 [FFmpeg](https://ffmpeg.org/download.html)，把 `ffmpeg` 和 `ffprobe` 所在目录加入 `PATH`。新开终端，运行 `ffmpeg -version` 和 `ffprobe -version` 检查安装。
3. 在 [Releases](https://github.com/I-love-study/rotaeno-stabilizer/releases) 的 2.x 版本下，按系统和处理器架构下载并解压文件名含 **desktop** 的压缩包。Windows 下载 `.zip`，Linux 和 macOS 下载 `.tar.gz`。桌面版无需安装 Python。默认的传统模式无需 Vulkan。
4. 打开程序，选择「输入视频」，确认「输出视频」的保存位置。想加曲绘的话，在「封面图片」里选好图片。
5. 点击「开始」。传统模式会先分析旋转角度，再编码视频。处理失败时，展开「详细日志」查看 FFmpeg 的错误信息。

### 已经录好了，怎么选模式？

- **四角有 V2 标记**，保留默认设置即可。想用 GPU 旋转画面，可以在「处理后端」中选择 Libplacebo，需要 Vulkan 和支持该滤镜的 FFmpeg。
- **旧版 V1 录屏**，把「旋转模式」改为 V1。命令行使用 `--rotation-version 1`。
- **没有四角标记**，在传统模式下试试「视觉追踪（实验性）」。它会追踪画面中央的菱形，游戏画面需要居中。文字被遮挡时，画面可能突然偏转 90°。

## 命令行

桌面版带参数启动时也能使用命令行。没有桌面环境可以下载并解压 **cli** 版。下面假设可执行文件已命名为 `rotaeno-stabilizer` 并加入 `PATH`。在 PowerShell 中也可以直接运行解压出的文件，例如 `.\rotaeno-stabilizer-cli-Windows-X64.exe`。

```sh
# 导出稳定后的视频
rotaeno-stabilizer -i recording.mp4 -o stable.mp4

# 同时导出视频和遮罩
rotaeno-stabilizer -i recording.mp4 -o edit.mp4 --mask mask.mp4

# 加上曲绘背景，保留原始帧时间戳
rotaeno-stabilizer -i recording.mp4 -o cover.mp4 --cover jacket.png --vfr
```

只需要 FFmpeg 旋转指令时，用 `--cmd rotation.cmd`，省略 `-o` 和 `--mask`。无标记录屏可以尝试 `--backend legacy --rotation-version visual --vfr`。

## 从 1.x 升级

2.0 用 Rust 重写了桌面版和命令行工具。原来的 Python 桌面版保留在 [v1.x 分支](https://github.com/I-love-study/rotaeno-stabilizer/tree/v1.x)，也可以直接[下载 1.0.3](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.3)。

如果你用脚本批量处理录屏，请把输入文件改为用 `-i` 指定，把旧版的 `-bg` / `--background-path` 改为 `--cover`。要在 Python 里直接调用新版处理引擎，请看 [Python 绑定](crates/python/README.md)。

## 开发与相关项目

[构建与测试](CONTRIBUTING.md) · [更新记录](CHANGELOG.md) · [许可证](LICENSE)

- [Lawrenceeeeeeee/python_rotaeno_stabilizer](https://github.com/Lawrenceeeeeeee/python_rotaeno_stabilizer)
- [linnaea/obs-rotaeno-stabilizer](https://github.com/linnaea/obs-rotaeno-stabilizer)
