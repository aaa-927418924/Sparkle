# Sparkle Native (Rust)

WebView2 / Python を使わない Sparkle の Windows ネイティブ実装です。

- 描画: tiny-skia + cosmic-text + fontdb (mmap) + GDI DIB / BitBlt
- データ: 既存の `%APPDATA%\Sparkle\clips.db` をそのまま開く (スキーマ互換)
- 起動: ウィンドウ表示 約21ms / 初回フレーム 約35ms / RSS 約25MiB (中央値)

## ビルド・実行

```
cd native
cargo build --release
target\release\SparkleNative.exe
```

## テスト

```
cargo test --release
```

## プラグイン

Rust プラグイン方式 (ABI v1)。作成方法と旧 HTML プラグインの移植方法は
`../skills/sparkle-plugin-author/SKILL.md` と
`../skills/sparkle-plugin-author/references/plugin-format.md` を参照。
