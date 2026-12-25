<img src="logo.png" align="right" width="92" alt="">

# Rotaeno Stabilizer

[English](README.en.md) · [简体中文](README.md) · **日本語**

スマホを回しても、プレイ画面は正位置のまま。Rotaeno Stabilizer は録画の四隅にあるマーカーから回転角を読み取り、フレームごとに向きを補正します。ジャケット画像を背景にした動画や、編集用のマスクを出力できます。

## 録画から書き出しまで

1. **録画前に** Rotaeno で V2 の録画モードを有効にします。四隅のマーカーが切れないよう、元の録画をそのまま使ってください。
2. [FFmpeg](https://ffmpeg.org/download.html) をインストールし、`ffmpeg` と `ffprobe` に `PATH` を通します。新しいターミナルで `ffmpeg -version` と `ffprobe -version` を実行し、両方のバージョンが表示されることを確認します。
3. [リリース一覧](https://github.com/I-love-study/rotaeno-stabilizer/releases) から OS と CPU に合う **desktop** 版をダウンロードし、引数なしで起動します。既定の設定では Vulkan は不要です。
4. 「入力動画」を選び、「出力動画」の保存先を確認して「開始」を押します。既定では回転角を解析してから動画をエンコードします。

## 出力を調整する

| 目的 | コマンドライン引数 |
| --- | --- |
| ジャケット画像を背景にする | `--cover jacket.png` |
| 合成用のマスクも書き出す | `-o video.mp4` に `--mask mask.mp4` を追加 |
| 円の外側も残す | `--no-circle-crop` |
| 16∶9 への自動クロップを無効にする | `--no-auto-crop` |
| 正方形にするための余白を省く | `--no-display-all` |
| 元のフレームのタイムスタンプを維持する | `--vfr` |
| FFmpeg の回転コマンドだけを保存する | `--cmd rotation.cmd` を指定し、`-o` と `--mask` を省略 |

## コマンドライン

デスクトップ版も引数を渡すと CLI として動作します。GUI が不要な場合は **cli** 版を選べます。以下では実行ファイルを `rotaeno-stabilizer` にリネームし、`PATH` を通したものとします。PowerShell では `.\rotaeno-stabilizer-cli-Windows-X64.exe` など、実際のファイル名に置き換えても実行できます。

```sh
rotaeno-stabilizer -i recording.mp4 -o stable.mp4
rotaeno-stabilizer -i recording.mp4 -o edit.mp4 --mask mask.mp4
rotaeno-stabilizer -i recording.mp4 -o cover.mp4 --cover jacket.png
```

## 録画に合う回転モードを選ぶ

- **V2 マーカーあり** — 既定のまま使えます。GPU で回転する場合は、Vulkan と対応する FFmpeg を用意し、`--backend libplacebo` を指定します。
- **V1 マーカーあり** — `--rotation-version 1` を指定します。
- **マーカーなし** — `--backend legacy --rotation-version visual --vfr` で中央のひし形を追跡できます（実験機能）。ゲーム画面を中央に配置してください。文字が隠れると 90° ずれることがあります。

[詳細設定](docs/guide.ja.md) · [Python](crates/python/README.md) · [ビルドとテスト](CONTRIBUTING.md) · [ライセンス](LICENSE)

[1.x](https://github.com/I-love-study/rotaeno-stabilizer/tree/v1.x) から移行する場合、入力ファイルは `-i` で指定し、`-bg` は `--cover` に変更してください。従来の Python 版 GUI は [Python GUI v1.0.2](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.2) をご覧ください。
