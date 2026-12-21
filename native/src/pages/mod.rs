pub mod home;
pub mod modals;
pub mod note_editor;
pub mod notes;
pub mod profile;
pub mod projects;
pub mod settings;

use crate::app::{AppState, Page, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::images::ImageStore;
use crate::theme::Theme;
use crate::ui::{hash_id, id_str, Ui};
use crate::win;

pub fn checkbox(ui: &mut Ui, id: crate::ui::Id, rect: Rect, checked: bool, theme: &Theme) -> bool {
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    let bg = if checked { theme.accent } else { Color::rgb(0x0f0f11) };
    let border = if checked { theme.accent } else { Color::rgb(0x4a4a50) };
    ui.round(rect, 5.0, bg);
    ui.stroke(rect, 5.0, border, 1.5);
    if checked {
        let cx = rect.x;
        let cy = rect.y;
        let white = Color::rgb(0xffffff);
        ui.line(cx + 3.4, cy + 8.2, cx + 6.6, cy + 11.4, white, 2.0);
        ui.line(cx + 6.6, cy + 11.4, cx + 12.4, cy + 4.8, white, 2.0);
    }
    r.clicked
}

pub fn icon_circle_button(
    ui: &mut Ui,
    images: &mut ImageStore,
    id: crate::ui::Id,
    rect: Rect,
    icon: &str,
    color: Color,
    theme: &Theme,
    filled: bool,
) -> bool {
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    if filled {
        let bg = if r.hovered { theme.surface_hover } else { theme.surface_raised };
        ui.circle(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, rect.w * 0.5, bg);
        ui.stroke(
            Rect::new(rect.x + 0.5, rect.y + 0.5, rect.w - 1.0, rect.h - 1.0),
            rect.w * 0.5,
            if r.hovered { theme.border_strong } else { theme.border },
            1.0,
        );
    } else if r.hovered {
        ui.round(rect, 8.0, theme.accent_soft);
    }
    let isz = 16.0f32.min(rect.w - 4.0);
    ui.icon(
        images,
        icon,
        Rect::new(rect.x + (rect.w - isz) * 0.5, rect.y + (rect.h - isz) * 0.5, isz, isz),
        color,
    );
    r.clicked
}

pub fn toolbar_pill(ui: &mut Ui, id: crate::ui::Id, rect: Rect, label: &str, active: bool, theme: &Theme) -> bool {
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    let (bg, fg) = if active {
        (Color::rgb(0x363a4f), Color::rgb(0xffffff))
    } else {
        (Color::rgb(0x212232), Color::rgb(0xa1a1a1))
    };
    ui.round(rect, rect.h * 0.5, if r.hovered && !active { Color::rgb(0x2a2b3d) } else { bg });
    ui.text(
        rect,
        label,
        &TextOpt::new(14.0, 600, fg).align(HAlign::Center).valign(VAlign::Center),
    );
    r.clicked
}

pub fn primary_pill(ui: &mut Ui, id: crate::ui::Id, rect: Rect, label: &str, _theme: &Theme) -> bool {
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    let bg = if r.hovered { Color::rgb(0x41465e) } else { Color::rgb(0x363a4f) };
    ui.round(rect, rect.h * 0.5, bg);
    ui.text(
        rect,
        label,
        &TextOpt::new(14.0, 600, Color::rgb(0xffffff)).align(HAlign::Center).valign(VAlign::Center),
    );
    r.clicked
}

pub fn today_ymd() -> String {
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

pub fn sidebar_width(state: &AppState) -> f32 {
    if state.sidebar_collapsed {
        76.0
    } else {
        240.0
    }
}

pub fn main_content_metrics(ui: &Ui, state: &AppState) -> (f32, f32, f32) {
    let sidebar_w = sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let content_x = inset;
    let content_w = (ui.width - inset - 40.0).max(160.0);
    (content_x, content_w, sidebar_w)
}

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let nav_before = state.nav.clone();
    let theme = ui.theme.clone();
    let width = ui.width;
    let height = ui.height;
    let sidebar_w = sidebar_width(state);

    // Custom theme wallpaper sits behind the translucent custom-theme surfaces.
    if state.setting("appearance_theme", "catppuccin") == "custom" {
        if let Some(path) = crate::plugins::custom_wallpaper_render_path(&state.data.settings) {
            let trans = state
                .setting("custom_wallpaper_transparency", "15")
                .parse::<f32>()
                .unwrap_or(15.0)
                .clamp(0.0, 100.0);
            let opacity = 1.0 - trans / 100.0;
            let req = crate::images::ImageRequest {
                source: crate::images::ImageSource::File(path),
                target_w: (width * ui.scale).round().max(1.0) as u32,
                target_h: (height * ui.scale).round().max(1.0) as u32,
                radius: 0,
                round: crate::images::RoundMode::None,
            };
            let key = state.images.request(req);
            if state.images.get(&key).is_some() {
                ui.image(&mut state.images, &key, Rect::new(0.0, 0.0, width, height), opacity);
            }
        }
    }

    // Backing color (titlebar + sidebar + behind main panel corner).
    ui.fill(Rect::new(0.0, 0.0, width, height), theme.sidebar_bg);
    // Main rounded surface starts below the titlebar and right of the sidebar.
    ui.round(
        Rect::new(sidebar_w, TITLEBAR_H, width - sidebar_w, height - TITLEBAR_H),
        18.0,
        theme.bg,
    );

    let modal_open = state.any_modal_open();
    ui.input_blocked = modal_open;

    let nav = state.nav.clone();
    match nav {
        Page::Home => home::draw(ui, state),
        Page::Notes => notes::draw(ui, state),
        Page::Projects => projects::draw(ui, state),
        Page::ProjectDetail(id) => projects::draw_detail(ui, state, id),
        Page::Settings => settings::draw(ui, state),
        Page::Profile => profile::draw(ui, state),
        Page::NoteEditor(id) => note_editor::draw(ui, state, id),
        Page::Plugin(id) => {
            let (cx, cw, _) = main_content_metrics(ui, state);
            if state.plugin_panel_cache.as_ref().map(|(k, _)| k != &id).unwrap_or(true) {
                let res = if state.disabled_plugins.contains(&id) {
                    Err("このプラグインは無効になっています。設定 → プラグイン から有効にしてください。".to_string())
                } else {
                    crate::plugins::load_plugin_panel(&id)
                };
                state.plugin_panel_cache = Some((id.clone(), res));
            }
            let cached = state.plugin_panel_cache.as_ref().map(|(_, r)| r.clone());
            let (title, body, is_err) = match cached {
                Some(Ok(p)) => (p.title, p.body, false),
                Some(Err(e)) => ("プラグインを読み込めません".to_string(), e, true),
                None => ("プラグイン".to_string(), String::new(), false),
            };
            let top = TITLEBAR_H + 22.0;
            let back_rect = Rect::new(cx, top + 2.0, 80.0, 30.0);
            let back_id = id_str("plugin.back");
            let br = ui.interact(back_rect, back_id);
            if br.hovered {
                ui.mark_hand(true);
            }
            ui.text(
                back_rect,
                "← 戻る",
                &TextOpt::new(14.0, 600, if br.hovered { theme.accent } else { theme.muted }).valign(VAlign::Center),
            );
            if br.clicked {
                state.navigate(Page::Settings);
                state.settings_category = "plugins".into();
            }
            let card_w = cw.min(980.0);
            let text_w = (card_w - 56.0).max(100.0);
            let (_, body_h) = ui.measure(&body, 14.0, 400, Some(text_w), true);
            let card_h = 84.0 + body_h.max(24.0) + 20.0;
            let viewport = Rect::new(sidebar_w, TITLEBAR_H, width - sidebar_w, height - TITLEBAR_H);
            let scroll_id = id_str("plugin.page.scroll");
            let offset = ui.scroll_begin(scroll_id, viewport, top + card_h + 32.0);
            let card_y = top + 44.0 - offset;
            let card = Rect::new(cx, card_y, card_w, card_h);
            ui.shadow(card, 16.0, 12.0, Color::rgba(0, 0, 0, 50));
            ui.round(card, 16.0, theme.surface_raised);
            ui.stroke(card, 16.0, theme.border, 1.0);
            ui.text(
                Rect::new(card.x + 28.0, card.y + 24.0, text_w, 30.0),
                &title,
                &TextOpt::new(22.0, 700, theme.text).ellipsis(true),
            );
            let badge = Rect::new(card.right() - 118.0, card.y + 24.0, 90.0, 26.0);
            ui.round(badge, 13.0, theme.accent_soft);
            ui.text(
                badge,
                "Rustプラグイン",
                &TextOpt::new(11.0, 600, theme.accent).align(HAlign::Center).valign(VAlign::Center),
            );
            ui.line(card.x + 28.0, card.y + 68.0, card.right() - 28.0, card.y + 68.0, theme.border, 1.0);
            ui.text(
                Rect::new(card.x + 28.0, card.y + 84.0, text_w, body_h.max(24.0)),
                &body,
                &TextOpt::new(14.0, 400, if is_err { theme.danger } else { theme.text }).wrap(true).line_height(22.0),
            );
            ui.scroll_end(scroll_id, viewport, top + card_h + 32.0, &theme);
        }
    }
    draw_sidebar(ui, state, sidebar_w);
    ui.input_blocked = false;
    modals::draw(ui, state);
    draw_titlebar(ui, state);
    draw_toast(ui, state);
    // Navigation triggered while drawing (sidebar, title bar, modals) must
    // schedule a new frame; request it after all widgets have been processed.
    if state.nav != nav_before {
        crate::win::invalidate(ui.hwnd);
    }
}

pub(crate) fn draw_toast(ui: &mut Ui, state: &mut AppState) {
    let Some(toast) = &state.toast else { return };
    let theme = ui.theme.clone();
    let msg = toast.message.clone();
    let (tw, _) = ui.measure(&msg, 13.0, 500, None, false);
    let w = tw + 32.0;
    let rect = Rect::new((ui.width - w) * 0.5, ui.height - 72.0, w, 38.0);
    ui.round(rect, 12.0, theme.surface_raised);
    ui.stroke(rect, 12.0, theme.border_strong, 1.0);
    ui.text(
        rect,
        &msg,
        &TextOpt::new(13.0, 500, theme.text).align(crate::gfx::HAlign::Center).valign(VAlign::Center),
    );
}

fn draw_sidebar(ui: &mut Ui, state: &mut AppState, sidebar_w: f32) {
    let theme = ui.theme.clone();
    let collapsed = state.sidebar_collapsed;
    let pad = 12.0;
    let top = TITLEBAR_H + 14.0;
    let items: [(&str, &str, Page); 3] = [
        ("home", "ホーム", Page::Home),
        ("memo", "タスク・メモ", Page::Notes),
        ("projects", "プロジェクト", Page::Projects),
    ];
    let active_key = state.nav.nav_key();
    let mut y = top;
    for (key, label, page) in items {
        let active = active_key == Some(key);
        let (rect, _) = if collapsed {
            let w = 44.0;
            let x = ((sidebar_w - w) * 0.5).floor();
            (Rect::new(x, y + 2.0, w, 44.0), 44.0)
        } else {
            (Rect::new(pad, y + 2.0, sidebar_w - pad * 2.0, 32.0), 32.0)
        };
        let id = ui.id(&format!("nav.{key}"));
        let resp = ui.interact(rect, id);
        if resp.hovered {
            ui.mark_hand(true);
        }
        let bg = if active {
            Some(theme.sidebar_active_bg)
        } else if resp.hovered {
            Some(theme.sidebar_hover_bg)
        } else {
            None
        };
        if let Some(bg) = bg {
            ui.round(rect, 10.0, bg);
        }
        let icon_px = if collapsed { 20.0 } else { 18.0 };
        let color = Color::rgb(0xffffff);
        if collapsed {
            let cx = rect.x + (rect.w - icon_px) * 0.5;
            let cy = rect.y + (rect.h - icon_px) * 0.5;
            ui.icon(&mut state.images, key, Rect::new(cx, cy, icon_px, icon_px), color);
        } else {
            let icon_x = rect.x + 12.0;
            let icon_y = rect.y + (rect.h - icon_px) * 0.5;
            ui.icon(&mut state.images, key, Rect::new(icon_x, icon_y, icon_px, icon_px), color);
            ui.text(
                Rect::new(icon_x + icon_px + 10.0, rect.y, rect.w - 40.0, rect.h),
                label,
                &TextOpt::new(14.0, 500, theme.sidebar_text).valign(VAlign::Center),
            );
        }
        if resp.clicked {
            state.navigate(page);
        }
        y += if collapsed { 48.0 } else { 36.0 };
    }

    // Bottom tools.
    let profile_label = if collapsed { 44.0 } else { 40.0 };
    let tools_block = if collapsed { 44.0 + 4.0 + 44.0 } else { 40.0 };
    let line_y = ui.height - 14.0 - tools_block - 8.0;
    ui.fill(Rect::new(pad, line_y, sidebar_w - pad * 2.0, 1.0), theme.border);
    let btn_y = line_y + 9.0;

    let draw_avatar = |ui: &mut Ui, state: &mut AppState, cx: f32, cy: f32, d: f32| {
        let profile_icon = crate::paths::uploads_dir().join("profile").join("icon.png");
        let scale = ui.scale;
        let px = (d * scale).round().max(8.0) as u32;
        if profile_icon.exists() {
            let req = crate::images::ImageRequest {
                source: crate::images::ImageSource::File(profile_icon),
                target_w: px,
                target_h: px,
                radius: 0,
                round: crate::images::RoundMode::Circle,
            };
            let key = state.images.request(req);
            if state.images.get(&key).is_some() {
                ui.image(&mut state.images, &key, Rect::new(cx - d * 0.5, cy - d * 0.5, d, d), 1.0);
                return;
            }
        }
        ui.circle(cx, cy, d * 0.5, Color::rgb(0x363a4f));
        let initial = state
            .data
            .profile
            .username
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "U".into());
        ui.text(
            Rect::new(cx - d * 0.5, cy - d * 0.5, d, d),
            &initial,
            &TextOpt::new((d * 0.42).round(), 600, Color::rgb(0xf4f4f2))
                .align(crate::gfx::HAlign::Center)
                .valign(VAlign::Center),
        );
    };

    if collapsed {
        let x = ((sidebar_w - 44.0) * 0.5).floor();
        let profile_rect = Rect::new(x, btn_y, 44.0, 44.0);
        let pr = ui.interact(profile_rect, ui.id("side.profile"));
        if pr.hovered {
            ui.mark_hand(true);
            ui.round(profile_rect, 10.0, theme.surface_hover);
        }
        draw_avatar(ui, state, profile_rect.x + 22.0, profile_rect.y + 22.0, 28.0);
        if pr.clicked {
            state.navigate(Page::Profile);
        }
        let settings_rect = Rect::new(x, btn_y + 44.0 + 4.0, 44.0, 44.0);
        let sr = ui.interact(settings_rect, ui.id("side.settings"));
        if sr.hovered {
            ui.mark_hand(true);
            ui.round(settings_rect, 10.0, theme.surface_hover);
        }
        ui.icon(
            &mut state.images,
            "settings",
            Rect::new(settings_rect.x + 14.0, settings_rect.y + 14.0, 16.0, 16.0),
            Color::rgba(255, 255, 255, if sr.hovered { 255 } else { 184 }),
        );
        if sr.clicked {
            state.navigate(Page::Settings);
        }
    } else {
        let settings_rect = Rect::new(sidebar_w - pad - 40.0, btn_y, 40.0, 40.0);
        let profile_rect = Rect::new(pad, btn_y, settings_rect.x - 4.0 - pad, 40.0);
        let pr = ui.interact(profile_rect, ui.id("side.profile"));
        if pr.hovered {
            ui.mark_hand(true);
            ui.round(profile_rect, 10.0, theme.surface_hover);
        }
        let avatar_cx = profile_rect.x + 6.0 + 13.0;
        let avatar_cy = profile_rect.y + profile_rect.h * 0.5;
        draw_avatar(ui, state, avatar_cx, avatar_cy, 26.0);
        ui.stroke(
            Rect::new(profile_rect.x + 6.0, avatar_cy - 13.0, 26.0, 26.0),
            13.0,
            theme.border,
            1.0,
        );
        ui.text(
            Rect::new(profile_rect.x + 6.0 + 26.0 + 8.0, profile_rect.y, profile_rect.w - 54.0, profile_rect.h),
            &state.data.profile.username,
            &TextOpt::new(13.0, 600, theme.text).valign(VAlign::Center).ellipsis(true),
        );
        if pr.clicked {
            state.navigate(Page::Profile);
        }
        let sr = ui.interact(settings_rect, ui.id("side.settings"));
        if sr.hovered {
            ui.mark_hand(true);
            ui.round(settings_rect, 10.0, theme.surface_hover);
        }
        ui.icon(
            &mut state.images,
            "settings",
            Rect::new(settings_rect.x + 12.0, settings_rect.y + 12.0, 16.0, 16.0),
            Color::rgba(255, 255, 255, if sr.hovered { 255 } else { 184 }),
        );
        if sr.clicked {
            state.navigate(Page::Settings);
        }
    }
    let _ = profile_label;
}

