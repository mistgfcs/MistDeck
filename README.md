<div align="center">
  <img src="assets/app-icon.png" alt="Mist Deck" width="96" height="96">
  <h1>Mist Deck</h1>
  <p>Rust + GPUI で作られた、元ファイルを移動せずに管理するローカル画像管理アプリ</p>
  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License: Apache-2.0"></a>
  </p>
  <p>日本語 | <a href="README.en.md">English</a></p>
</div>

## 概要

**Mist Deck** は、以下のコンセプトで開発したローカル完結型のデスクトップ画像管理アプリです。

- **非破壊管理**: 取り込んだ画像ファイルは移動・コピーせず、元のパスのままローカル SQLite データベースでメタデータとサムネイルを管理
- **日付別ビュー**: 撮影日時・更新日時・取込日時に応じて日／月／年単位で改行・グループ化して表示
- **Rust + [GPUI](https://github.com/zed-industries/gpui)**: ネイティブかつ高速な描画

## 主な機能

- **非破壊インポート & リンク確認**: フォルダ・ファイルのドラッグ＆ドロップ取り込み、インポート時のグループ／タグ指定、起動時のリンク切れ自動確認
- **表示・選択**: 日付別ビュー / グリッドビュー、サムネイルサイズスライダー、並び替え、表示設定の永続化、ドラッグ範囲選択（マーキー選択）・`Ctrl` + クリックによる複数選択
- **グループ & タグ**: 階層グループ（ドラッグ＆ドロップで移動・並び替え・開閉・名前変更）、タググループ付き 2 ペインのタグ選択ダイアログ、フォルダ管理画面（一括削除・再スキャン・グループ順変更）
- **検索・フィルタ**: キーワード検索、評価、拡張子、カラー（プリセット＋カラーピッカー）、タグによる絞り込み
- **詳細インスペクター & 拡大表示**: EXIF（カメラ・レンズ・F値・シャッター・ISO・焦点距離・露出補正）とカラーパレットの表示、ホイール拡大・ドラッグ移動に対応したライトボックス
- **自動取り込み & カメラ連携**: 指定フォルダの監視による新規画像自動取り込み、リムーバブルドライブの `DCIM` 検出による PC への安全移動＆自動インポート
- **多言語対応**: 日本語 / English の即時切り替え（表示設定メニュー内）
- **アプリ内自動アップデート**: GitHub Releases から更新を検知し、SHA-256 検証付きでダウンロード・適用（Windows インストーラー / ポータブル ZIP / macOS に対応）

## 対応画像フォーマット

- **標準画像**: `png`, `jpg`, `jpeg`, `webp`, `gif`, `bmp`, `tif`, `tiff`, `ico`, `tga`, `qoi`
- **RAW 画像**: `arw`, `cr2`, `cr3`, `crw`, `dng`, `nef`, `nrw`, `orf`, `ori`, `pef`, `raf`, `raw`, `rw2`, `rwl`, `srw`, `3fr`, `fff`, `x3f`, `ari`, `crm`, `dcr`, `dcs`, `erf`, `iiq`, `kdc`, `mef`, `mos`, `mrw`, `qtk`

## インストール

[GitHub Releases](https://github.com/mistgfcs/MistDeck/releases) から最新版をダウンロードできます。

- **Windows (インストーラー)**: `mist-deck-<tag>-windows-x86_64-setup.exe`
- **Windows (ポータブル ZIP)**: `mist-deck-<tag>-windows-x86_64.zip`

※現在は CI / リリースパイプラインで Windows 版をビルドしています。

## キーボードショートカット

テキスト入力欄にフォーカスがない状態で利用できます。

| キー | 動作 |
| --- | --- |
| `Space` | 拡大表示（ライトボックス）を開く / 閉じる |
| `Esc` | ダイアログ・メニュー・拡大表示を閉じる |
| `←` / `→` | 拡大表示中に前後の画像へ移動 |
| `Ctrl+A` (`Cmd+A`) | 表示中の画像をすべて選択 |
| `Delete` | 選択中の画像をライブラリから削除（確認ダイアログあり） |
| `0` – `5` | 選択中の画像に評価（★0〜5）を設定 |

## 開発・ビルド

### 前提条件

- Rust (Edition 2024 対応の安定版)

### コマンド

```sh
# 実行
cargo run

# Lint（警告ゼロ）
cargo clippy --all-targets --locked -- -D warnings

# テスト
cargo test --locked

# リリースビルド
cargo build --release --locked
```

## データ保存先・環境変数

ライブラリデータ（`library.sqlite` および `thumbnails/`）は OS のローカルアプリデータディレクトリに保存されます。

| 環境変数 | 用途 |
| --- | --- |
| `MIST_DECK_DATA_DIR` | データベース・サムネイルの保存先ディレクトリを上書き |
| `MIST_DECK_UPDATE_REPO` | 自動アップデート確認先の GitHub リポジトリ（`owner/repo`）を上書き（既定: `mistgfcs/MistDeck`） |
| `MIST_DECK_DISABLE_AUTO_UPDATE` | `1` または `true` で起動時の自動アップデート確認を無効化 |

## ライセンス

[Apache License 2.0](LICENSE) — Copyright 2026 mistgfcs

### 主な依存ライブラリ

- [GPUI](https://github.com/zed-industries/gpui) (`Apache-2.0`)
- [rawler](https://crates.io/crates/rawler) (`LGPL-2.1`) — RAW 画像のデコード
- [image](https://crates.io/crates/image) (`MIT OR Apache-2.0`)
- [rusqlite](https://crates.io/crates/rusqlite) (`MIT`)
- [kamadak-exif](https://crates.io/crates/kamadak-exif) (`BSD-2-Clause`)
- [ureq](https://crates.io/crates/ureq) (`MIT OR Apache-2.0`)
- [zip](https://crates.io/crates/zip) (`MIT`)
