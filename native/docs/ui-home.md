# Sparkle Native UI Spec — App Shell + Home

Sources: `frontend/index.html`, `style.css`, `home-figma.css`, `codex-shell.css`, `native-backdrop.css`, `appearance-theme.css`, `app.js`, `pins.js`, `codex-shell.js`, `search-history.js`, `page-transition.js`, `appearance-theme.js`, `plugin-theme.js`, plus `app_entry.py` for window geometry. All values are CSS px (treat as Direct2D DIPs at 96 DPI). Effective cascade order: `style.css` → `home-figma.css` → `codex-shell.css` → `native-backdrop.css` → `appearance-theme.css` → inline plugin-theme vars. `codex-shell.css` is authoritative for the shell.

**Reference notes:** `screenshot.png` is an older glass/blue build (no sidebar toggle/pins; larger search/category styling) and is not pixel-authoritative. `sparkle-bench/reference/01_home.png` does not exist in this checkout. The current build forces `data-theme="dark"` at boot (`index.html` + `pins.js initTheme`); light tokens exist but are unreachable through the current UI.

**Static interaction override:** `codex-shell.css` ends with `*, *::before, *::after { animation: none !important; transition: none !important; scroll-behavior: auto !important; }`. Current Home has no CSS animations/transitions: no card lift, page fade, modal fade/slide, or smooth hover fades. Instant state changes remain (hover borders/shadows, button `scale`, arrow rotation, dropdown transforms, JS timers). For a native port, implement the final states; optional motion should be treated as new polish, not parity.

## 1. Window, Titlebar, Drag & Resize

| Item | Spec |
|---|---|
| Window title / class | `Sparkle`; default profile `default` |
| Default size | 1510 × 820; clamped to work area minus 24px margin; min shrinks to fit small displays |
| Minimum size | 960 × 640 (pointer-resize clamps to this; work-area config can lower only when display is smaller) |
| Frame | Frameless custom titlebar (`frameless=True`, `easy_drag=False`), resizable; native OS caption is always off (`_apply_window_caption(window, False)`) |
| Zoom | Fixed 100% (`zoomable=False`); Ctrl/Cmd+wheel and Ctrl/Cmd + `+ - = _ 0` keydown are prevented |
| Background | `#202231`; Windows 11 rounded corners ~8px; optional DWM acrylic mode described in §2 |
| Body font | `system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", "Hiragino Kaku Gothic ProN", "Noto Sans JP", sans-serif`; weights 500/600/700 common, 650/750 in a few controls |
| User selection | `body.home-page { user-select:none }`; inputs/textareas/`[contenteditable]` re-enable text selection |

### Titlebar (height 32px, fixed top, z-index 1100)

- Background `#202231`, text `#f4f4f2`, no border/shadow, `user-select:none`, full width. Below it `.layout` is `height: calc(100vh - 32px); margin-top:32px; overflow:hidden`.
- History buttons (left): 2 × 40×32px, no radius/gap; icons 18×18, viewBox 20, stroke `currentColor` 1.8, round caps/joins; back path `M12.5 4.5 7 10l5.5 5.5`, forward `m7.5 4.5 5.5 5.5-5.5 5.5`. Color `#a1a1aa`; hover/focus `#f4f4f2` on `#2a2d40`; active `scale:.96`; focus outline 2px `#d97957`, offset -2. Titles/aria: `戻る`, `進む`; actions `history.back()` / `history.forward()`.
- Sidebar toggle (injected after history buttons): 40×32px, icon 16×16 viewBox 28, stroke 1.6, rounded rect 21×19 at (3.5,4.5) + divider line x=10.5; same hover/focus colors as history. `aria-controls="mainNavigation"`, `aria-expanded` true/false, title/aria `サイドバーを折りたたむ` / `サイドバーを展開`. Hidden ≤640px.
- Drag space: flex 1, fills between toggle and window controls; draggable.
- Window controls (right): 3 buttons × 46×32px, gap 0, color `#f4f4f2`; icons 11×11 viewBox 16, stroke 1.25: minimize `M3 8h10`, maximize `M3 3h10v10H3z`, close `m4 4 8 8M12 4l-8 8`. Hover/focus bg `#2a2d40`; close hover/focus bg `#c42b1c`, color `#fff`; focus outline 2px `#f4f4f2` offset 0 + inset 1px text ring. Titles: `最小化`, `最大化`↔`元に戻す`, `閉じる`.

### Drag regions & resize

- Window drag starts on left mousedown in `.app-titlebar.window-drag-region` or `#stickyHeader`, excluding `button, a, input, select, textarea, [role=listbox], .sort-select, .fav-only, .search-wrap`.
- Sidebar drag: only when target is `.side-spacer`, or target is the sidebar element itself and not within ±4px vertically of any `.side-btn`/`.sidebar-tools`; excludes `[data-window-action], [data-history-action], .side-btn, .sidebar-tools, .window-controls`.
- Fallback custom resize handles (8 directions): N/S 6px high, E/W 6px wide, corners 8×8, inset edges 8px, z-index 2147483646; min 960×640. (Native port can use Win32 hit-test/`WM_NCHITTEST` equivalents.)

## 2. Shell Geometry, Sidebar & Theme Tokens

### Main panel and sidebar relationship

- Sidebar is fixed, full height below titlebar: `top:32px; bottom:0; left:0`; no rounded corners; background `var(--sidebar-bg)` = `#202231` in both themes.
- `.main` occupies full viewport width from `y=32`, is the scroll container (`height:100%; overflow-y:auto; overflow-x:hidden; box-sizing:border-box`), background `#202231`, and padding: top 32, right 40, bottom 72, left `sidebar-width + 44`.
- A fixed `::before` layer paints the rounded main surface behind scrolling content: inset `32px 0 0 sidebar-width`, `border-top-left-radius:18px`, background `var(--bg)` (`#24273a` dark / `#f4f3ef` light), z-index -1 inside `.main { isolation:isolate }`. This creates the visible 18px top-left corner cut from the `#202231` backing.
- Content inset tokens: `--shell-sidebar-width:240px`, `--shell-sidebar-main-gap:44px`, `--shell-main-content-inset:284px`, `--shell-sidebar-edge:240px`, `--shell-main-corner-radius:18px`, `--app-titlebar-height:32px`.
- Sidebar right edge: 1px vertical divider via `::after` at `right:0`, transparent until 9px, full `var(--border)` at 18px to bottom; sidebar `border-right-color:transparent`.

| State / breakpoint | Sidebar width | Main content padding L/R/T/B | Grid columns | Grid gap |
|---|---|---|---|---|
| Expanded, >900px | 240px | 284 / 40 / 32 / 72 | 5 (>1180) | 72px (>1500), 36px (≤1500) |
| Expanded, 641–900px | 216px | 260 / 24 / 32 / 72 | 4 (821–1180), 3 (≤820) | 36px (≤1500), 24px (≤820) |
| Collapsed, ≥641px | 76px | 120 / 40 / 32 / 72 | unchanged | unchanged |
| ≤640px (below min window) | 64px | 92 / 18 / 24 / 60 | 3 (≤820), 2 (≤560), 1 (≤380) | 24px |

- Note: actual min window is 960px, so the 240px sidebar + 4-column grid at 960px is the smallest real layout. At 960px the topbar wraps (≤1440), giving a 100px toolbar.

### Sidebar details

