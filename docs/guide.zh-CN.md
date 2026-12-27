[← Rotaeno Stabilizer](../README.md)

# 进阶设置

| 后端 | 旋转模式 | 帧率模式 | `--cmd` |
| --- | --- | --- | --- |
| `legacy` | V1, V2, `visual` | CFR, VFR | ✓ |
| `pipeline` | V1, V2 | CFR | — |
| `libplacebo` | V2 | CFR, VFR | — |

## GPUI 界面

GUI 版无参数时默认打开 GPUI 界面，带参数时直接进入 CLI。CLI 版适合无桌面环境。使用两个构建目录可以保留两版程序。

```powershell
cargo build --locked --release -p rotaeno-stabilizer
cargo build --locked --release -p rotaeno-stabilizer --no-default-features --target-dir target/cli
```

处理开始后，窗口会切换到紧凑进度页。传统模式分别显示旋转分析和视频编码的进度，完成的阶段会收起并保留耗时。仅导出旋转指令时只显示分析。百分比和预计剩余时间针对当前阶段，成功写入输出后才显示 100%。

传统模式和 libplacebo 编码优先显示 FFmpeg 报告的帧率和倍速。缺少有效帧率时，程序在阶段开始至少 0.5 秒后按已处理帧数估算平均速度。管线模式和旋转分析也使用这一估算方式。

展开「详细日志」可查看视频参数、编解码器、阶段记录和实时统计。复制或保存日志时会包含当前统计，只有展开「FFmpeg 命令」后才会附上命令参数。分享前请检查文件路径和自定义参数。

取消会中断分析、解码和编码中的 FFmpeg 进程。部分探测和封面加载仍需等待。开始提交输出后，程序会完成提交或在失败时尝试回滚。若恢复失败，错误信息会给出原文件的备份位置。进程崩溃或断电时无法保证多个文件同时恢复。

自动硬件检测按编解码器缓存到进程结束。手动运行硬件检测可更新测试结果。更换 FFmpeg 后请重启程序，以重新读取编解码器列表。

## 后端与配置

没有四角色块时，可用 `--backend legacy --rotation-version visual --vfr` 启用实验性中央菱形追踪，Python 对应 `rotation_version="visual"`。数字旋转版本只接受 1 和 2。默认仍为 V2。请保持游戏画面居中。遮挡或隐藏文字可能造成 90° 方向错误。相邻可靠帧间隔超过 250 ms 时会分段追踪，期间未识别的帧使用零旋转。

通过 `--backend legacy|pipeline|libplacebo` 选择后端。
`--pipeline` 和 `--libplacebo` 仍可使用，但不能同时指定或与 `--backend` 混用。

```toml
[video]
backend = "libplacebo"
```

旧配置的 `use_pipeline = true` 仍有效；显式 `backend` 优先。命令行选项覆盖配置，
未指定的裁切、输出高度、旋转版本和编码参数沿用配置。封面读取失败会报告错误。
进度区分准备、旋转分析（legacy）和编码阶段；GUI 与处理后端共用一次视频探测。

## 主题

语言选择旁的“主题”按钮可设置外观和强调色，默认均跟随系统。
可选择浅色、深色、颜色预设或自定义 RGB；修改立即生效，作用于当前会话。

## 输出帧率

GUI 顶部“编码模式”选项可切换码率模式和定制参数，仅提交当前模式的设置。
额外参数支持单、双引号，例如 `-metadata title="我的视频"`；引号未闭合会报告错误。
Windows 路径建议用单引号保留反斜杠，例如 `-metadata comment='C:\Videos\demo'`。
CLI 只指定 `--mask` 或 `--cmd` 时，仅生成对应输出；未指定任何输出时才生成默认视频。

默认明确输出 CFR，帧率采用探测到的输入帧率；`--fps 60` 可指定输出帧率。
`--vfr` 保留输入逐帧时间戳，适用于 legacy 和 libplacebo，不能与 `--fps` 同时使用。
GUI 的“帧率模式 → VFR”选项和配置文件 `[video] vfr = true` 提供相同功能；
`--cfr` 可覆盖配置中的 VFR。Vello CPU pipeline 仅支持 CFR。

```powershell
rotaeno-stabilizer --libplacebo --vfr -i input.mp4 -o output.mp4 --mask mask.mp4
```

