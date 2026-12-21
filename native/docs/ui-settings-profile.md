# Sparkle Rust port — Settings / Profile / Onboarding / Plugins / Remote / AI provider UI spec
Verified against `feat/rust-native` at `ff2509f`. Primary sources:
`frontend/settings.html`, `profile.html`, `profile.js`, `profile-figma.css`, `plugin-manager.js`, `plugin-manager.css`, `plugin-ui.js`, `remote-access.js`, `remote-client-settings.js`, `ai-provider-settings.js`, `appearance-theme.js`, `appearance-theme.css`, `pins.js`, `codex-shell.js`, `codex-shell.css`, `style.css`, `setup.*`, `migration.*`, `tutorial.*`, `extension-guide.*`;
backend contracts from `routers.py`, `main.py`, `remote_runtime.py`, `remote_auth.py`, `project_assistant.py`, `plugin_api.py`, `plugin_manager.py`, `maintenance.py`, `setup.py`, `ai_export.py`, `remote_client.py`.

Rust-specific product rules:
- Existing SQLite data and user files open unchanged; settings keys and API semantics below are the compatibility baseline. **External web access is OFF by default in the Rust port even when the old app previously enabled it.** Old `remote-auth.json` / `client-auth.json` enabled flags, key hashes and sessions are never auto-restored. Re-enabling is an explicit opt-in from `高度な機能 → レガシー設定`. Remote MCP stays disabled (already explicitly neutralised in the current app).
- HTML plugin compatibility is dropped; keep the manager UI conventions below but back it with the new Rust plugin model.
## 1. Shared shell, layout and tokens
Every page below is a custom-titlebar page (`data-theme="dark"` forced; legacy key `sparkle.titlebarMode` removed from localStorage). The shell has a 32 px titlebar, a 240 px sidebar and a rounded main surface.

| Shell item | Value / behavior |
|---|---|
| Titlebar `.app-titlebar` | 32 px tall, drag region (`window-drag-region`), width 100%. Left: history buttons `data-history-action="back"` / `"forward"` (titles/aria 戻る / 進む; 20×20 chevron icons; browser-style history back/forward). Right: window controls `.window-control` 30×28, radius 6 px, muted icon; `data-window-action="minimize_window"`, `"toggle_maximize_window"`, `"close_window"` (titles/aria 最小化 / 最大化 / 閉じる). |
| Sidebar `.sidebar.sidebar--index` | Width `--shell-sidebar-width` 240 px (216 px ≤900 px, 64 px ≤640 px), full height, background `--sidebar-bg`, padding 14 px 12 px. Top nav: ホーム (`/Home`), タスク・メモ (`/Notes`), プロジェクト (`/Projects`), labels visible. `.side-spacer` pushes tools to bottom: profile link (`data-nav="profile"`, `/Profile`, 24 px circle avatar + username truncated at 15 chars + `…`; hidden until `/profile` loads → `body.profile-sidebar-loaded`), settings link (`data-nav="settings"`, `/Settings`, icon `icons/settings.svg`). Active item: white text on `--surface-active`, no lift, no glow shadow in current shell. Collapsible via `html.sidebar-collapsed` stored in localStorage `sparkle.sidebar.collapsed`. |
| Main `.main` | Background `--bg`; padding `32px 40px 72px 104px`. `html.native-titlebar` hides DOM titlebar; layout height = viewport minus titlebar. ≤900 px inline padding-left 92 px / right 24 px; ≤640 px `24px 18px 60px 78px`. |
| Typography | Default system UI stack; headings weight 700, letter-spacing −0.035em. Section headings `h3.modal-sub`: 14 px / 700 / muted, margin `18px 0 8px`. Description `.file-save-desc`: 12 px / muted. Status `.ai-export-status`: 12 px / line-height 1.5 / muted, `overflow-wrap:anywhere`; tones `[data-tone="success"]` #9bc6a3, `[data-tone="warning"]` #e8b37e. |
| Controls | `.modal-input`: full width, padding 8px 10px, 1 px border, radius 8 px, surface bg, text color. `.setting-select`: height 38 px, radius 8 px; focus border accent + 3 px accent-soft ring. `.setting-row`: flex space-between, gap 12 px, 14 px text, padding 6px 0; `.column` stacks with gap 6 px. Checkbox 18×18, accent-color accent. `.modal-btn`: padding 8px 18px, radius 8 px, accent bg, #fff text, weight 600. `.modal-btn.ghost`: transparent bg, muted text, 1 px border. Disabled opacity 0.5 / `cursor:not-allowed` (plugin manager) or browser default. Focus rings 2 px accent. |
| Modals / dialogs | `.modal` fixed inset 0, z-index 100, overlay `color-mix(in srgb, var(--text) 45%, transparent)`, centered; `.modal[hidden]` display none. `.modal-box` 420 px, radius 16 px, padding 22 px, bg surface, shadow token; `.wide` 480 px (settings modal in Home only). Title 18 px/700. `.modal-actions` right-aligned, gap 10 px, margin-top 20 px. |

Dark tokens (current `codex-shell.css` overrides `style.css`):

| Token | Value | Token | Value |
|---|---|---|---|
| `--bg` | #24273a | `--surface` | #202231 |
| `--sidebar-bg` | #202231 | `--surface-raised` | #202231 |
| `--surface-hover` | #2a2d40 | `--surface-active` | #363a4f |
| `--border` | rgba(255,255,255,0.10) | `--border-strong` | rgba(255,255,255,0.16) |
| `--text` | #f4f4f2 | `--muted` | #a1a1aa |
| `--accent` | #d97957 | `--accent-soft` | rgba(217,121,87,0.16) |
| `--shadow` | 0 16px 42px rgba(0,0,0,0.24) | `--shell-main-corner-radius` | 18 px |

Motion: global color/border transition 250 ms; no entry animations; respect `prefers-reduced-motion`. Missing `theme-ready` suppresses transitions. Custom theme (`html[data-custom-wallpaper="active"]`) uses translucent glass tokens and a fixed blurred wallpaper under the main surface.
## 2. Settings page (`/Settings`, title `Sparkle — 設定`)
### 2.1 Layout and category navigation
`body.settings-page` → `.layout` → sidebar + `main.settings-main`. Content root `.plugin-settings-layout` is a 2-column grid:
- left fluid panels; right sticky category nav 212 px (`position:sticky; top:16px; gap:6px; padding:8px; border:1px solid var(--border); radius:16px; bg:var(--surface-raised)`); grid gap 24 px. ≤520 px the nav shrinks to 48 px, buttons 40×40, labels visually hidden, padding 4 px.
- Settings page hides scrollbars (`scrollbar-width:none`). `.settings-page .settings-main` padding-top 22 px (remaining padding from shell). Card `.settings-page-card`: width `min(1120px, calc(100vw − 48px))`, padding `24px 28px 28px`, radius 16 px, 1 px border, bg `--surface-raised`, shadow `0 8px 24px rgba(0,0,0,0.08)`.
- ≤900 px card is 100% wide and `.settings-columns` stacks; ≤640 px stays 100%. Page `h2` is visually hidden: 「Sparkleの設定項目」. There is no visible page title.

Category nav (`nav.plugin-settings-category-nav.settings-category-nav`, aria-label 設定カテゴリ) has six buttons:
- each with an 18 px stroke icon (stroke-width 1.8), min-height 42 px, radius 10 px, 13 px/600 muted text; selected `aria-pressed="true"`: border `--border`, bg `--surface-active`, text color; hover: bg `--surface-hover`, text color; focus ring 2 px accent;
- every button except `plugins` has `aria-controls="generalSettingsPanel"`; `plugins` controls `pluginSettingsPanel`.

| Key | Label | Icon | Controlled panel |
|---|---|---|---|
| `general` | 一般 | sliders | `#generalSettingsPanel` |
| `theme` | テーマ | sun | `#generalSettingsPanel` |
| `connections` | 接続 | share nodes | `#generalSettingsPanel` |
| `ai` | AI | sparkles | `#generalSettingsPanel` |
| `advanced` | 高度な機能 | wrench | `#generalSettingsPanel` |
| `plugins` | プラグイン | puzzle | `#pluginSettingsPanel` |

Selection rules:
- exactly one button is `aria-pressed="true"`; initial selection is `general`. panel visible only when `data-settings-category-panel` equals the active key and `data-legacy-feature-enabled !== "false"`. `#generalSettingsPanel` is hidden when `plugins` is selected; `#pluginSettingsPanel` is shown only then.
- selecting a category scrolls `.settings-main` to top (`behavior:auto`). buttons with `data-open-settings-category` elsewhere can select a category. plugin UI contributions can reorder the nav (`settings.categories` in `GET /plugins/ui`) and hide buttons; if the active category is hidden, select `plugins`.

Section order per category (`.settings-page-card .settings-columns` is flex column, gap 32 px; siblings outside it follow the columns):
- **一般**: ホームの設定 → タスクの設定 → プロジェクトの設定 → アプリの更新 → footer action 設定をすべてデフォルトに戻す. **テーマ**: テーマ. **接続**: 外部Webアクセス (contains desktop-client server + data target blocks, hidden until legacy connections flag is on).
- **AI**: AI向けエクスポート → プロジェクト専属AI (only when legacy project-assistant flag is on; otherwise hidden and removed from layout). **高度な機能**: データ移行 → セットアップ → レガシー設定 (collapsed `details`). **プラグイン**: separate panel (§6).
### 2.2 Controls by section
**ホームの設定** (`data-settings-category-panel="general"`)