- Box: `display:flex; flex-direction:column; align-items:stretch; overflow:hidden; padding:14px 12px; row-gap:0; column-gap:4px; box-sizing:border-box`.
- Nav buttons (top→bottom): Home `ホーム` `/Home`, Notes `タスク・メモ` `/Notes`, Projects `プロジェクト` `/Projects`. Each is `<a class="side-btn">`, full inner width (214px at 240), height 32px, margin-block 2px, padding 0 12px, radius 10px, gap 10px, justify flex-start, color `#fff` (both active/inactive), font inherited 20px. Hover/focus/active bg: hover `var(--surface-hover)` `#2a2d40`; active `var(--surface-active)` `#363a4f`; no shadow. Focus outline 2px `#d97957`, offset -2. Press `scale: var(--sidebar-press-scale)` = 1 (no bounce).
- Nav icons: inline SVG `.sidebar-page-glyph` 18×18 (viewBox 24), fill none, stroke currentColor 1.8, round; Home house path, Notes rounded square + check, Projects panel with vertical divider and 3 text lines. Because they use `currentColor`, both states render white; no filter needed.
- Labels `.side-label`: 14px / 500 / line-height 1.3, white, ellipsis, nowrap.
- Pins section `.pins-section` is inserted before `.side-spacer`: border-top 1px `var(--border)`, margin-top 4, padding 4 0, gap 2, flex `0 1 auto`, `overflow-y:auto`, thin scrollbar thumb `rgba(255,255,255,.20)` hover `.34`, width 8px, radius 999. Hidden/empty when no pins. Pin row 32px high, radius 8, padding 0 8, gap 6, cursor grab; hover bg `accent-soft`; icon 16×16 (`clip3.svg` clip / `memo.svg` note / `project.svg` project); name 12px/1 ellipsis `var(--text)`; project counts 10px muted tabular, 11px inline icons, values `クリップ N件`, `タスク N件`, `メモ N件`. Dragging row opacity .4; drop line 2px high, left/right 6px, `var(--text)` + glow `0 0 7px rgba(255,255,255,.45)`, at top `-2px` or bottom `-2px`.
- Spacer `.side-spacer { flex:1 1 auto; min-height:16px }` pushes tools to bottom.
- Tools `.sidebar-tools`: width 100%, flex row, justify flex-end, gap 4, margin-top 4, padding-top 8, border-top 1px `var(--border)`. Profile link is 170×40px (flex 1), padding 0 6, gap 8, justify flex-start; avatar 26×26 + 1px border (28×28 outer), radius 50%, bg `var(--surface)`, object-fit cover, default `/icon.png`; username 13px/600 `var(--text)`, JS truncates to 15 chars + `…`; avatar/username `visibility:hidden` until body gets `profile-sidebar-loaded` (after `GET /profile` settles). Settings link 40×40px, icon `icons/settings.svg` 16×16, dark filter `brightness(0) invert(1)`, inactive opacity .72, active 1.
- Collapsed (≥641px): width 76px, padding stays 14px 12px; nav buttons 48×44px, centered, gap 0, padding 0, `flex:0 0 44px`; labels/username hidden; glyph 20×20, `.icon-nav` 18×18; active item has transparent bg and white icon unless hovered/focused (hover/focus shows `#363a4f`); pins section remains 50px wide with pin rows 50×32, icon 16px + name clipped to ~6px (no dedicated collapsed style; icon-only would be cleaner); tools column, align center, gap 4, padding-top 8; profile/settings 44×44, avatar 28px outer. Toggle hidden ≤640px; collapse state persisted as `sparkle.sidebar.collapsed`.
- Hover tooltip for pins: appears after 0ms timer + fetch; fixed, z-index 1000, min-width 180, max-width 280, padding 12, radius 12, border 1px `border-strong`, bg `surface-raised`, shadow `var(--shadow)`, pointer-events none. Positioned right of pin +10px; flips left if overflow; clamped 10px. Clip: thumb max-height 120 radius 8 or 80px placeholder, title 13/700, comment 12 muted, tag pills 10px accent-soft bg / accent text, padding 2 6 radius 4. Note: icon `📝`, title, 120-char body preview, project/task/clip lines. Project: icon `📊`, name, description, counts line, up to 3 preview rows (clips, notes, tasks).

### Theme token table (shell + Home)

| Token / element | Dark (effective) | Light (CSS exists, unreachable) |
|---|---|---|
| `--bg` | `#24273a` | `#f4f3ef` |
| `--sidebar-bg` | `#202231` | `#202231` |
| `--surface` | `#202231` | `#ffffff` |
| `--surface-raised` | `#202231` | `#fbfaf7` |
| `--surface-hover` | `#2a2d40` | `#f0eee9` |
| `--surface-active` | `#363a4f` | `#ebe7e0` |
| `--border` | `rgba(255,255,255,.10)` | `rgba(58,54,48,.14)` |
| `--border-strong` | `rgba(255,255,255,.16)` | `rgba(58,54,48,.22)` |
| `--text` | `#f4f4f2` | `#2e2b28` |
| `--muted` | `#a1a1aa` | `#77716a` |
| `--accent` | `#d97957` | `#c86d4d` |
| `--accent-soft` | `rgba(217,121,87,.16)` | `rgba(200,109,77,.12)` |
| `--shadow` | `0 16px 42px rgba(0,0,0,.24)` | `0 16px 42px rgba(52,45,38,.12)` |
| `--home-bg` / `--home-sidebar` | `#24273a` / `#202231` | `#24273a` / `#202231` |
| `--home-text` / `--home-muted` | `#f4f3ee` / `#b1ada1` | `#3f3f3f` / `#6b6a64` |
| `--home-border` / `--home-accent` | `#8f8a80` / `#d77a50` | `#b1ada1` / `#cc6d48` |
| `--home-card` / `--home-active` | `#d9d9d9` / `#d9d9d9` | `#d9d9d9` / `rgba(255,255,255,.25)` |
| Home hard-coded: search border, cat text, active cat, card bg, card title/comment | `#363845`, `#9c9c9c`, `#fff` on `rgba(255,255,255,.12)`, `#202231`, `#f4f3ee`/`#b1ada1` | same `#363845`, `#9c9c9c`, `#fff` on `rgba(255,255,255,.12)`, `#fbfaf7`, `#3f3f3f`/`#6b6a64` |
| Action buttons | bg `rgba(24,24,27,.9)`, hover `#18181b` | bg `rgba(244,243,238,.84)`, hover `#fff` |
| Sidebar active | bg `#363a4f`, text `#fff` | bg `#ebe7e0`, text `#fff` |
| Empty state | container `#b1ada1`, sub `#a1a1aa`, msg `#f4f4f2` | container `#6b6a64`, sub `#77716a`, msg `#2e2b28` |

- Important scope quirk: `--home-*` are defined on `.home-page .layout`, not `:root`. Modals (`#editModal`, `#uploadModal`, `#projectAttachModal`, `#pageDropOverlay`) are direct body children outside `.layout`; any modal rule referencing `var(--home-*)` without fallback becomes invalid at computed-value time. Effective edit-tag styling is described in §4.
- Custom wallpaper (`appearance-theme.js`, localStorage `sparkle.appearance.wallpaper` `{theme:"custom"|"catppuccin", blur:0..24=8, transparency:0..100=15, revision}`): custom adds `html[data-custom-wallpaper="active"]` and vars `--sparkle-wallpaper-image`, `--sparkle-wallpaper-blur` px, `--sparkle-wallpaper-opacity = (100-transparency)/100` (default .85). `appearance-theme.css` overrides `--bg: rgba(36,39,58,.42)`, `--sidebar-bg: rgba(32,34,49,.62)`, `--surface`/`--surface-raised: rgba(32,34,49,.74)`, `--surface-hover: rgba(42,45,64,.8)`, `--surface-active: rgba(54,58,79,.84)`; wallpaper is fixed `inset:-32px`, cover, center, no-repeat, blur, opacity, `scale(1.04)`, over solid `#24273a`; main panel uses translucent `--bg`, sidebar/titlebar use `--sidebar-bg`.
- Native backdrop (optional WebView2/DWM acrylic path): `html.native-backdrop-enabled` makes titlebar `rgba(32,34,49,.66)`, sidebar `rgba(32,34,49,.50)`, main `rgba(36,39,58,.35)`, main `::before` transparent, corner radii 0, window radius 8px.
- Plugin theme (`plugin-theme.js`): runs pre-paint from localStorage `sparkle.plugin-theme.cache.v1`, then syncs `GET /plugins/active-theme`; applies inline CSS vars on `<html>` and sets `data-sparkle-plugin-theme="<id>"`. Theme id regex `^[a-z0-9]+(?:-[a-z0-9]+)*$`; colors limited to `#rrggbb[aa]`, `rgb()`, `rgba()` ≤40 chars. Key→var map: `background→--bg`, `surface`, `surfaceRaised`, `surfaceHover`, `surfaceActive`, `sidebar→--sidebar-bg`, `border`, `borderStrong`, `text`, `muted`, `accent`, `accentSoft`; `sidebarText/TextActive/Hover/Active`; `homeBackground/Sidebar/Surface/Text/Muted/Border/Accent/Card/Active/ActionSurface/ActionText/TagText/TagBorder/TagActive/TagActiveText` → `--theme-home-*`; `controlBackground/Text/HoverBackground/HoverText/ActiveBackground/ActiveText` → `--theme-control-*`; `actionButtonBackground/Text/Border/HoverBackground/HoverText/HoverBorder` → `--theme-action-button-*`; `checkboxBackground/Border/Accent`; notes/project/task/memo vars. Icons: `sidebar/active/action/actionActive/inline` map to filters `none` (source), `brightness(0) saturate(100%)` (dark), or `brightness(0) saturate(100%) invert(1)` (light). `html[data-sparkle-plugin-theme]` rules in `codex-shell.css` route sidebar, Home category pills, Home action buttons, and tag chips through these tokens with normal token fallbacks.

## 3. Home Layout & Controls

### Vertical stack (inside `.main` scroll area)

