use crate::app::{AppState, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::images::{thumbnail_source, ImageRequest, ImageSource, RoundMode};
use crate::ui::{hash_id, id_str, TextInputStyle, Ui};
use crate::win;

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let theme = ui.theme.clone();
    let ui_w = ui.width;
    let ui_h = ui.height;
    let sidebar_w = super::sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let content_w = (ui_w - inset - 40.0).max(240.0);
    let card_w = 1120.0f32.min(content_w);
    let card_x = inset;
    let card_y = TITLEBAR_H + 22.0;
    let card_h = 590.0f32.min(ui_h - card_y - 20.0);
    let viewport = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    ui.push_clip(viewport);
    ui.shadow(Rect::new(card_x, card_y, card_w, card_h), 16.0, 12.0, Color::rgba(0, 0, 0, 50));
    ui.round(Rect::new(card_x, card_y, card_w, card_h), 16.0, theme.surface_raised);
    ui.stroke(Rect::new(card_x, card_y, card_w, card_h), 16.0, theme.border, 1.0);
    let pad = 28.0;
    let inner_x = card_x + pad;
    let inner_w = card_w - pad * 2.0;

    // Share button
    let share_rect = Rect::new(card_x + card_w - 18.0 - 36.0, card_y + 18.0, 36.0, 36.0);
    let share_id = id_str("profile.share");
    let sr = ui.interact(share_rect, share_id);
    if sr.hovered {
        ui.mark_hand(true);
        ui.round(share_rect, 10.0, theme.surface_hover);
    }
    ui.stroke(share_rect, 10.0, theme.border, 1.0);
    ui.icon(&mut state.images, "share", Rect::new(share_rect.x + 9.0, share_rect.y + 9.0, 18.0, 18.0), theme.text);
    if sr.clicked {
        state.toast("共有画像の書き出しは準備中です");
    }

    // Avatar
    let avatar_d = 96.0f32;
    let avatar_rect = Rect::new(inner_x, card_y + 24.0, avatar_d, avatar_d);
    let avatar_id = id_str("profile.avatar");
    let ar = ui.interact(avatar_rect, avatar_id);
    if ar.hovered {
        ui.mark_hand(true);
    }
    let icon_path = crate::paths::uploads_dir().join("profile").join("icon.png");
    let mut drew = false;
    if icon_path.exists() {
        let req = ImageRequest {
            source: ImageSource::File(icon_path),
            target_w: (avatar_d * ui.scale).round() as u32,
            target_h: (avatar_d * ui.scale).round() as u32,
            radius: 0,
            round: RoundMode::Circle,
        };
        let key = state.images.request(req);
        if state.images.get(&key).is_some() {
            ui.image(&mut state.images, &key, avatar_rect, 1.0);
            drew = true;
        }
    }
    if !drew {
        ui.circle(avatar_rect.x + 48.0, avatar_rect.y + 48.0, 48.0, theme.accent_soft);
        let initial = state.data.profile.username.chars().next().map(|c| c.to_string()).unwrap_or_else(|| "U".into());
        ui.text(
            avatar_rect,
            &initial,
            &TextOpt::new(38.0, 700, theme.accent).align(HAlign::Center).valign(VAlign::Center),
        );
    }
    // Circle border approximation
    ui.stroke(Rect::new(avatar_rect.x + 1.0, avatar_rect.y + 1.0, avatar_d - 2.0, avatar_d - 2.0), 47.0, theme.border_strong, 2.0);
    if ar.hovered {
        ui.circle(avatar_rect.x + 48.0, avatar_rect.y + 48.0, 47.0, Color::rgba(0, 0, 0, 115));
        ui.text(
            avatar_rect,
            "変更",
            &TextOpt::new(13.0, 600, Color::rgb(0xffffff)).align(HAlign::Center).valign(VAlign::Center),
        );
    }
    if ar.clicked {
        if let Some(path) = win::pick_file("プロフィール画像を選択", "画像ファイル (*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp\0\0") {
            if let Ok(img) = image::open(&path) {
                let rgba = img.to_rgba8();
                let (w, h) = (rgba.width(), rgba.height());
                let side = w.min(h);
                let cropped = image::imageops::crop_imm(&rgba, (w - side) / 2, (h - side) / 2, side, side).to_image();
                let resized = image::imageops::resize(&cropped, 256, 256, image::imageops::FilterType::Triangle);
                let dir = crate::paths::uploads_dir().join("profile");
                let _ = std::fs::create_dir_all(&dir);
                if resized.save(dir.join("icon.png")).is_ok() {
                    state.toast("アイコンを更新しました");
                }
            }
        }
    }

    // Name + hint
    let name_x = avatar_rect.right() + 20.0;
    let name_y = avatar_rect.y + 14.0;
    if state.profile_editing_name {
        let mut style = TextInputStyle::dark(&theme);
        style.bg = theme.bg;
        style.font_size = 18.0;
        style.weight = 600.0 as u32;
        style.font_size = 18.0;
        let id = id_str("profile.name_input");
        if ui.state.focused.is_none() {
            ui.state.focused = Some(id);
        }
        let mut text = state.profile_name_input.clone();
        let resp = ui.text_input(id, Rect::new(name_x, name_y, 280.0, 38.0), &mut text, "ユーザー名", &style, false);
        state.profile_name_input = text;
        let escaped = ui.input.key_pressed.contains(&0x1B);
        let save = resp.submitted || (ui.input.left_pressed && !ui.hovering(Rect::new(name_x, name_y, 280.0, 38.0)));
        if escaped {
            state.profile_editing_name = false;
            ui.state.focused = None;
        } else if save {
            let trimmed: String = state.profile_name_input.trim().chars().take(15).collect();
            if trimmed.is_empty() {
                state.profile_editing_name = false;
                ui.state.focused = None;
            } else {
                let _ = crate::db::set_profile_name(&state.conn, &trimmed);
                state.profile_editing_name = false;
                state.reload_data();
                state.toast("ユーザー名を更新しました");
            }
        }
    } else {
        let uname = state.data.profile.username.clone();
        let (nw, _) = ui.measure(&uname, 26.0, 700, None, false);
        let name_rect = Rect::new(name_x, name_y, nw + 8.0, 36.0);
        let nr = ui.interact(name_rect, id_str("profile.name"));
        if nr.hovered {
            ui.mark_hand(true);
        }
        ui.text(
            name_rect,
            &uname,
            &TextOpt::new(26.0, 700, if nr.hovered { theme.accent } else { theme.text }).valign(VAlign::Center),
        );
        if nr.clicked {
            state.profile_editing_name = true;
            state.profile_name_input = uname.clone();
            ui.state.focused = Some(id_str("profile.name_input"));
        }
    }
    let first = state
        .data
        .profile
        .first_used_at
        .as_deref()
        .and_then(|s| s.get(..10))
        .unwrap_or("—");
    ui.text(
        Rect::new(name_x, name_y + 44.0, inner_w - 150.0, 18.0),
        &format!("初回利用日: {first}"),
        &TextOpt::new(12.0, 400, theme.muted),
    );

    // Stats
    let stats_y = card_y + 24.0 + avatar_d + 24.0;
    let stat_w = (inner_w - 24.0) / 3.0;
    let stats = [
        (format!("{}", state.data.profile.total_saved), "累計保存クリップ"),
        (format!("{}", state.data.profile.week_saved), "一週間の保存クリップ"),
        (format!("{}日", state.data.profile.days_used), "登録からの日数"),
    ];
    for (i, (value, label)) in stats.iter().enumerate() {
        let rect = Rect::new(inner_x + i as f32 * (stat_w + 12.0), stats_y, stat_w, 88.0);
        ui.round(rect, 16.0, theme.surface_raised);
        ui.stroke(rect, 16.0, theme.border, 1.0);
        ui.text(Rect::new(rect.x + 18.0, rect.y + 14.0, rect.w - 36.0, 34.0), value, &TextOpt::new(28.0, 700, theme.text));
        ui.text(Rect::new(rect.x + 18.0, rect.y + 52.0, rect.w - 36.0, 18.0), label, &TextOpt::new(12.0, 600, theme.muted));
    }

    // Picks
    let picks_y = stats_y + 88.0 + 26.0;
    ui.text(
        Rect::new(inner_x, picks_y, 240.0, 24.0),
        "おすすめのクリップ",
        &TextOpt::new(16.0, 700, theme.text),
    );
    let count_text = format!("{} / 3", state.data.profile.picks.len());
    ui.text(
        Rect::new(inner_x + 180.0, picks_y + 3.0, 80.0, 20.0),
        &count_text,
        &TextOpt::new(12.0, 600, theme.muted),
    );
    let add_rect = Rect::new(inner_x + inner_w - 164.0, picks_y - 6.0, 164.0, 36.0);
    let add_id = id_str("profile.pick_add");
    let add_resp = ui.interact(add_rect, add_id);
    if add_resp.hovered {
        ui.mark_hand(true);
        ui.round(add_rect, 9.0, theme.surface_hover);
    }
    ui.stroke(add_rect, 9.0, if add_resp.hovered { theme.accent } else { theme.border_strong }, 1.0);
    ui.text(
        add_rect,
        "＋ クリップを追加",
        &TextOpt::new(13.0, 600, theme.muted).align(HAlign::Center).valign(VAlign::Center),
    );
    if add_resp.clicked {
        if state.data.profile.picks.len() >= 3 {
            state.toast("おすすめのクリップは3つまで登録できます。");
        } else {
            state.pick_modal = true;
            state.pick_search.clear();
            state.pick_scroll = 0.0;
        }
    }
    let picks_top = picks_y + 38.0;
    if state.data.profile.picks.is_empty() {
        ui.text(
            Rect::new(inner_x, picks_top + 8.0, inner_w, 24.0),
            "おすすめはまだありません。「クリップを追加」から登録しましょう。",
            &TextOpt::new(13.0, 400, theme.muted),
        );
    } else {
        let pick_w = (inner_w - 24.0) / 3.0;
        let pick_ids = state.data.profile.picks.clone();
        let mut remove_id: Option<i64> = None;
        for (i, cid) in pick_ids.iter().enumerate() {
            let Some(clip) = state.data.clips.iter().find(|c| c.id == *cid).cloned() else { continue };
            let rect = Rect::new(inner_x + i as f32 * (pick_w + 12.0), picks_top, pick_w, 196.0);
            ui.round(rect, 14.0, theme.surface_raised);
            ui.stroke(rect, 14.0, theme.border, 1.0);
            let thumb = Rect::new(rect.x + 10.0, rect.y + 10.0, pick_w - 20.0, (pick_w - 20.0) * 9.0 / 16.0);
            let mut drew = false;
            if let Some(url) = clip.thumbnail_url.as_deref() {
                if let Some(src) = thumbnail_source(url) {
                    let req = ImageRequest {
                        source: src,
                        target_w: (thumb.w * ui.scale).round().max(1.0) as u32,
                        target_h: (thumb.h * ui.scale).round().max(1.0) as u32,
                        radius: (8.0 * ui.scale).round() as u32,
                        round: RoundMode::All,
                    };
                    let key = state.images.request(req);
                    if state.images.get(&key).is_some() {
                        ui.image(&mut state.images, &key, thumb, 1.0);
                        drew = true;
                    }
                }
            }
            if !drew {
                ui.round(thumb, 8.0, Color::rgb(0x363a4f));
                ui.icon(&mut state.images, "clip", Rect::new(thumb.x + thumb.w * 0.5 - 16.0, thumb.y + thumb.h * 0.5 - 16.0, 32.0, 32.0), theme.muted);
            }
            ui.text(
                Rect::new(rect.x + 12.0, thumb.bottom() + 10.0, rect.w - 24.0, 20.0),
                clip.display_title(),
                &TextOpt::new(13.0, 600, theme.text).ellipsis(true),
            );
            ui.text(
                Rect::new(rect.x + 12.0, thumb.bottom() + 32.0, rect.w - 24.0, 18.0),
                &clip.url,
                &TextOpt::new(11.0, 400, theme.muted).ellipsis(true),
            );
            let rm = Rect::new(rect.x + 16.0, rect.y + 16.0, 24.0, 24.0);
            let rm_id = hash_id(id_str("profile.pick_remove"), &cid.to_le_bytes());
            let rr = ui.interact(rm, rm_id);
            if rr.hovered {
                ui.mark_hand(true);
            }
            ui.circle(rm.x + 12.0, rm.y + 12.0, 12.0, if rr.hovered { theme.danger } else { Color::rgba(0, 0, 0, 140) });
            ui.icon(
                &mut state.images,
                "close",
                Rect::new(rm.x + 6.0, rm.y + 6.0, 12.0, 12.0),
                Color::rgb(0xffffff),
            );
            if rr.clicked {
                remove_id = Some(*cid);
            }
        }
        if let Some(cid) = remove_id {
            let _ = crate::db::remove_pick(&state.conn, cid);
            state.reload_data();
            state.toast("おすすめから外しました");
        }
    }
    ui.pop_clip();
    let _ = TextInputStyle::dark(&theme);
}
