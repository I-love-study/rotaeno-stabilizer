<img src="logo.png" align="right" width="92" alt="">

# Rotaeno Stabilizer

[English](README.md) · **简体中文** · [日本語](README.ja.md)

玩 Rotaeno 时手机一直在转，录屏里判定区也跟着转。Rotaeno Stabilizer 会读取画面四角的标记，逐帧反向旋转，让判定区保持正向。你可以加上曲绘直接导出，也可以同时导出遮罩，留到剪辑时再换背景。

## 第一次用，怎么录、怎么导出？

1. **录屏前**，在 Rotaeno 里开启 V2 直播录像。保留原始录屏，别裁掉四角的标记。
2. 安装 [FFmpeg](https://ffmpeg.org/download.html)，把 `ffmpeg` 和 `ffprobe` 所在目录加入 `PATH`。新开终端，分别运行 `ffmpeg -version` 和 `ffprobe -version`，确认都能看到版本号。
3. 从 [发布页](https://github.com/I-love-study/rotaeno-stabilizer/releases) 下载与系统和处理器匹配的 **desktop** 版，直接打开。默认设置不需要 Vulkan。
4. 选择「输入视频」，确认「输出视频」的保存位置，点击「开始」。默认的传统模式会先分析旋转角度，再编码视频。

## 想要什么效果？

| 需要的效果 | 命令行参数 |
| --- | --- |
| 用曲绘做背景 | `--cover jacket.png` |
| 另存一份与成片对齐的遮罩，方便后期合成 | 在 `-o video.mp4` 之外加 `--mask mask.mp4` |
| 保留圆形区域外的画面 | `--no-circle-crop` |
| 保留原画幅，跳过自动 16∶9 裁切 | `--no-auto-crop` |
| 不补成正方形 | `--no-display-all` |
| 保留录屏每一帧的原始时间戳 | `--vfr` |
| 只提取 FFmpeg 旋转指令 | 只指定 `--cmd rotation.cmd`，省略 `-o` 和 `--mask` |

## 命令行示例

桌面版带参数运行就会进入命令行。没有桌面环境可以下载 **cli** 版。下面假设程序已命名为 `rotaeno-stablizer` 并加入 `PATH`。在 PowerShell 中也可以把命令开头换成下载的实际文件名，例如 `.\rotaeno-stablizer-cli-Windows-X64.exe`。

```sh
rotaeno-stablizer -i recording.mp4 -o stable.mp4
rotaeno-stablizer -i recording.mp4 -o edit.mp4 --mask mask.mp4
rotaeno-stablizer -i recording.mp4 -o cover.mp4 --cover jacket.png
```

## 录屏已经有了，怎么选旋转模式？

- **四角有 V2 标记**，用默认设置即可。想用 GPU 旋转画面，可以试试 `--backend libplacebo`，需要 Vulkan 和支持该滤镜的 FFmpeg。
- **旧版 V1 录屏**，加上 `--rotation-version 1`。
- **四角没有标记**，可以试试 `--backend legacy --rotation-version visual --vfr`。实验性的视觉追踪依赖画面中央的菱形。请保持游戏画面居中，文字被遮挡时可能突然偏转 90°。

[进阶设置](docs/guide.zh-CN.md) · [Python](crates/python/README.md) · [构建与测试](CONTRIBUTING.md) · [许可证](LICENSE)

如果你在找之前的 Python 桌面版，请看 [Python GUI v1.0.2](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.2)。