| Control | Label / options | Default | Persistence & behavior |
|---|---|---|---|
| `select#fileSaveMethod` | ファイル保存方式: `copy` アプリ内へコピー / `reference` 元ファイル参照 | `reference` (server default) | `GET/PUT /settings/file_save_method` with `{value}`. `#fileSaveMethodDesc`: copy → 「リンク切れの心配はありませんが、その分データ容量が増えます。」; reference → 「アップロードしたファイルの場所をそのまま参照します。」. Change saves immediately (no rollback/error UI). Static HTML initially selects first option (`copy`) until load. |
| `#updateCurrentVersion` | 現在のバージョン: **…** | — | Filled from `GET /update/status` → `current`. |
| `#updateStatus` | status line | 更新を確認しています… | See §2.3 update states. |
| `#updateCheckBtn` | 更新を確認 | — | `POST /update/check`; status 更新を確認しています… then reload status; failure text 「更新を確認できませんでした。」 with `#updateError` 「ネットワークに接続してください。」. |
| `#updateApplyBtn` | 更新して再起動 (hidden unless applicable) | hidden | Confirm message 「最新版に更新して再起動します。よろしいですか？」, title 「更新を適用しますか？」, confirm label 更新して再起動. Then `POST /update/download`, poll `GET /update/status` every 800 ms up to 180 s until stage `ready`/`error`/`installing`; on ready `POST /update/apply`. Error texts: 「ダウンロードを開始できませんでした。」, 「ダウンロードまたは検証に失敗しました。」, 「更新を適用しています…（アプリは自動的に再起動します）」, 「更新の適用に失敗しました。」 with detail 「ログを確認するか、あらためて更新を確認してください。」. |

**タスクの設定**

| Control | Label / options | Default | Persistence & behavior |
|---|---|---|---|
| `select#taskAutoDelete` | 完了したタスクを自動削除: `3d` 3日後 / `1w` 1週間後 / `1m` 1か月後 / `never` 自動削除しない | `1w` | `GET/PUT /settings/task_auto_delete`. On successful PUT immediately `POST /maintenance/cleanup`; on network failure `alert('自動削除設定の保存に失敗しました。')`. Backend validates values (422 「タスク自動削除の設定値が不正です。」). Cleanup deletes tasks with `is_done=1` and `completed_at` older than interval; `never` does nothing. |

**プロジェクトの設定**

| Control | Label | Default | Persistence & behavior |
|---|---|---|---|
| `input#autoCreateNoteOnProject` checkbox | プロジェクト作成時に同名の空メモを自動作成する | `false` | Shared boolean helper: `GET /settings/auto_create_note_on_project`, then `PUT` `{value:"true"\|"false"}`. Current backend returns 404 until a row exists, so the frontend migrates legacy localStorage `autoCreateNoteOnProject` (missing → false) and writes it back; the mirror localStorage key is also updated on every save. While saving, checkbox disabled; on failure revert. Backend validates only `true`/`false` (422 「自動メモ作成の設定値が不正です。」). Rust: return `false` as default, keep the localStorage mirror. |

**テーマ**

| Control | Label / values | Default | Persistence & behavior |
|---|---|---|---|
| `select#pluginThemeSelect` | 適用するテーマ | `catppuccin` | Options are rebuilt by the plugin manager: 「Catppuccin - Macchiato」(`catppuccin`), 「カスタムテーマ」(`custom`), and one option per enabled compatible theme plugin labelled with the plugin name, value `plugin:<id>`. Selected value comes from `GET /plugins/active-theme` (`{theme:{id,…}\|null}`): enabled theme plugin → `plugin:<id>`; else appearance theme `custom` → `custom`; else `catppuccin`. Change calls `PUT /plugins/active-theme {plugin_id: null\|id}` then applies local appearance (plugin theme uses Catppuccin base, custom → `custom`). |
| `[data-appearance-theme-fields]` | Custom-theme fields container | hidden | Shown only when custom theme selected; fields disabled when not custom. |
| `input#appearanceBackgroundFile` (file, hidden inside label button) | 背景画像 / 「背景画像を選択」 button | — | Accept `.png,.jpg,.jpeg,.webp,.avif,.gif,.bmp` + image MIME. Max 25 MB. Stored as Blob in IndexedDB DB `sparkle-appearance` v1, store `assets`, key `background` as `{blob, name}`. Display name `#appearanceBackgroundName` default 「画像は選択されていません」. Unsupported status 「PNG、JPG、WebP、AVIF、GIF、BMP画像（25 MB以下）を選択してください。」 |
| `input#appearanceBackgroundBlur` range | 背景画像のぼかし | 8 | 0–24 step 1; output `#appearanceBackgroundBlurValue` `${n} px`. Input saves live into localStorage `sparkle.appearance.wallpaper` JSON `{theme, blur, transparency, revision}`. |
| `input#appearanceBackgroundTransparency` range | 背景画像の透明度 | 15 | 0–100 step 1; output `${n}%`; description 「0%は不透明、100%で見えなくなります。」. Opacity = (100 − transparency)/100. |
| `#appearanceBackgroundStatus` | status | 画像を選ぶとカスタム背景が表示されます。 | Messages: 背景画像を保存しています… / 背景画像を保存しました。/ 背景画像は表示中ですが、設定を保存できませんでした。/ 背景画像を保存できませんでした。別の画像を選んでください。/ 背景画像を表示できませんでした。/ 保存した背景画像を読み込めませんでした。/ 表示設定をこの端末に保存できませんでした。/ 背景画像の表示設定を保存しました。/ テーマ設定をこの端末に保存できませんでした。 |
| Description | 背景画像と設定はこの端末のSparkleに保存されます（画像は25 MBまで）。 | — | Preview data URL (≤1,200,000 chars, image/webp\|png\|jpeg) cached in localStorage `sparkle.appearance.wallpaper.preview`. Defaults `{theme:"catppuccin", blur:8, transparency:15}`. No server persistence. The settings reset action does **not** reset appearance (controller exposes reset but no UI calls it). |

**接続 → 外部Webアクセス** (`.settings-remote-col[data-settings-category-panel="connections"]`, full grid width)

Static copy:
- heading 「外部Webアクセス」. description 「AndroidなどTailscaleに接続できる端末にはServe、Tailscaleアプリを入れられない端末にはFunnelを使えます。Web入口はアクセスキーで管理します。Funnel Webでは443を使用し、Serve Web / AndroidではWebをServe 8443へ分離します。」.

| Control | Exact text / behavior |
|---|---|
| `select#remoteAccessMode` | Web公開方式: `funnel` 「Funnel Web（Tailscaleなしでアクセス）」 / `serve` 「Serve Web / Android（Tailscale接続端末のみ）」. Selecting alone does not apply. |
| `button#remoteAccessModeApply` | 方式を適用. Confirm: `{Funnel Web\|Serve Web（Android）}に公開方式を変更します。現在有効なWeb入口がある場合は接続先を切り替えます。続行しますか？`; cancel just refreshes. Progress 「公開方式を切り替えています…」; failure 「公開方式の変更に失敗しました：{message}」. Endpoint `POST /settings/remote-access/mode {mode}`. |
| `#remoteAccessModeHint` | funnel desc 「Tailscaleなしの端末からアクセスできます。」; serve desc 「AndroidなどTailscaleに接続した端末からだけアクセスできます。」. |
| `#remoteAccessStatus` | Initial 「状態を確認しています…」; tones via `data-tone` (success/warning). Messages in §3. |
| `p#remoteAccessUrl` + `a#remoteAccessUrlLink` | Hidden unless route `public_url`. Text 「接続URL: {url}」, opens in new tab (`target=_blank rel=noreferrer`). |
| `#remoteAccessKeyPanel` | Hidden unless a key was just returned by enable/rotate. Label 「今回のアクセスキー」, readonly text input + 「コピー」 (`#remoteAccessCopyKey`); copy success status 「Web公開用アクセスキーをコピーしました。」; note 「このキーは設定ファイルには保存されません。紛失した場合はキーを再発行してください。」. Never persist or re-display old keys. |
| `#remoteAccessEnable` | Dynamic text `{mode name}を有効にする` (static first paint: Funnel Webを有効にする). Opens enable confirmation (funnel: 「インターネット上からアクセスできるFunnel Web入口を作成します。アクセスキーを知っている人だけに共有してください。続行しますか？」; serve: 「Android向けのTailscale Serve入口をHTTPS 8443番ポートに作成します。続行しますか？」), then `POST /settings/remote-access/enable {}`; show returned `access_key`. |
| `#remoteAccessRetry` | 接続を再試行; shown only when enabled and route not active; `POST /settings/remote-access/retry`. |
| `#remoteAccessRotate` | アクセスキーを再発行; shown when enabled; confirm 「アクセスキーを再発行すると、既存の全ブラウザのログインが解除されます。続行しますか？」; `POST /settings/remote-access/rotate`; show returned key. |
| `#remoteAccessRevokeAll` | 信頼端末をすべて解除; shown when enabled; confirm 「すべての信頼端末を解除します。続行しますか？」; `POST /settings/remote-access/revoke-all`. |
| `#remoteAccessDisable` | Dynamic `{mode name}を無効にする` (static first paint: Web公開を無効にする); shown when enabled; confirm `{mode name}を停止し、外部Webからのアクセスを無効にします。続行しますか？`; `POST /settings/remote-access/disable`. |
| Footer note | 「この端末を信頼する」を選んだブラウザだけが、以後キーなしで利用できます。ブラウザのCookieを削除した場合やログアウトした場合は再入力が必要です。 |

Remote-access polling and operation flow:
- `GET /settings/remote-access` on load and every 5 s. every mutation sets status 「処理しています…」, disables the triggering button, calls `POST` with `{}`, renders `data.status || data`, surfaces `data.error` as warning, then refreshes. request error text 「処理に失敗しました：{message}」 / 「状態を取得できません：{message}」.
- Rust must replicate copy and confirmation labels with its own dialog.

**接続 → デスクトップクライアント接続 / データ接続先**

Both blocks `.remote-client-server-settings` and `.remote-client-data-settings` are hidden until `GET /settings/legacy_connections_enabled` returns `"true"`; they refresh on `sparkle-legacy-connection-settings-changed` and localStorage `sparkle.legacyConnectionsEnabled` events (Rust: state events). Each block sits below 外部Webアクセス with margin-top 24 px, padding-top 20 px, border-top `--border`.