| Block | Spec |
|---|---|
| `.sticky-header` | Despite the name, `position:static`; its `::before`/`::after`/`.scrolled` chrome are disabled. Padding: top 28, right 40 (24 at ≤900, 18 at ≤640), bottom 24, left content inset. Margin: top -32 (main top padding), right/left negative to span full width. It scrolls away with content. No JS adds `.scrolled` or `.page-scrolled` on Home. |
| `.topbar` | Flex, gap 12, align center, margin 0. Default (no sort): only search, height 48, y=60. With legacy sort enabled >1440px: search + sort on one row, height 58 (sort trigger drives height). At ≤1440px: wraps, row-gap 10, column-gap 10, align stretch; search order -1 flex 1 1 100%, sort flex 1 1 0 full row height 40; topbar height 100. |
| `.heading-row` | Present only to host `#activeTag`; `min-height:0; margin:0; display:flex; align-items:center; gap:14px`. Empty/hidden = 0px. With active tags: 30px tall and adds 30px before categories. |
| `#categories` | Flex wrap, gap 10, margin 0 0 28px; y=132 (default), 142 (sort single row), 184 (wrapped) or +30 with active tags. |
| `.section-heading` ("Explore Clips") | `display:none` on Home. |
| `#grid` | CSS grid + JS column wrappers (see below). Starts 28px after categories. |
| `#empty` | Appears after grid when zero matches; see empty state. |
| `#batchBar` | Fixed overlay, not in flow; see §4. |

### Search

- Wrap `.search-wrap`: `position:relative; z-index:31; flex:1 1 680px; min-width:0; max-width:none; width:100%`. At ≤1440px it takes its own full-width row.
- `.search-liquid`: height 48px, radius 24px, border 1px solid `#363845`, `box-sizing:border-box`, background `color-mix(in srgb, var(--surface-raised) 86%, transparent)` (dark ≈ `rgba(32,34,49,.86)`; light ≈ `rgba(251,250,247,.86)`), `backdrop-filter: blur(11px)`, no shadow.
- `#search` (`input[type=search]`): width 100%, height 48px, padding 0 18px, border 0, radius 24px, transparent bg, color `var(--home-text)`, font `"SF Pro Display", "Segoe UI Light", system-ui, sans-serif`, 15px / 300, letter-spacing `-0.03em`; placeholder same color at opacity .92. Normal computed box-shadow retains `0 8px 24px rgba(0,0,0,.08)`; on focus shadow none, border none, outline none. No custom focus ring on Home.
- Focus behavior: focus adds `.show` to `#searchOverlay` (`position:fixed; inset:0; z-index:25; background:rgba(0,0,0,.60); opacity:1; pointer-events:auto`; transition disabled). `#searchWrap` z-index 31 sits above it. Search has no custom clear button; Chromium's native `type=search` cancel affordance is used (and native Escape clear). Text selection drag inside search keeps focus/overlay via mouseup rAF restore.
- Outside clicks: while search focused or overlay shown, capture-phase mousedown/click outside `#searchWrap`/`.sidebar` is swallowed, overlay/suggestions close, search blurs. Clicking sidebar is allowed. Window blur closes overlay/suggestions/sort and blurs search.
- Suggestions `#searchSuggest`: absolute `top:calc(100% + 6px); left:0; right:0; z-index:32`; hidden when no items. Surface: bg `surface-raised`, border 1px `border-strong`, radius 12px, padding 6px, shadow `var(--shadow)`, max-height 320px, `overflow-y:auto`, thin scrollbar (thumb `rgba(255,255,255,.20)`, hover `.34`, 8px, min-height 34px, radius 999). Item: flex, gap 8, padding 8px 10px, radius 8, font 14px, color `var(--text)`; hover/active bg `accent-soft`. Delete button `×`: 16px, muted, padding 0 2, hover accent.
- History: localStorage `clipSearchHistory`, JSON string array, max 30, trimmed, dedupe case-insensitively and move to front; filter is case-insensitive substring. Focus/click opens matching history; typing re-renders; ArrowDown/Up cycle with wrap; Enter selects active or commits typed text; Escape closes; clicking item selects, clicking `×` deletes without selecting. Selection/commit calls `runSearch(q)` (sets query, input value, render) and closes box.

### Category / favorite pills (`#categories`)

- Order: `すべて` (`data-cat=""`, active when `activeCategory===null`), `お気に入り` (`data-favorite-filter="true"`, `aria-pressed`, title `お気に入りのみ表示`), then API categories in order (`data-cat="<name>"`). Labels escaped; category pill text 12px.
- Base: `padding:7px 14px; border:1px solid transparent; border-radius:999px; min-height:40px; background:transparent; color:#9c9c9c; font-size:12px; font-weight:500; cursor:pointer`. Button border-box yields 40px height (text centered); width content + 28px.
- States: hover/focus-visible → border `#9c9c9c`, color `#9c9c9c`, bg `rgba(244,243,238,.16)`. Active (and active:hover/focus-visible) → border `#fff`, color `#fff`, bg `rgba(255,255,255,.12)`. Focus-visible outline 2px `#fff`, offset 2. Pressed `:active` → `scale:.96` instant.
- Behavior: category click sets single `activeCategory` (clicking active category keeps it; `すべて` clears); favorite click toggles independent `favOnly`; both can be active simultaneously and combine with active tags and query (AND). After render, selected pill is `scrollIntoView({behavior:"smooth", block:"nearest"})`.
- Context menu on category pills only (not `すべて`/favorite): right-click opens `.ctx-menu` at cursor with `カテゴリを削除` → confirmation popover anchored to pill → `DELETE /categories/{id}`.

### Active tag chips

- `#activeTag` row (in `.heading-row`) hidden when no tags. Chips `.active-tag-filter`: inline-flex, center, min-height 30px, padding 4px 11px, border 1px `rgba(255,255,255,.24)`, radius 999px, transparent bg, `#fff`, 13px / line-height 1.2. Hover/focus bg `rgba(255,255,255,.10)`, border `#fff`; focus outline 2px `#fff`, offset 2. Click removes that tag from `activeTags`; tags are AND-combined (`clip.tags` must contain every active tag).

### Sort dropdown (`#sortSelect`)

- Hidden by default (`hidden` attr + `display:none !important`) unless localStorage `sparkle.legacySortEnabled === "true"`. Toggled via Settings legacy section; reacts to `sparkle-legacy-settings-changed` and `storage` events. Persisted mode key `clipSortMode` (default `date_desc`); label is also pre-filled from localStorage by an inline script.
- Options: `date_desc` `最近追加した順` (created_at descending), `title` `アルファベット順（タイトル）` (`localeCompare(...,"ja")`), `recent_opened` `最近開いた順` (localStorage `clipOpenedAt` id→ms descending), `random` `ランダム` (per-clip `_rand = Math.random()`, reassigned on each data change; stable across renders until data changes).
- Trigger `.sort-trigger`: flex, align center, justify space-between, gap 10, padding 6px 14px 10px, min-height 40px content-box → total 58px in single-row desktop (>1440px); at ≤1440px `box-sizing:border-box`, width 100%, height 40px, padding-inline 10px. Border 1px solid `var(--border)`, radius 11px, transparent bg, color `#f4f3ee` dark / `#3f3f3f` light, 13px / 500, opacity .78. Hover closed: border `border-strong`, color `var(--text)`, bg `surface-active`. Open/focus: border `var(--border)`, transparent bg, color `home-text`, opacity .78.
- Label `.sort-label`: flex 1, centered, underline transparent, offset 6px, thickness 2; open/focus underline stays transparent. Arrow 10×6 viewBox `0 0 10 6`, path `M1 1l4 4 4-4`, stroke currentColor 1.5, opacity .6; rotates 180° when open.
- Dropdown `.sort-dropdown`: absolute `top:calc(100% + 6px); right:0; left:auto` (right-aligned to trigger, origin top right), min-width 100%, padding 6px, radius 12px, border 1px `border-strong`, bg `surface-raised`, shadow `var(--shadow)`, z-index 9999, nowrap. Closed: opacity 0, translateY(-8px) scale(.92), pointer-events none; open: opacity 1, translateY(0) scale(1), pointer-events auto (instant). Options: padding 10px 14px, radius 10px, 14px / 500, color `var(--text)`; hover bg `accent-soft`, color `accent`. No keyboard arrow navigation; click trigger toggles, option click saves+renders+closes+blurs, outside click closes+blurs.

### Clip grid & cards

