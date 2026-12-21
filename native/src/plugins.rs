use crate::gfx::Color;
use crate::paths;
use crate::theme::Theme;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: String,
    pub enabled: bool,
    /// Legacy HTML plugin (Python/WebView2 era). Not executable in the native app.
    pub legacy: bool,
}

/// Scan installed plugins. Native (Rust) plugins are directories with a
/// `manifest.json` whose `"engine"` is `"rust"`. Older HTML plugins are still
/// listed so the user can see what needs porting, but they are marked legacy.
pub fn scan_plugins() -> Vec<PluginInfo> {
    let mut out = Vec::new();
    let root = paths::plugins_dir();
    let Ok(entries) = std::fs::read_dir(&root) else { return out };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let manifest_path = dir.join("manifest.json");
        let Ok(text) = std::fs::read_to_string(&manifest_path) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("unknown").to_string();
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string();
        let version = v.get("version").and_then(|x| x.as_str()).unwrap_or("0.0.0").to_string();
        let kind = v
            .get("type")
            .and_then(|x| x.as_str())
            .unwrap_or(if dir.join("theme.json").exists() { "theme" } else { "feature" })
            .to_string();
        let engine = v.get("engine").and_then(|x| x.as_str()).unwrap_or("html");
        let legacy = engine != "rust";
        let enabled = !legacy && v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
        out.push(PluginInfo { id, name, version, kind, enabled, legacy });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Panel payload returned by a native Rust feature plugin
/// (`sparkle_plugin_panel` -> UTF-8 JSON `{"title": "...", "body": "..."}`).
#[derive(Clone, Debug)]
pub struct PluginPanel {
    pub title: String,
    pub body: String,
}

fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Load and call a native Rust feature plugin's panel entry point.
///
/// ABI v1 (all symbols `extern "C"`):
/// - `u32 sparkle_plugin_abi_version()` -> must return 1
/// - `const char* sparkle_plugin_panel()` -> NUL-terminated UTF-8 JSON
pub fn load_plugin_panel(id: &str) -> Result<PluginPanel, String> {
    if !valid_plugin_id(id) {
        return Err("プラグインIDが不正です".into());
    }
    let dir = paths::plugins_dir().join(id);
    let manifest_text = std::fs::read_to_string(dir.join("manifest.json"))
        .map_err(|_| "manifest.json が見つかりません".to_string())?;
    let manifest: serde_json::Value =
        serde_json::from_str(&manifest_text).map_err(|e| format!("manifest.json が不正です: {e}"))?;
    if manifest.get("engine").and_then(|x| x.as_str()) != Some("rust") {
        return Err("旧HTMLプラグインはRustネイティブ版では実行できません。SKILL.md の移植方法を参照してください。".into());
    }
    let entry = manifest.get("entry").and_then(|x| x.as_str()).unwrap_or("plugin.dll");
    if entry.contains('/') || entry.contains('\\') || entry.contains("..") {
        return Err("entry にパス区切りは使えません".into());
    }
    let dll = dir.join(entry);
    if !dll.exists() {
        return Err(format!("プラグイン本体 {} が見つかりません", entry));
    }
    unsafe {
        let lib = libloading::Library::new(&dll).map_err(|e| format!("DLLを読み込めません: {e}"))?;
        let abi_fn: libloading::Symbol<unsafe extern "C" fn() -> u32> = lib
            .get(b"sparkle_plugin_abi_version\0")
            .map_err(|_| "sparkle_plugin_abi_version がエクスポートされていません".to_string())?;
        let abi = abi_fn();
        if abi != 1 {
            return Err(format!("未対応のプラグインABI v{abi} です（対応: v1）"));
        }
        let panel_fn: libloading::Symbol<unsafe extern "C" fn() -> *const std::ffi::c_char> = lib
            .get(b"sparkle_plugin_panel\0")
            .map_err(|_| "sparkle_plugin_panel がエクスポートされていません".to_string())?;
        let ptr = panel_fn();
        if ptr.is_null() {
            return Err("プラグインが空のパネルを返しました".into());
        }
        let text = std::ffi::CStr::from_ptr(ptr)
            .to_str()
            .map_err(|_| "パネル応答がUTF-8ではありません".to_string())?
            .to_string();
        // Keep the DLL mapped for the lifetime of the process (plugins may hold
        // global state; unloading a Rust cdylib can also be unsafe).
        std::mem::forget(lib);
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("パネル応答がJSONではありません: {e}"))?;
        let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("プラグイン").to_string();
        let body = v.get("body").and_then(|x| x.as_str()).unwrap_or("").to_string();
        Ok(PluginPanel { title, body })
    }
}

fn parse_color(v: &serde_json::Value) -> Option<Color> {
    let s = v.as_str()?.trim();
    let hex = s.strip_prefix('#')?;
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Color::rgb(rgb)),
        8 => Some(Color::rgba((rgb >> 24) as u8, (rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)),
        _ => None,
    }
}