Desktop-client server block:
- heading 「デスクトップクライアント接続」. description 「別のSparkleデスクトップクライアントから、このPCのクリップ・メモ・タスク・プロジェクト・Ask AIを利用できるようにします。Web公開とは別のキーを使います。Serve方式ではクライアント専用のHTTPS 8444番を使用します。」. status `#remoteClientServerStatus` initial 「状態を確認しています…」; URL line 「クライアント接続URL: {url}」.
- key panel label 「今回のクライアント用アクセスキー」 + 「コピー」 + note 「キーは設定ファイルには保存されません。紛失した場合は再発行してください。」. buttons: `#remoteClientEnable` 「クライアント接続を有効にする」, `#remoteClientRetry` 「接続を再試行」 (hidden), `#remoteClientRotate` 「アクセスキーを再発行」 (hidden), `#remoteClientRevokeAll` 「接続をすべて解除」 (hidden), `#remoteClientDisable` 「クライアント接続を無効にする」 (hidden). visibility tracks `status.client_auth.enabled` and `status.client_route.active`: enable hidden when enabled; retry hidden unless enabled && !active; rotate/revoke/disable hidden unless enabled; URL hidden unless `client_route.public_url`; key panel shown only after enable/rotate returns `access_key`.
- server operation confirmations:
  - enable 「このPCのデータをデスクトップクライアントへ公開します。続行しますか？」 (`/settings/remote-access/client/enable`); retry no confirm (`…/client/retry`); rotate 「既存のデスクトップクライアント接続をすべて無効にして、キーを再発行します。続行しますか？」 (`…/client/rotate`);
  - revoke 「既存のデスクトップクライアント接続をすべて解除します。続行しますか？」 (`…/client/revoke-all`); disable 「デスクトップクライアントからの接続を停止します。続行しますか？」 (`…/client/disable`).
- progress text 「処理しています…」; errors shown with `data.error` or raw error message. Copy uses shared clipboard helper.

Data target block (`.remote-client-data-settings`):
- heading 「データ接続先」; description 「デフォルトはこのPCのローカルDBを使用します。オンにすると、このデスクトップクライアントの操作対象をサーバー側DBへ切り替えます。接続に失敗してもローカルDBへ自動切替しません。」. checkbox `#remoteDataEnabled` label 「サーバー側のデータを使用する」; config `#remoteDataConfig` shown only when checkbox checked. fields: 「サーバーURL」 `#remoteDataServerUrl` url placeholder `https://server.tailnet.ts.net`; 「クライアント用アクセスキー」 `#remoteDataAccessKey` password placeholder 「サーバー側で発行したキー」.
- buttons: `#remoteDataConnect` 「接続して適用」 (hidden when enabled), `#remoteDataTest` 「接続テスト」 (shown only when enabled), `#remoteDataDisconnect` 「ローカルDBに戻す」 (shown only when enabled). status `#remoteDataStatus` default 「ローカルDBを使用中」, enabled → `サーバーDBを使用中：{server_label || server_url}` (tone success). `GET /settings/remote-client` → `{enabled, server_url, server_label, server_version, expires_at, authenticated}`; checkbox mirrors `enabled`; URL filled when returned; unchecking while enabled and disconnect visible triggers disconnect immediately; checking only reveals config.
- Connect validates non-empty URL and key → 「サーバーURLとアクセスキーを入力してください。」; progress 「サーバーへ接続しています…」; `POST /settings/remote-client/connect {server_url, access_key}`; success clears key field, status 「接続しました。画面を再読み込みします…」, reload after 450 ms; failure message or 「接続できませんでした。」 and uncheck. Test: progress 「接続を確認しています…」; `POST /settings/remote-client/test {}`; success `接続中：{status.server || "Sparkle"}`; failure message or 「接続を確認できません。」. Disconnect confirm 「ローカルDBへ戻します。サーバー側のデータは削除されません。続行しますか？」 (cancel re-checks box); progress 「ローカルDBへ切り替えています…」; `POST /settings/remote-client/disconnect {}` then reload; failure message or 「切り替えに失敗しました。」.
- When remote data mode is active, every page shows a fixed bottom-right pill `.remote-data-mode-banner` (`role=status`): 「サーバーDB接続中：{server_label}」 (or 「サーバーDB接続中」), max-width 360 px, radius 999 px, 11 px text, pointer-events none, and `body.remote-data-mode`; background polling slows to 5 s. In Rust show an equivalent persistent status chip on all views.

**AI向けエクスポート** (`data-settings-category-panel="ai"`, `div.settings-ai-col`)

| Control | Exact text / behavior |
|---|---|
| `#aiExportEnabled` checkbox | Label 「AI向けエクスポートを有効にする」. Initial HTML checked+disabled until `GET /data/ai-export/status`. Default `true` (`ai_export_enabled`). Turning off opens confirm: message 「エクスポートした内容が全て削除されますが、続行しますか？\nデータ自体は保持されます。」, title 「AI向けエクスポートを無効にしますか？」, confirm label 無効にする. Save `PUT /settings/ai_export_enabled {value:"true"\|"false"}`; backend turning off deletes generated Markdown (only `EXPORT_FILENAMES` and temp files) and forces `ai_edit_enabled=false`. On save reload both status endpoints; on failure revert + status 「設定を保存できませんでした。」. |
| `#aiExportDesc` | Initial 「保存先のMarkdownをClaudeのFileSystemMCPやOpenCodeなどから読み込めます。」; after load `保存先: {path}` (or 「保存先を確認できません。」). Export directory `~/Documents/Sparkle/ai-export`. |
| `#aiExportStatus` | Initial 状態を確認中…; disabled → 「無効です。Markdownは自動生成されません。」; last_error → 「更新に失敗しました。次回保存時に再試行します。」; last_exported_at → `最終更新: {ts}`; else 「まだ生成されていません。」; load error 「状態を確認できません。」. |
| `#aiExportOpen` button | フォルダを開く. `POST /data/ai-export/open`; success updates export status; failure alert 「エクスポートフォルダを開けませんでした。`\n{message}`」. |
| `#aiEditEnabled` checkbox | Label 「AIによる編集を許可する」. Disabled whenever export is off and then forced unchecked; status 「エクスポートを有効にすると編集を許可できます。」. When allowed, change does `PUT /settings/ai_edit_enabled`; reload edit status; failure revert + 「設定を保存できませんでした。」. Backend default `false`. |
| `#aiEditStatus` | Initial 状態を確認中…; export off → 「エクスポートが無効のため、編集オフです。」; last_error → `反映に失敗しました: {last_error}`; last_apply_at → `最終反映: {ts}（clips.md反映 {applied} 件 / プロジェクトへのクリップ添付 {project_links_applied} 件 / 無効ID {project_links_skipped} 件 / 削除ブロック {skipped_deletes} / 新規ブロック {skipped_new} / 保護フィールド {skipped_protected}）`; else 「clips.md と projects.md の変更を監視しています。」. |
| Generated files | Fixed set: `README.md`, `index.md`, `all.md`, `clips.md`, `notes.md`, `tasks.md`, `projects.md`, `taxonomy.md` (debounced ~1 s after DB commits). Only clips.md partial fields and projects.md 関連クリップ may be applied back; deletions, ID changes, new blocks and unattach are refused. |

**プロジェクト専属AI** (`.settings-ai-provider-col`, `data-settings-category-panel="ai"`, initial `data-legacy-feature-enabled="false" hidden`)
- visible only when `GET /settings/project_assistant_enabled` is `"true"` (missing → false, cached in localStorage `sparkle.projectAssistantEnabled`) and category `ai` is selected. toggled from レガシー設定 (§2.2 advanced). See §4.

**高度な機能 → データ移行** (`data-settings-category-panel="advanced"`, `.settings-data-col`)

| Control | Exact text / behavior |
|---|---|
| `#dbExportBtn` | エクスポート. Opens settings operation lock (below), asks native folder via backend `POST /data/export-backup {browser_settings}`; returns `{ok, filename, path, message}` or `{ok:false, cancelled:true}`. Lock messages: 保存先を選択しています… → バックアップを保存しました。{filename} or 保存先の選択をキャンセルしました。; failure エクスポートに失敗しました。{message \|\| もう一度お試しください。}. Archive name `Sparkle-backup-YYYYMMDD-HHMMSS.zip` (suffix `-2`, `-3` if exists); content `clips.db` snapshot, `settings.json` `{browser:{…}}`, `uploads/` tree. |
| `#dbImportBtn` + hidden `#dbImportFile` (accept `.zip,application/zip,application/x-zip-compressed`) | インポート. File pick triggers confirm: message 「このZIPのclips.dbを既存データへ結合し、uploadsと設定・プロフィール情報を復元します。」, title 「バックアップをインポートしますか？」, confirm インポートする. Then lock 「バックアップをインポートしています…」 and `POST /data/import-backup` multipart `file`. On success apply `settings.browser` to localStorage, notice 「バックアップをインポートしました。画面を更新します…」 then reload. Failure notice インポートに失敗しました。{message \|\| もう一度お試しください。}. Backend merges DB rows with FK remapping; imported `settings` rows overwrite existing keys, profile picks remapped, `uploads` copied over; rejects bad ZIP/path traversal/symlinks; limits 2 GiB upload and 4 GiB unpacked. Response `{ok, message, merged, settings}`. Source ZIP must contain `clips.db`; `settings.json` and `uploads/` optional. |
| Description | 保存データをZIPでエクスポート出来ます。 |

Operation lock dialog `#settingsOperationLock.modal.settings-operation-lock`:
- `z-index:500`, backdrop blur 8 px, bg mix of bg and black, cursor wait, user-select none, `aria-hidden` toggled. centered card 460 px, radius 18 px, padding 26px 28px 24px, `role=alertdialog aria-modal=true`, focusable. spinner + title 「バックアップを処理しています」, description 「完了するまでアプリを閉じたり、ページを移動したりしないでください。」, status line `#settingsOperationLockMessage` (default 処理を実行しています…).
- while active `.layout` inert, all keyboard/pointer input trapped except inside dialog, `beforeunload` warns, body overflow hidden; focus returns to trigger on close. `waitForSettingsOperationNotice(message,duration)` updates text before finishing.

**高度な機能 → セットアップ**

| Control | Exact text / behavior |
|---|---|
| `#setupTutorialBtn` | セットアップガイドを開く. Section 「セットアップ」 desc 「PC・Tailscale・Androidの接続手順を確認できます。」. Navigates `/Tutorial?source=settings`. |

**高度な機能 → レガシー設定** (`details.settings-legacy-col`, collapsed by default)

`summary` 「レガシー設定」 + 22 px circular +/− indicator; border-top before it; padding-top 10 px for content.