- Breakpoints/columns and gaps: see table in §2. CSS: `display:grid; grid-template-columns:repeat(N,minmax(0,1fr)); column-gap:72px (>1500) / 36px (≤1500) / 24px (≤820); row-gap:normal; align-items:start`. JS creates N `.grid-col` flex columns and assigns `list[index % N]` so visual order fills left→right by rows while each column stacks vertically. Each column `display:flex; flex-direction:column; min-width:0`. Cards have `margin-bottom:56px`.
- Measured card widths (with 12 cards, main scrollbar ≈10px): 1510px→177.6px; 1440px→192.4px; 1280px→160.4px; 1180px→184.5px (4 cols); 960px→129.5px; 900px→124.5px; 820px→159.3px (3 cols); 640px→157.3px; 560px→208px (2 cols); 380px→260px (1 col). Content width = viewport − (sidebar+44) − right padding − scrollbar (≈10px thin when overflowing); 1510px overflowing grid width 1176px.
- Resize: 150ms debounce; re-render only if `gridColCount()` changes (same boundaries: ≤380 1, ≤560 2, ≤820 3, ≤1180 4, else 5).
- Card `.card`: `<article draggable="false">`, cursor pointer, `position:relative; overflow:visible; margin-bottom:56px; background:var(--surface-raised)` (`#202231` dark / `#fbfaf7` light), border 1px solid `var(--border)`, radius 16px, shadow `0 8px 24px rgba(0,0,0,.08)`. Hover: border `border-strong`, shadow `0 14px 32px rgba(0,0,0,.14)`, transform none (static override). `::after` gradient removed. No card lift, no category badge on cards, no file badge (CSS exists but unused).
- Selected card: `outline:2px solid var(--home-accent)` (`#d77a50`), `outline-offset:5px`, `box-shadow:none`; hover also gets hover shadow. No selection checkbox is rendered anywhere on Home; selection is shown solely by this orange outline + batch bar.
- Thumbnail `.card-img`: width 100%, height auto (natural image aspect ratio; no fixed aspect-ratio box), display block, object-fit cover, background `#d9d9d9`, border-radius 14px, outline 1px solid `oklch(1 0 0 / .10)` offset -1 (light: `oklch(0 0 0 / .10)`). Lazy loaded, draggable false. Load error replaces it with `.card-ph` containing `🖼`.
- Placeholder `.card-ph`: width 100%, height 220px, radius 14px, background `#d9d9d9`, color `var(--home-muted)` (`#b1ada1` dark / `#6b6a64` light), flex centered, font-size 28px. Folder clips show `icons/folder.svg` 44×44. Local non-text files render an empty placeholder (the JS `fileIconHtml` returns `""`; `card-file-badge` CSS is unused). Web clips without thumbnail show `🖼`.
- Local text preview `.card-ph-text`: same 220px height/radius/bg, padding 10px 12px, font `ui-monospace, monospace` 11px / line-height 1.5, color `var(--text)`, 8-line clamp, `white-space:pre-wrap; word-break:break-all`; loading text `読み込み中…` muted; `.loaded` bg `var(--surface)` and color `var(--text)`; fetch failure/empty shows `（プレビューなし）`. Text extensions: txt, md, json, csv, log, xml, yaml, yml, toml, ini, cfg, conf, py, js, ts, html, css, java, c, cpp, h, rs, go, rb, php, sh, bat, sql.
- Caption `.card-caption`: padding 14px 10px 0; accent top bar removed. Title 14px / 600 / line-height 1.3, color `var(--home-text)` (`#f4f3ee` dark / `#3f3f3f` light), max 2 lines; fallback `(無題)`. Comment 12px / 400, color `var(--home-muted)`, margin-top 3px, max 2 lines; omitted when empty.
- Tags `.tags`: flex wrap, gap 5px, padding 10px. `.tag-chip`: border 1px solid `var(--border-strong)` (dark `rgba(255,255,255,.16)`; light `rgba(58,54,48,.22)`), transparent bg, `#9c9c9c`, radius 999px, padding 3px 9px, 11px. Hover/focus bg `rgba(255,255,255,.06)`, color `#9c9c9c`, same border. Active: border `#fff`, bg `rgba(255,255,255,.12)`, color `#fff`. Focus-visible outline 2px `#fff`, offset 2. Each chip has `data-tag`, `aria-pressed`, aria-label `タグ「X」で絞り込む`. Click toggles tag filter (stopPropagation); right-click opens `タグを削除`.
- Card action bar `.card-actions`: absolute top 12, left 12, right 12, z-index 2, flex wrap, gap 7, justify-content flex-end, box-sizing border-box, opacity 0; opacity 1 only while `.card:hover` (no `:focus-within`). At ≤820px top/left/right 8, gap 6. Buttons are 40×40px circles (`min-width/height:40`), radius 50%, border 1px solid `var(--border)`, backdrop blur 8px, shadow `0 2px 8px rgba(0,0,0,.16)`, bg `rgba(24,24,27,.9)` dark / `rgba(244,243,238,.84)` light, hover bg `#18181b` / `#fff`, hover border `border-strong`, hover `transform:scale(1.08)` instant. Icons `.icon-btn` 16×16; dark theme filters non-favorite icons to white. Flex-wrap means 5 buttons (228px) fit one row only on wide cards (~260px); at 177px cards they wrap to 2 rows.
- Action order/meaning: (1) pin `icons/clip2.svg`, title `ピン止め`, toggles `.on`; `.pin-btn.on .icon-btn` `scale(1.15)` + orange filter; (2) copy `icons/clipboard.svg`, title `リンクをコピー` or `ファイルパスをコピー`, shows text `✓` for 1200ms; (3) local-only explorer `icons/folder.svg`, title `エクスプローラーで表示`; (4) favorite text `☆`/`★`, title `お気に入り`, font 17px, `.on` color `var(--home-accent)` (`#d77a50` dark / `#cc6d48` light), dark non-on white; (5) edit `icons/pencil.svg`, title `編集`; (6) delete `icons/trash.svg`, title `削除`. All stopPropagation so card body click doesn't fire.
- Empty state `#empty`: `text-align:center; padding:80px 20px; color:var(--home-muted)`. Illustration `⌁` 56px, margin-bottom 12px. Message 18px / 700, color `var(--text)`, margin 0 0 6px: `クリップはまだありません`. Sub 14px, color `var(--muted)`: `Chrome 拡張機能からクリップを保存してみましょう。`. Same empty block is used for zero search/filter matches (no separate “no results” copy). Backend load failure changes msg to `バックエンドに接続できません` and sub to `サーバー(<origin>)を起動してください。`.
- Page drop overlay `#pageDropOverlay`: fixed inset 0, z-index 90, padding 24, bg `color-mix(in srgb, var(--bg) 62%, transparent)`, hidden opacity 0/visibility hidden, active `.is-active` opacity 1/visible; pointer-events none. Frame `width:min(620px,100vw-48px); min-height:180px; padding:28px; gap:10px; border:2px dashed var(--accent); border-radius:18px; background:color-mix(in srgb, var(--surface-raised) 94%, transparent); box-shadow:0 0 0 1px accent-24%, 0 22px 52px rgba(0,0,0,.28)`. Icon `↓` 30px accent; message `ここにドロップしてアップロード` clamp(16px,1.6vw,20px)/650; hint `ファイルを離すとアップロード画面が開きます` 13px muted.

## 4. Batch Bar, Modals, Overlays & Menus

### Shared modal chrome

- `.modal`: fixed inset 0, z-index 100, padding 20, flex centered, bg `rgba(0,0,0,.66)`, backdrop blur 8px; `[hidden]{display:none}`.
- `.modal-box`: default width 420px content (+44 padding +2 border = 466 outer), `.wide` 480px content, max-width 100%, max-height 90vh, overflow-y auto, padding 22px, radius 20px, border 1px `border-strong`, bg `surface-raised` (`#202231`), color `var(--text)`, shadow `var(--shadow)`, `overscroll-behavior:contain`.
- Title 18px/700, margin 0 0 16px. Labels 13px/600, color `var(--muted)`, margin 10px 0 4px. Inputs width 100%, padding 8px 10px, border 1px `var(--border)`, radius 8px, bg `var(--surface)`, color `var(--text)`, 16px inherited; focus border `var(--accent)` + `box-shadow:0 0 0 3px var(--accent-soft)`, outline none. Textarea vertical resize. Actions flex end, gap 10, margin-top 20.
- Buttons `.modal-btn`: min-height 40px, padding 8px 18px, radius 11px, border 1px `border-strong`, font 600, 16px. Primary: border/bg `var(--accent)` (`#d97957`), text `#000` dark (`#1b1715` light; hover `#1b1715`), hover bg `color-mix(accent 86%, white)`. Ghost: transparent bg, color `var(--muted)`, border 1px `var(--border)`; hover border `accent`, bg `accent-soft`, color `var(--text)`. Active `scale:.96`; focus-visible outline 2px accent, offset 3.
- Focus management (`codex-shell.js`): modals get role dialog/aria-modal/aria-labelledby/tabindex -1; on open rAF focuses first focusable; Tab wraps first↔last; focusin outside pulls focus back; on close restores previous focus. Applies to `.modal`, `.md-cheatsheet`, `.app-confirm-popover`.

