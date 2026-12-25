app-title = Rotaeno Stabilizer
language = 语言

# GPUI 界面
about-project = 关于项目
theme = 主题
encoding-mode = 编码模式
bitrate-mode = 码率模式
custom-mode = 定制参数
bitrate = 码率
extra-args = 额外参数
select = 选择
pick-input = 选择输入视频
pick-cover = 选择封面图片
picker-error = 无法打开文件选择器
input-video = 输入视频
cover-image = 封面图片
output-video = 输出视频
mask-video = 遮罩视频
rotation-data = 旋转数据
force-overwrite = 强制覆盖
start = 开始
running = 处理中…
implementation = 处理后端
legacy = 传统模式
pipeline = 管线模式
libplacebo = Libplacebo
auto-crop = 自动裁切（16:9）
circle-crop = 圆形裁切
display-all = 全部显示
type = 类型
codec = 编解码器
note = 备注
frame-timing = 帧率模式
cfr-only = 仅 CFR
search-codecs = 搜索编解码器…
fps = 帧率
output-height = 输出高度
rotation-version = 旋转模式
visual-rotation = 视觉追踪（实验性）
test-hardware = 测试
processing-finished = 处理完成
processing-failed = 处理失败
progress-frames = { $current } / { $total } 帧
ok = 确定
error-title = 错误
theme-settings = 主题设置
appearance = 外观
system = 跟随系统
light = 浅色
dark = 深色
system-accent = 使用系统强调色
close = 关闭
author = 作者：ILStudy
project-homepage = 项目主页
accent-blue = 蓝色
accent-purple = 紫色
accent-pink = 粉色
accent-red = 红色
accent-orange = 橙色
accent-green = 绿色

# Codec
encoder = 编码器
decoder = 解码器
hw-test-empty = 请先输入编码器名称。
hw-testing = 🔍 正在测试 { $codec }...
hw-none = 未找到 { $codec } 的硬件加速。
hw-error = ❌ { $error }

# HW 表格备注列 + 编解码器本机可用状态
codec-note = { $vendor } · { $format } { $kind }
vendor-nvidia = NVIDIA
vendor-intel = Intel
vendor-amd = AMD
vendor-apple = Apple
vendor-vaapi = VA-API
vendor-vulkan = Vulkan
vendor-microsoft = Microsoft
vendor-cpu = CPU
format-h264 = H.264/AVC
format-hevc = HEVC/H.265
format-av1 = AV1
format-vp9 = VP9
format-vp8 = VP8
format-mpeg2 = MPEG-2
format-mpeg4 = MPEG-4
format-mjpeg = MJPEG
format-vc1 = VC-1
format-prores = ProRes
format-other = 其他
kind-hw-encode = 硬件编码
kind-hw-decode = 硬件解码
kind-sw-encode = 软件编码
kind-sw-decode = 软件解码
codec-ok = ✓ { $codec } 本机可用
codec-fail = ✗ { $codec } 本机不可用

# Processing
preprocessing = 预处理中...
computing-rotation = 计算旋转数据中...
generating-video = 生成视频中...
generating-mask = 生成掩码中...
task-finished = 任务完成！
processing = 处理中...

# Status
ready = 就绪
running = 运行中...
completed = 已完成
error = 错误

# Errors
ffmpeg-not-found = 未找到 ffmpeg，请先安装 ffmpeg。
ffprobe-not-found = 未找到 ffprobe，请先安装 ffmpeg。
video-not-found = 输入视频未找到。
file-exists = 输出文件已存在：{ $path }
unknown-error = 发生错误：{ $error }

# Warning
warning-title = 警告
warning-not-official = 这不是官方视频稳定器。
warning-understand = 知道了
warning-leave = 非官方？我不用了！
warning-file-exists = 以下文件已存在，是否覆盖？
warning-yes = 是
warning-no = 否
force-rewrite = 勾选“强制覆盖”后可覆盖它们。

# CLI
enter-input-video = 请输入输入视频路径：
enter-output-video = 请输入输出视频路径（留空跳过）：
enter-mask-path = 请输入掩码输出路径（留空跳过）：
enter-cmd-path = 请输入旋转数据路径（留空跳过）：
enter-rotation-version = 旋转模式（1、2、visual）：
enable-auto-crop = 启用自动 16:9 裁切？
enable-circle-crop = 启用圆形裁切？
enable-display-all = 输出正方形版本？
enter-height = 请输入输出高度（0 为自动）：
enter-encoder = 请输入编码器（留空自动）：
enter-bitrate = 请输入码率：
enter-extra-params = 请输入额外 ffmpeg 参数（如 -crf 23）：

rotation-analysis = 旋转分析

encoding = 编码中

job-cancel = 取消处理
job-cancelling = 正在取消…
job-cancelled = 已取消
job-elapsed = 已用时间
job-eta = 当前阶段剩余
job-frames = 处理帧数
job-reveal = 打开所在文件夹
job-details = 查看详细日志
job-hide = 收起日志
job-back = 返回主页
job-speed = 处理速度
job-waiting = 等待中
job-finalizing = 正在完成输出…
job-copy = 复制日志
job-save = 保存日志
job-commands = FFmpeg 命令
job-average = 平均速度
job-factor = 处理倍速
job-analysis = 旋转分析
job-encode = 视频编码