| Control | Label / description | Storage & behavior |
|---|---|---|
| `#legacySortEnabled` | ホーム画面の並び替えボタンを表示 / 有効にすると、ホーム画面に並び替えメニューを表示します。 | localStorage `sparkle.legacySortEnabled` (`"true"` only), default false; no server call. Dispatches `sparkle-legacy-settings-changed`. |
| `#legacyConnectionsEnabled` | デスクトップクライアント接続とデータ接続先を有効にする / 有効にすると「デスクトップクライアント接続」と「データ接続先」の設定が表示されます。初期状態ではどちらも無効で、ローカルDBを使用します。 | `GET/PUT /settings/legacy_connections_enabled` (`"true"`/`"false"`; missing GET → false). Status `#legacyConnectionsStatus`: 設定を確認中… → 接続機能は有効です。/ 接続機能は無効です.; on save 設定を保存しています… then 接続機能を有効にしました。/ 接続機能を無効にしました.; failure reverts and 「設定を保存できませんでした。接続を確認してください。」. Controls visibility of the two blocks in 接続 and refreshes them. Mirror localStorage `sparkle.legacyConnectionsEnabled`. Default **false**. |
| `#legacyProjectAssistantEnabled` | プロジェクト専属AIを有効にする / 有効にすると、AI設定の「プロジェクト専属AI」とプロジェクト画面の「Ask AI」ボタンが表示されます。 | `GET/PUT /settings/project_assistant_enabled`; status `#legacyProjectAssistantStatus`: 設定を確認中… → プロジェクト専属AIは有効です。/ プロジェクト専属AIは無効です。; save states mirror connections (プロジェクト専属AIを有効にしました。 / 無効にしました。 / failure 「設定を保存できませんでした。接続を確認してください。」). Dispatches `sparkle-project-assistant-enabled-changed`. Mirror localStorage `sparkle.projectAssistantEnabled`. Default **false**. |
| Remote MCP block | Heading 「Remote MCP」; description 「このアプリではRemote MCP機能を無効化しています。」; `#remoteMcpStatus` 「Remote MCPはこのアプリでは無効化されています。」 | No controls. Backend exposes remote-MCP endpoints but every one rejects with this message; keep disabled in Rust. |

**Rust port legacy gate for external web access (new requirement):**
- add to レガシー設定 a checkbox, e.g. 「外部Webアクセスを有効にする」 (default off), gating the 外部Webアクセス section in 接続. desktop-client server/data-target blocks require both their existing legacy-connections flag and this gate. on first Rust launch after upgrade ignore/reset old `remote-auth.json` `enabled`, `access_key_hash`, `sessions`, `remote_mode`; ignore `client-auth.json` enabled state and client sessions; do not start the gateway, Serve/Funnel routes or the client server.
- when the gate is off, hide the 接続 category or show only 「外部Webアクセスは無効です。高度な機能のレガシー設定から有効にできます。」. once the gate is on, pressing 「Funnel Webを有効にする」/「Serve Web（Android）を有効にする」 generates a fresh access key; no legacy key is reused.

**一般 → 設定をすべてデフォルトに戻す** (`#settingsReset.modal-btn.ghost` in `.settings-page-actions`, border-top, margin-top 24 px)

Confirm:
- message 「設定をすべてデフォルトに戻しますか？\n保存したクリップ、検索履歴は保持されます。」, title 「設定をリセットしますか？」, confirm リセットする. resets only:
  - localStorage `autoCreateNoteOnProject="false"`, remove `hideAutoCheatsheet`, `sparkle.legacySortEnabled="false"`; server `auto_create_note_on_project=false`; `project_assistant_enabled=false`;
  - `legacy_connections_enabled=false`; `ai_export_enabled=true` then `ai_edit_enabled=false`; `task_auto_delete="1w"` + cleanup;
  - `file_save_method="reference"`.
- does **not** reset appearance theme/wallpaper, profile, AI provider keys/models, plugins, update state, remote access/web keys, or remote-client data target. no success toast; rely on updated states/status lines. UI checkboxes are updated immediately.
### 2.3 Update state rendering (`GET /update/status`)
Fields: `enabled`, `current`, `latest`, `stage` (`idle|checking|available|latest|error|downloading|verifying|ready|installing`), `progress` (0–1), `error`.

| Condition | `#updateStatus` text | Apply button |
|---|---|---|
| `!enabled` | ソース版では自動更新は利用できません。 | hidden |
| `stage==="available"` | `v{latest} が利用できます。` | visible |
| `stage==="latest"` or default idle | 最新版です。 | hidden |
| `stage==="error"` | エラー (+ `#updateError` = `state.error \|\| 更新を確認できませんでした。`) | hidden |
| `stage==="checking"` | 更新を確認しています… | hidden |
| `stage==="downloading"` | `ダウンロード中… {round(progress*100)}%` (0 when progress missing/≤0) | hidden |
| `stage==="verifying"` | SHA-256 を検証しています… | hidden |
| `stage==="ready"` | ダウンロード完了。更新して再起動できます。 | visible |
| `stage==="installing"` | 更新を適用しています…（アプリは自動的に再起動します） | disabled |

Loading status network failure → 「更新を確認できませんでした。」.
### 2.4 Settings keys, API and defaults
Settings live in SQLite `settings(key, value)`:
- `GET /settings/{key}` returns `{value:"…"}` when present or in `SETTING_DEFAULTS`, else 404. `PUT /settings/{key}` upserts any key with `{value}`; special validation only for listed keys. legacy key `auto_create_note_on_task` is explicitly rejected with 404.
- `SettingsPage` should keep unknown keys pass-through for forward compatibility; explicit defaults are recommended for the gates below.

| Key | Default | Storage / notes |
|---|---|---|
| `file_save_method` | `reference` | values `copy` / `reference` |
| `task_auto_delete` | `1w` | `3d` / `1w` / `1m` / `never` |
| `ai_export_enabled` | `true` | `true` / `false`; false clears export files and forces `ai_edit_enabled=false` |
| `ai_edit_enabled` | `false` | effective gate is export && edit |
| `auto_create_note_on_project` | absent in backend defaults → effective false (migrated from localStorage) | Rust: default `false`, accept only true/false (422 otherwise) |
| `project_assistant_enabled` | absent → false | true/false; legacy gate |
| `legacy_connections_enabled` | absent → false | true/false; legacy gate |
| `titlebar_mode` | `custom` | in SETTING_DEFAULTS but UI removes local value; keep inert |
| `ai_active_provider` | `""` | provider id or empty |
| `ai_model_deepseek` / `ai_model_gemini` / `ai_model_openai` / `ai_model_ollama` | `deepseek-v4-flash` / `gemini-3.6-flash` / `gpt-5.4` / `llama3.2` | trimmed, max 160 |
| `ai_base_url_ollama` | `""` (effective default `http://127.0.0.1:11434`) | http/https URL only; configuring requires non-empty base URL |
| `profile_username` | `"ユーザー"` | trimmed, max 15 chars (schema) |
| `stats_total_saved` | seeded from clips count on first `/profile` | integer string; increment on clip save |
| `profile_first_used_at` | earliest created_at among clips/tasks/notes/projects, or setup marker time, or now | stored `YYYY-MM-DD HH:MM:SS`, API exposes date only |
| `migration_builtin_chatgpt_provider_removed_v1` (etc.) | internal markers | retired chatgpt provider cleanup; not UI |

Related endpoints:
- `GET/PUT /settings/{key}`, `POST /maintenance/cleanup`. `GET /update/status`, `POST /update/check`, `POST /update/download`, `POST /update/apply`. `POST /data/export-backup`, `POST /data/import-backup`; legacy `GET /data/export` (SQLite snapshot) and `POST /data/import` (512 MB file merge).
- `GET /data/ai-export/status` → `{enabled, path, files:[…], last_exported_at, snapshot_id, last_error}`; `POST /data/ai-export` (export now); `GET /data/ai-export/files`; `GET /data/ai-export/files/{filename}`; `POST /data/ai-export/open`. `GET /data/ai-edit/status` → `{enabled, last_apply_at, applied, skipped_deletes, skipped_new, skipped_protected, project_links_applied, project_links_skipped, last_error}`. `GET /settings/remote-access*`, `GET /settings/remote-client*` (see §3).
## 3. Remote access status contract and state machine
`GET /settings/remote-access` returns:
- `mode` (`"tailscale"` when web access disabled, else `web_mode`); `web_mode` (`funnel|serve`); `auth{enabled, session_count, trusted_devices?, …}`;
- `client_auth{…}`; `client_route{available, active, target, public_url}`; `web_route{available, active, target, public_url, error?}`;
- legacy aliases `android` / `funnel` / `serve` of the web route; `mcp_route`, `mcp_auth` (forced `{enabled:false, session_count:0, trusted_devices:[]}`), `mcp_available:false`, `mcp_url:null`; `remote_server` bool, `last_error`.

Route targets and ports:
- Funnel web route: target `"remote"`, HTTPS 443. Serve web route (Android): target `"main"`, HTTPS 8443. Desktop-client server under Serve: HTTPS 8444; under Funnel shares remote gateway on 443.
- MCP: 443, intentionally disabled in this app.

Auth store files (app data directory):
- `remote-auth.json`, `client-auth.json`, `mcp-auth.json`: `{version, remote_mode, enabled, access_key_hash, access_key_created_at, sessions}`; access keys are `secrets.token_urlsafe(24)`, shown once, stored only as SHA-256; sessions keyed by token hash; trust-device sessions last 365 days, normal browser sessions 12 hours; key rotation invalidates all. `remote-client.json` (client mode): `{enabled, server_url, server_label, server_version, expires_at}` plus token in Windows Credential Manager (service `Sparkle Remote Client`, user `desktop-client-session`). Gateway client routes: `/remote/login`, `/remote/logout`, `/remote/session`, `/remote-client/login`, `/remote-client/logout`, `/remote-client/status`; client login uses device label 「Sparkleデスクトップ」 and trust_device=true.

