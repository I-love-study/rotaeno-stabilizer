app-title = Rotaeno Stabilizer
language = 言語

# GPUI インターフェース
about-project = プロジェクトについて
theme = テーマ
encoding-mode = エンコード設定
bitrate-mode = ビットレート
custom-mode = 追加引数
bitrate = ビットレート
extra-args = 追加引数
select = 選択
pick-input = 入力動画を選択
pick-cover = カバー画像を選択
picker-error = ファイル選択画面を開けません
input-video = 入力動画
cover-image = カバー画像
output-video = 出力動画
mask-video = マスク動画
rotation-data = 回転データ
force-overwrite = 強制上書き
start = 開始
running = 処理中…
implementation = 処理方式
legacy = レガシー
pipeline = パイプライン
libplacebo = Libplacebo
auto-crop = 自動クロップ（16:9）
circle-crop = 円形クロップ
display-all = 全体を表示
type = 種類
codec = コーデック
note = 備考
frame-timing = FPS モード
cfr-only = CFR のみ
search-codecs = コーデックを検索…
fps = FPS
output-height = 出力高さ
rotation-version = 回転モード
visual-rotation = 視覚追跡（実験機能）
test-hardware = テスト
processing-finished = 処理完了
processing-failed = 処理に失敗しました
progress-frames = { $current } / { $total } フレーム
ok = OK
error-title = エラー
theme-settings = テーマ設定
appearance = 外観
system = システム
light = ライト
dark = ダーク
system-accent = システムのアクセントカラーを使う
close = 閉じる
author = 作者：ILStudy
project-homepage = プロジェクトホームページ
accent-blue = 青
accent-purple = 紫
accent-pink = ピンク
accent-red = 赤
accent-orange = オレンジ
accent-green = 緑

# Codec
encoder = エンコーダー
decoder = デコーダー
hw-test-empty = コーデック名を入力してください。
hw-testing = 🔍 { $codec } をテスト中...
hw-none = { $codec } のハードウェアアクセラレーションが見つかりません。
hw-error = ❌ { $error }

# HW テーブル備考列 + コーデック可用性ステータス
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
format-other = その他
kind-hw-encode = ハードウェアエンコード
kind-hw-decode = ハードウェアデコード
kind-sw-encode = ソフトウェアエンコード
kind-sw-decode = ソフトウェアデコード
codec-ok = ✓ { $codec } はこのマシンで利用可能
codec-fail = ✗ { $codec } はこのマシンで利用不可

# Processing
preprocessing = 前処理中...
computing-rotation = 回転データ計算中...
generating-video = 動画生成中...
generating-mask = マスク生成中...
task-finished = タスク完了！
processing = 処理中...

# Status
ready = 準備完了
running = 実行中...
completed = 完了
error = エラー

# Errors
ffmpeg-not-found = ffmpeg が見つかりません。ffmpeg をインストールしてください。
ffprobe-not-found = ffprobe が見つかりません。ffmpeg をインストールしてください。
video-not-found = 入力動画が見つかりません。
file-exists = 出力ファイルは既に存在します：{ $path }
unknown-error = エラーが発生しました：{ $error }

# Warning
warning-title = 警告
warning-not-official = これは公式の動画安定化ツールではありません。
warning-understand = 理解しました
warning-leave = 非公式？使用しません！
warning-file-exists = 以下のファイルは既に存在します。上書きしますか？
warning-yes = はい
warning-no = いいえ
force-rewrite = 「強制上書き」をオンにすると置き換えられます。

# CLI
enter-input-video = 入力動画パスを入力してください：
enter-output-video = 出力動画パスを入力してください（空白でスキップ）：
enter-mask-path = マスク出力パスを入力してください（空白でスキップ）：
enter-cmd-path = 回転データパスを入力してください（空白でスキップ）：
enter-rotation-version = 回転モード（1、2、visual）：
enable-auto-crop = 自動 16:9 トリミングを有効にしますか？
enable-circle-crop = 円形トリミングを有効にしますか？
enable-display-all = 正方形バージョンを出力しますか？
enter-height = 出力高さを入力してください（0 は自動）：
enter-encoder = エンコーダを入力してください（空白で自動）：
enter-bitrate = ビットレートを入力してください：
enter-extra-params = 追加 ffmpeg 引数を入力（例：-crf 23）：

rotation-analysis = 回転解析

encoding = エンコード中

job-cancel = キャンセル
job-cancelling = キャンセル中…
job-cancelled = キャンセル済み
job-elapsed = 経過時間
job-eta = 現在の工程の残り
job-frames = フレーム数
job-reveal = フォルダーで表示
job-details = ログを表示
job-hide = ログを隠す
job-back = 設定に戻る
job-speed = 処理速度
job-waiting = 待機中
job-finalizing = 出力を確定中…
job-copy = ログをコピー
job-save = ログを保存
job-commands = FFmpeg コマンド
job-average = 平均速度
job-factor = 処理倍率
job-analysis = 回転解析
job-encode = 動画エンコード
