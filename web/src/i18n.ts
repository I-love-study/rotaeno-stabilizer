// The source text doubles as the Simplified Chinese translation.
const strings: Record<string, readonly string[]> = {
  '处理范围': ['Range', '処理範囲', '처리 범위'],
  '前 5 秒': ['First 5 seconds', '冒頭 5 秒', '처음 5초'],
  '前 30 秒': ['First 30 seconds', '冒頭 30 秒', '처음 30초'],
  '完整视频': ['Full video', '動画全体', '전체 동영상'],
  '输出尺寸': ['Output size', '出力サイズ', '출력 크기'],
  '自动（原始尺寸）': ['Auto (source size)', '自動（元のサイズ）', '자동 (원본 크기)'],
  '自定义': ['Custom', 'カスタム', '사용자 지정'],
  '正方形边长（偶数像素）': ['Side length (even pixels)', '一辺の長さ（偶数ピクセル）', '한 변의 길이 (짝수 픽셀)'],
  '高级设置': ['Advanced settings', '詳細設定', '고급 설정'],
  '视频编码': ['Video codec', '映像コーデック', '비디오 코덱'],
  '视频码率': ['Video bitrate', '映像ビットレート', '비디오 비트레이트'],
  '自动': ['Auto', '自動', '자동'],
  '选择或拖入 MP4 / MOV': ['Choose or drop an MP4 or MOV', 'MP4 / MOV を選択またはドロップ', 'MP4 / MOV 선택 또는 끌어놓기'],
  '选择带 V2 四角标记的原始录屏。视频仅在本机处理。': ['Use a recording with V2 corner markers. Your video stays on this device.', '四隅に V2 マーカーがある録画を選んでください。処理は端末内で行われます。', '네 모서리에 V2 마커가 있는 원본을 선택하세요. 기기에서만 처리됩니다.'],
  '可选，用作圆形画面的背景': ['Optional background for the circle', '円内の背景に使用（任意）', '원 안의 배경으로 사용 (선택 사항)'],
  '添加曲绘': ['Add cover art', 'ジャケットを追加', '재킷 추가'],
  '移除曲绘': ['Remove cover', 'ジャケットを削除', '재킷 제거'],
  '直接保存到磁盘，适合长视频': ['Save directly to disk for long videos', '長い動画をディスクに直接保存', '긴 동영상은 디스크에 직접 저장'],
  '预览前 5 秒': ['Preview first 5 s', '冒頭 5 秒をプレビュー', '처음 5초 미리 보기'],
  '开始导出': ['Export', '書き出す', '내보내기'],
  '处理速度': ['Speed', '処理速度', '처리 속도'],
  '平均 FPS': ['Average FPS', '平均 FPS', '평균 FPS'],
  '耗时': ['Elapsed', '経過時間', '경과 시간'],
  '处理期间请保持页面在前台。': ['Keep this tab in the foreground while processing.', '処理中はこのタブを開いたままにしてください。', '처리 중에는 이 탭을 화면에 유지하세요.'],
  '保存 MP4': ['Save MP4', 'MP4 を保存', 'MP4 저장'],
  '桌面版': ['Desktop app', 'デスクトップ版', '데스크톱 앱'],
  '反馈问题': ['Report an issue', '問題を報告', '문제 신고'],
  '已可离线使用': ['Available offline', 'オフラインで使用可能', '오프라인 사용 가능'],
  '离线缓存不可用': ['Offline cache unavailable', 'オフライン保存不可', '오프라인 캐시 사용 불가'],
  '预计输出': ['Estimated size', '推定サイズ', '예상 크기'],
  '时长未知': ['Unknown duration', '長さ不明', '길이 알 수 없음'],
  '请拖入一个 MP4 或 MOV 文件。': ['Drop one MP4 or MOV file.', 'MP4 または MOV を 1 つドロップしてください。', 'MP4 또는 MOV 파일 하나를 끌어놓으세요.'],
  '已取消': ['Canceled', 'キャンセルしました', '취소됨'],
  '取消处理': ['Cancel', 'キャンセル', '취소'],
  '临时文件': ['Temporary file', '一時ファイル', '임시 파일'],
  '磁盘': ['Disk', 'ディスク', '디스크'],
  '内存模式，长视频可能耗尽内存': ['Memory mode, long videos may run out of memory', 'メモリ使用中。長い動画はメモリ不足になる場合があります', '메모리 모드, 긴 영상은 메모리가 부족할 수 있습니다'],
  '正在读取录屏…': ['Reading recording…', '録画を読み込み中…', '녹화 파일 읽는 중…'],
  '无法启动处理线程': ['Worker failed to start', 'ワーカーを開始できません', '작업 스레드를 시작할 수 없습니다'],
  '帧': ['frames', 'フレーム', '프레임'],
  '已处理': ['Processed', '処理済み', '처리됨'],
  '预计剩余': ['Remaining', '残り', '남은 시간'],
  '预览完成': ['Preview ready', 'プレビュー完了', '미리 보기 완료'],
  '已保存到磁盘': ['Saved to disk', 'ディスクに保存しました', '디스크에 저장됨'],
  '导出完成': ['Export complete', '書き出し完了', '내보내기 완료'],
  '存储空间不足，请直接保存到磁盘或降低码率。': ['Storage full. Save directly to disk or reduce the bitrate.', '容量不足です。直接保存するかビットレートを下げてください。', '저장 공간이 부족합니다. 직접 저장하거나 비트레이트를 낮추세요.'],
  '当前设备不支持此尺寸的 HEVC 编码，请降低尺寸或选择 H.264。': ['HEVC encoding unavailable at this size. Reduce the size or use H.264.', 'このサイズで HEVC を使用できません。サイズを下げるか H.264 を選んでください。', '이 크기에서는 HEVC 인코딩을 지원하지 않습니다. 크기를 줄이거나 H.264를 선택하세요.'],
  '视频或输出尺寸超出支持范围': ['Unsupported input or output size', '非対応の動画サイズです', '지원하지 않는 영상 크기입니다'],
  '没有找到视频轨道。': ['No video track found.', '映像トラックがありません。', '비디오 트랙이 없습니다.'],
  '没有解码出视频帧。': ['No frames decoded.', 'フレームをデコードできません。', '디코딩된 프레임이 없습니다.'],
  '无法转换视频或音频轨道，请试试更低分辨率或 H.264 + AAC。': ['Conversion failed. Try a lower resolution or H.264 + AAC.', '変換できません。解像度を下げるか H.264 + AAC をお試しください。', '변환 실패. 해상도를 낮추거나 H.264 + AAC를 사용하세요.'],
  '请使用不同的文件名，避免覆盖原始录屏。': ['Choose a different name to protect the recording.', '元の録画とは異なる名前を選んでください。', '원본 보호를 위해 다른 이름을 선택하세요.'],
  '输出文件不可写': ['Cannot write output', '書き込めません', '출력 파일에 쓸 수 없습니다'],
  '没有生成输出文件': ['No output generated', '出力ファイルがありません', '출력 파일이 없습니다'],
  '需要支持 WebCodecs 和 OffscreenCanvas 的浏览器，请使用 HTTPS 或 localhost。': ['Use a browser with WebCodecs and OffscreenCanvas on HTTPS or localhost.', 'HTTPS または localhost で WebCodecs と OffscreenCanvas 対応ブラウザを使用してください。', 'HTTPS 또는 localhost에서 WebCodecs 및 OffscreenCanvas 지원 브라우저를 사용하세요.'],
  '此浏览器无法使用 WebGPU，请选择 WebGL2。': ['WebGPU unavailable. Select WebGL2.', 'WebGPU を使用できません。WebGL2 を選んでください。', 'WebGPU를 사용할 수 없습니다. WebGL2를 선택하세요.'],
  '无法启动 WebGL2，请检查浏览器图形加速设置。': ['WebGL2 unavailable. Check hardware acceleration.', 'WebGL2 を使用できません。ハードウェアアクセラレーションを確認してください。', 'WebGL2를 시작할 수 없습니다. 하드웨어 가속 설정을 확인하세요.'],
  '无法创建曲绘画布': ['Cannot create cover canvas', 'ジャケットを描画できません', '재킷 캔버스를 만들 수 없습니다'],
  'GPU 设备已断开': ['GPU disconnected', 'GPU が切断されました', 'GPU 연결 끊김'],
  '无法创建 WebGPU 画布': ['Cannot create WebGPU canvas', 'WebGPU キャンバスを作成できません', 'WebGPU 캔버스를 만들 수 없습니다'],
  '需要直接解码的视频帧，请切换 WebGL2。': ['Direct decoding required. Switch to WebGL2.', '直接デコードが必要です。WebGL2 に切り替えてください。', '직접 디코딩이 필요합니다. WebGL2로 전환하세요.'],
  '无法创建着色器': ['Cannot create shader', 'シェーダーを作成できません', '셰이더를 만들 수 없습니다'],
  'GPU 上下文已丢失，请降低分辨率后重试。': ['GPU context lost. Reduce the resolution and retry.', 'GPU 接続が失われました。解像度を下げてください。', 'GPU 연결이 끊겼습니다. 해상도를 낮추세요.'],
  '无法解码，请尝试 H.264 录屏。': ['Cannot decode. Try an H.264 recording.', 'デコードできません。H.264 の録画をお試しください。', '디코딩할 수 없습니다. H.264 녹화를 사용하세요.'],
}
const languages = ['en', 'ja', 'ko', 'zh']
const picker = document.querySelector<HTMLSelectElement>('#language')!
let locale = navigator.language.split('-')[0]
try { locale = localStorage.getItem('language') || locale } catch {}
picker.value = languages.includes(locale) ? locale : 'en'

export function t(source: string) {
  return strings[source]?.[languages.indexOf(picker.value)] ?? source
}

// Retain the original text nodes so switching languages keeps files and settings.
export function translatePage(refresh: () => void) {
  const nodes = new Map<Text, string>()
  const walker = document.createTreeWalker(document.querySelector('main')!, NodeFilter.SHOW_TEXT)
  while (walker.nextNode()) {
    const node = walker.currentNode as Text
    if (Object.hasOwn(strings, node.data.trim())) nodes.set(node, node.data.trim())
  }
  function update() {
    document.documentElement.lang = picker.value === 'zh' ? 'zh-CN' : picker.value
    for (const [node, source] of nodes) node.data = t(source)
    refresh()
  }
  picker.onchange = () => {
    try { localStorage.setItem('language', picker.value) } catch {}
    update()
  }
  update()
}