Web-access status rendering when enabled:
- active → `{name}は有効です。{scope}信頼端末{count}台` (tone success), where name is `Funnel Web` or `Serve Web（Android）`; funnel scope 「アクセスキーを知っている端末からアクセスできます。」; serve scope 「Tailscale接続端末からアクセスできます。」. `last_error || route.error` → 「設定は保存されていますが、{name}に接続できません：{error}」 (warning). `!route.available` → 「設定は保存されています。Tailscaleの状態を確認できるまで待っています。」 (warning).
- else → 「{name}を起動しています…」 (warning). URL visible only if `public_url`; key input cleared when disabled. disabled → 「通常モード：Tailscale経由の接続を使用しています。{name}を使う場合は方式を選んで有効にしてください。」; URL/key panel hidden.
- operation response `{ok, access_key?, status, error?}`.

Client-server status rendering:
- disabled → 「無効（クライアントはこのPCのデータへ接続できません）」. enabled + active → `有効（接続中のクライアント {n}台）` (success). enabled + not active → 「有効ですが、接続入口が停止しています。再試行してください。」 (warning).
- status fetch failure → 「状態を取得できません：{message}」.

Rust invariants:
- remote access starts disabled regardless of old files; no Tailscale CLI calls, gateway bind or listening socket until re-enabled from レガシー設定. never persist or re-display old access keys; only freshly generated key shown once in the key panel.
## 4. AI providers and action permissions
Legacy gate: everything below is hidden until `project_assistant_enabled` is true (see §2.2).
- API keys live in Windows Credential Manager under service `Sparkle.ProjectAssistant`, account = provider id. Keys are never written to SQLite, backups, AI exports, logs or UI; never rendered back. Non-secret provider fields live in `settings`.

| Provider id | Label | Default model | Credentials / endpoint |
|---|---|---|---|
| `deepseek` | DeepSeek | `deepseek-v4-flash` | API key required |
| `gemini` | Gemini | `gemini-3.6-flash` | API key required |
| `openai` | OpenAI | `gpt-5.4` | API key required |
| `ollama` | Ollama | `llama3.2` | No key required; Base URL required (placeholder `http://サーバーPC:11434`; default `http://127.0.0.1:11434`); optional API key（任意） placeholder 「認証が必要な場合のみ」; uses OpenAI-compatible `/v1/chat/completions` |

Section layout:
- heading 「プロジェクト専属AI」. description 1 「プロジェクトのクリップ・メモ・タスクを参照して、プロジェクト内の質問に回答します。参照範囲は専属AI画面で「プロジェクト内」または「全て」から選べます。」. description 2 「APIキーはWindows資格情報マネージャーに保存し、データベース・バックアップ・AI向けエクスポートには含めません。」.
- `.ai-active-provider-row`: label 「使用するAIプロバイダー」, `#aiActiveProvider`, status `#aiActiveProviderStatus`; static initial option 「APIキーを保存してください」. after load: placeholder option value `""` text 「設定済みのプロバイダーを選択」 (or 「資格情報マネージャーを利用できません」 when unavailable); one option per provider `${label}（設定済み|未設定）` (disabled if unconfigured); active status `${label}を使用します。`, else 「APIキーを保存すると選択できます。」; unconfigured placeholder status 「APIキーを保存すると選択できます。」; unavailable status uses `availability_message` or 「状態を確認できません。」; initial static status 状態を確認中…; select disabled when unavailable. card status badge `#aiProviderStatus-{id}`: 未設定 / 設定済み / 使用中.

Provider cards:
- `.ai-provider-grid`: 3 columns, gap 12 px, margin-top 16 px; 1 column ≤900 px. `.ai-provider-card`: 14 px padding, radius 14 px, 1 px border, bg surface; header title 14 px + status badge. non-Ollama controls: 「APIキー」 `#aiProviderKey-{id}` password placeholder 「入力すると更新」 (autocomplete new-password); 「モデル名」 `#aiProviderModel-{id}` text.
- Ollama control order: 「Base URL」 `#aiProviderBaseUrl-ollama` url placeholder `http://サーバーPC:11434`; 「APIキー（任意）」 `#aiProviderKey-ollama` placeholder 「認証が必要な場合のみ」; 「モデル名」 `#aiProviderModel-ollama` placeholder `llama3.2`; help 「OllamaのOpenAI互換API（/v1/chat/completions）を利用します。サーバーPCのファイアウォール設定も確認してください。」. buttons: `[data-ai-save="<id>"]` primary 「保存」; `[data-ai-delete="<id>"]` ghost 「キーを削除」 (Ollama 「設定を削除」); message `#aiProviderMessage-{id}`.

Save flow (`PUT /ai/providers/{id}` body `{api_key?, model, base_url?}`):
- Ollama without Base URL → 「OllamaのBase URLを入力してください。」 + focus. other provider unconfigured and empty key → 「APIキーを入力してください。」 + focus. while saving disable all buttons/inputs in card, message 「保存しています…」.
- success: clear key input, rerender, message 「保存しました。APIキーは表示されません。」; Ollama/non-Ollama both call project-assistant refresh. failure: message = server detail or 「保存できませんでした。」.

Delete flow:
- confirm `{name}の設定を削除を実行します。続けますか？` (using provider label; button text differs for Ollama but dialogue action string is 「設定を削除」). `DELETE /ai/providers/{id}`; progress 「削除しています…」; success message 「APIキーを削除しました。」; failure text or 「削除できませんでした。」; refresh project assistant. backend: configuring an unconfigured provider while active setting empty/invalid auto-selects it; deleting the active provider picks the first remaining configured provider; unconfigured active is null.
- changing active provider: `PUT /ai/settings {active_provider}`; select disabled, status 「切り替えています…」; success rerender; failure restore + error text. API shape: `{available, availability_message, active_provider, providers:[{id, label, configured, active, model, default_model, base_url}]}`. backend validation: API key no control chars; model max 160; base URL max 500 and must be http/https for Ollama; base URL on non-Ollama is 422 「Base URLは指定できるのはOllamaだけです。」.

Action permissions block `.ai-action-permissions` (visible only when project-assistant legacy enabled):
- heading 「AIによる変更操作の許可」; description 「「常に許可」はアプリ全体でその操作に適用されます。ここからいつでも解除できます。」. `#aiActionPermissions` initial 「状態を確認中…」; fetch `GET /ai/action-permissions` → `{permissions:[{operation, label, always_allowed}]}` ordered `attach_clip`, `create_note`, `edit_note`; labels 「クリップ添付」「メモ作成」「メモ編集」. row: label + status 「常に許可」 or 「実行時に確認」; if always allowed ghost button 「常に許可を解除」 (`DELETE /ai/action-permissions/{operation}`) refreshes list.
- empty list message 「許可状態を取得できませんでした。」; load failure 「許可状態を確認できません。」; delete failure text error or 「許可を解除できませんでした。」. related assistant endpoints used by project UI: `POST /projects/{id}/assistant`, `/assistant/stream` (SSE), `GET/DELETE /assistant/history`, `DELETE /assistant/history/{message_id}`, `POST /assistant/history/{message_id}/edit`, `POST /assistant/actions` (revalidates permission server-side).
## 5. Profile page (`/Profile`, title `Sparkle — プロフィール`)
Loading: `body.profile-page.profile-loading` removes loading state only after `GET /profile` resolves; until then hide share button, head, stats, picks via `visibility:hidden` (picks reserved min-height 168 px).
Card: `.settings-page-card.profile-card`, width `min(1120px, 100%)`, max 100%, padding 24px 28px 28px, gap 24 px, radius 16 px, bg surface-raised, border, page bottom padding 24 px. `html.profile-document`, `body.profile-page` hide scrollbars.
### 5.1 Structure top→bottom
1. Share button `#profileShare` absolute top 18 px / right 18 px, 36×36, radius 10 px, 1 px border, bg surface-raised, hover surface-hover; icon `icons/share.svg` 18×18; title/aria 「共有画像をコピー」.
2. `.profile-head` flex row, gap 20 px, wrap:
   - avatar button `#profileIconBtn` (96×96 circle `img#profileIcon` src `/icon.png` default, 2 px solid border-strong, cover); hover/focus shows overlay `rgba(0,0,0,0.45)` with 30×30 camera icon `icons/cam.svg`;
   - clicking opens hidden `input#profileIconFile` accept `image/*`;
   - copy column: `button#profileNameBtn` 26 px/700 text (default 「ユーザー」, truncates to 15 chars + `…`, dashed underline on hover); hidden `input#profileNameInput` (maxlength 15, 18 px/600, radius 8 px, padding 6px 10px, border-strong); hint `#profileFirstUsed` 「初回利用日: —」 → `初回利用日: {first_used_at || "—"}` in 12 px muted.
3. Stats `.profile-stats-row`: 3-column grid, gap 12 px (1 column ≤900 px).
   - `.profile-stat`: padding 18 px, radius 16 px, 1 px border, bg surface-raised, flex column gap 6 px; value 28 px/700 line-height 1.1, label 12 px/600 muted.
   - `#profileTotalSaved` 「0」 + label 「累計保存クリップ」.
   - `#profileWeekSaved` 「0」 + label 「一週間の保存クリップ」.
   - `#profileDays` `{n}日` + label 「登録からの日数」.
4. Picks header `.profile-picks-head` flex gap 12 px: h2 「おすすめのクリップ」 16 px/700; count `#profilePicksLimit` `{n} / 3` 12 px/600 muted; button `#profilePickAdd` margin-left auto ghost 「＋ クリップを追加」.
   - grid `#profilePicks`: 3 columns, gap 12 px.
   - empty `#profilePicksEmpty` hidden when picks exist: 「おすすめはまだありません。「クリップを追加」から登録しましょう。」.
5. Pick card `.profile-pick`: padding 10 px, radius 14 px, 1 px border, bg surface-raised, flex column gap 8 px.
   - thumbnail `.profile-pick-thumb` width 100%, aspect-ratio 16/9, cover, radius 8 px, bg surface-active, placeholder centered 🔗.
   - title 13 px/600 ellipsis (fallback `clip.title || clip.url || "(無題)"`), URL 11 px muted ellipsis.
   - remove button `.profile-pick-remove` absolute top/right 16 px, 24×24 circle, bg `rgba(0,0,0,0.55)`, white ×, hover `rgba(219,122,92,0.9)`, title 「おすすめから外す」.
   - remove → `DELETE /profile/picks/{clip_id}`; success 「おすすめから外しました」; failure 「削除に失敗しました。{message}」.
   - thumbnails: same-origin/relative/data URL used directly; remote URL via `/thumbnail-proxy?url=…`.