### Batch selection bar

- `#batchBar`: fixed `bottom:24px; left:50%`, z-index 100, flex center, gap 10, padding 10px 18px, bg `surface-raised` (`#202231`), border 1px `border-strong`, radius 14px, shadow `var(--shadow)`, nowrap. Hidden: `transform:translateX(-50%) translateY(120%); opacity:0; pointer-events:none`. `.visible`: translateY(0), opacity 1, pointer-events auto (instant). At ≤760px max-width calc(100vw−24px), wrap, center.
- Count `#batchCount`: 13px/600, color `var(--accent)`, margin-right 4px, text `${n}件選択`.
- Buttons (ghost `.modal-btn`): 13px, padding 6px 14px, min-height 40px, radius 11px, border `var(--border)`, color `var(--muted)`: `タグ付け`, `カテゴリ変更`, `プロジェクトに添付`, `削除` (inline color `#db7a5c`). Hover: accent border/bg `accent-soft`, text `var(--text)`.

### Edit clip modal (`#editModal`)

- Box width 420px content (466 outer), padding 22, title `クリップを編集`. Fields top→bottom: `タイトル` text input; `サムネイル` row (preview 72×72 + 1px border = 74×74 outer, radius 8, object-fit cover, hidden until URL; button `サムネイルを変更`, ghost; hidden file input `accept="image/*"`); `コメント` textarea rows 3; `カテゴリ` combobox + clear `×`; `タグ（Enterで追加）` chip box + input placeholder `タグを入力`; actions `キャンセル` (ghost) / `保存` (primary).
- Category clear `.cat-clear`: 34×34, radius 8, border 1px `var(--border)`, bg `surface`, color muted, 18px; hover border/color accent.
- Combobox suggestions (category and tag): absolute above input (`bottom:calc(100% + 6px); left:0; right:0; z-index:60`), grid gap 2, padding 6, max-height min(240px,30vh), overflow-y auto, radius 12, border 1px `border-strong`, bg `surface-raised`, shadow `var(--shadow)`; item padding 8px 10px, radius 8, 13px / line-height 1.35, color text, ellipsis; hover/active bg `accent-soft`. Category list = all registered category names; tag list = registered tags excluding already-added tags; filter case-insensitive substring. ArrowUp/Down cycle, Enter selects, Escape closes, click selects, outside mousedown closes; empty list closes.
- Edit tag chips `.tag-box`: flex wrap, gap 5, min-height 0. Effective `.tag` (because `--home-*` vars are unresolved outside `.layout`): inline-flex, center, gap 4, padding 3px 5px 3px 9px, radius 999px, transparent bg, no border (`border-style:none`), color `var(--text)` (`#f4f4f2`), 11px / line-height 1.2; remove button 18×18, radius 50%, transparent, 13px, currentColor. (Intended home-figma styling was 70% `--home-border` border, 10% `--home-accent` bg, `--home-muted` text, accent hover; it never resolves here.) Native port may implement the intended tinted chip or exact transparent effective style.
- Save payload: `{title: trim||null, comment: trim||null, category: trim||null, tags: editTags, thumbnail_url?}` → `PUT /clips/{id}`. Thumbnail selection reads as data URL and immediately `POST /uploads/thumbnail` `{data_url}` → `{url}`, sets pending thumbnail. Cancel/backdrop click closes; backdrop closes only if pointerdown started on backdrop. Escape closes only an open suggestion list, not the modal. No explicit double-click behavior.

### Upload modal (`#uploadModal`)

- No visible “add file” button exists on Home (`#addLocalBtn` absent from DOM); the modal opens only from file drop or `openUploadModal()` flow. Overlay dark: `rgba(0,0,0,.52)` (light: `rgba(63,63,63,.24)`), blur 8px, opacity 0→1 via `.is-open` (instant). Close removes `.is-open`, waits 180ms, then sets hidden.
- Dark box `.modal-box.wide`: width `min(680px,100%)` content (738px outer at 1510), max-height `min(760px,100vh-40px)`, padding 28px, border 1px `#514f4a`, radius 20px, bg `#232327`, color `#f4f3ee`, shadow `0 24px 64px rgba(0,0,0,.42)`, overflow-y auto. Title `ファイルをアップロード` 20px/650, letter-spacing `-0.02em`, margin-bottom 22.
- Drop zone `#uploadDropZone`: min-height 132px, flex column center, margin-bottom 20, padding 28px 24px, border 1px dashed `#8f8a80`, radius 14px, bg `rgba(255,255,255,.035)`, color `#b1ada1`; hover/focus-visible border `#d77a50`, bg `rgba(215,122,80,.12)`, color `#f4f3ee`. Text 14px / line-height 1.7 / letter-spacing .01em: `ここにファイルをドロップ、またはクリックして選択`. Action row flex center, gap 10, margin-top 12: `ファイルを選択`, `フォルダーを選択`, each min-width 132px, min-height 40px, padding 9px 18px, radius 10px, 13px/600, ghost border `#8f8a80`, transparent, color `#b1ada1`; hover border `#d77a50`, bg `rgba(215,122,80,.12)`, color `#d77a50`. Clicking drop zone (not a button) triggers file button.
- File types: upload file input has no `accept` filter and `multiple`; folder picker uses server dialog. Thumbnail upload accepts `image/*`. Wallpaper types are separate (`avif,bmp,gif,jpeg,jpg,png,webp`, ≤25MB).
- Bulk area `#uploadBulk` (hidden until files exist): three rows flex column gap 4 margin-bottom 8: `一括タグ（Enterで追加）` (chips box + input placeholder `タグを入力` + datalist), `一括カテゴリ` (input + datalist), `一括コメント` (button `.app-confirm-btn.upload-comment-toggle` with `icons/comment.svg` 14px + label `コメントを追加`/`コメントを編集`, min-height 34, padding 6 12, radius 9, border `border-strong`, 12px/650). Bulk chip spans have no dedicated chip CSS (plain inline spans with remove buttons); inputs use modal-input styles. Datalists contain all registered tags/categories.
- File list `#uploadFileList`: hidden when no files; otherwise max-height `min(300px,38vh)`, padding 4px 0, overflow-y auto, border-top/bottom 1px `rgba(143,138,128,.56)`. Row grid: `minmax(130px,1.2fr) minmax(155px,2fr) minmax(80px,0.7fr) auto 28px`, align center, gap 7, padding 10px 0, border-bottom `rgba(143,138,128,.42)`, font 13px. Columns: (1) name, 600, ellipsis, `#f4f3ee`; folder rows prefix `📁 `; (2) tag box (chips 11px, padding 1 7, radius 999, bg `accent-soft`, color muted, gap 3; remove × 12px) + input `タグを追加` (padding 4 6, radius 10, border `#8f8a80`, bg `rgba(24,24,27,.72)`, color `#f4f3ee`, 12px; focus border `#d77a50`, bg `#18181b`, ring 3px `rgba(215,122,80,.18)`); (3) category input placeholder `カテゴリ`, width auto, same field style; (4) comment button, 24px high, padding 2 8, radius 6, border `var(--border)`, 12px, icon 13px, label `追加`/`編集`; `.has-comment` bg `#d97957`, border accent, color `#1b1715`; (5) remove `×`, 28×28, radius 8, color `#b1ada1`, hover bg `rgba(215,122,80,.14)`, color `#d77a50`.
- Footer: with files, margin-top 22, padding-top 18, border-top 0 (home-figma removes border; `.upload-file-list` bottom border is separator), buttons `キャンセル` (ghost) and `保存` (`#uploadSave`: border/bg `#d77a50`, color `#18181b`, hover `#c56d49`). Empty state: file list hidden, footer margin-top 4, padding-top 0, no border. All upload-modal buttons min-height 40, padding 9 18, radius 10, 13px/600, active `scale:.96`.
- Duplicate confirm overlay `#uploadDuplicateConfirm`: absolute inset 0, z-index 5, flex center, padding 24, radius inherit, bg `rgba(12,12,14,.76)`, opacity/transform `.is-open`; inner `.app-confirm-card` width `min(390px,100%)`. Title `同じファイルが見つかりました`; message `「<name>」と同じファイルがすでに保存されています。\nアップロードを続行しますか？`; buttons `キャンセル` / `続行する`.
- Comment popup `#uploadCommentPopup`: same overlay at z-index 6; card width `min(420px,100%)`, single column. Title `コメントを追加`; message `保存するすべてのクリップにコメントを付けられます。`; textarea placeholder `コメントを入力…`, rows 4, padding 10 12, radius 9, border `border-strong`, bg `surface`, 13px/1.5; buttons `キャンセル` / `保存する`. Comment button label switches to `コメントを編集` when bulk comment non-empty; per-row button to `編集` when row comment non-empty.

