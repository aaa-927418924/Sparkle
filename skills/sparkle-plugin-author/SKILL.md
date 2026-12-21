---
name: sparkle-plugin-author
description: Create ZIP-importable Rust plugins for Sparkle Native, or port legacy HTML plugins to the Rust plugin format. Never modify or build Sparkle itself.
---

# Sparkle Rust プラグイン作成ガイド

Sparkle ネイティブ版（Rust 版 v0.5.0 以降）は **Rust プラグイン方式** を採用しています。
旧 Python/WebView2 版の HTML プラグイン（API v1〜v5）は互換性を持たず、読み込まれません。
このスキルでは (1) 新規 Rust プラグインの作り方、(2) 既存 HTML プラグインの移植方法 を説明します。

## 守ること（スコープ）

- Sparkle 本体のソース・ビルド成果物・データベース・設定ファイルを変更しない。変更はすべて新しいプラグインパッケージ内に閉じる。
- 配布物は `manifest.json` が ZIP ルートに来る **ZIP プラグイン**。展開済みフォルダはレビュー用コピーとして残す。
- プラグインにユーザー名・ドライブ文字・マシン固有の絶対パス・API キー・認証情報を含めない。
- プラグインは「テーマ」か「機能パネル」のどちらか（併用も可）として作る。ホスト UI への CSS/JS 注入はできない。
- 既存の Rust テーマプラグインは設定 →「テーマ」で選択、機能プラグインは設定 →「プラグイン」の一覧をクリックすると開く。
- 対応 OS は Windows。プラグインのビルドには Rust ツールチェーン（`cargo`）を使う（テーマのみなら不要）。

# 1. Rust プラグイン作成方法

## 1.1 パッケージ構成

ZIP ルート（または単一のトップレベルフォルダ）に置く：

~~~~text
manifest.json      必須
theme.json         テーマプラグイン必須（"type": "theme"）
plugin.dll         機能プラグイン必須（"type": "feature"、entry で変更可）
~~~~

インストール先は `%APPDATA%\Sparkle\plugins\<id>\`。取り込みは
**設定 → プラグイン →「ZIPをインポート」**。取り込んだプラグインは一覧のバッジをクリックで有効/無効を切替できる
（`native-state.json` の `disabled_plugins` に保存）。

## 1.2 manifest.json

~~~~json
{
  "id": "ocean-night",
  "name": "Ocean Night",
  "version": "1.0.0",
  "api_version": 1,
  "engine": "rust",
  "type": "theme",
  "description": "A deep blue theme.",
  "enabled": true
}
~~~~

| フィールド | 必須 | 内容 |
|---|---|---|
| `id` | ○ | 一意な ID。英小文字・数字・`-`・`_` のみ。フォルダ名になる |
| `name` | ○ | 設定画面に表示する名前 |
| `version` | ○ | セマンティックバージョン等 |
| `api_version` | ○ | 現在 `1` |
| `engine` | ○ | **`"rust"` 固定**。これが無い/`html` の旧プラグインは「旧HTML形式（要移植）」として無効表示される |
| `type` | ○ | `"theme"` または `"feature"` |
| `entry` | feature のみ | DLL ファイル名（既定 `"plugin.dll"`）。パス区切り不可 |
| `description` | 任意 | 説明文 |
| `enabled` | 任意 | 既定 `true`。ユーザーが後から無効化できる |

## 1.3 テーマプラグイン（コンパイル不要）

`theme.json` に色トークンを書く：

~~~~json
{
  "colors": {
    "background": "#171A22",
    "sidebar": "#12151B",
    "surface": "#1D212B",
    "surfaceRaised": "#242934",
    "surfaceHover": "#2B323F",
    "surfaceActive": "#343C4B",
    "border": "#323A47",
    "borderStrong": "#485266",
    "text": "#E6E3DC",
    "muted": "#A9A8A2",
    "accent": "#E7B76C",
    "accentSoft": "#3B3224",
    "danger": "#DB7A5C"
  }
}
~~~~

- 値は `#RRGGBB` または `#RRGGBBAA`（A は不透明度）。`background` の明るさからダーク/ライトを自動判定する。
- 指定したトークンだけ組込みテーマ（Catppuccin 系ダーク）に上書きされる。未指定はそのまま。
- 設定 →「テーマ」→「適用するテーマ」に `name（Rustテーマ）` として現れ、選ぶと即時適用される。
- コントラストは本文 4.5:1、大きめ文字・アイコン 3:1 以上を目安に確認すること。

## 1.4 機能プラグイン（Rust cdylib）

Rust プラグインは **C ABI v1** をエクスポートする `cdylib`。ホストが
`entry` の DLL を読み込み、パネルを開いたときに `sparkle_plugin_panel()` を 1 回呼ぶ。

エクスポート必須シンボル（`unsafe extern "C"`）:

~~~~rust
// ABI バージョン。現在は 1 を返す。
#[no_mangle]
pub extern "C" fn sparkle_plugin_abi_version() -> u32 { 1 }