6. Status `#profileShareStatus` min-height 18 px, 12 px muted; `.ok` #3fb47f, `.err` #db7a5c; every status auto-clears after 2000 ms.
### 5.2 Behaviors and API
Icon update:
- client reads file as data URL, scales to max 256 px longest side on canvas, exports `image/png`. `POST /profile/icon {data_url}`; server validates data URL/base64, PIL thumbnails 256×256 RGBA PNG (or stores raw if PIL fails), writes `uploads/profile/icon.png` atomically, returns profile. success 「アイコンを更新しました」; bad image 「画像を読み込めませんでした。別の画像を試してください。」; failure 「アイコンの保存に失敗しました。{message}」.

Name edit:
- click name → input visible/focused/selected; Enter or blur saves; Escape cancels; trim + slice 15; empty/unchanged cancels. `PUT /profile/name {name}`; success 「ユーザー名を更新しました」; failure 「ユーザー名の保存に失敗しました。{message}」. server rejects empty (422 「ユーザー名を入力してください。」); max 15 enforced by schema; default username stored only after first edit; icon URL returned as absolute `…/uploads/profile/icon.png` when file exists else null.

Profile GET / polling:
- `GET /profile` seeds `stats_total_saved` from clip count if absent; computes week count (`created_at` within 7 days UTC); ensures `profile_first_used_at`; returns `{username, icon_url, total_saved, first_used_at:YYYY-MM-DD|null, days_since_first, saved_last_7_days, picks:[ClipOut]}`. `POST /profile/stats/reset` exists (resets total to 0) but has no UI control; include only for parity if needed. poll `GET /profile` every 5 s while document visible (skip hidden); update stats text only when counts changed; render picks only when pick count changed and modal closed, not naming, not sharing; sidebar link updates via shared profile loader.

Pick modal `#pickModal.modal` → `.modal-box.wide`:
- h2 「おすすめに追加するクリップ」; `#pickSearch` text placeholder 「クリップを検索…」; `#pickList` max-height 320 px. items exclude already-picked clips; search is case-insensitive substring over title, url, comment and joined tag names. row `.clip-pick-item`: thumbnail 56×36 radius 6 px placeholder 🔗; title 13 px/600 + URL 11 px muted ellipsis; pill `.clip-pick-add` 「追加」 accent text on accent-soft, radius 999 px.
- whole row `role=button tabindex=0`; click/Enter/Space adds `POST /profile/picks {clip_id}` (201; server max 3 → 400 「おすすめのクリップは3つまで登録できます。」; missing clip 404 「Clip not found」). adding rerenders; when count reaches 3 closes modal; success status 「おすすめに追加しました」; error shown on share status line. empty filtered list `#pickEmpty` 「該当するクリップがありません」; `/clips` load failure clears list and sets pickEmpty text 「クリップ一覧を取得できませんでした。」.
- close via `#pickClose` 「閉じる」, backdrop click, or Escape in search; open resets search and focuses it.

Share image (canvas 800×480 PNG rendered locally, no server asset generation):
- while busy disable button, status 「画像を生成しています…」; failure 「共有画像の生成に失敗しました。{message}」. background vertical gradient `#1c2033` → `#262b45`; label 「SPARKLE」 at (40,44), 600 18px `rgba(255,255,255,0.55)`. avatar circle 88 px at (40,84) from `profile.icon_url || /icon.png`, fallback fill `#4f46e5`; username 700 32px white at (152,138), truncated 18 chars.
- stats labels 500 15px `rgba(255,255,255,0.6)` at x=40+250·i, y=256; values 700 24px white 30 px below: `{total_saved}件`, `{saved_last_7_days}件`, `{days_since_first}日`; labels 累計保存クリップ / 一週間の保存クリップ / 登録からの日数. heading 「おすすめのクリップ」 700 20px `rgba(255,255,255,0.85)` at (40,338). three cards 228×150, gap 16, start x=40,y=356, radius 14, bg `rgba(255,255,255,0.08)`; thumbnail area top 92 px (padded 8 px; fallback fills `#4f46e5`, `#0e9488`, `#c2410c` with centered 🔗 34 px); title 600 15px white at (x+12,y+118) truncated 24 chars; URL 500 12px `rgba(255,255,255,0.6)` at (x+12,y+138) truncated 34 chars.
- cross-origin images loaded through `/thumbnail-proxy?url=…` with `crossOrigin=anonymous`. copy: `POST /clipboard/image {data_url}` (base64 PNG ≤8 MB, Windows DIB clipboard); fallback `navigator.clipboard.write(ClipboardItem image/png)`. success 「共有画像をクリップボードにコピーしました」.
- copy failure → open `#shareModal` (title 「共有画像」, preview `#sharePreview` in centered max-height 60vh scroll wrap, text 「クリップボードにコピーできなかったため、画像を表示しています。右クリックから保存できます。」, button 「閉じる」), status 「画像を表示しました。右クリックから保存できます。」; modal closes via button or backdrop.
## 6. Plugin manager panel (`/Settings` → プラグイン)
`#pluginSettingsPanel.settings-page-card[data-settings-category-panel="plugins"]` (hidden otherwise).
- h2 sr-only 「プラグイン設定」; content `.plugin-settings-content` (`.plugin-settings-col`, width 100%). h3 「プラグイン」; description 「プラグインはSparkle本体とは別に保存されます。API非対応のプラグインは無効状態で保持されます。」.
### 6.1 Authoring skill card `#pluginSkillCard.plugin-manager-card`
- h4 「AI向けプラグイン作成スキル」; description 「OpenCode・Codex・Claude Codeで、Sparkle用プラグインを作成する手順を導入します。」. button `#pluginSkillInstall.modal-btn.ghost`; status `#pluginSkillStatus.ai-export-status`; list `#pluginSkillAgents.plugin-agent-status-list` (flex wrap, gap 8×16 px, 13 px muted items `${agent}: ${statusLabel}`). `GET /plugins/authoring-skill/status` → `{results:[{agent,status}]}`; required agents exactly 「OpenCode」「Codex」「Claude Code」.
- status labels: `missing` 未導入, `outdated` 更新が必要, `unknown` 未確認, `installed` 導入済み, `updated` 更新済み, `conflict` 同名スキルがあるため変更していません, `failed` 導入できませんでした, other 状態不明. button text: any outdated & any missing → 「作成スキルを更新して未導入のAIにも導入」; any outdated → 「作成スキルを更新」; any missing → 「作成スキルをAIへ導入」; else 「作成スキルを3つのAIへ導入」. card hidden when all three installed.
- status-check failure: card visible, button 「作成スキルを3つのAIへ導入」, empty list, status 「各AIの導入状況を確認できません。導入ボタンは表示しています。」. click: disable button, status 「3つのAI向けスキルを導入しています…」, `POST /plugins/install-authoring-skill` → `{skill, results:[{agent,status}]}`; render rows; if any failed/conflict → 「一部のAIに導入できませんでした。」 else 「作成スキルを導入しました。必要に応じて各AIを再起動してください。」; refresh status. Rust: reuse for a bundled Rust-plugin authoring skill (SKILL.md) or hide the card if none is shipped; keep layout and status vocabulary if offered.
### 6.2 Import card `.plugin-manager-card`
- h4 「プラグインをインポート」; description 「ZIPのルートにmanifest.jsonがある形式に対応しています。インポートしたプラグインは無効状態で追加されます。」. label-as-button `#pluginZipLabel.plugin-file-label` (min-height 40 px, padding 8×14 px, radius 10 px, bg surface-active, border; Enter/Space opens picker) 「ZIPファイルを選択」; visually hidden `input#pluginZipInput` accept `.zip,application/zip`; filename `#pluginZipFileName.plugin-file-name` initial 「ファイルが選択されていません」; status `#pluginImportStatus`. on choose: show filename; >20 MB → 「ZIPファイルは20MB以下にしてください。」, clear input+filename; else status 「ZIPを検査してインポートしています…」, multipart `POST /plugins/import` field `file`; success `{plugin.name|id}を無効状態で追加しました。` + refresh; failure error text; always clear input/filename to 「ファイルが選択されていません」.
- backend limits: 20 MB archive, 40 MB unpacked, 12 MB per file, 256 files, 128 KB manifest, 2 MB panel, 2 MB storage; non-`.zip` → 422 「ZIPファイルを選択してください。」; oversized → 413 「ZIPファイルは20MB以下にしてください。」. Rust: validate new Rust plugin package atomically, keep disabled-on-import, keep filename label / status copy; update format descriptions as needed.
### 6.3 Plugin list and cards
- `#pluginList.plugin-list` (grid, gap 12 px, margin-block 16 px) + `#pluginEmpty` 「プラグインはまだありません。作成したZIPをインポートできます。」 (hidden when list non-empty). `GET /plugins` → `{api_version, plugins:[entry]}`. card `.plugin-card`: padding 16 px, radius 12 px, 1 px border, bg surface-raised, grid gap 12 px.
- header `.plugin-card-title` 15 px/700 `name || id`; `.plugin-card-meta` 13 px muted `${typeLabel} · v${version || "不明"} · ${status}`; type label `theme` テーマ, `feature` 機能, else プラグイン. `plugin.description` if present. permissions line `.plugin-card-permissions`: 「許可中の権限: {mapped labels joined by 、 or なし}」, text color.
- optional capabilities `.plugin-card-capabilities` (boxed, bg surface, border, radius 8 px, padding 8×10 px): prefix 「UI寄与: 」 + items joined by ・: sidebar.label → 「サイドバーに「{label}」を追加」; project_action.label → 「プロジェクト画面に「{label}」を追加」; ui.hide non-empty → 「指定したUIを非表示」; ui.order non-empty → 「UIを並び替え」; ui.styles non-empty → 「指定UIのスタイルを変更」. incompatible/error cards show `.plugin-card-error` accent text. status text: error → 読み込みエラー; !compatible → このSparkleでは未対応 (Rust legacy HTML plugins); else enabled → 有効 / 無効.
- card aria-label `${name}、${status}`.
### 6.4 Card actions
`.plugin-actions` flex wrap, gap 8 px; buttons min-height 38 px.
- toggle label `.plugin-toggle`: hidden checkbox `role=switch` + 42×24 track (radius 999 px, border-strong, bg surface-active; checked border/bg accent, knob 16 px translates 18 px, checked knob bg surface) + `.plugin-toggle-label` 有効/無効 13 px muted. checkbox disabled when `plugin.error || !plugin.compatible`; aria-label `${name}を${enabled ? "無効" : "有効"}にする`. change: if enabling and plugin requires `ui.customize` but lacks grant → permission prompt first; then `POST /plugins/{id}/enabled {enabled}`; refresh theme/list/UI; error restores checkbox and shows message in `#pluginImportStatus`.
- feature-only button 「開く」 ghost, disabled unless enabled; opens panel. 「ZIPでエクスポート」 ghost: `GET /plugins/{id}/export` blob download `${id}.zip`; failure 「ZIPを作成できませんでした。」. 「権限を削除」 ghost, disabled when no granted permissions: `DELETE /plugins/{id}/permissions`; closes open panel; message 「{name}の権限をすべて削除しました。必要になった権限は再度許可できます。」.
- 「削除」 ghost always: confirm 「「{name}」を削除しますか？\n\nOKを選ぶとプラグイン本体・権限・専用データを削除します。プラグインがSparkleのクリップやプロジェクトに加えた変更はそのまま残ります。」; cancel aborts; `DELETE /plugins/{id}?delete_data=true`; close panel; success 「プラグインと専用データを削除しました。」; refresh. Errors go to `#pluginImportStatus`.
### 6.5 Permission labels and prompt
| Permission | Label | Permission | Label |
|---|---|---|---|
| `storage` | プラグイン専用ストレージ | `notifications` | Sparkle内通知 |
| `ui.customize` | SparkleのUI変更 | `clips.read` | クリップの読み取り |
| `clips.write` | クリップの作成・編集 | `clips.delete` | クリップの削除 |
| `projects.read` | プロジェクトの読み取り | `projects.write` | プロジェクトの作成・編集 |
| `projects.delete` | プロジェクトの削除 | `notes.read` | メモの読み取り |
| `notes.write` | メモの作成・編集 | `notes.delete` | メモの削除 |
| `tasks.read` | タスクの読み取り | `tasks.write` | タスクの作成・編集 |
| `tasks.delete` | タスクの削除 | `ai.request` | 設定済みAIの利用 |
| `network.request` | 外部ネットワークアクセス | `auth.oauth` | 外部アカウント認証 |