/// Custom theme: Catppuccin base text/card colors with the translucent
/// surfaces used by the legacy custom-wallpaper theme.
pub fn custom_theme() -> Theme {
    let mut t = Theme::dark();
    t.bg = Color::rgba(36, 39, 58, 107);
    t.sidebar_bg = Color::rgba(32, 34, 49, 158);
    t.surface = Color::rgba(32, 34, 49, 189);
    t.surface_raised = Color::rgba(32, 34, 49, 189);
    t.surface_hover = Color::rgba(42, 45, 64, 204);
    t.surface_active = Color::rgba(54, 58, 79, 214);
    t.titlebar_bg = Color::rgba(32, 34, 49, 158);
    t.home_bg = t.bg;
    t.notes_panel = t.surface;
    t.notes_card = t.surface_raised;
    t.home_card = t.surface_raised;
    t
}

/// Path of the pre-rendered (cropped/blurred) custom wallpaper, falling back
/// to the original uploaded wallpaper when no render cache exists yet.
pub fn custom_wallpaper_render_path(settings: &HashMap<String, String>) -> Option<std::path::PathBuf> {
    let uploads = crate::paths::uploads_dir();
    if let Some(name) = settings.get("custom_wallpaper_render").filter(|s| !s.is_empty()) {
        let p = uploads.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    let name = settings.get("custom_wallpaper").filter(|s| !s.is_empty())?;
    let p = uploads.join(name);
    if p.is_file() { Some(p) } else { None }
}

/// Resolve the active theme from settings. `appearance_theme` holds either
/// "catppuccin" (built-in dark) or the ID of an enabled Rust theme plugin whose
/// package contains `theme.json`.
pub fn resolve_theme(settings: &HashMap<String, String>, disabled: &HashSet<String>) -> Theme {
    let mut theme = Theme::dark();
    let active = settings.get("appearance_theme").map(|s| s.as_str()).unwrap_or("catppuccin");
    if active == "custom" {
        return custom_theme();
    }
    if active.is_empty() || active == "catppuccin" || disabled.contains(active) {
        return theme;
    }
    let dir = paths::plugins_dir().join(active);
    let Ok(manifest_text) = std::fs::read_to_string(dir.join("manifest.json")) else { return theme };
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&manifest_text) else { return theme };
    if manifest.get("engine").and_then(|x| x.as_str()) != Some("rust") {
        return theme;
    }
    let Ok(theme_text) = std::fs::read_to_string(dir.join("theme.json")) else { return theme };
    let Ok(theme_v) = serde_json::from_str::<serde_json::Value>(&theme_text) else { return theme };
    let Some(colors) = theme_v.get("colors").and_then(|c| c.as_object()) else { return theme };
    let get = |key: &str| colors.get(key).and_then(parse_color);
    if let Some(c) = get("background") {
        theme.bg = c;
        theme.home_bg = c;
        let r = c.r() as u32;
        let g = c.g() as u32;
        let b = c.b() as u32;
        theme.dark = (r * 299 + g * 587 + b * 114) / 1000 < 128;
    }
    if let Some(c) = get("sidebar") {
        theme.sidebar_bg = c;
        theme.titlebar_bg = c;
    }
    if let Some(c) = get("surface") {
        theme.surface = c;
    }
    if let Some(c) = get("surfaceRaised") {
        theme.surface_raised = c;
        theme.surface = c;
        theme.home_card = c;
        theme.notes_card = c;
    }
    if let Some(c) = get("surfaceHover") {
        theme.surface_hover = c;
        theme.sidebar_hover_bg = c;
    }
    if let Some(c) = get("surfaceActive") {
        theme.surface_active = c;
        theme.sidebar_active_bg = c;
        theme.home_active = c;
    }
    if let Some(c) = get("border") {
        theme.border = c;
        theme.home_border = c;
    }
    if let Some(c) = get("borderStrong") {
        theme.border_strong = c;
    }
    if let Some(c) = get("text") {
        theme.text = c;
        theme.home_text = c;
        theme.notes_text = c;
        theme.sidebar_text = c;
    }
    if let Some(c) = get("muted") {
        theme.muted = c;
        theme.home_muted = c;
        theme.notes_muted = c;
    }
    if let Some(c) = get("accent") {
        theme.accent = c;
        theme.home_accent = c;
        theme.accent_soft = c.with_alpha(41);
    }
    if let Some(c) = get("accentSoft") {
        theme.accent_soft = c;
    }
    if let Some(c) = get("danger") {
        theme.danger = c;
    }
    theme
}

/// Remove an installed plugin directory (legacy folders can always be
/// deleted; a loaded Rust DLL may be locked until the next restart).
pub fn remove_plugin(id: &str) -> Result<(), String> {
    if !valid_plugin_id(id) {
        return Err("プラグインIDが不正です".into());
    }
    let dir = paths::plugins_dir().join(id);
    if !dir.exists() {
        return Ok(());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| format!("削除できませんでした（DLLが使用中の可能性があります）: {e}"))
}