### Project attach modal (`#projectAttachModal`)

- Box `.modal-box.wide.project-attach-box`: width `min(760px,100vw-32px)` content (806 outer at 1510), max-height `min(760px,100vh-32px)`, padding 22, radius 20, bg `surface-raised`, border `border-strong`, shadow `var(--shadow)`. Title `プロジェクトに添付` 18/700.
- Help `.project-attach-help`: margin -4px 0 18px, 13px/1.5 muted; initial text `選択したクリップを追加するプロジェクトを選択してください。`, updated to `${n}件のクリップを追加するプロジェクトを選択してください。`. Label `プロジェクトを検索`; input type search, placeholder `プロジェクト名で検索…`, full width.
- List `.project-attach-list`: grid `repeat(auto-fill,minmax(220px,1fr))`, gap 10, max-height `min(460px,52vh)`, margin-top 10, padding 2, overflow-y auto. Item: flex center, gap 10, min-width 0, min-height 72, padding 12, border 1px `var(--border)`, radius 12, bg `var(--surface)` (`#202231`), color `var(--text)`, text-align left; hover border accent, shadow `0 8px 20px rgba(0,0,0,.14)`, translateY(-1px) instant; focus-visible outline 2px accent offset 3; disabled opacity .6 cursor wait. Name 13px/1.35, 2-line clamp (fallback `（無題のプロジェクト）`); description 11px/1.3 muted 2-line clamp; state pill 10px/1, padding 5 7, radius 999, bg `accent-soft`, color muted, text `完了`/`進行中`; trailing plus `＋` 20px accent. Empty message `.project-attach-empty`: grid-column 1/-1, padding 24 12, 13px muted, center: `添付先のプロジェクトがありません。` / `検索条件に一致するプロジェクトがありません。` / `読み込み中…` / `読み込みに失敗しました。もう一度お試しください。`.
- Status `#projectAttachStatus`: min-height 1.4em, margin 10px 2px 0, 12px muted. Initial load `プロジェクトを読み込み中…`; loaded `${n}件のクリップを添付します。`; progress `${i+1} / ${n}件を添付中…`; partial `${ok}件を添付しました。${fail}件は添付できなかったため選択を残しています。`; load error `プロジェクトを読み込めませんでした。`. Footer single ghost button `キャンセル`.

### Confirmation popover, context menus, status

- `window.appConfirm(message, options)` creates/uses one fixed `.app-confirm-popover`: z-index 4000, width `min(360px,100vw-24px)`, hidden via `[hidden]`, open `.is-open` opacity 1/translateY(0) scale(1), closed opacity 0/translateY(8px) scale(.98). Positioned above anchor centered (`top = anchor.top - h - 10`), flips below (`anchor.bottom + 10`) if top < 12, clamped 12px margins; no anchor → viewport center. Default title `本当に削除しますか？`, message default `この操作は元に戻せません。`, cancel `キャンセル`, confirm `削除する`; cancel button focused on open; outside pointerdown cancels (unless disabled), Escape cancels (unless disabled), Tab trapped, focus restored on cancel. Confirm button label defaults `削除する`; deletion callers pass no custom title/label.
- Confirm card: grid 32px + 1fr, gap 12, padding 16, border 1px `color-mix(accent 58%, border-strong)`, radius 16, bg `color-mix(surface-raised 96%, accent-soft)`, shadow `0 18px 44px rgba(0,0,0,.36), 0 0 0 1px rgba(255,255,255,.03)`. Mark 30×30 circle, border 70% accent, accent `!`, 750. Title 15px/700, letter-spacing -.015em, margin 1px 0 5px. Message 12px/1.55 muted, pre-line. Actions grid-column 2, flex end, gap 8, margin-top 2. Buttons `.app-confirm-btn`: min-height 34, padding 6 12, border 1px `border-strong`, radius 9, transparent, 12px/650; hover accent border + `accent-soft`; submit bg accent, border accent, color `#1b1715`; active `scale:.96`.
- Generic `.ctx-menu` (category/tag): fixed at cursor, z-index 2000, min-width 120px, padding 4px, radius 10px, border 1px `var(--border)`, bg `var(--surface)` (`#202231`), shadow `0 4px 16px rgba(0,0,0,.12)`, opacity 0→1 rAF (instant). Item `.ctx-item`: block, width 100%, padding 8px 14px, radius 6px, transparent, 13px, color text, left/white-space nowrap; hover bg `accent-soft`, color accent. Click outside or right-click closes.
- Pin `.pin-ctx-menu`: same structure but codex-shell overrides radius 12px, border `border-strong`, bg `surface-raised`, shadow `var(--shadow)`; single item `ピン止めを解除`.
- No custom toast system on Home. Feedback: native `alert` for failures/partial failures, native `prompt` for batch tag/category, `appConfirm` popover for deletion, button label `保存中…`, copy `✓` 1.2s, project attach status line, remote banner, and sr-only `#appStatus` live region for update flows.
- Remote DB banner: `codex-shell.js` calls `GET /settings/remote-client`; if enabled, adds `body.remote-data-mode` and fixed bottom-right pill: right 16, bottom 16, z-index 1200, max-width `min(360px,100vw-32px)`, padding 7px 11px, radius 999px, border 1px `color-mix(accent 55%, border)`, bg `color-mix(surface 94%, accent)`, color text, 11px/1.3, shadow `0 8px 24px rgb(0 0 0 / 22%)`, pointer-events none; text `サーバーDB接続中：<server_label>` (label optional).
- Update prompt (shell, Home included): on load polls `GET /update/status` up to 24 attempts every 800ms; if `stage==="available"`, appConfirm anchored to profile avatar, title `Sparkleのアップデートがあります`, message `新しいバージョン v<latest> が利用できます。\n現在のバージョン: v<current>`, buttons `閉じる` / `アップデートする`, outside/Escape disabled, blocks replacement. Dismiss stores `sparkle.update.dismissedRelease`; confirm does `POST /update/download`, polls status every 800ms up to 180s, then `POST /update/apply`; failure shows `アップデートに失敗しました` with `設定を開く`.

## 5. Home Interaction & Data Behavior

### Load, refresh & polling

- Boot: `loadAll()` → `GET /settings/file_save_method` → focus `?clip_id=N` (scrollIntoView center + add `.command-palette-target` for 1800ms; no Home stylesheet defines it). `loadAll` fetches `/clips`, `/categories`, `/tags` in parallel (`cache:"no-store"`, `Accept: application/json`), dedupes concurrent calls unless `force`, builds `JSON.stringify({clips,categories,tags})` signature and skips all rendering if unchanged. On change: prune `selectedIds` to surviving clip ids, assign `_rand`, rebuild `catMap`, refresh sort visibility/label, render categories + grid. Failure shows backend-error empty state.
- Visibility: `visibilitychange` → visible calls `loadAll()` and, if sort enabled + `recent_opened`, `render()`.
- Focus: `window.focus` → same `loadAll()` + recent-opened re-render.
- Polling: `setInterval` 1000ms; does nothing when `document.visibilityState !== "visible"`; enforces minimum 1000ms between calls (5000ms when `body.remote-data-mode`); calls `loadAll()` (signature skips redraw). `recent_opened` is not re-sorted on poll unless `loadAll` sees changed data; visibility/focus do force the re-render.
- Resize: 150ms debounce; re-render only when column count changes.
- All API failures in polling are swallowed; no toast.

### Filtering, sorting, selection, click rules