Permission prompt (host-rendered modal dialog, queued sequentially):
- title 「{plugin.name || plugin.id}が権限を要求しています」. description `${permissionTitle}：${permissionDetail}` from `permissionText` in `frontend/plugin-ui.js` (each permission has a title + explanatory detail; e.g. storage explains plugin-only storage, clips.read excludes file contents/local paths, network.request only public HTTPS and no localhost/private networks, auth.oauth says PKCE/callback validation and credential manager, tokens never handed to plugin). persistence note 「許可はこのPCに保存されます。各プラグインの「権限を削除」から、いつでもすべて取り消せます。」.
- status line for errors; buttons ghost 「今回は許可しない」 and primary 「許可する」; Escape/cancel/backdrop → deny. allow → `PUT /plugins/{id}/permissions/{permission} {granted:true}`, update granted list, refresh; error shows in status and re-enables buttons. authorization decisions: API v3+ plugins start with zero grants; permission-required API failures carry detail `{permission_required: "<perm>"}` so UI can prompt and retry.
### 6.6 Panel display, themes and contributions
- manifest `panel_display` defaults to `"dialog"`; allowed `"dialog"` or `"page"`. `dialog`: host modal dialog (`dialog.plugin-panel-dialog`), header with plugin title + ghost 「閉じる」, iframe sandboxed with `allow-scripts` (for plugin id `ai-chat` adds `allow-popups allow-popups-to-escape-sandbox`), panel CSP default-src none / connect-src none / frame-ancestors self / img self+data / style unsafe-inline; `GET /plugins/{id}/panel` serves HTML. `page`: navigate to standalone `/Plugin/{plugin_id}` (`plugin-page.html`, route checks migration/setup gates); panel iframe fills the shell; sidebar contribution item marked active; back returns to previous view; page panel context is passed through pending-page-context session key.
- context/theme messages are posted into the iframe (`sparkle-plugin-context`, theme tokens); `plugin-ui.js` also handles `sparkle-plugin-open-link`, namespaced sessionStorage bridge (`sparkle.plugin-session.<pluginId>.<key>`), and `data-open-settings-category`. theme manager: `GET/PUT /plugins/active-theme` (`{theme}` / `{plugin_id}`), synced with appearance controller; disabling/removing the active theme plugin clears active theme and falls back to base selection; plugin theme tokens applied via `html[data-sparkle-plugin-theme]`; `GET /plugins/ui` returns `{api_version, hidden, order, styles, sidebar_items, project_actions}` from enabled+compatible feature plugins with granted `ui.customize`. Rust plugins should expose equivalent declarative contributions only for capabilities the Rust runtime honours; do not silently accept unsupported contributions.
### 6.7 Rust plugin UI spec (replacing HTML compatibility)
Keep the same manager structure: authoring-skill card (optional) → import card → plugin list/empty state. Keep card anatomy and permission-label vocabulary where capabilities map. Each Rust plugin card shows:
- display name; version; kind badge (機能 / テーマ / プラグイン); description. status: 有効 / 無効 / 読み込みエラー; inline error detail if any. 「許可中の権限:」 list (or なし), with mapped labels.
- declared capabilities/contributions in boxed 「UI寄与:」 line if any. controls: enable/disable switch with permission-before-grant rule; 「開く」 for feature plugins (enabled only); 「エクスポート」 if Rust package export is supported; 「権限を削除」; 「削除」 with the same destructive confirmation semantics (delete plugin files, permissions, plugin-only data; host data edits remain). Drop the old sentence about API非対応 plugins or replace it with a Rust-appropriate note. Detected old HTML plugins: show as non-enableable rows `旧HTMLプラグイン（Rust版では未対応）` with delete/cleanup only; never execute HTML/JS or iframes.
- Import validates the new Rust manifest/package atomically and always adds disabled. Never auto-enable. New panels are native (dialog or page per manifest); no WebView/HTML embedding. Theme plugins contribute a bounded palette/token set only (no arbitrary CSS).
## 7. Onboarding pages (first-run / migration flow)
Only reachable when required; existing DBs skip setup. Backend markers under app data:
- `.migration-complete.json`; `.post-migration-onboarding.json` (stages `setup` → `extension`); `.initial-setup-complete.json` (`SETUP_VERSION=1`);
- `.setup-tutorial.json` (`SETUP_TUTORIAL_VERSION=1`, stages `extension` → `tutorial`, status pending/complete).

Routing:
- `GET /Home` and `GET /Plugin/{id}` redirect to `/Migration` when legacy data is detected, else `/Setup` when setup incomplete. `/Setup`, `/Migration`, `/Tutorial`, `/ExtensionGuide` pages are served directly. Rust: implement the same gates/flow; routes or direct equivalents; existing DB/markers must not re-run onboarding.

Shared onboarding visual tokens:
- body bg `--bg`; `.migration-window` padding `18px 22px 24px` (titlebar row min-height 34 px, margin-bottom 16 px, titlebar drag area + window controls right). `.migration-card` width `min(100%, 680px)`, margin auto, padding `30px 32px 28px`, radius 18 px, 1 px border-strong, bg surface, shadow token. eyebrow `.migration-eyebrow`: 12 px/700 muted, letter-spacing 0.08em, uppercase, margin-bottom 9 px.
- h1 `clamp(24px, 4vw, 32px)`, line-height 1.15, letter-spacing −0.035em. description 14 px muted, line-height 1.75, max-width 58ch, margin `14px 0 24px`. status `.migration-status`: min-height 22 px, 13 px muted, line-height 1.55, margin-top 18 px.
- actions `.migration-actions`: flex justify-end, gap 10 px, margin-top 16 px; buttons min-height 40 px, padding 0 16 px, radius 10 px, 13 px/700; primary bg surface-active + text + border-strong; secondary transparent + muted + border-strong; hover primary border text + bg surface-hover, secondary color text + bg surface-hover; active scale .96; focus 2 px accent outline offset 3 px; disabled opacity .55 cursor wait; ≤640 px column-reverse full width. debug pills: 24 px pill, accent text, accent-soft bg.
### 7.1 Migration (`/Migration`, title 「Sparkleへ移行」)
- eyebrow 「初回セットアップ」; h1 「Sparkleへ移行します」; description 「以前のアプリのデータとバックアップが見つかりました。ボタンを押すと、保存データ・Markdown・関連ファイルをSparkle用の場所へまとめて移行します。」. panel: heading 「検出された項目」 + `#migrationSummary` `{items.length}項目 / {totalFiles}ファイル / {size}` (size omitted when 0; units B/KB/MB/GB, one decimal below 10); list `#migrationItems` max-height 210 px scroll; each item strong label 13 px + span source path 11 px muted ellipsis. status `#migrationStatus`; buttons ghost 「終了」 + primary 「Sparkleへ移行する」.
- `GET /migration/status` → `{required, conflict, items:[{kind,label,source,target,action,files,bytes}], legacy_app_name}`; detects legacy app data, Markdown export, backup renames, legacy executable/update cleanup, autostart registration. if `!required` redirect `/Home`. if `conflict`: disable run, status 「Sparkle側に既存データがあるため、自動移行を安全に実行できません。旧データを確認してから再度起動してください。」.
- run: disable both buttons, status 「データを検証して移行しています。しばらくお待ちください…」; `POST /migration/run`; on ok, if `warnings.length` → 「移行は完了しました。一部の項目を確認したあと、設定の確認へ進みます。」 else 「移行が完了しました。続いてSparkleの設定を確認します…」; navigate `/Setup?source=migration`. error re-enables buttons; status error || 「移行に失敗しました。データは削除されていません。もう一度お試しください。」. Exit quits app.
### 7.2 Setup (`/Setup`, title 「Sparkleの初期設定」)
- Query `source=migration`: title becomes 「Sparkle — 設定の確認」; eyebrow 「移行後の確認」; h1 「設定を確認しましょう」; description 「データの移行が完了しました。Sparkleで使う保存方法や整理方法を確認し、必要なら変更してください。」. Card 720 px; panel heading 「基本設定」 + right label 「あとから変更できます」. rows (label + control on right; grid 1fr + minmax(180px,220px), padding 14 px, bg surface, border-bottom):
  - ファイル保存方式: `copy` アプリ内へコピー / `reference` 元ファイル参照 (default reference; help toggles copy 「リンク切れの心配はありませんが、その分データ容量が増えます。」 / reference 「アップロードしたファイルの場所をそのまま参照します。」). 完了したタスクを自動削除: default 1w; help 「完了後のタスクを自動的に整理します。」. checkbox プロジェクト作成時に同名の空メモを自動作成する; help 「プロジェクトの概要をメモとして一緒に管理できます。」.
  - checkbox AI向けエクスポートを有効にする; help 「無効にすると、エクスポート済みMarkdownを削除します。元データは保持されます。」.