/// WordPress-style "open folder" helper for the plugins directory.
pub fn plugins_dir_path() -> std::path::PathBuf {
    let dir = paths::plugins_dir();
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Import a native Rust plugin ZIP into the user plugin directory using
/// PowerShell's built-in archive extraction. Returns the plugin display name.
pub fn import_zip(zip_path: &Path) -> Result<String, String> {
    import_zip_to(zip_path, &paths::plugins_dir())
}

pub fn import_zip_to(zip_path: &Path, root: &Path) -> Result<String, String> {
    let text = zip_path.to_string_lossy().to_string();
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join(format!("._import-{}", std::process::id()));
    if tmp.exists() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let status = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                text.replace('\'', "''"),
                tmp.to_string_lossy().replace('\'', "''")
            ),
        ])
        .status()
        .map_err(|e| e.to_string())?;
    let cleanup = |tmp: &Path| {
        let _ = std::fs::remove_dir_all(tmp);
    };
    if !status.success() {
        cleanup(&tmp);
        return Err("ZIPを展開できませんでした".into());
    }
    // Support both `manifest.json` at ZIP root and a single top-level folder.
    let mut base = tmp.clone();
    if !base.join("manifest.json").exists() {
        if let Ok(mut entries) = std::fs::read_dir(&tmp) {
            if let Some(first) = entries.next().and_then(|e| e.ok()).map(|e| e.path()) {
                if first.is_dir() && first.join("manifest.json").exists() {
                    base = first;
                }
            }
        }
    }
    let manifest_path = base.join("manifest.json");
    let manifest_text = std::fs::read_to_string(&manifest_path).map_err(|_| "manifest.jsonが見つかりません".to_string())?;
    let v: serde_json::Value = serde_json::from_str(&manifest_text).map_err(|e| format!("manifest.jsonが不正です: {e}"))?;
    let engine = v.get("engine").and_then(|x| x.as_str()).unwrap_or("");
    if engine != "rust" {
        cleanup(&tmp);
        return Err("旧HTMLプラグインはRustネイティブ版では動作しません。skills/sparkle-plugin-author/SKILL.md の移植方法を参照してください。".into());
    }
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("unknown").to_string();
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') {
        cleanup(&tmp);
        return Err("プラグインIDが不正です（英小文字・数字・-・_ のみ）".into());
    }
    let dest = root.join(&id);
    if dest.exists() {
        let _ = std::fs::remove_dir_all(&dest);
    }
    if base == tmp {
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    } else {
        std::fs::rename(&base, &dest).map_err(|e| e.to_string())?;
        cleanup(&tmp);
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_zip(dir: &Path, name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let src = dir.join(format!("src-{name}"));
        let _ = std::fs::remove_dir_all(&src);
        std::fs::create_dir_all(&src).unwrap();
        for (file, content) in files {
            std::fs::write(src.join(file), content).unwrap();
        }
        let zip = dir.join(format!("{name}.zip"));
        let _ = std::fs::remove_file(&zip);
        let status = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Compress-Archive -Path '{}' -DestinationPath '{}' -Force",
                    src.join("*").to_string_lossy(),
                    zip.to_string_lossy()
                ),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "Compress-Archive failed");
        zip
    }

    #[test]
    fn zip_import_accepts_rust_plugin_and_rejects_legacy_html() {
        let dir = std::env::temp_dir().join(format!("sparkle-plugin-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("plugins");
        std::fs::create_dir_all(&root).unwrap();

        let rust_manifest = r#"{"id":"ocean-night","name":"Ocean Night","version":"1.0.0","api_version":1,"engine":"rust","type":"theme"}"#;
        let theme = r##"{"colors":{"background":"#101820"}}"##;
        let zip = make_zip(&dir, "rust-theme", &[("manifest.json", rust_manifest), ("theme.json", theme)]);
        let name = import_zip_to(&zip, &root).unwrap();
        assert_eq!(name, "Ocean Night");
        assert!(root.join("ocean-night").join("manifest.json").exists());
        assert!(root.join("ocean-night").join("theme.json").exists());

        let legacy_manifest = r#"{"id":"ai-chat","name":"AI Chat","version":"3.2.9","api_version":5,"type":"feature"}"#;
        let legacy_zip = make_zip(&dir, "legacy", &[("manifest.json", legacy_manifest), ("panel.html", "<html></html>")]);
        let err = import_zip_to(&legacy_zip, &root).expect_err("legacy HTML plugin must be rejected");
        assert!(err.contains("SKILL.md"), "unexpected error: {err}");
        assert!(!root.join("ai-chat").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_import_rejects_invalid_id() {
        let dir = std::env::temp_dir().join(format!("sparkle-plugin-test-id-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("plugins");
        std::fs::create_dir_all(&root).unwrap();
        let manifest = r#"{"id":"Bad Id!","name":"Bad","version":"1.0.0","engine":"rust","type":"theme"}"#;
        let zip = make_zip(&dir, "bad", &[("manifest.json", manifest)]);
        assert!(import_zip_to(&zip, &root).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