- `matches(clip)`: AND of (a) `activeCategory` null or `catMap.get(clip.category_id) === activeCategory`; (b) every active tag exists in `clip.tags[].name`; (c) `favOnly` false or `clip.is_favorite`; (d) query: trimmed lowercase substring in `[title, comment, ...tagNames].join(" ").toLowerCase()` (does not search URL/category).
- Sort: unless `sparkle.legacySortEnabled === "true"`, always `date_desc`; otherwise `state.sortMode` (`date_desc`, `title`, `recent_opened`, `random`) as in §3. `recordOpened(id)` writes `Date.now()` into `clipOpenedAt[id]` and immediately re-renders only if sort enabled + `recent_opened`.
- Card body click (target not inside a button): if `suppressNextCardClick`, consume and return; if Shift/Ctrl/Meta → `toggleSelection(id)` (no open); if any selection exists → `clearSelection()` and return (first plain click only clears selection); otherwise if URL exists: `recordOpened(id)` then local `local://` → `POST /clips/{id}/open`, web URL → open in default browser (`window.open(url,"_blank","noopener")`). No URL → no-op. No double-click handler; double click = two single clicks (external browser/local open twice if no selection).
- Selection has no checkboxes. Shift/Ctrl/Meta+click toggles one card and adds/removes `.selected`; batch bar count updates. Selection persists across filter/search renders; hidden selected IDs still count and batch operations act on them; `loadAll` prunes only IDs deleted server-side.
- Rubber-band: left mousedown on `.main` empty area (not `.card`, button, select, input) starts; additive if Shift/Ctrl/Meta held. `.rubber-band`: fixed, z-index 9999, bg `rgba(220,122,92,.12)`, border 1.5px solid `var(--accent)`, radius 4. On mouseup: if dragged, clear selection unless additive, select every card whose rect overlaps band (inclusive), suppress the synthetic click; if no drag (blank click), clear selection unless additive. Escape cancels band and clears selection unless project-attach modal is open. Selection modifiers: Shift/Ctrl/Meta (Meta treated as Ctrl on Windows).
- Card buttons: pin toggles localStorage pin, updates `.on`, re-renders sidebar pins, bumps `pins_ts`; favorite optimistic toggle then `PATCH /clips/{id}/favorite` (rollback only on rejected fetch, not on non-OK HTTP; no re-render, so `favOnly` view keeps an unfavorited card until next render); copy resolves path then clipboard write + `✓` 1200ms (no error UI); explorer `POST /clips/{id}/explorer`; edit opens modal; delete calls `confirmDeletion("このクリップを削除します。", {anchor: card, immediate: event.shiftKey})` (Shift skips confirm), then `DELETE /clips/{id}`, removes from state/selection, renders; error alert `削除に失敗しました。`.
- Local path: `local://reference/<abs>` slices after prefix; `local://copy/<name>` calls `GET /clips/{id}/path` → `{path}`. Local filename is last `/` segment. `isLocalClip` = URL starts `local://`.

### Batch operations

- `batchTag()`: `prompt("追加するタグをカンマ区切りで入力してください：")`; split on `,` or `，`, trim, drop empties; clear selection; sequentially `PUT /clips/{id}` with `{tags: unique([...existingTagNames, ...newTags])}`; `loadAll({force:true})`; refresh pinned clip/project data; alert only if failures: `${ok}件成功、${fail}件失敗しました。`.
- `batchCategory()`: `prompt("カテゴリ名を入力してください（クリアするには空のままOKを押す）：\n\n既存のカテゴリ:\n" + names.join(", "))`; null cancels; empty/whitespace → `null`; clear selection; sequential `PUT /clips/{id}` `{category}`; reload + refresh pins; same partial-failure alert.
- `batchDelete(event)`: `confirmDeletion("${n}件のクリップを削除します。", {anchor: batchDelBtn, immediate: event.shiftKey})`; Shift skips confirm; clear selection; sequential `DELETE /clips/{id}`; `loadAll({force:true})`; refresh all pinned clips/projects; same partial-failure alert.
- `batchProjectBtn`: opens project attach modal for current `selectedIds` (requires non-empty and not busy).

### Edit modal behavior

- Open: fills title/comment/category name/tags from clip; thumbnail preview = `clip.thumbnail_url`; resets pending thumbnail; closes suggestions. Modal visible by removing `hidden`; no open animation.
- Thumbnail: file → `FileReader.readAsDataURL` → `POST /uploads/thumbnail` `{data_url}` → `{url}`; sets pending URL + preview; failure alert `画像のアップロードに失敗しました。`; input cleared.
- Tags: add on Enter or comma (uses highlighted suggestion value if active, else input text), trim, exact-match dedupe, clear input, close suggestions; Backspace on empty input pops last tag and reopens suggestions; remove chip × splices by index. Category input: focus/click/input opens suggestions, Arrow keys move, Enter selects highlighted, Escape closes; clear button empties input and closes suggestions.
- Save: `PUT /clips/{id}` JSON as above; success closes modal, `loadAll({force:true})`, refreshes pinned clip + projects; failure alert `更新に失敗しました。`. Cancel closes. Backdrop click closes only when pointerdown began on the backdrop. No Escape-to-close.

### Upload / drag-drop behavior

- Page drag: document dragenter/dragover with file payload increments depth and shows `#pageDropOverlay`; dragleave decrements; drop resets overlay and handles files; dragend/window blur reset. Drag events inside open upload modal are stopped from reaching document.
- Mode source: `#fileSaveMethod` loaded from `GET /settings/file_save_method` (defaults `"copy"` in app.js; pins.js fallback `"reference"`). Copy mode = upload file bytes / server copies folder; reference mode = store absolute path.
- Drop in reference mode: open modal; get paths via pywebview native dropped-file bridge or `File.path`; if none, fallback `POST /dialog/open-files`; `addReferenceFiles(entries)` dedupes by `refPath` within batch, checks duplicate against existing local clip (title==name and file_size==size), adds rows.
- Drop in copy mode: `POST /dialog/inspect-paths` `{paths}` → entries; open modal; folder entries go through `addFolderEntry` (dedupe folderPath, duplicate check, if folder size > 1 GiB and mode copy confirm title `フォルダが1GBを超えています` / message `本当にコピーモードのまま続行しますか？フォルダ「<name>」が1GBを超えています。` / buttons キャンセル・続行する); plain files (excluding folder paths) go through `addUploadFiles` (skip same name+size already in list; duplicate check; push).
- File button: reference mode → `POST /dialog/open-files` then add; copy mode → native `<input type=file multiple>` change → `addUploadFiles`. Folder button → `POST /dialog/open-folder` → `{path,name?,size?}` → `addFolderEntry` (dialog failure alerts `ファイル選択ダイアログを開けませんでした。サーバーが起動しているか確認してください。` / `フォルダー選択ダイアログを開けませんでした。…`).
- Duplicate check `findExistingClipMatch(name,size)`: local clip with `title===name && file_size===size`; if size null no match. Confirm overlay as §4; cancel skips that file; confirm continues.
- Per-row inputs: tags add on Enter/comma (trim, exact dedupe, rerender list), remove chip; category input updates `u.category`; comment button opens comment popup for that row; remove × splices row and rerenders. Bulk tag input adds on Enter/comma, Backspace on empty pops last; bulk category input updates state; bulk comment toggle opens comment popup for bulk.
- Save: disabled guard; button text `保存中…`, disabled + aria-busy; sequential per row: `mergedTags = unique([...bulkTags, ...row.tags])`; `cat = row.category || bulkCategory`; `comment = row.comment.trim() || bulkComment`. Folder+copy → `POST /clips/local/copy-path` `{path,title,comment:comment||null,category:cat||null,tags:mergedTags.join(",")}`; folder+reference → `POST /clips/local/reference` `{file_path,title,comment,category,tags}`; `refPath` → same `/clips/local/reference`; File object copy → `POST /clips/local` multipart FormData (`file`, `comment`, `tags` if nonempty, `category` if nonempty). Restore button; close modal; `loadAll({force:true})`; if failures alert `${ok}件成功、${fail}件失敗しました。\n<details>`.
- Close: cancel, backdrop click (if duplicate confirm active, cancels confirm instead), Escape (if target inside duplicate confirm, cancels confirm; else closes modal). Closing resets upload files/bulk tags, hides comment popup/duplicate confirm, clears `.has-upload-files`, waits 180ms before hidden and focus restore. Modal open resets all fields, focuses cancel button.

### Project attach behavior

- Open: captures selected count and focus; resets search/list; help/status as §4; shows modal; focuses search next frame; `GET /projects`; populates list; `renderProjectAttachList` filters `name`/`description` by trimmed `toLocaleLowerCase()` substring. Search input re-filters live. Modal cancels on cancel button, backdrop click, Escape (document listener; selection Escape handler returns early while modal open).
- Attach: click item → guard busy/valid id; if no selection close; set busy (disable search/buttons, aria-busy); sequential `POST /projects/{projectId}/clips/{clipId}` (`Accept: application/json`); track successes/failures; remove only successful ids from selection; update batch bar; `loadAll({force:true})` (failure swallowed) + `render()`; refresh pinned clips + projects; unset busy; if no failures close modal; else keep modal open with status and re-render list. No parallel attach.

### Pins behavior

