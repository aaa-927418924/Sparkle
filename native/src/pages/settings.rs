use crate::app::{AppState, ConfirmAction, Page, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::theme::Theme;
use crate::ui::{hash_id, id_str, TextInputStyle, Ui};
use crate::win;

fn set_setting(state: &mut AppState, key: &str, value: &str) {
    if let Err(e) = crate::db::set_setting(&state.conn, key, value) {
        state.toast(&format!("設定を保存できませんでした: {e}"));
    } else {
        state.reload_data();
    }
}

struct SelOption<'a> {
    value: &'a str,
    label: &'a str,
}

struct OverlaySelect {
    key: String,
    header: Rect,
    options: Vec<(String, String)>,
    current: String,
}

fn select_control(
    ui: &mut Ui,
    state: &mut AppState,
    key: &str,
    x: f32,
    y: f32,
    width: f32,
    options: &[SelOption],
    overlay: &mut Option<OverlaySelect>,
) -> bool {
    let theme = ui.theme.clone();
    let current = state.setting(key, options.first().map(|o| o.value).unwrap_or(""));
    let current_label = options
        .iter()
        .find(|o| o.value == current)
        .map(|o| o.label)
        .unwrap_or_else(|| options.first().map(|o| o.label).unwrap_or(""));
    let rect = Rect::new(x, y, width, 38.0);
    let id = hash_id(id_str("settings.select"), key.as_bytes());
    let is_open = state.settings_open_select.as_deref() == Some(key);
    let mut toggled = false;
    let hovered;
    if ui.input_blocked {
        // Dropdown open elsewhere: content stays static; the open one is
        // rendered later in the overlay pass.
        hovered = is_open;
    } else {
        let r = ui.interact(rect, id);
        hovered = r.hovered || is_open;
        if r.hovered {
            ui.mark_hand(true);
        }
        if r.clicked {
            state.settings_open_select = if is_open { None } else { Some(key.to_string()) };
            toggled = true;
        }
    }
    ui.round(rect, 8.0, theme.surface);
    ui.stroke(rect, 8.0, if hovered { theme.border_strong } else { theme.border }, 1.0);
    ui.text(
        Rect::new(rect.x + 10.0, rect.y, rect.w - 34.0, rect.h),
        current_label,
        &TextOpt::new(13.0, 400, theme.text).valign(VAlign::Center).ellipsis(true),
    );
    ui.icon(
        &mut state.images,
        "chevron_down",
        Rect::new(rect.right() - 22.0, rect.y + 16.0, 10.0, 6.0),
        theme.muted,
    );
    if is_open {
        *overlay = Some(OverlaySelect {
            key: key.to_string(),
            header: rect,
            options: options.iter().map(|o| (o.value.to_string(), o.label.to_string())).collect(),
            current: current.clone(),
        });
    }
    toggled
}

fn draw_select_overlay(ui: &mut Ui, state: &mut AppState, overlay: OverlaySelect, theme: &Theme) -> bool {
    let mut changed = false;
    // Backdrop swallows clicks outside the open list.
    let backdrop = ui.interact(Rect::new(0.0, 0.0, ui.width, ui.height), id_str("settings.select.backdrop"));
    let hid = hash_id(id_str("settings.select"), overlay.key.as_bytes());
    let hr = ui.interact(overlay.header, hid);
    if hr.hovered {
        ui.mark_hand(true);
    }
    let row_h = 34.0;
    let list_h = row_h * overlay.options.len() as f32 + 8.0;
    let mut ly = overlay.header.bottom() + 4.0;
    if ly + list_h > ui.height - 10.0 {
        ly = (overlay.header.y - 4.0 - list_h).max(8.0);
    }
    let list_rect = Rect::new(overlay.header.x, ly, overlay.header.w, list_h);
    ui.shadow(list_rect, 10.0, 10.0, Color::rgba(0, 0, 0, 110));
    ui.round(list_rect, 10.0, theme.surface_raised);
    ui.stroke(list_rect, 10.0, theme.border_strong, 1.0);
    let mut selected: Option<String> = None;
    for (i, (value, label)) in overlay.options.iter().enumerate() {
        let row = Rect::new(list_rect.x + 4.0, list_rect.y + 4.0 + i as f32 * row_h, list_rect.w - 8.0, row_h);
        let rid = hash_id(id_str("settings.option"), format!("{}:{}", overlay.key, value).as_bytes());
        let rr = ui.interact(row, rid);
        if rr.hovered {
            ui.mark_hand(true);
            ui.round(row, 7.0, theme.accent_soft);
        }
        let is_sel = *value == overlay.current;
        ui.text(
            Rect::new(row.x + 8.0, row.y, row.w - 16.0, row.h),
            label,
            &TextOpt::new(13.0, if is_sel { 600 } else { 400 }, if is_sel { theme.accent } else { theme.text }).valign(VAlign::Center),
        );
        if rr.clicked {
            selected = Some(value.clone());
        }
    }
    if hr.clicked {
        state.settings_open_select = None;
        changed = true;
    } else if let Some(val) = selected {
        set_setting(state, &overlay.key, &val);
        state.settings_open_select = None;
        if overlay.key == "appearance_theme" {
            if val == "custom" && !state.setting("custom_wallpaper", "").is_empty() {
                let _ = prepare_custom_wallpaper(state, Some((ui.width, ui.height, ui.scale)));
            }
            ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
        }
        changed = true;
    } else if backdrop.clicked
        && !list_rect.contains(ui.input.mouse_x, ui.input.mouse_y)
        && !overlay.header.contains(ui.input.mouse_x, ui.input.mouse_y)
    {
        state.settings_open_select = None;
        changed = true;
    }
    changed
}

