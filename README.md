# brain_5th_hack

Brainの第5世代（PW-x1）で遊ぼう！

## Crates

| crate                                                     | 内容                                                     |
| --------------------------------------------------------- | -------------------------------------------------------- |
| [brain-rom-dumper](crates/brain-rom-dumper/README.md)     | SDU 更新パッケージの検証・展開                           |
| [brain-app-analyzer](crates/brain-app-analyzer/README.md) | AppMain.bin の起動コード・初期化テーブルの解析           |
| [reflex](crates/reflex/README.md)                         | 第5世代 Brain アプリ向けの実行基盤・描画・入力・音声 API |
| [reflex-cli](crates/reflex-cli/README.md)                 | アプリのビルド・SD カードへの配置                        |
| [brain-tetris](crates/brain-tetris/README.md) | テトリス |
| [brain-calculator](crates/brain-calculator/README.md)     | 関数電卓                                                 |
| [brain-hello-world](crates/brain-hello-world/README.md)   | Hello world の描画デモ                                   |
| [brain-doom](crates/brain-doom/README.md)                 | Reflex を使う Doom                                       |
| [brain-tic80](crates/brain-tic80/README.md) | TIC-80 Luaカートリッジプレイヤー |
| [brain-inspector](crates/brain-inspector/README.md)       | 画面・入力・音声の計測アプリ                             |
| [brain-log](crates/brain-log/README.md)                   | システムログの常駐ウィンドウ（実機未検証）               |
| [brain-explorer](crates/brain-explorer/README.md) | フォルダー移動・ファイル内容の閲覧 |
| [brain-usb-probe](crates/brain-usb-probe/README.md) | USB通信・再送の実験的な疎通確認 |
| [brain-browser](crates/brain-browser/README.md) | NetSurf・美咲フォント・USB経由のHTTP(S)ブラウザ |
| [brain-pocketjs](crates/brain-pocketjs/README.md) | PocketJS / MicroTSのTSXカウンター |

コマンドはリポジトリのルートで実行する。各 crate の使い方・ビルド手順はリンク先を参照。

## 解析資料

- [SDU フォーマット](docs/sdu-format.md)
- [アプリバイナリ形式](docs/app-binary-format.md)
- [SharpLib API 一覧](docs/sharplib-api.md)
- [音声 API](docs/audio.md)
- [ファイル操作 API](docs/filesystem.md)
- [PCConnect・USB通信](docs/usb.md)

## 開発

```sh
cargo fmt --all
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
```
