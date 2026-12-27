<img src="logo.png" align="right" width="92" alt="">

# Rotaeno Stabilizer

[简体中文](README.md) · [English](README.en.md) · **日本語** · [한국어](README.ko.md)

Rotaeno のプレイ中にスマートフォンを回すと、録画の判定エリアも一緒に回転します。Rotaeno Stabilizer は元の録画の四隅にあるマーカーから回転角を読み取り、フレームごとに向きを補正して、判定エリアを常に正位置に保ちます。

[デスクトップ版をダウンロード](https://github.com/I-love-study/rotaeno-stabilizer/releases) · [Web 版（V2・端末内処理）](https://i-love-study.github.io/rotaeno-stabilizer/) · [詳細設定](docs/guide.ja.md) · [1.x からの移行](#1x-からの移行)

## 出力例

| 既定の出力 | ジャケット画像を背景にした出力 |
| :---: | :---: |
| ![円形にクロップした補正後の画面](docs_image/normal.avif) | ![ジャケット画像を背景にした補正後の画面](docs_image/with_background.avif) |

プレビューには、[PIKASONIC](https://space.bilibili.com/262995951) feat. [兰音 Reine](https://space.bilibili.com/698029620) の楽曲「[今天不是明天](https://www.bilibili.com/video/BV1pi4y1B7oz)」を使った 1.x のデモ映像を使用しています。再生にはアニメーション AVIF に対応したブラウザーが必要です。以下は 2.x のデスクトップ版と CLI での操作です。

| やりたいこと | デスクトップ版 | コマンドライン |
| --- | --- | --- |
| ジャケット画像を背景にする | 「カバー画像」を選択 | `--cover jacket.png` |
| [円の外側も残す](docs_image/no_circle_crop.avif) | 「円形クロップ」をオフにする | `--no-circle-crop` |
| [16∶9 にクロップしない](docs_image/no_auto_crop.avif) | 「自動クロップ（16:9）」をオフにする | `--no-auto-crop` |
| [正方形にするための余白を省く](docs_image/no_display_all.avif) | 「全体を表示」をオフにする | `--no-display-all` |
| Premiere Pro や DaVinci Resolve で背景を差し替えるためのマスクを書き出す | 「出力動画」と「マスク動画」の両方を指定 | `-o video.mp4 --mask mask.mp4` |

ジャケット画像は [Rotaeno 中国語 Wiki](https://wiki.rotaeno.cn/) の楽曲ページで探せます。

## はじめて使うとき

1. **録画前に**、Rotaeno で V2 の録画モードを有効にします。四隅のマーカーが切れないよう、元の録画をそのまま使ってください。
2. [FFmpeg](https://ffmpeg.org/download.html) をインストールし、`ffmpeg` と `ffprobe` のあるフォルダーを `PATH` に追加します。新しいターミナルで `ffmpeg -version` と `ffprobe -version` を実行し、インストールを確認します。
3. [リリース一覧](https://github.com/I-love-study/rotaeno-stabilizer/releases) の 2.x で、OS と CPU アーキテクチャに合う **desktop** のアーカイブをダウンロードして展開します。Windows は `.zip`、Linux と macOS は `.tar.gz` を選びます。デスクトップ版に Python は不要です。既定の「レガシー」では Vulkan も不要です。
4. アプリを開いて「入力動画」を選び、「出力動画」の保存先を確認します。ジャケット画像を背景にする場合は「カバー画像」も選びます。
5. 「開始」を押します。「レガシー」では回転角を解析してから動画をエンコードします。処理に失敗したら、「ログを表示」を押して FFmpeg のエラーを確認します。

### 録画に合う回転モードを選ぶ

- **四隅に V2 マーカーがある録画**は、既定の設定で処理できます。GPU で画面を回転させる場合は、「処理方式」で「Libplacebo」を選びます。Vulkan と `libplacebo` フィルターに対応した FFmpeg が必要です。
- **旧版の V1 録画**は、「回転モード」を「1」に変更します。コマンドラインでは `--rotation-version 1` を指定します。
- **四隅にマーカーがない録画**は、「レガシー」の「視覚追跡（実験機能）」を試せます。画面中央のひし形を追跡するため、ゲーム画面を中央に配置してください。文字が隠れると、映像の向きが突然 90° ずれることがあります。

## コマンドライン

デスクトップ版も引数を付けて起動すると CLI として動作します。デスクトップ環境がない場合は **cli** 版のアーカイブをダウンロードして展開します。以下の例では、実行ファイルを `rotaeno-stabilizer` にリネームし、`PATH` を通したものとします。PowerShell では、`.\rotaeno-stabilizer-cli-Windows-X64.exe` のように展開した実行ファイルをそのまま起動できます。

```sh
# 補正した動画を書き出す
rotaeno-stabilizer -i recording.mp4 -o stable.mp4

# 動画とマスクを一緒に書き出す
rotaeno-stabilizer -i recording.mp4 -o edit.mp4 --mask mask.mp4

# ジャケット画像を背景にし、元のフレームのタイムスタンプを維持する
rotaeno-stabilizer -i recording.mp4 -o cover.mp4 --cover jacket.png --vfr
```

FFmpeg の回転コマンドだけを書き出すには、`--cmd rotation.cmd` を指定し、`-o` と `--mask` を省略します。四隅にマーカーがない録画には `--backend legacy --rotation-version visual --vfr` を試せます。

## 1.x からの移行

2.0 ではデスクトップ版とコマンドラインツールを Rust で書き直しました。従来の Python 製デスクトップ版は [v1.x ブランチ](https://github.com/I-love-study/rotaeno-stabilizer/tree/v1.x) にあり、[1.0.3 をダウンロード](https://github.com/I-love-study/rotaeno-stabilizer/releases/tag/v1.0.3)することもできます。

スクリプトで録画を一括処理する場合は、入力ファイルを `-i` で指定し、`-bg` または `--background-path` を `--cover` に置き換えてください。新しい処理エンジンを Python から直接呼び出す方法は、[Python バインディング](crates/python/README.md)を参照してください。

## 開発と関連プロジェクト

[ビルドとテスト](CONTRIBUTING.md) · [変更履歴](CHANGELOG.md) · [ライセンス](LICENSE)

- [Lawrenceeeeeeee/python_rotaeno_stabilizer](https://github.com/Lawrenceeeeeeee/python_rotaeno_stabilizer)
- [linnaea/obs-rotaeno-stabilizer](https://github.com/linnaea/obs-rotaeno-stabilizer)