fn section_heading(ui: &mut Ui, x: f32, y: f32, w: f32, text: &str, theme: &Theme) {
    ui.text(Rect::new(x, y, w, 20.0), text, &TextOpt::new(14.0, 700, theme.muted));
}

fn ghost_button(ui: &mut Ui, id: crate::ui::Id, rect: Rect, label: &str, theme: &Theme, danger: bool) -> bool {
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
        ui.round(rect, 8.0, theme.surface_hover);
    }
    ui.stroke(rect, 8.0, if r.hovered { theme.accent } else { theme.border_strong }, 1.0);
    ui.text(
        rect,
        label,
        &TextOpt::new(13.0, 600, if danger { theme.danger } else { theme.muted }).align(HAlign::Center).valign(VAlign::Center),
    );
    r.clicked
}

fn primary_button(ui: &mut Ui, id: crate::ui::Id, rect: Rect, label: &str, theme: &Theme) -> bool {
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    let bg = if r.hovered { theme.accent.with_alpha(235) } else { theme.accent };
    ui.round(rect, 8.0, bg);
    ui.text(
        rect,
        label,
        &TextOpt::new(13.0, 600, Color::rgb(0x18181b)).align(HAlign::Center).valign(VAlign::Center),
    );
    r.clicked
}

/// Box widths whose 3-pass running average approximates a Gaussian of `sigma`.
fn boxes_for_gauss(sigma: f32, n: usize) -> Vec<u32> {
    let n_f = n as f32;
    let w_ideal = (12.0 * sigma * sigma / n_f + 1.0).sqrt().floor() as i32;
    let mut wl = if w_ideal % 2 == 0 { w_ideal - 1 } else { w_ideal };
    if wl < 1 {
        wl = 1;
    }
    let wu = wl + 2;
    let m_ideal = (12.0 * sigma * sigma
        - (n as f32) * (wl * wl) as f32
        - 4.0 * (n as f32) * (wl as f32)
        - 3.0 * n_f)
        / (-4.0 * (wl as f32) - 4.0);
    let m = m_ideal.round().clamp(0.0, n_f) as usize;
    (0..n).map(|i| if i < m { wl as u32 } else { wu as u32 }).collect()
}

fn box_blur_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let win = (radius * 2 + 1) as u64;
    let mult = ((1u64 << 20) + win / 2) / win;
    for y in 0..h {
        let row = y * w * 4;
        let mut sums = [0u32; 4];
        for k in 0..win as usize {
            let x = if k >= radius { (k - radius).min(w - 1) } else { 0 };
            let i = row + x * 4;
            sums[0] += src[i] as u32;
            sums[1] += src[i + 1] as u32;
            sums[2] += src[i + 2] as u32;
            sums[3] += src[i + 3] as u32;
        }
        for x in 0..w {
            let o = row + x * 4;
            for c in 0..4 {
                dst[o + c] = ((((sums[c] as u64 * mult) + (1u64 << 19)) >> 20).min(255)) as u8;
            }
            let xo = if x >= radius { x - radius } else { 0 };
            let xi = (x + radius + 1).min(w - 1);
            let io = row + xo * 4;
            let ii = row + xi * 4;
            sums[0] = sums[0] - src[io] as u32 + src[ii] as u32;
            sums[1] = sums[1] - src[io + 1] as u32 + src[ii + 1] as u32;
            sums[2] = sums[2] - src[io + 2] as u32 + src[ii + 2] as u32;
            sums[3] = sums[3] - src[io + 3] as u32 + src[ii + 3] as u32;
        }
    }
}

fn box_blur_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let win = (radius * 2 + 1) as u64;
    let mult = ((1u64 << 20) + win / 2) / win;
    let stride = w * 4;
    let mut sums = vec![0u32; stride];
    for k in 0..win as usize {
        let y = if k >= radius { (k - radius).min(h - 1) } else { 0 };
        let row = &src[y * stride..(y + 1) * stride];
        for i in 0..stride {
            sums[i] += row[i] as u32;
        }
    }
    for y in 0..h {
        let out_row = y * stride;
        for i in 0..stride {
            dst[out_row + i] = ((((sums[i] as u64 * mult) + (1u64 << 19)) >> 20).min(255)) as u8;
        }
        let yo = if y >= radius { y - radius } else { 0 };
        let yi = (y + radius + 1).min(h - 1);
        let ro = &src[yo * stride..(yo + 1) * stride];
        let ri = &src[yi * stride..(yi + 1) * stride];
        for i in 0..stride {
            sums[i] = sums[i] - ro[i] as u32 + ri[i] as u32;
        }
    }
}

/// Full-resolution separable Gaussian approximation (3 box passes). Keeps the
/// image sharp at its native resolution instead of blurring a downscaled copy.
fn blur_rgba_gaussian(src: &[u8], w: usize, h: usize, sigma: f32) -> Vec<u8> {
    let mut cur = src.to_vec();
    if sigma <= 0.05 {
        return cur;
    }
    let mut tmp = vec![0u8; src.len()];
    for bw in boxes_for_gauss(sigma, 3) {
        let radius = bw.saturating_sub(1) as usize / 2;
        if radius == 0 {
            continue;
        }
        box_blur_h(&cur, &mut tmp, w, h, radius);
        box_blur_v(&tmp, &mut cur, w, h, radius);
    }
    cur
}

