# Rotaeno Stabilizer Web

从仓库根目录执行以下命令，需要 Node.js 22.18+（直接运行 TypeScript 脚本）、npm 和 Rust 工具链。

```sh
cd web
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
npm ci
npm run dev
```

更新依赖后，`wasm-bindgen-cli` 的版本应与根目录 `Cargo.lock` 中的 `wasm-bindgen` 一致。打开终端显示的 localhost 地址，选择或拖入带 V2 四角标记的原始 MP4 或 MOV。视频只在设备上处理，运行时不需要 FFmpeg。处理期间请保持页面在前台。

界面默认跟随浏览器语言，可在右上角切换简体中文、英语、日语和韩语。主题跟随系统明暗设置。页脚提供项目源码、桌面版下载和问题反馈入口。

## 预览和导出

- 先用「预览前 5 秒」检查方向、圆环和音频。预览会生成独立的短片，不改变导出范围。默认导出完整视频，也可选 5 秒或 30 秒。
- 输出为 MP4，保留主音轨。默认 H.264，可在「高级设置 → 视频编码」选择 H.265（HEVC）。解码与编码能力各自独立，建议先用目标尺寸预览 5 秒。设备不支持 HEVC 编码时可降低尺寸或改选 H.264。
- 默认输出 1080×1080。选择「自动（原始尺寸）」时，按旋转元数据校正方向，居中裁切到 16∶9，再以裁切宽度向上取偶数作为正方形边长。也可选 720、1080、1920 或自定义偶数边长，实际可用尺寸取决于显卡和浏览器编码器。自动尺寸使用 24 Mbps，指定边长时 ≤720、721–1080、>1080 分别使用 5、10、24 Mbps。高级设置中可手动选择码率。文件大小估算按视频码率和 160 kbps 音频计算，实际大小取决于编码器和内容。
- 自动模式优先尝试 WebGPU。初始化或渲染报错时改用 WebGL2。网页自动选择渲染方式，只有测速和回归测试脚本可以指定后端。编解码支持取决于设备和浏览器。
- 默认分块写入浏览器私有文件系统（OPFS），完成后可预览和下载。换片、重新处理或退出会清理临时文件。异常退出留下的文件会在下次打开且文件超过 24 小时时尝试清理。OPFS 不可写时回退到内存，长视频可能超出可用内存。
- 支持文件选择器的浏览器可勾选「直接保存到磁盘」，选择与原视频不同的文件名。成功后才提交写入。取消会终止 Worker 并放弃尚未提交的写入。若磁盘或浏览器配额在导出途中耗尽，请释放空间后重试。

## 离线和部署

在 `web/` 运行 `npm run build`，将整个 `dist/` 放到 HTTPS 站点，支持仓库子路径。首次联网访问生产页面，等待「已可离线使用」后即可断网重开。浏览器支持安装时可从菜单添加到主屏幕。缓存只包含页面、脚本、图标和 WASM。关闭所有旧标签页后，新版本才会接管。开发服务器不注册 Service Worker。

[Web 工作流](../.github/workflows/web.yml) 在拉取请求和主分支上构建并检查生产包。首次发布前，在仓库 Settings → Pages → Build and deployment 中将 Source 设为 GitHub Actions。默认分支推送或在默认分支手动触发工作流时，检查通过后部署到 GitHub Pages。拉取请求不发布。

## 在电脑上复测

需要已安装 Chrome。样片由测试者提供，本地样片不纳入版本管理。以下命令从 web 目录运行。

```sh
npm run bench -- ../test/test_full.mp4 1080 30
npm run bench -- ../test/test_full.mp4 1080 0
npm run bench -- ../test/test_full.mp4 1080 0 gpu ../test/Songs_today-is-not-tomorrow.png
```

前三个参数依次为视频路径、输出边长（偶数像素或 `auto`）和处理秒数（5、30、0 表示整段）。第四个参数可选 `auto`（默认）、`gl`（WebGL2）或 `gpu`（WebGPU）。第五个参数是可选的曲绘路径。脚本通过 Playwright 启动无头 Chrome，运行与网页相同的处理流程，覆盖保存到 `../target/web-<模式>.mp4`，带曲绘时文件名加 `-cover`。整段导出最长等待 30 分钟。

