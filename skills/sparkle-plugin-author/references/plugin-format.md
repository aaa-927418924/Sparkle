# Sparkle native plugin package format (Rust plugins, API v1)

Sparkle Native (Rust edition, app version 0.5.0+) loads **Rust plugins** only.
Legacy HTML plugins from the Python/WebView2 edition (API v1–v5) are not
compatible and are never executed. They are listed in Settings → Plugins as
`旧HTML形式（要移植）` until ported.

The distributable is a ZIP whose root (or single top-level folder) contains
`manifest.json`. Import it from Settings → Plugins → `ZIPをインポート`.
Installed packages live in `%APPDATA%\Sparkle\plugins\<id>\`.

## manifest.json

```json
{
  "id": "ocean-night",
  "name": "Ocean Night",
  "version": "1.0.0",
  "api_version": 1,
  "engine": "rust",
  "type": "theme",
  "description": "A deep blue theme.",
  "entry": "plugin.dll",
  "enabled": true
}
```

| Field | Required | Notes |
|---|---|---|
| `id` | yes | Lowercase ASCII letters, digits, `-`, `_`. Becomes the install folder name. |
| `name` | yes | Display name in Settings. |
| `version` | yes | Free-form version string. |
| `api_version` | yes | `1`. |
| `engine` | yes | Must be `"rust"`. Missing or any other value is treated as a legacy HTML plugin. |
| `type` | yes | `"theme"` or `"feature"`. |
| `entry` | feature only | DLL file name relative to the package root (default `"plugin.dll"`). Path separators and `..` are rejected. |
| `description` | no | Shown in package listings. |
| `enabled` | no | Defaults to `true`. The user can toggle native plugins from the Settings list; disabled IDs are stored in `native-state.json` (`disabled_plugins`). |

Unknown fields are ignored. `permissions`, `contributes`, `panel_display` and
`api_version` 2–5 semantics from the legacy HTML format have no meaning here.

## Theme plugin

Files: `manifest.json` (`"type": "theme"`, `"engine": "rust"`) + `theme.json`.

```json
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
```

- Colors are `#RRGGBB` or `#RRGGBBAA` (A = opacity).
- Omitted tokens keep the built-in Catppuccin-style dark palette values.
- `background` luminance decides `dark` vs `light` (luminance below 128 = dark).
- Mapping: `background` → window/main background; `sidebar` → sidebar and title bar;
  `surface` → plain surface; `surfaceRaised` → raised cards/panels; `surfaceHover` /
  `surfaceActive` → hover/active states; `border` / `borderStrong` → outlines;
  `text`, `muted` → copy; `accent` / `accentSoft` → accent & soft accent (soft
  defaults to accent at alpha 41); `danger` → destructive actions.
- Applied when selected in Settings → Theme (`appearance_theme` setting holds the
  plugin ID; `"catppuccin"` is the built-in default).
- No CSS is injected into the host UI. Legacy `plugin-pages.css` is ignored.

## Feature plugin (C ABI v1)

Files: `manifest.json` (`"type": "feature"`, `"engine": "rust"`, optional
`"entry"`) + the compiled DLL.

Required exports, all `extern "C"`:

```rust
#[no_mangle]
pub extern "C" fn sparkle_plugin_abi_version() -> u32 { 1 }

#[no_mangle]
pub extern "C" fn sparkle_plugin_panel() -> *const std::ffi::c_char { /* static CString */ }
```

- `sparkle_plugin_abi_version()` must return `1`.
- `sparkle_plugin_panel()` returns a pointer to a NUL-terminated UTF-8 JSON
  object: `{"title": "<heading>", "body": "<text>"}`. `body` may contain `\n`
  and is word-wrapped by the host. HTML is not interpreted.
- The host calls `sparkle_plugin_panel()` once when the user opens the plugin
  from Settings → Plugins (clicking the plugin row). The result is cached per
  visit.
- The DLL is loaded with the OS loader and kept mapped until process exit, so
  plugin global state (e.g. `OnceLock`) persists and the file stays locked.
- Errors (missing DLL, missing symbol, ABI mismatch, non-JSON response) are
  shown in the panel frame as red text.
- Legacy APIs (permission bridge, clip/project/note/task/AI/OAuth helpers,
  `panel.html` sandbox messaging) do not exist in ABI v1. Feature plugins do
  their own work in Rust and return the rendered result as panel text.

Minimal `Cargo.toml`:

```toml
[package]
name = "sparkle-plugin-example"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]
```

## Import validation

ZIP import (Settings → Plugins → `ZIPをインポート`) expands via PowerShell
`Expand-Archive` into a temporary folder under the plugins directory, then:

1. Finds `manifest.json` at the ZIP root or in a single top-level folder.
2. Parses it as JSON.
3. Rejects the package unless `"engine": "rust"` (legacy HTML packages get a
   message pointing at `skills/sparkle-plugin-author/SKILL.md`).
4. Validates `id` (`[a-z0-9_-]+`), replaces an existing install of the same ID,
   and moves the package to `plugins/<id>/`.

## Security and portability

- Never embed credentials, API keys, tokens, user names or machine-specific
  absolute paths in a package.
- A feature plugin runs in-process with the user's privileges; review the
  source before importing unknown DLLs.