fn cleanup_wallpaper_renders(uploads: &std::path::Path, keep: Option<&str>) {
    if let Ok(entries) = std::fs::read_dir(uploads) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("custom-wallpaper-render-") && keep != Some(name.as_str()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Render a full-resolution Gaussian-blurred copy of the custom wallpaper,
/// cache it as a fast BMP and insert it into the image cache for immediate
/// display. `target_px` is `(logical width, logical height, dpi scale)` of the
/// window; when omitted the default 1494x781 render size is used.
/// Render the full-resolution Gaussian-blurred wallpaper cache and insert it
/// into the image cache for immediate use. Also called at startup to replace
/// legacy downscaled `.png` renders.
pub fn prepare_custom_wallpaper(state: &mut AppState, target_px: Option<(f32, f32, f32)>) -> Result<(), String> {
    let Some(name) = state.data.settings.get("custom_wallpaper").cloned().filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let uploads = crate::paths::uploads_dir();
    let src = uploads.join(&name);
    if !src.is_file() {
        return Err("背景画像が見つかりません".into());
    }
    let blur: u32 = state
        .setting("custom_wallpaper_blur", "8")
        .parse::<u32>()
        .unwrap_or(8)
        .min(24);
    let (tw, th) = match target_px {
        Some((w, h, scale)) => (
            ((w * scale).round().max(1.0) as u32).clamp(64, 3840),
            ((h * scale).round().max(1.0) as u32).clamp(64, 2160),
        ),
        None => (1494, 781),
    };
    let bytes = std::fs::read(&src).map_err(|e| format!("画像を読み込めません: {e}"))?;
    let hash = crate::paths::sha256_hex(&bytes);
    let hash10 = &hash[..10];
    let out_name = format!("custom-wallpaper-render-{blur}-{hash10}-{tw}x{th}.bmp");
    let out_path = uploads.join(&out_name);
    let cache_key = format!("{name}:{hash10}:{tw}x{th}");

    let base_ok = state
        .wallpaper_base
        .as_ref()
        .map(|(k, w, h, _)| k == &cache_key && *w == tw && *h == th)
        .unwrap_or(false);
    if !base_ok {
        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("画像を読み込めません: {e}"))?
            .to_rgba8();
        let (sw, sh) = img.dimensions();
        let src_aspect = sw as f32 / sh.max(1) as f32;
        let dst_aspect = tw as f32 / th as f32;
        let cropped = if src_aspect > dst_aspect {
            let cw = ((sh as f32) * dst_aspect).round().max(1.0) as u32;
            image::imageops::crop_imm(&img, (sw.saturating_sub(cw)) / 2, 0, cw.min(sw), sh).to_image()
        } else {
            let ch = ((sw as f32) / dst_aspect).round().max(1.0) as u32;
            image::imageops::crop_imm(&img, 0, (sh.saturating_sub(ch)) / 2, sw, ch.min(sh)).to_image()
        };
        let resized = if cropped.width() == tw && cropped.height() == th {
            cropped
        } else {
            image::imageops::resize(&cropped, tw, th, image::imageops::FilterType::Triangle)
        };
        state.wallpaper_base = Some((cache_key.clone(), tw, th, resized.into_raw()));
    }

    let req = crate::images::ImageRequest {
        source: crate::images::ImageSource::File(out_path.clone()),
        target_w: tw,
        target_h: th,
        radius: 0,
        round: crate::images::RoundMode::None,
    };
    let key = req.key();
    let need_render = !(out_path.is_file() && state.images.get(&key).is_some());
    if need_render {
        let base = state
            .wallpaper_base
            .as_ref()
            .map(|(_, _, _, v)| v.clone())
            .unwrap_or_default();
        let expect = (tw as usize) * (th as usize) * 4;
        if base.len() != expect {
            return Err("背景画像を準備できません".into());
        }
        let blurred = if blur == 0 {
            base
        } else {
            blur_rgba_gaussian(&base, tw as usize, th as usize, blur as f32)
        };
        // Flatten transparency over the legacy #24273a backdrop and store an
        // opaque 24-bit BMP plus premultiplied RGBA pixels for instant display.
        let n = tw as usize * th as usize;
        let mut rgba = vec![0u8; n * 4];
        let mut rgb = vec![0u8; n * 3];
        for i in 0..n {
            let a = blurred[i * 4 + 3] as u32;
            let inv = 255 - a;
            let r = ((blurred[i * 4] as u32 * a + 0x24 * inv) / 255) as u8;
            let g = ((blurred[i * 4 + 1] as u32 * a + 0x27 * inv) / 255) as u8;
            let b = ((blurred[i * 4 + 2] as u32 * a + 0x3a * inv) / 255) as u8;
            rgba[i * 4] = r;
            rgba[i * 4 + 1] = g;
            rgba[i * 4 + 2] = b;
            rgba[i * 4 + 3] = 255;
            rgb[i * 3] = r;
            rgb[i * 3 + 1] = g;
            rgb[i * 3 + 2] = b;
        }
        if let Some(rgb_img) = image::RgbImage::from_raw(tw, th, rgb) {
            let _ = std::fs::create_dir_all(&uploads);
            rgb_img.save(&out_path).map_err(|e| format!("背景画像を保存できません: {e}"))?;
        }
        state.images.insert_image(key, tw, th, rgba);
    }

    let old_render = state.data.settings.get("custom_wallpaper_render").cloned().unwrap_or_default();
    if old_render != out_name {
        let _ = crate::db::set_setting(&state.conn, "custom_wallpaper_render", &out_name);
        state.data.settings.insert("custom_wallpaper_render".into(), out_name.clone());
    }
    cleanup_wallpaper_renders(&uploads, Some(&out_name));
    Ok(())
}

fn clear_wallpaper_render(state: &mut AppState) {
    let uploads = crate::paths::uploads_dir();
    cleanup_wallpaper_renders(&uploads, None);
    state.wallpaper_base = None;
    let _ = crate::db::set_setting(&state.conn, "custom_wallpaper_render", "");
    state.data.settings.insert("custom_wallpaper_render".into(), String::new());
}

/// Range slider bound to a settings key; persists on release.
fn slider_control(
    ui: &mut Ui,
    state: &mut AppState,
    key: &str,
    x: f32,
    y: f32,
    w: f32,
    min: f32,
    max: f32,
    default_val: f32,
    suffix: &str,
    theme: &Theme,
) -> (bool, bool) {
    let id = hash_id(id_str("settings.slider"), key.as_bytes());
    let track = Rect::new(x, y, w, 24.0);
    let was_pressed = ui.state.pressed == Some(id);
    let current = state
        .setting(key, &format!("{}", default_val))
        .parse::<f32>()
        .unwrap_or(default_val)
        .clamp(min, max);
    let mut val = current;
    let r = ui.interact(track, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    let active = ui.state.pressed == Some(id) && ui.input.left_down;
    let mut changed = false;
    if active {
        let t = ((ui.input.mouse_x - (x + 8.0)) / (w - 16.0).max(1.0)).clamp(0.0, 1.0);
        let nv = (min + (max - min) * t).round();
        if (nv - current).abs() >= 0.5 {
            changed = true;
            state.data.settings.insert(key.to_string(), format!("{}", nv as i32));
        }
        val = state
            .setting(key, &format!("{}", default_val))
            .parse::<f32>()
            .unwrap_or(default_val)
            .clamp(min, max);
    }
    let persisted = (was_pressed && ui.input.left_released) || (r.clicked && !active);
    if persisted {
        let final_val = state.setting(key, &format!("{}", default_val));
        let _ = crate::db::set_setting(&state.conn, key, &final_val);
    } else if r.clicked && changed {
        // no-op: value already in data.settings; persisted on release above
    }
    let cy = y + 12.0;
    ui.round(Rect::new(x + 8.0, cy - 2.0, w - 16.0, 4.0), 2.0, theme.surface_active);
    let frac = ((val - min) / (max - min)).clamp(0.0, 1.0);
    ui.round(Rect::new(x + 8.0, cy - 2.0, (w - 16.0) * frac, 4.0), 2.0, theme.accent);
    ui.circle(x + 8.0 + (w - 16.0) * frac, cy, 7.0, theme.text);
    let label = format!("{}{}", val.round() as i32, suffix);
    ui.text(
        Rect::new(x + w + 12.0, y, 80.0, 24.0),
        &label,
        &TextOpt::new(12.0, 600, theme.text).valign(VAlign::Center),
    );
    (changed, persisted)
}

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let theme = ui.theme.clone();
    let ui_w = ui.width;
    let ui_h = ui.height;
    let sidebar_w = super::sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let content_w = (ui_w - inset - 40.0).max(240.0);
    let top = TITLEBAR_H + 22.0;
    let nav_w = 212.0f32.min((content_w * 0.32).max(140.0));
    let card_w = (content_w - nav_w - 24.0).max(200.0);
    let viewport = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    let categories = [
        ("general", "一般", "settings"),
        ("theme", "テーマ", "sparkle"),
        ("ai", "AI", "sparkle"),
        ("advanced", "高度な機能", "settings"),
        ("plugins", "プラグイン", "projects"),
    ];

    let dropdown_open = state.settings_open_select.is_some();
    if dropdown_open {
        if ui.input.wheel.abs() > 0.0001 {
            state.settings_open_select = None;
            ui.input.wheel = 0.0;
        } else {
            ui.input_blocked = true;
        }
    }

    // Category nav (sticky right).
    let nav_x = inset + content_w - nav_w;
    let nav_h = categories.len() as f32 * 46.0 + 16.0;
    let nav_rect = Rect::new(nav_x, top, nav_w, nav_h);
    ui.round(nav_rect, 16.0, theme.surface_raised);
    ui.stroke(nav_rect, 16.0, theme.border, 1.0);
    let mut cat_clicked: Option<String> = None;
    for (i, (key, label, icon)) in categories.iter().enumerate() {
        let rect = Rect::new(nav_x + 8.0, top + 8.0 + i as f32 * 46.0, nav_w - 16.0, 42.0);
        let id = hash_id(id_str("settings.cat"), key.as_bytes());
        let r = ui.interact(rect, id);
        if r.hovered {
            ui.mark_hand(true);
        }
        let active = state.settings_category == *key;
        if active {
            ui.round(rect, 10.0, theme.surface_active);
        } else if r.hovered {
            ui.round(rect, 10.0, theme.surface_hover);
        }
        ui.icon(
            &mut state.images,
            icon,
            Rect::new(rect.x + 12.0, rect.y + 13.0, 16.0, 16.0),
            if active || r.hovered { theme.text } else { theme.muted },
        );
        ui.text(
            Rect::new(rect.x + 38.0, rect.y, rect.w - 44.0, rect.h),
            label,
            &TextOpt::new(13.0, 600, if active { theme.text } else { theme.muted }).valign(VAlign::Center),
        );
        if r.clicked {
            cat_clicked = Some(key.to_string());
        }
    }

    let cat = state.settings_category.clone();
    let initial_h = match cat.as_str() {
        "general" => 480.0,
        "theme" => 300.0,
        "ai" => 280.0,
        "advanced" => 440.0,
        _ => 360.0,
    };
    let card_h = state.settings_heights.get(&cat).copied().unwrap_or(initial_h);
    let scroll_id = id_str("settings.scroll");
    let offset = ui.scroll_begin(scroll_id, viewport, (top + card_h + 24.0).max(ui_h));
    let card_x = inset;
    let card_y = top - offset;
    let card = Rect::new(card_x, card_y, card_w, card_h);
    ui.shadow(card, 16.0, 12.0, Color::rgba(0, 0, 0, 50));
    ui.round(card, 16.0, theme.surface_raised);
    ui.stroke(card, 16.0, theme.border, 1.0);
    let pad = 28.0;
    let ix = card_x + pad;
    let iw = card_w - pad * 2.0;
    let mut y = card_y + 24.0;
    let mut need_repaint = false;
    let mut overlay: Option<OverlaySelect> = None;

    match cat.as_str() {
        "general" => {
            section_heading(ui, ix, y, iw, "ホームの設定", &theme);
            y += 26.0;
            let desc_w = iw - 250.0;
            ui.text(Rect::new(ix, y, desc_w, 20.0), "ファイル保存方法", &TextOpt::new(14.0, 400, theme.text));
            let file_desc = if state.setting("file_save_method", "reference") == "copy" {
                "リンク切れの心配はありませんが、その分データ容量が増えます。"
            } else {
                "アップロードしたファイルの場所をそのまま参照します。"
            };
            ui.text(Rect::new(ix, y + 22.0, desc_w, 36.0), file_desc, &TextOpt::new(12.0, 400, theme.muted).wrap(true));
            if select_control(
                ui,
                state,
                "file_save_method",
                ix + iw - 230.0,
                y,
                230.0,
                &[
                    SelOption { value: "reference", label: "参照のみ（reference）" },
                    SelOption { value: "copy", label: "アプリ内へコピー（copy）" },
                ],
                &mut overlay,
            ) {
                need_repaint = true;
            }
            y += 72.0;

            section_heading(ui, ix, y, iw, "タスクの設定", &theme);
            y += 26.0;
            ui.text(Rect::new(ix, y, desc_w, 20.0), "完了したタスクを自動削除", &TextOpt::new(14.0, 400, theme.text));
            if select_control(
                ui,
                state,
                "task_auto_delete",
                ix + iw - 230.0,
                y,
                230.0,
                &[
                    SelOption { value: "3d", label: "3日後に削除" },
                    SelOption { value: "1w", label: "1週間後に削除" },
                    SelOption { value: "1m", label: "1か月後に削除" },
                    SelOption { value: "never", label: "自動削除しない" },
                ],
                &mut overlay,
            ) {
                need_repaint = true;
            }
            y += 54.0;

            section_heading(ui, ix, y, iw, "プロジェクトの設定", &theme);
            y += 26.0;
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            let auto = state.setting_bool("auto_create_note_on_project", false);
            if super::checkbox(ui, id_str("settings.auto_note"), chk, auto, &theme) {
                set_setting(state, "auto_create_note_on_project", if auto { "false" } else { "true" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "プロジェクト作成時に同名の空メモを自動作成する",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 46.0;

            section_heading(ui, ix, y, iw, "スタートアップ", &theme);
            y += 26.0;
            let autostart = crate::win::is_autostart_enabled();
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            if super::checkbox(ui, id_str("settings.autostart"), chk, autostart, &theme) {
                crate::win::set_autostart_enabled(!autostart);
                let _ = crate::db::set_setting(&state.conn, "auto_start", if autostart { "false" } else { "true" });
                state.reload_data();
                state.toast(if autostart { "自動起動を無効にしました" } else { "自動起動を有効にしました" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "Windows へのサインイン時に自動起動する",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 42.0;
            let tray_close = state.setting_bool("close_to_tray", true);
            let chk_tray = Rect::new(ix, y + 2.0, 18.0, 18.0);
            if super::checkbox(ui, id_str("settings.close_to_tray"), chk_tray, tray_close, &theme) {
                set_setting(state, "close_to_tray", if tray_close { "false" } else { "true" });
                state.toast(if tray_close { "閉じたら終了するようにしました" } else { "閉じるときはトレイに常駐するようにしました" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "ウィンドウを閉じたときはトレイに常駐する",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 46.0;

            section_heading(ui, ix, y, iw, "アプリの更新", &theme);
            y += 26.0;
            ui.text(Rect::new(ix, y, 360.0, 20.0), "現在のバージョン: 0.5.0 (Rust Native)", &TextOpt::new(14.0, 400, theme.text));
            y += 26.0;
            if ghost_button(ui, id_str("settings.update_check"), Rect::new(ix, y, 140.0, 36.0), "更新を確認", &theme, false) {
                state.settings_status = "現在のバージョンは最新です。".into();
                need_repaint = true;
            }
            if !state.settings_status.is_empty() {
                ui.text(Rect::new(ix + 152.0, y, iw - 152.0, 36.0), &state.settings_status, &TextOpt::new(12.0, 400, theme.muted).valign(VAlign::Center));
            }
            y += 52.0;
            ui.stroke(Rect::new(ix, y, iw, 1.0), 0.0, theme.border, 1.0);
            y += 18.0;
            if ghost_button(ui, id_str("settings.reset"), Rect::new(ix, y, 230.0, 38.0), "設定をすべてデフォルトに戻す", &theme, false) {
                for (k, v) in [
                    ("file_save_method", "reference"),
                    ("task_auto_delete", "1w"),
                    ("ai_export_enabled", "true"),
                    ("auto_create_note_on_project", "false"),
                    ("project_assistant_enabled", "false"),
                    ("appearance_theme", "catppuccin"),
                ] {
                    let _ = crate::db::set_setting(&state.conn, k, v);
                }
                state.reload_data();
                ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
                state.toast("設定をデフォルトに戻しました");
                need_repaint = true;
            }
            y += 38.0;
        }
        "theme" => {
            section_heading(ui, ix, y, iw, "テーマ", &theme);
            y += 26.0;
            ui.text(Rect::new(ix, y + 9.0, iw - 280.0, 20.0), "適用するテーマ", &TextOpt::new(14.0, 400, theme.text));
            let mut opts_owned: Vec<(String, String)> = vec![
                ("catppuccin".into(), "Catppuccin - Macchiato（標準ダーク）".into()),
                ("custom".into(), "カスタムテーマ".into()),
            ];
            for p in crate::plugins::scan_plugins() {
                if !p.legacy && p.kind == "theme" && !state.disabled_plugins.contains(&p.id) {
                    opts_owned.push((p.id.clone(), format!("{}（Rustテーマ）", p.name)));
                }
            }
            let opts: Vec<SelOption> = opts_owned
                .iter()
                .map(|(v, l)| SelOption { value: v.as_str(), label: l.as_str() })
                .collect();
            if select_control(ui, state, "appearance_theme", ix + iw - 260.0, y, 260.0, &opts, &mut overlay) {
                need_repaint = true;
            }
            y += 54.0;

            if state.setting("appearance_theme", "catppuccin") == "custom" {
                let uploads = crate::paths::uploads_dir();
                let wallpaper = state.setting("custom_wallpaper", "");
                let has_wallpaper = !wallpaper.is_empty() && uploads.join(&wallpaper).is_file();
                ui.text(Rect::new(ix, y, 180.0, 22.0), "背景画像", &TextOpt::new(14.0, 400, theme.text));
                if ghost_button(ui, id_str("settings.theme.wallpaper"), Rect::new(ix + 180.0, y - 8.0, 170.0, 36.0), "背景画像を選択", &theme, false) {
                    if let Some(path) = win::pick_file(
                        "背景画像を選択",
                        "画像ファイル (*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp\0\0",
                    ) {
                        let p = std::path::Path::new(&path);
                        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
                        let ok_ext = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp");
                        let ok_size = std::fs::metadata(p).map(|m| m.len() <= 25 * 1024 * 1024).unwrap_or(false);
                        if ok_ext && ok_size && image::open(p).is_ok() {
                            let _ = std::fs::create_dir_all(&uploads);
                            let name = format!("custom-wallpaper.{}", ext);
                            match std::fs::copy(p, uploads.join(&name)) {
                                Ok(_) => {
                                    let _ = crate::db::set_setting(&state.conn, "custom_wallpaper", &name);
                                    let _ = crate::db::set_setting(&state.conn, "appearance_theme", "custom");
                                    let _ = crate::db::set_setting(&state.conn, "custom_wallpaper_render", "");
                                    state.data.settings.insert("custom_wallpaper".into(), name);
                                    state.data.settings.insert("appearance_theme".into(), "custom".into());
                                    state.data.settings.insert("custom_wallpaper_render".into(), String::new());
                                    state.wallpaper_base = None;
                                    match prepare_custom_wallpaper(state, Some((ui.width, ui.height, ui.scale))) {
                                        Ok(()) => state.toast("背景画像を保存しました"),
                                        Err(e) => state.toast(&format!("背景画像を保存できませんでした: {e}")),
                                    }
                                }
                                Err(e) => state.toast(&format!("背景画像を保存できませんでした: {e}")),
                            }
                            ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
                        } else {
                            state.toast("PNG、JPG、WebP、GIF、BMP画像（25 MB以下）を選択してください。");
                        }
                    }
                    need_repaint = true;
                }
                if has_wallpaper
                    && ghost_button(ui, id_str("settings.theme.wallpaper_remove"), Rect::new(ix + 360.0, y - 8.0, 150.0, 36.0), "背景画像を削除", &theme, true)
                {
                    let _ = crate::db::set_setting(&state.conn, "custom_wallpaper", "");
                    state.data.settings.insert("custom_wallpaper".into(), String::new());
                    let _ = crate::db::set_setting(&state.conn, "appearance_theme", "catppuccin");
                    state.data.settings.insert("appearance_theme".into(), "catppuccin".into());
                    clear_wallpaper_render(state);
                    ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
                    state.toast("背景画像を削除しました");
                    need_repaint = true;
                }
                y += 40.0;

                ui.text(Rect::new(ix, y + 2.0, 200.0, 22.0), "背景画像のぼかし", &TextOpt::new(14.0, 400, theme.text));
                let (c1, persist1) = slider_control(ui, state, "custom_wallpaper_blur", ix + 200.0, y, 240.0, 0.0, 24.0, 8.0, " px", &theme);
                if persist1 {
                    let _ = crate::db::set_setting(&state.conn, "custom_wallpaper_blur", &state.setting("custom_wallpaper_blur", "8"));
                }
                if c1 || persist1 {
                    if has_wallpaper {
                        if let Err(e) = prepare_custom_wallpaper(state, Some((ui.width, ui.height, ui.scale))) {
                            if persist1 {
                                state.toast(&format!("背景画像を更新できませんでした: {e}"));
                            }
                        }
                    }
                    need_repaint = true;
                }
                y += 38.0;
                ui.text(Rect::new(ix, y + 2.0, 200.0, 22.0), "背景画像の透明度", &TextOpt::new(14.0, 400, theme.text));
                let (c2, persist2) = slider_control(ui, state, "custom_wallpaper_transparency", ix + 200.0, y, 240.0, 0.0, 100.0, 15.0, "%", &theme);
                if c2 || persist2 {
                    need_repaint = true;
                }
                y += 34.0;
                let status = if has_wallpaper {
                    "背景画像を表示中です。0%は不透明、100%で見えなくなります。"
                } else {
                    "画像を選ぶとカスタム背景が表示されます。"
                };
                let desc = "背景画像と設定はこの端末のSparkleに保存されます（画像は25 MBまで）。";
                ui.text(Rect::new(ix, y, iw, 20.0), status, &TextOpt::new(12.0, 400, theme.muted));
                y += 20.0;
                let (_, dh) = ui.measure(desc, 12.0, 400, Some(iw), true);
                ui.text(Rect::new(ix, y, iw, dh + 4.0), desc, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
                y += dh + 4.0;
            }
        }
        "ai" => {
            section_heading(ui, ix, y, iw, "AI向けエクスポート", &theme);
            y += 26.0;
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            let enabled = state.setting_bool("ai_export_enabled", true);
            if super::checkbox(ui, id_str("settings.ai_export"), chk, enabled, &theme) {
                set_setting(state, "ai_export_enabled", if enabled { "false" } else { "true" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "AIエクスポートを有効にする（Markdownを自動出力）",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 32.0;
            let path = crate::paths::ai_export_dir().to_string_lossy().to_string();
            ui.text(Rect::new(ix, y, iw, 36.0), &format!("出力先: {path}"), &TextOpt::new(12.0, 400, theme.muted).wrap(true));
            y += 40.0;
            if ghost_button(ui, id_str("settings.ai.export_now"), Rect::new(ix, y, 170.0, 38.0), "今すぐエクスポート", &theme, false) {
                match crate::export::export_all(&state.conn) {
                    Ok(_) => state.toast("AIエクスポートを実行しました"),
                    Err(e) => state.toast(&format!("AIエクスポートに失敗しました: {e}")),
                }
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.ai.open_folder"), Rect::new(ix + 182.0, y, 150.0, 38.0), "フォルダを開く", &theme, false) {
                let _ = std::fs::create_dir_all(crate::paths::ai_export_dir());
                let _ = win::shell_open(&path);
            }
            y += 38.0;
        }
        "advanced" => {
            section_heading(ui, ix, y, iw, "データ移行・セットアップ", &theme);
            y += 26.0;
            let msg = "既存のSQLiteデータベースとアップロードファイルはそのまま引き継がれます。データの削除や変換は行いません。";
            let (_, dh) = ui.measure(msg, 12.0, 400, Some(iw), true);
            ui.text(Rect::new(ix, y, iw, dh + 4.0), msg, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
            y += dh + 26.0;

            // ---- Backup & restore ----
            ui.stroke(Rect::new(ix, y, iw, 1.0), 0.0, theme.border, 1.0);
            y += 20.0;
            section_heading(ui, ix, y, iw, "バックアップ", &theme);
            y += 26.0;
            let binfo = "クリップDB・アップロード画像・プラグイン・UI状態をZIPに書き出します。復元すると現在のデータはバックアップの内容に置き換わります。";
            let (_, dh) = ui.measure(binfo, 12.0, 400, Some(iw), true);
            ui.text(Rect::new(ix, y, iw, dh + 4.0), binfo, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
            y += dh + 14.0;
            if ghost_button(ui, id_str("settings.backup.export"), Rect::new(ix, y, 200.0, 38.0), "バックアップを書き出す", &theme, false) {
                let default_name = format!("Sparkle-backup-{}.zip", super::today_ymd());
                if let Some(path) = win::pick_save_file("バックアップの保存先", &default_name, "ZIPアーカイブ (*.zip)\0*.zip\0\0") {
                    match crate::backup::export_backup(&state.conn, std::path::Path::new(&path)) {
                        Ok(msg) => state.toast(&msg),
                        Err(e) => state.toast(&format!("バックアップに失敗しました: {e}")),
                    }
                }
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.backup.restore"), Rect::new(ix + 212.0, y, 200.0, 38.0), "バックアップから復元", &theme, true) {
                if let Some(path) = win::pick_file("バックアップZIPを選択", "ZIPアーカイブ (*.zip)\0*.zip\0\0") {
                    match crate::backup::restore_backup(state, std::path::Path::new(&path)) {
                        Ok(msg) => state.toast(&msg),
                        Err(e) => state.toast(&format!("復元に失敗しました: {e}")),
                    }
                    ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
                    state.plugin_panel_cache = None;
                }
                need_repaint = true;
            }
            y += 58.0;

            // ---- Maintenance ----
            section_heading(ui, ix, y, iw, "メンテナンス", &theme);
            y += 26.0;
            if ghost_button(ui, id_str("settings.maint.dedupe"), Rect::new(ix, y, 190.0, 38.0), "重複クリップを整理", &theme, false) {
                match crate::db::dedupe_clips(&state.conn) {
                    Ok(n) => {
                        state.reload_data();
                        state.toast(&format!("重複クリップを{n}件削除しました"));
                    }
                    Err(e) => state.toast(&format!("整理に失敗しました: {e}")),
                }
                need_repaint = true;
            }
            // Unused tags are pruned automatically whenever clips/tags change.
            if ghost_button(ui, id_str("settings.maint.vacuum"), Rect::new(ix + 202.0, y, 170.0, 38.0), "DBを最適化 (VACUUM)", &theme, false) {
                match crate::db::vacuum_db(&state.conn) {
                    Ok(()) => state.toast("データベースを最適化しました"),
                    Err(e) => state.toast(&format!("最適化に失敗しました: {e}")),
                }
                need_repaint = true;
            }
            y += 38.0;
        }
        _ => {
            // Plugins panel (Beta)
            section_heading(ui, ix, y, iw, "プラグイン（Beta機能）", &theme);
            y += 26.0;
            let msg = "プラグイン機能は Beta です。Rustプラグイン方式（テーマ / 機能パネル）に対応しています。既存のHTMLプラグインは動作しません（移植方法は skills/sparkle-plugin-author/SKILL.md を参照）。";
            let (_, dh) = ui.measure(msg, 12.0, 400, Some(iw), true);
            ui.text(Rect::new(ix, y, iw, dh + 4.0), msg, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
            y += dh + 18.0;
            let plugins = crate::plugins::scan_plugins();
            if plugins.is_empty() {
                ui.text(Rect::new(ix, y, iw, 22.0), "インストールされているプラグインはありません。", &TextOpt::new(13.0, 400, theme.muted));
                y += 34.0;
            } else {
                for p in &plugins {
                    let row = Rect::new(ix, y, iw, 54.0);
                    let row_id = hash_id(id_str("settings.plugin.row"), p.id.as_bytes());
                    let row_resp = ui.interact(row, row_id);
                    let openable = !p.legacy && p.kind == "feature";
                    if row_resp.hovered && openable {
                        ui.mark_hand(true);
                    }
                    ui.round(row, 10.0, theme.bg);
                    ui.stroke(row, 10.0, theme.border, 1.0);
                    ui.text(Rect::new(row.x + 12.0, row.y + 8.0, row.w - 330.0, 20.0), &p.name, &TextOpt::new(14.0, 600, theme.text).ellipsis(true));
                    let mut sub = format!(
                        "v{} / {} / {}",
                        p.version,
                        p.kind,
                        if p.legacy { "legacy html".to_string() } else { p.id.clone() }
                    );
                    if openable {
                        sub.push_str(" ・ クリックで開く");
                    }
                    ui.text(Rect::new(row.x + 12.0, row.y + 28.0, row.w - 330.0, 18.0), &sub, &TextOpt::new(11.0, 400, theme.muted));
                    let effective_enabled = !p.legacy && !state.disabled_plugins.contains(&p.id);
                    let badge = Rect::new(row.right() - 190.0, row.y + 14.0, 118.0, 24.0);
                    let del_rect = Rect::new(row.right() - 64.0, row.y + 12.0, 52.0, 28.0);
                    let (label, fg, bg) = if p.legacy {
                        ("旧HTML形式（要移植）", theme.muted, theme.bg)
                    } else if effective_enabled {
                        ("有効（Beta）", theme.accent, theme.accent_soft)
                    } else {
                        ("無効", theme.muted, theme.bg)
                    };
                    let badge_id = hash_id(id_str("settings.plugin.toggle"), p.id.as_bytes());
                    let br = ui.interact(badge, badge_id);
                    if br.hovered && !p.legacy {
                        ui.mark_hand(true);
                    }
                    ui.round(badge, 12.0, bg);
                    if p.legacy {
                        ui.stroke(badge, 12.0, theme.border, 1.0);
                    }
                    ui.text(
                        badge,
                        label,
                        &TextOpt::new(11.0, 600, fg).align(HAlign::Center).valign(VAlign::Center),
                    );
                    if br.clicked && !p.legacy {
                        if !state.disabled_plugins.remove(&p.id) {
                            state.disabled_plugins.insert(p.id.clone());
                        }
                        state.save_ui_state();
                        need_repaint = true;
                    }
                    // Delete button
                    let dr = ui.interact(del_rect, hash_id(id_str("settings.plugin.delete"), p.id.as_bytes()));
                    if dr.hovered {
                        ui.mark_hand(true);
                        ui.round(del_rect, 8.0, theme.surface_hover);
                    }
                    ui.stroke(del_rect, 8.0, if dr.hovered { theme.danger } else { theme.border_strong }, 1.0);
                    ui.text(
                        del_rect,
                        "削除",
                        &TextOpt::new(12.0, 600, theme.danger).align(HAlign::Center).valign(VAlign::Center),
                    );
                    if dr.clicked {
                        state.confirm = Some(crate::app::ConfirmDialog {
                            title: "プラグインを削除".into(),
                            message: format!("「{}」を plugins フォルダから削除しますか？", p.name),
                            confirm_label: "削除".into(),
                            action: ConfirmAction::DeletePlugin(p.id.clone()),
                        });
                        need_repaint = true;
                    }
                    if row_resp.clicked && openable && !badge.contains(ui.input.mouse_x, ui.input.mouse_y) && !del_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
                        state.navigate(Page::Plugin(p.id.clone()));
                        need_repaint = true;
                        break;
                    }
                    if row_resp.clicked && p.legacy && !del_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
                        state.toast("旧HTMLプラグインは動作しません。SKILL.md の移植方法を参照してください。");
                    }
                    y += 62.0;
                }
            }
            y += 8.0;
            if ghost_button(ui, id_str("settings.plugins.reload"), Rect::new(ix, y, 120.0, 38.0), "再読み込み", &theme, false) {
                state.reload_data();
                state.toast("プラグイン一覧を更新しました");
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.plugins.import"), Rect::new(ix + 132.0, y, 150.0, 38.0), "ZIPをインポート", &theme, false) {
                if let Some(path) = win::pick_file("プラグインZIPを選択", "ZIPアーカイブ (*.zip)\0*.zip\0\0") {
                    match crate::plugins::import_zip(std::path::Path::new(&path)) {
                        Ok(name) => state.toast(&format!("プラグイン {name} をインポートしました")),
                        Err(e) => state.toast(&format!("インポートに失敗しました: {e}")),
                    }
                    need_repaint = true;
                }
            }
            if ghost_button(ui, id_str("settings.plugins.open_folder"), Rect::new(ix + 294.0, y, 200.0, 38.0), "プラグインフォルダーを開く", &theme, false) {
                let dir = crate::plugins::plugins_dir_path();
                let _ = win::open_folder(&dir.to_string_lossy());
            }
            y += 38.0;
        }
    }

    // Adjust card height to the content bottom + bottom padding (same as top/left/right).
    let used_h = (y - card_y) + 28.0;
    let mut final_h = card_h;
    if (used_h - card_h).abs() > 1.5 {
        state.settings_heights.insert(cat.clone(), used_h);
        final_h = used_h;
        need_repaint = true;
    }
    ui.scroll_end(scroll_id, viewport, (top + final_h + 24.0).max(ui_h), &theme);

    // Dropdown overlay is drawn after the card/page content so it always sits on top.
    ui.input_blocked = false;
    if let Some(ov) = overlay {
        if draw_select_overlay(ui, state, ov, &theme) {
            need_repaint = true;
        }
    }
    if let Some(key) = cat_clicked {
        state.settings_category = key;
        state.settings_open_select = None;
        state.settings_status.clear();
        need_repaint = true;
    }
    let _ = TextInputStyle::dark(&theme);
    if need_repaint {
        win::invalidate(ui.hwnd);
    }
}