fn draw_titlebar(ui: &mut Ui, state: &mut AppState) {
    let theme = ui.theme.clone();
    let width = ui.width;
    ui.fill(Rect::new(0.0, 0.0, width, TITLEBAR_H), theme.titlebar_bg);

    let btn_w = 40.0;
    let back_rect = Rect::new(0.0, 0.0, btn_w, TITLEBAR_H);
    let fwd_rect = Rect::new(btn_w, 0.0, btn_w, TITLEBAR_H);
    let toggle_rect = Rect::new(btn_w * 2.0, 0.0, btn_w, TITLEBAR_H);

    let back = ui.interact(back_rect, ui.id("title.back"));
    if back.hovered {
        ui.mark_hand(true);
        ui.fill(back_rect, theme.surface_hover);
    }
    let back_color = if state.can_back() { theme.muted } else { theme.muted.with_alpha(110) };
    ui.icon(&mut state.images, "back", Rect::new(11.0, 7.0, 18.0, 18.0), if back.hovered { theme.text } else { back_color });
    if back.clicked && state.can_back() {
        state.go_back();
    }
    let fwd = ui.interact(fwd_rect, ui.id("title.forward"));
    if fwd.hovered {
        ui.mark_hand(true);
        ui.fill(fwd_rect, theme.surface_hover);
    }
    let fwd_color = if state.can_forward() { theme.muted } else { theme.muted.with_alpha(110) };
    ui.icon(&mut state.images, "forward", Rect::new(btn_w + 11.0, 7.0, 18.0, 18.0), if fwd.hovered { theme.text } else { fwd_color });
    if fwd.clicked && state.can_forward() {
        state.go_forward();
    }
    if width > 640.0 {
        let toggle = ui.interact(toggle_rect, ui.id("title.toggle_sidebar"));
        if toggle.hovered {
            ui.mark_hand(true);
            ui.fill(toggle_rect, theme.surface_hover);
        }
        ui.icon(
            &mut state.images,
            "sidebar_toggle",
            Rect::new(btn_w * 2.0 + 12.0, 8.0, 16.0, 16.0),
            if toggle.hovered { theme.text } else { theme.muted },
        );
        if toggle.clicked {
            state.sidebar_collapsed = !state.sidebar_collapsed;
            state.save_ui_state();
        }
    }

    // Window controls (46x32 each).
    let ctrl_w = 46.0;
    let wx = width - ctrl_w * 3.0;
    let min_rect = Rect::new(wx, 0.0, ctrl_w, TITLEBAR_H);
    let max_rect = Rect::new(wx + ctrl_w, 0.0, ctrl_w, TITLEBAR_H);
    let close_rect = Rect::new(wx + ctrl_w * 2.0, 0.0, ctrl_w, TITLEBAR_H);

    let minr = ui.interact(min_rect, ui.id("title.min"));
    if minr.hovered {
        ui.mark_hand(true);
        ui.fill(min_rect, theme.surface_hover);
    }
    ui.icon(&mut state.images, "minimize", Rect::new(min_rect.x + 17.5, 10.5, 11.0, 11.0), theme.text);
    if minr.clicked {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(ui.hwnd, windows::Win32::UI::WindowsAndMessaging::SW_MINIMIZE);
        }
    }

    let maxr = ui.interact(max_rect, ui.id("title.max"));
    if maxr.hovered {
        ui.mark_hand(true);
        ui.fill(max_rect, theme.surface_hover);
    }
    let max_icon = if state.maximized { "restore" } else { "maximize" };
    ui.icon(&mut state.images, max_icon, Rect::new(max_rect.x + 17.5, 10.5, 11.0, 11.0), theme.text);
    if maxr.clicked {
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{IsZoomed, ShowWindow, SW_MAXIMIZE, SW_RESTORE};
            if IsZoomed(ui.hwnd).as_bool() {
                let _ = ShowWindow(ui.hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(ui.hwnd, SW_MAXIMIZE);
            }
        }
    }

    let close = ui.interact(close_rect, ui.id("title.close"));
    if close.hovered {
        ui.mark_hand(true);
        ui.fill(close_rect, Color::rgb(0xc42b1c));
    }
    ui.icon(
        &mut state.images,
        "close",
        Rect::new(close_rect.x + 17.5, 10.5, 11.0, 11.0),
        if close.hovered { Color::rgb(0xffffff) } else { theme.text },
    );
    if close.clicked {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(ui.hwnd),
                windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    }
}

pub fn placeholder_page(ui: &mut Ui, _state: &mut AppState, title: &str) {
    let theme = ui.theme.clone();
    let (cx, cw, _) = main_content_metrics(ui, _state);
    let viewport = Rect::new(0.0, TITLEBAR_H, ui.width, ui.height - TITLEBAR_H);
    ui.push_clip(viewport);
    ui.text(Rect::new(cx, 64.0, cw, 40.0), title, &TextOpt::new(26.0, 700, theme.text));
    ui.pop_clip();
    let _ = id_str;
    let _ = win::exe_dir;
}