复现[版本性能测试](../docs/version-benchmark.zh-CN.md)时，先运行 `npm run build`，再设置环境变量 `BENCH_DIST=1`（使用生产包）和 `BENCH_MBPS=8`（目标视频码率 8 Mbps），以 `auto 0 auto` 为参数分别处理两段原片。固定尺寸的对照组用 `1920 0 auto`。默认输出 H.264，可设置 `BENCH_CODEC=hevc` 测试 HEVC。可用 `BENCH_OUTPUT` 指定不同的输出路径。日志中的 `Elapsed seconds` 从点击导出前计到页面恢复可操作，不含下载。

Windows 双显卡机器可在 PowerShell 里先执行 `$env:HIGH_GPU='1'`，请求 Chrome 使用高性能 GPU 和 D3D11。查看日志中的 Worker 实际渲染器，浏览器可能忽略请求。

- 计时从准备好保存位置开始，包含 Worker 初始化、媒体处理和文件写入，不包含用户手动下载。
- 速度为处理的视频时长除以耗时。平均 FPS 为处理帧数除以耗时。短片更容易受到初始化开销影响。建议同一设备和片段重复三次取中位数。
- WebGL 渲染器名称只能说明图形后端，无法证明编解码是否启用了硬件加速。
- 合并方向校正时按轨道方向反查原始帧坐标，四角和画面使用同一种映射。镜像轨道沿用库自带的转换。WebGL2 复用桌面端的 [V2 hook](../crates/core/src/processing/libplacebo_rotate_v2.hook)。WebGPU 使用 WGSL 和 `importExternalTexture` 采样解码帧，需要支持该接口的浏览器，遇到不支持的输入可切回 WebGL2。
- 曲绘按圆环直径缩放，以 20% 不透明度合成在黑色背景上，处理开始时上传一次纹理。当前只支持 V2，暂未支持 V1、视觉追踪和单独导出遮罩。

## 维护与检查

- `index.html` 是 Vite 的页面入口。页面逻辑、样式和翻译在 `src/`，视频处理和渲染后端在 `src/worker/`，离线资源在 `src/pwa/`。
- `scripts/` 存放构建和测速脚本，`tests/` 存放浏览器检查。
- `npm run typecheck` 检查页面、Worker、渲染器和 Node 脚本。`npm run build` 也会执行类型检查。
- 页面使用原生 HTML 和 TypeScript。页面与 Worker 的消息类型定义在 [messages.ts](src/worker/messages.ts)。
- 桌面端与 Web 共用 [VideoGeometry](../crates/core/src/geometry.rs) 的裁切、圆环和曲绘布局。每次任务启动时，Worker 通过 [WASM 接口](../crates/web/src/lib.rs) 读取一次带类型的几何参数。
- Vite 启动开发服务器、测速或构建时，自动调用 Cargo 编译 Web 模块。[build.rs](../crates/web/build.rs) 用 Naga 将 hook 中 `// BEGIN SHARED` 和 `// END SHARED` 包围的 GLSL 转换为 WGSL。四角解码、旋转、裁切、遮罩、圆环和混合在这里维护。纹理读取和入口函数由各后端提供。
- [build-rust.ts](scripts/build-rust.ts) 定位 Cargo 产物，并在 `.generated/` 生成 JavaScript、TypeScript 声明和供浏览器加载的 WASM。Vite 将绑定代码和 WGSL 打入 Worker，并把带哈希的 WASM 放入 `dist/assets`。部署时复制整个 `dist`。修改 Rust 或 hook 后重新启动开发服务器以更新两种后端。
- `npm test` 使用本机 Chrome 的 WebGPU 计算着色器，模拟四角像素，检查全部 4096 个 V2 编码及其旋转方向。

## 跨后端回归

安装 Chrome、FFmpeg 和 ffprobe，并且先完成上面的 npm 安装和生产构建。以下命令在仓库根目录运行。

```sh
cargo build --locked -p rotaeno-stabilizer --no-default-features
python tests/web_regression.py
# 有 Vulkan、libplacebo 和 WebGPU 的机器可强制检查全部后端
python tests/web_regression.py --libplacebo --webgpu
```

测试在 `target/web-regression/` 生成带已知角度、非对称色块和音轨的短片。比较 Legacy、Pipeline、WebGL2、自动模式及可选 GPU 后端的旋转方向、圆环、遮罩、帧时间戳、音轨起点和时长。SSIM 比较前统一色彩矩阵和范围。浏览器测试从子路径打开生产页面，检查断网重载、分块保存、取消和回退。直接保存测试用 OPFS 文件句柄代替系统保存对话框。