- AI export uncheck confirm same copy as settings disable (message 「エクスポートした内容が全て削除されますが、続行しますか？\nデータ自体は保持されます。」, title 「AI向けエクスポートを無効にしますか？」, confirm 無効にする). `GET /setup/status` → `{required, completed, defaults, values}`; defaults `{file_save_method:"reference", task_auto_delete:"1w", auto_create_note_on_project:false, ai_export_enabled:true}`; saved DB values overlay defaults; localStorage `autoCreateNoteOnProject` overrides the project-note checkbox when non-null. if `!required && !debug=setup && !source=migration` redirect `/Home`.
- `debug=setup`: debug pill 「開発用デバッグ表示」; Exit text 「閉じる」 → `/Home`; status 「デバッグ用に初期設定画面を表示しています。」. migration mode status 「移行した設定を確認できます。必要ならここで変更してください。」. buttons ghost 「終了」 + primary 「次へ」; status `#setupStatus`.
- complete: disable controls, status 「設定を保存しています…」; `POST /setup/complete {flow:"initial"|"migration", file_save_method, task_auto_delete, auto_create_note_on_project, ai_export_enabled}`; backend 409 if migration required and flow not ready; 422 invalid values or flow; persists `file_save_method`, `task_auto_delete`, `ai_export_enabled` (and clears exported files when disabled), marks setup complete; frontend mirrors localStorage. success status 「設定が完了しました。Chrome拡張の案内を表示します…」 (migration: 「確認が完了しました。Chrome拡張の更新案内を表示します…」); navigate migration → `/ExtensionGuide?source=migration`; initial → `/ExtensionGuide?source=setup` (debug appends `&debug=extension`). failure restores controls; status error || 「初期設定に失敗しました。設定はまだ完了していません。」. Exit quits app (debug → `/Home`).
### 7.3 Extension guide (`/ExtensionGuide`, title 「Chrome拡張機能の案内」)
- Card 740 px; eyebrow 「おすすめのセットアップ」; h1 「Chrome拡張をインストールしましょう」; description 「Chrome拡張を入れると、閲覧中のページをワンクリックでSparkleへ保存できます。あとから設定することもできます。」. `source=migration`: eyebrow 「移行後の仕上げ」; title 「Sparkle — Chrome拡張の更新」; h1 「Chrome拡張も更新しましょう」; description 「Sparkleへの移行が完了しました。Chrome拡張も新しいSparkleに合わせて更新して、これまでどおりページを保存できるようにしましょう。あとから設定することもできます。」; done button 「Sparkleを始める」. `source=setup` or `debug`: done button 「次へ」.
- 3 steps (each row grid 30 px + content, padding 13px 14px, radius 12 px, bg 76% surface-raised, border; number circle 30 px accent-soft):
  1. 「Chromeの拡張機能画面を開く」 — `chrome://extensions`.
  2. 「デベロッパーモードをオンにする」 — toggle top-right switch.
  3. 「「パッケージ化されていない拡張機能を読み込む」を選ぶ」 — select downloaded `extension` folder.
- buttons ghost 「導入しない」 + primary done; Escape triggers finish; primary focused on open. finish logic:
  - migration → `POST /setup/post-migration/complete`, then `/Home` (ignore request failure; pending marker resumes next launch). setup non-debug → `POST /setup/tutorial/start`; failure restores buttons + status error || 「続きの案内を開けませんでした。もう一度お試しください。」; success → `/Tutorial?source=setup`. debug → `/Tutorial?source=setup&debug=tutorial`; other → `/Home`.
- Rust: keep if Chrome extension still shipped; otherwise make this a no-op/skip step in Rust flow while still completing migration markers cleanly.
### 7.4 Tutorial (`/Tutorial`, title 「Sparkleのセットアップガイド」)
- Card 760 px; eyebrow 「セットアップガイド」; h1 「PCとスマホをつなぎましょう」; description 「SparkleはPCをデータの保管場所として使います。3つの手順で、PC・Tailscale・Androidをつなぎます。」. progress nav aria-label セットアップの進行状況: 3 items (1 PC, 2 Tailscale, 3 Android), 28 px circles, 11 px/700 labels; active/complete accent-soft + accent mixed border; active `aria-current="step"`. step card grid 48 px + content, min-height 220 px, padding 20 px, radius 14 px, bg 80% surface-raised; number 48×48 radius 14 px accent-soft (01/02/03); h2 18 px; body 13 px muted line-height 1.7.
- Step 1: h2 「PCでSparkleを起動する」; text 「SparkleのデータベースはPCに保存されます。Androidを使うときも、PC版Sparkleを起動したままにしてください。」; checklist 「PC版Sparkleのホーム画面が表示されている」「PCがスリープやシャットダウンになっていない」. Step 2: h2 「Tailscaleで安全に接続する」; text 「PCとスマホの両方を同じTailscaleネットワークに接続します。PCのAPIはインターネット全体には公開せず、tailnet内だけで使います。」; callout 「PCで確認すること」: 「管理者PowerShellで `tailscale serve status` を実行し、PCのHTTPS/MagicDNS URLと、転送先が `127.0.0.1:8000` であることを確認します。」; note 「Tailscaleの設定変更はこの画面から自動では行いません。現在のServe設定を確認してから次へ進んでください。」. Step 3: h2 「AndroidをPCへ接続する」; text 「Android版Sparkleのサイドバーから「PC接続設定」を開き、TailscaleのHTTPS/MagicDNS URLを入力します。」; ordered list: Android版Sparkleで「PC接続設定」を開く / PCのHTTPS/MagicDNS URLを入力する / 「保存して接続確認」を押す; note 「接続後もクリップのデータベースはPCだけに残ります。Android側にPCのデータベースを複製することはありません。」.
- controls: `#tutorialBack` ghost 「戻る」 (disabled step 0); `#tutorialSkip` ghost 「あとで設定」 (source=settings → 「設定に戻る」); `#tutorialNext` primary 「次へ」, last step: source=settings → 「設定に戻る」 else 「Sparkleを始める」; `#tutorialStatus` `${step+1} / ${steps.length} の手順`. next on last step or skip → complete: busy disables all; status 「セットアップガイドを保存しています…」; unless debug `POST /setup/tutorial/complete`; navigate `/Settings` when source=settings else `/Home`; failure re-enables, status error || 「保存できませんでした。接続を確認して、もう一度お試しください。」. keyboard ArrowLeft/ArrowRight move steps; on step change focus current h2 (`tabindex=-1`); debug pill 「デバッグ用にセットアップガイドを表示しています。」 for `debug=tutorial`.
- backend endpoints: `GET /setup/tutorial/status` `{required, completed, version, stage}`; `POST /setup/tutorial/start` (stage tutorial); `POST /setup/tutorial/complete` (stage complete). settings 「セットアップガイドを開く」 opens `/Tutorial?source=settings`.
## 8. Gotchas and Rust implementation checklist
- Keep exact IDs and labels where reasonable for automation/tests; render with the token tables above, not the older plain `style.css` light palette. Initial paint currently shows static first-option values and disabled toggles then updates after fetch; Rust should load settings before showing controls to avoid flicker while preserving final states. Current web polling is aggressive (remote-access every 5 s; settings page reloads settings + AI/update statuses every 2 s; profile every 5 s). Prefer event-driven updates with the same visible behavior and poll only while visible when needed.
- Server accepts arbitrary keys at `PUT /settings/{key}`; Rust should restrict writes to the documented allowlist plus forward-compatible unknown keys, and expose explicit defaults for `auto_create_note_on_project`, `project_assistant_enabled`, `legacy_connections_enabled`. Legacy gates are all default off: desktop-client server/data target, project assistant/AI providers/action permissions, legacy sort (local-only), and external web access. External web access must ignore old persisted enabled state; the レガシー設定 toggle is the only way to re-enable. Secrets never go to SQLite/backups/exports/logs: provider API keys (Windows Credential Manager `Sparkle.ProjectAssistant`), remote-client token (`Sparkle Remote Client`), remote access keys (hash only, shown once). Restoring backups must not carry secrets over.
- Browser localStorage keys included in backup/restore: `clipSortMode`, `sparkle.legacySortEnabled`, `autoCreateNoteOnProject`, `hideAutoCheatsheet`, `clipSearchHistory`, `pins`. `sparkle.appearance.wallpaper`, `sparkle.appearance.wallpaper.preview`, IndexedDB `sparkle-appearance` wallpaper and `sparkle.sidebar.collapsed` are per-device and not in the backup set. Rust plugin compatibility is intentionally dropped: never execute HTML/JS plugins or iframes; present legacy HTML plugins as non-enableable rows or omit, and build the manager around the new Rust manifest/permission model using §6 conventions. Migration/setup markers must stay compatible with old files (`.migration-complete.json`, `.initial-setup-complete.json`, `.setup-tutorial.json`, `.post-migration-onboarding.json`) so existing installs do not re-run onboarding and legacy moves still detect completion. Keep AI export folder `~/Documents/Sparkle/ai-export` (legacy `~/Documents/AIClipSaveApp/ai-export` migrated), profile avatar `uploads/profile/icon.png`, plugin root `app_data/plugins` if reusing layout.
- Native dialogs should reproduce all confirm titles/messages/confirm-labels from the tables (reset, backup import/export, update apply, AI export disable, remote access enable/disable/rotate/revoke, plugin delete) and treat every cancel path as a no-op that restores prior state.