// UTF-8 の NUL 終端 JSON を返す。文字列はプラグイン側で 'static に保持する。
// {"title": "パネル見出し", "body": "本文（\\n で改行、長文は自動折返し）"}
#[no_mangle]
pub extern "C" fn sparkle_plugin_panel() -> *const std::ffi::c_char { ... }
~~~~

`Cargo.toml` の最小例：

~~~~toml
[package]
name = "sparkle-plugin-wordcount"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]
~~~~

実装例（標準ライブラリのみ、依存なし）：

~~~~rust
use std::ffi::c_char;

static PANEL: std::sync::OnceLock<std::ffi::CString> = std::sync::OnceLock::new();

#[no_mangle]
pub extern "C" fn sparkle_plugin_abi_version() -> u32 { 1 }

#[no_mangle]
pub extern "C" fn sparkle_plugin_panel() -> *const c_char {
    let c = PANEL.get_or_init(|| {
        let body = "このパネルは Rust プラグインから生成されています。\n2行目も表示できます。";
        let json = format!("{{\"title\":\"サンプルプラグイン\",\"body\":\"{}\"}}", body.replace('\n', "\\n"));
        std::ffi::CString::new(json).unwrap()
    });
    c.as_ptr()
}
~~~~

- `cargo build --release` で `target/release/sparkle_plugin_<name>.dll` ができるので、`plugin.dll` にリネームして `manifest.json` と一緒に ZIP 化する（`"type": "feature"`、`"engine": "rust"`、任意で `"entry": "plugin.dll"`）。
- ホストは DLL をプロセス終了までアンロードしない（プラグイン内のグローバル状態は保持される）。DLL を差し替えるときは Sparkle を再起動する。
- パネル応答は `{"title": string, "body": string}` の JSON のみ。HTML は解釈されない。外部通信・DB アクセスが必要な処理はプラグイン側の責任で行い、失敗時は `body` にエラーメッセージを返す。
- パネルを開けない場合はエラー理由がカードに赤字で表示される（ABI 不一致、シンボル不足、DLL 不在など）。

## 1.5 ZIP 化と取り込み

1. `manifest.json`（と `theme.json` または `plugin.dll`）をフォルダ直下に置き、その中身を ZIP のルートにする。
2. Sparkle の 設定 →「プラグイン」→「ZIPをインポート」で選ぶ。
3. 旧 HTML 形式の manifest（`engine` なし、または `"engine": "html"`）はインポート時に拒否される。
4. テーマは 設定 →「テーマ」で選択、機能プラグインは 設定 →「プラグイン」の行をクリックで開く。

# 2. 既存HTMLプラグイン移植方法

旧プラグインは `manifest.json`（`api_version` 1〜5）＋ `theme.json` / `panel.html` 構成。
ネイティブ版には WebView・HTML レンダラ・旧 JS ブリッジ（`sparkle-plugin-*` メッセージ、権限 API）は無い。
機能ごとに次のどちらかへ移植する。

| 旧プラグインの種類 | 移植先 | やること |
|---|---|---|
| テーマ（`theme.json` + `plugin-pages.css`） | Rust テーマプラグイン | `manifest.json` に `"engine":"rust"` を追加（`type` は `"theme"` のまま）。`theme.json` の色を §1.3 のトークン名へ対応付け。`plugin-pages.css` はパネルが無いため破棄する |
| サイドバー/ダイアログ型の機能（`panel.html` + JS） | Rust 機能プラグイン（DLL） | UI ロジックを Rust に書き直し、`sparkle_plugin_panel()` が返す `{title, body}` として結果を表示する。`panel.html` は使わない |
| AI チャット等のホスト API 利用プラグイン | Rust 機能プラグイン | 旧 JS ブリッジ（`clips.read` 等）は存在しない。必要なデータ取得・処理をプラグイン側 Rust で実装し、結果をパネル本文に整形する |

手順:

1. 旧パッケージをコピーし、新しいフォルダ（例 `plugins/<id>-native/`）を作る。旧フォルダは書き換えず残してよい。
2. `manifest.json` を書き換える：`"engine": "rust"` を追加し、不要な `permissions`・`contributes`・`panel_display` を削除。`version` は上げる（例 `major+1.0.0`）。
3. テーマなら `theme.json` のキーを §1.3 に合わせる（`background`→`background`、`surface`→`surface`、`text`→`text` など。旧トークンのうち未対応のものは近い色へ）。CSS は削除。
4. 機能なら `panel.html` の表示内容・処理を Rust の `sparkle_plugin_panel()` に移植する。画面は「見出し＋テキスト本文」のみ。ボタンや複雑な UI が必要なら、結果をテキストで提示する形に再設計する。
5. `cargo build --release` → DLL を `plugin.dll` にリネーム → manifest と一緒に ZIP 化。
6. Sparkle で ZIP をインポートし、設定 →「プラグイン」で有効/無効、テーマは 設定 →「テーマ」で適用を確認する。

旧プラグインをそのまま `plugins/` に置いた場合も、設定 →「プラグイン」に「旧HTML形式（要移植）」として表示される（実行はされない）。
