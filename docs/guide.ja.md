[← Rotaeno Stabilizer](../README.ja.md)

# 詳細設定

| バックエンド | 回転モード | フレームレート | `--cmd` |
| --- | --- | --- | --- |
| `legacy` | V1, V2, `visual` | CFR, VFR | ✓ |
| `pipeline` | V1, V2 | CFR | — |
| `libplacebo` | V2 | CFR, VFR | — |

## バックエンドと設定

四隅のマーカーがない場合、`--backend legacy --rotation-version visual --vfr` で中央のひし形を追跡できます（実験機能）。Python では `rotation_version="visual"` を指定します。数値の回転バージョンは 1 と 2 のみです。既定は V2 です。画面のずれや文字の遮蔽により 90° の誤差が生じる場合があります。検出間隔が 250 ms を超えると追跡を分割し、未検出フレームの回転を 0° にします。

`--backend legacy|pipeline|libplacebo` で選択できます。
従来の `--pipeline` と `--libplacebo` も使用できますが、相互または `--backend` との併用はできません。

```toml
[video]
backend = "libplacebo"
```

旧設定の `use_pipeline = true` は引き続き有効で、明示的な `backend` が優先されます。
コマンドライン指定が設定を上書きし、未指定のクロップ、高さ、回転バージョン、コーデックは設定を使用します。
カバーの読み込み失敗はエラーになります。進捗は準備、回転解析（legacy）、エンコードを区別し、
GUI と処理バックエンドは一度の動画解析結果を共有します。

## テーマ

言語選択の横にある「テーマ」ボタンから外観とアクセントカラーを設定できます。
既定はシステムに追従します。ライト／ダーク、プリセット、RGB を選択でき、
変更は現在のセッションに即時適用されます。

## 出力フレームレート

GUI の「エンコード設定」でビットレートと追加引数を切り替え、選択中の設定だけを適用します。
追加引数は単一・二重引用符に対応します（例：`-metadata title="My video"`）。閉じていない引用符はエラーになります。
Windows パスは単一引用符で囲んでください（例：`-metadata comment='C:\Videos\demo'`）。
CLI で `--mask` または `--cmd` のみ指定した場合、その出力だけを生成します。

既定では検出した入力フレームレートで CFR を出力します。`--fps 60` で指定できます。
`--vfr` は legacy と libplacebo で入力の各フレームのタイムスタンプを保持し、
`--fps` とは併用できません。GUI の「FPS モード → VFR」と設定の `[video] vfr = true`
も同じ機能です。`--cfr` は設定を上書きします。Vello CPU pipeline は CFR のみ対応します。

動画とマスクは一度のデコード・回転処理を共有します。マスクはアルファの被覆率を示し、
動画と同じサイズとタイムスタンプで出力されます。

## FFmpeg の要件

`--libplacebo` には FFmpeg 5.0 以降と、次の機能を含むビルドが必要です。

- `libplacebo` filter
- Vulkan
- shader compiler（通常は `libshaderc`）
- `ffmpeg -h filter=libplacebo` に表示される `custom_shader_path`

起動時にこれらの機能をチェックします。ディストリビューションによっては、十分に
新しい FFmpeg でも Vulkan や libplacebo が無効化されているため、バージョン番号だけ
では判定できません。Windows では `ffmpeg.exe` と `ffprobe.exe` を PATH に追加してください。

## Vulkan デバイスの選択

デフォルトは `--vulkan-device auto` です。Vulkan デバイスを列挙し、独立 GPU を優先し、
実際の RGBA/libplacebo 経路を小さな probe で確認します。`linear_images=1` が必要なデバイス
には自動的に再試行します。

番号または名前の一部を指定することもできます。

```text
--vulkan-device 0
--vulkan-device NVIDIA
--vulkan-device Intel
```

Vulkan の番号は環境によって変わります。詳細は
[FFmpeg のデバイス仕様](https://www.ffmpeg.org/ffmpeg.html)を参照してください。

## 回転サンプリング

```text
--rotation-filter bilinear   # デフォルト。滑らか
--rotation-filter nearest    # 軽量だがエイリアシングの可能性あり
```

この hook は独自のピクセル空間回転を行います。FFmpeg/libplacebo の通常の
`upscaler` / `downscaler` は拡大縮小用の kernel であり、任意角度の UV 回転サンプルを
直接指定するものではありません。

## 設定とパスの扱い

既定の `config.toml` がない場合は内蔵の既定値を使用します。`--config` で指定したファイルがない場合、読み込めない場合、TOML が無効な場合はエラーを報告します。`[other] loglevel` でログレベルを指定でき、`RUST_LOG` が優先されます。ログフィルターの `/` 以降は文字列として部分一致で検索します（例 `RUST_LOG=info/Video`）。デスクトップ版は引数なしで起動すると既定で GUI を開きます。引数を指定した場合や `default_gui = false` の場合は CLI が起動します。`rotaeno-stabilizer-cli` は常に CLI で動作します。

翻訳と単色ロゴはプログラムに埋め込まれています。Windows アイコンは Cargo の `OUT_DIR` に生成し、ソースディレクトリには書き込みません。入力と出力のハードリンク別名を検査し、FFmpeg フィルターパスの引用符、空白、コンマ、角括弧を処理します。Vello CPU pipeline の回転補間は既定で bilinear です。`--rotation-filter nearest` も指定できます。

## libplacebo の hook の仕組み

libplacebo バックエンドは FFmpeg のバイナリプロセスとして動作します。Rust が動画
フレームを処理したり、FFmpeg DLL をロードしたりする必要はありません。

```powershell
ffmpeg -init_hw_device vulkan=vk:<device> -filter_hw_device vk `
  -i input.mp4 -i background.png `
  -filter_complex "[0:v]hwupload,libplacebo=fps=60:w=2204:h=2204:format=rgba:custom_shader_path=rotation_v2.generated.hook:upscaler=none:downscaler=none:peak_detect=false[video];[1:v]loop=loop=-1:size=1:start=0,fps=60,hwupload[background];[background][video]libplacebo=inputs=2:w=2204:h=2204:format=yuv420p:upscaler=none:downscaler=none:peak_detect=false[output]" `
  -map "[output]" -map 0:a? -c:v libx264 -c:a copy output.mp4
```

`rotation_v2.generated.hook` は具体的な値を埋め込んだ hook ファイルです。リポジトリ
内の [libplacebo_rotate_v2.hook](../crates/core/src/processing/libplacebo_rotate_v2.hook) はテンプレートであり、出力サイズ、
クロップ範囲、円形モード、サンプリングモードは入力動画に依存します。値を埋めた後は、
FFmpeg/libplacebo だけで実行できます。

Vulkan デバイスを自動選択する場合：

```powershell
rotaeno-stabilizer --libplacebo --vulkan-device auto -i input.mp4 -o output.mp4
```