视频和 mask 共用一次解码/旋转处理。mask 输出与视频尺寸、时间戳一致，表示透明度覆盖范围。

## FFmpeg 要求

`--libplacebo` 要求 FFmpeg 5.0 或更新版本，并且构建时包含：

- `libplacebo` filter；
- Vulkan 支持；
- shader compiler，通常是 `libshaderc`；
- `ffmpeg -h filter=libplacebo` 中存在 `custom_shader_path`。

程序启动时会检查这些能力。仅检查版本号不够，因为发行版可能在编译时关闭
Vulkan 或 libplacebo。Windows 下请将 `ffmpeg.exe` 和 `ffprobe.exe` 加入 PATH。

## Vulkan 设备选择

默认参数是 `--vulkan-device auto`。程序会读取 Vulkan 设备列表，优先尝试可能
的独立 GPU，并对实际的 RGBA/libplacebo 路径执行探针测试。如果某个设备需要
FFmpeg 的 `linear_images=1` 兼容模式，程序会自动重试。

也可以手动指定设备编号或名称片段：

```text
--vulkan-device 0
--vulkan-device NVIDIA
--vulkan-device Intel
```

Vulkan 编号取决于本机环境，不能写死为某个 GPU。可参考
[FFmpeg 设备文档](https://www.ffmpeg.org/ffmpeg.html)。

## 旋转采样

```text
--rotation-filter bilinear   # 默认，更平滑
--rotation-filter nearest    # 采样开销较低，可能出现锯齿
```

本项目 hook 使用自定义的像素空间旋转。FFmpeg/libplacebo 的普通
`upscaler` 和 `downscaler` 是缩放 kernel，并不是任意旋转 UV 查询的直接采样器。

## 配置与路径处理

默认 `config.toml` 不存在时使用内置默认值。显式 `--config` 指定的文件不存在、无法读取或 TOML 无效时会报告错误。`[other] loglevel` 设置日志级别，可由 `RUST_LOG` 覆盖。日志过滤器中 `/` 后面的内容按字面子串匹配，例如 `RUST_LOG=info/Video`。`default_gui = false` 使 GUI 版无参数启动时也进入 CLI。

翻译与字标内嵌在程序中，不依赖启动工作目录。生成的 Windows 图标位于 Cargo `OUT_DIR`，构建不再写回源码目录。输入和输出会检查硬链接别名；FFmpeg 滤镜路径支持单引号、空格、逗号和方括号。Vello CPU pipeline 默认使用双线性旋转采样，也支持 `--rotation-filter nearest`。

额外编码参数保留现有的 Windows 反斜杠规则；单引号中的内容按字面保留，不执行 shell 展开。Rust 侧翻译目前支持单行消息与 `{ $变量 }` 替换，新增完整 Fluent 语法时应使用 `fluent-bundle`。

## libplacebo 着色器原理

libplacebo 方案通过 FFmpeg 二进制进程运行。Rust 不处理视频帧，也不需要加载
FFmpeg DLL。

```powershell
ffmpeg -init_hw_device vulkan=vk:<device> -filter_hw_device vk `
  -i input.mp4 -i background.png `
  -filter_complex "[0:v]hwupload,libplacebo=fps=60:w=2204:h=2204:format=rgba:custom_shader_path=rotation_v2.generated.hook:upscaler=none:downscaler=none:peak_detect=false[video];[1:v]loop=loop=-1:size=1:start=0,fps=60,hwupload[background];[background][video]libplacebo=inputs=2:w=2204:h=2204:format=yuv420p:upscaler=none:downscaler=none:peak_detect=false[output]" `
  -map "[output]" -map 0:a? -c:v libx264 -c:a copy output.mp4
```

`rotation_v2.generated.hook` 必须是已经填入具体参数的 hook 文件。仓库中的
[libplacebo_rotate_v2.hook](../crates/core/src/processing/libplacebo_rotate_v2.hook) 是模板，因为输出尺寸、裁剪区域、
圆形模式和采样模式取决于输入视频。填入参数后，FFmpeg/libplacebo 可以脱离
本软件独立运行。

使用自动 Vulkan 设备选择：

```powershell
rotaeno-stabilizer --libplacebo --vulkan-device auto -i input.mp4 -o output.mp4
```