- Stored in localStorage `pins` as ordered `[{id,type:"clip"|"note"|"project",order,name?,counts?}]`; `pins_ts` timestamp bumped on every change to trigger cross-tab `storage` sync (`pins` or `pins_ts` re-renders sidebar). Add pushes with `order=pins.length`; remove filters and reindexes. Metadata (name, project counts) remembered into pins localStorage after fetch.
- Init: missing name/project counts are hydrated with `fetchPinData` before first `renderSidebarPins`; then render. Render hides section if no pins; row drag reorders by `clientY` relative to target midpoint, removes source then inserts before/after target, reindexes, saves, re-renders, bumps timestamp. Click opens: clip → fetch `/clips/{id}`, local → `POST /clips/{id}/open`, web → external open, missing/no URL → `/Home`; note → `/Note?id=`; project → `/Projects?id=`. Hover shows tooltip after fetch; mouseleave/click hides; right-click pin menu removes pin, syncs all `[data-pin]` buttons, re-renders, bumps timestamp. `openSettings()` navigates `/Settings`; sidebar links are real anchors to `/Home`, `/Notes`, `/Projects`, `/Profile`, `/Settings`.
- Pin data fetch: `/clips/{id}`, `/notes/{id}`, `/projects/{id}`; for project also `/clips?project_id=`, `/tasks?project_id=`, `/notes?project_id=` in parallel. Cached in memory with revision invalidation; refresh pinned on edit/delete/batch/attach.

### Navigation, swipe & shell utilities

- Route order Home(0) → Notes(1) → Projects(2), looping. Horizontal trackpad swipe (desktop host with pywebview bridge): wheel deltaX only, ignore momentum/zero/ctrl/meta/shift/alt/defaultPrevented, ignored targets (`.sidebar`, `.window-controls`, `.window-drag-region`, open `.modal`/`.app-confirm-popover`, inputs, textareas, selects, buttons, links, contenteditable, `[data-no-page-swipe]`, or horizontal scroll parent); require `|x| > |y| * 1.2`; accumulate same-sign deltaX (line=16px, page=innerWidth); threshold 96px. Negative deltaX (left swipe) advances +1 (Home→Notes→Projects→Home), positive goes -1. Marker stored in sessionStorage `sparkle.pageTransition` (valid 2000ms) for 240ms fade classes (animations disabled by static override). Sidebar clicks mark forward/back. Shift+click sidebar links prevented from opening external browser and navigates in-app.
- Update status flow described in §4. Ctrl/Cmd zoom blocked globally. Autocomplete forced `off` on all form/input/textarea/select elements via MutationObserver. Clipboard copy event routed through native bridge when available (mostly irrelevant to Home).
- Copy/status: `window.sparkleCopyText`; Home copy button uses `navigator.clipboard.writeText` directly (native fallback only in codex-shell copy event).

### Keyboard shortcuts (Home)

| Key / modifier | Action |
|---|---|
| Shift / Ctrl / Meta + card click | Toggle card selection; does not open |
| Shift + click delete (card or batch bar) | Delete immediately without confirmation |
| Shift / Ctrl / Meta + drag on blank area | Additive rubber-band selection |
| Escape | Close project attach modal if open; else cancel rubber band + clear selection (when no modal); closes open upload modal (or duplicate confirm first); closes edit combobox suggestions; closes confirm popover unless disabled; closes search suggestions; cancels comment popup |
| Enter / `,` | Add tag in edit/tag inputs (Enter selects highlighted suggestion in edit combobox); in search commits typed/active history item and blurs |
| Backspace (empty tag input) | Remove last tag chip |
| ArrowUp / ArrowDown | Cycle edit combobox suggestions; cycle search history suggestions (wraps) |
| Tab / Shift+Tab | Trapped inside open modal/confirm; wraps first↔last |
| Ctrl/Cmd + `+ - = _ 0`, Ctrl/Cmd+wheel | Blocked (no zoom) |
| Ctrl/Cmd+C | Copy selected text via native bridge/clipboard fallback |
| Enter in edit title/comment/category | No save shortcut; only combobox Enter handling |

No Ctrl+F/Ctrl+A/Delete/Ctrl+Z/command-palette shortcut is bound on Home; `command-palette.css/js` are not loaded by `index.html`.

### API endpoints used by Home / shell

| Method & path | Trigger / purpose |
|---|---|
| GET `/clips`, `/categories`, `/tags` | `loadAll` (initial, poll, focus, visibility, post-mutation) |
| GET `/settings/file_save_method` | Initial load → `"copy"`/`"reference"` |
| PATCH `/clips/{id}/favorite` | Favorite toggle (optimistic) |
| PUT `/clips/{id}` | Edit save; batch tag; batch category |
| DELETE `/clips/{id}` | Single delete; batch delete; category/tag delete uses `/categories/{id}` / `/tags/{id}` |
| POST `/uploads/thumbnail` | Edit thumbnail upload `{data_url}` → `{url}` |
| POST `/clips/{id}/explorer` | Local card explorer button |
| POST `/clips/{id}/open` | Local card click / local pin click |
| GET `/clips/{id}/path` | Resolve `local://copy/` path for copy button |
| GET `/clips/{id}/text-preview` | Local text card preview `{preview}` |
| GET `/clips/{id}`, `/notes/{id}`, `/projects/{id}` (+ `?project_id=` lists) | Pin hydration/tooltips/refresh |
| GET `/projects` | Project attach modal |
| POST `/projects/{projectId}/clips/{clipId}` | Attach one selected clip (sequential) |
| DELETE `/categories/{id}`, `/tags/{id}` | Context-menu managed deletion |
| POST `/clips/local` | Upload copy-mode file (multipart) |
| POST `/clips/local/reference` | Reference file or folder `{file_path,...}` |
| POST `/clips/local/copy-path` | Copy-mode folder `{path,...}` |
| POST `/dialog/open-files`, `/dialog/open-folder`, `/dialog/inspect-paths` | Native pickers / dropped path classification |
| GET `/profile` | Sidebar avatar `icon_url` + `username` (fallback `ユーザー`, truncated 15) |
| GET `/settings/remote-client` | Remote DB banner |
| GET `/plugins/active-theme` | Plugin theme sync |
| GET `/update/status`, POST `/update/download`, POST `/update/apply` | Shell update prompt/apply |

### localStorage / sessionStorage keys

| Key | Shape / purpose |
|---|---|
| `clipSearchHistory` | JSON string[] max 30, newest first |
| `clipSortMode` | `date_desc` default, `title`, `recent_opened`, `random` |
| `sparkle.legacySortEnabled` | `"true"` shows sort dropdown; default off |
| `clipOpenedAt` | JSON map `{clipId: epochMs}` for `recent_opened` |
| `pins` / `pins_ts` | Ordered pin array / sync timestamp |
| `sparkle.sidebar.collapsed` | `"true"` / `"false"` |
| `sparkle.plugin-theme.cache.v1` | Cached normalized plugin theme |
| `sparkle.appearance.wallpaper` / `.preview` | Custom wallpaper settings / preview data URL (full image in IndexedDB `sparkle-appearance` store `assets` key `background`) |
| `sparkle.update.dismissedRelease` | Latest dismissed version tag |
| `sparkle.pageTransition`, `sparkle.pageSwipePhysicalGesture` (sessionStorage) | Navigation fade marker / swipe inertia latch |

## 6. Effective-Style Quirks to Preserve or Deliberately Fix

- Static mode kills all animations/transitions; `.sticky-header` is not sticky and its scroll-state rules are dead on Home; `.page-scrolled` sidebar hide is dead (overridden to stay visible); `.section-heading` is hidden.
- Sort control is absent by default; `#favOnly` and `#addLocalBtn` are referenced in CSS but absent from `index.html`/`app.js`. Upload modal opens only through drag-drop. Edit-tag home styling and edit thumbnail placeholder fail because `--home-*` vars are scoped to `.home-page .layout` while modals live outside it.
- Sort trigger is 58px tall in single-row desktop because `min-height:40px` is content-box; at ≤1440px it becomes 40px border-box and full-row. Search input retains a legacy normal-state shadow (`0 8px 24px rgba(0,0,0,.08)`) and loses it on focus; Home has no focus ring on search (only dimming overlay).
- `.main` uses standard `scrollbar-width:thin` with `scrollbar-color:rgba(255,255,255,.20) transparent !important`; Chromium's thin scrollbar consumes ~10px and narrows grid/search when content overflows. Document/layout/sidebar scrollbars are hidden; search-suggest and pins use 8px custom scrollbars.
- No selection checkboxes, no category badge, no file badge, no card lift, no double-click action, no edit-modal Escape close, no visible upload button. Enter in search may commit typed text instead of arrow-highlighted history because app.js's Enter handler hides suggestions before search-history.js's handler runs (click selection works reliably). Favoriting with `favOnly` active does not immediately remove the card until next render.
- Collapsed sidebar has no pin-specific styling (50px rows, names clipped to ~6px); consider icon-only pins in the native port. Light theme is defined in CSS but forced off at runtime; if exposed later, Home's category pills and `#363845` search border are hard-coded dark-oriented colors.
