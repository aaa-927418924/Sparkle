use crate::app::{AppState, CardMetrics, ConfirmAction, EditClipModal, Page, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::images::{thumbnail_source, ImageRequest, ImageSource, RoundMode};
use crate::ui::{hash_id, id_str, TextInputStyle, Ui};
use crate::win;
use std::collections::HashMap;

const TITLE_LINE_H: f32 = 18.2;
const COMMENT_LINE_H: f32 = 16.0;

fn estimate_text_width(text: &str, size: f32, weight: u32) -> f32 {
    let ascii = if weight >= 600 {
        0.56
    } else if weight <= 300 {
        0.46
    } else {
        0.52
    };
    let mut w = 0.0;
    for ch in text.chars() {
        w += if ch.is_ascii() {
            if ch == ' ' {
                size * 0.28
            } else {
                size * ascii
            }
        } else if ch.is_whitespace() {
            size * 0.3
        } else {
            size
        };
    }
    w
}

fn estimate_lines(text: &str, size: f32, weight: u32, max_w: f32) -> usize {
    let ascii = if weight >= 600 {
        0.56
    } else if weight <= 300 {
        0.46
    } else {
        0.52
    };
    let mut lines = 1usize;
    let mut cur = 0.0f32;
    for ch in text.chars() {
        if ch == '\n' {
            lines += 1;
            cur = 0.0;
            continue;
        }
        let w = if ch.is_ascii() {
            if ch == ' ' {
                size * 0.28
            } else {
                size * ascii
            }
        } else if ch.is_whitespace() {
            size * 0.3
        } else {
            size
        };
        if cur > 0.0 && cur + w > max_w {
            lines += 1;
            cur = w;
        } else {
            cur += w;
        }
    }
    lines.max(1)
}

fn estimate_tags_area(clip: &crate::models::Clip, widths: &HashMap<String, f32>, max_w: f32) -> f32 {
    if clip.tags.is_empty() {
        return 0.0;
    }
    let mut x = 0.0f32;
    let mut rows = 1usize;
    for tag in &clip.tags {
        let chip_w = widths
            .get(&tag.name)
            .copied()
            .unwrap_or_else(|| estimate_text_width(&tag.name, 11.0, 400) + 20.0);
        if x > 0.0 && x + chip_w > max_w {
            rows += 1;
            x = 0.0;
        }
        x += chip_w + 5.0;
    }
    20.0 + rows as f32 * 22.0 + (rows as f32 - 1.0) * 5.0
}

enum HomeAction {
    ToggleFav(i64),
    Delete(i64),
    Edit(i64),
    TogglePin(String),
    Copy(String, String),
    Open(String),
    Toast(String),
}

struct CardItem {
    idx: usize,
    key: Option<String>,
    source: Option<ImageSource>,
    x: f32,
    y: f32,
    image_h: f32,
    title_h: f32,
    comment_h: f32,
    tags_area_h: f32,
    total_h: f32,
}

fn tags_area_height(ui: &mut Ui, clip: &crate::models::Clip, card_w: f32, active_tags: &[String]) -> f32 {
    if clip.tags.is_empty() {
        return 0.0;
    }
    let max_w = (card_w - 20.0).max(20.0);
    let mut x = 0.0;
    let mut rows = 1;
    for tag in &clip.tags {
        let (tw, _) = ui.measure(&tag.name, 11.0, 400, None, false);
        let chip_w = tw + 20.0;
        if x > 0.0 && x + chip_w > max_w {
            rows += 1;
            x = 0.0;
        }
        x += chip_w + 5.0;
    }
    let _ = active_tags;
    // .tags padding: 10px all around.
    20.0 + rows as f32 * 22.0 + (rows as f32 - 1.0) * 5.0
}

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let ui_w = ui.width;
    let ui_h = ui.height;
    let theme = ui.theme.clone();
    let sidebar_w = super::sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let content_x = inset;
    let content_w = (ui_w - inset - 40.0).max(160.0);

    let cols = if ui_w <= 380.0 {
        1
    } else if ui_w <= 560.0 {
        2
    } else if ui_w <= 820.0 {
        3
    } else if ui_w <= 1180.0 {
        4
    } else {
        5
    };
    let gap = if ui_w <= 820.0 {
        24.0
    } else if ui_w <= 1500.0 {
        36.0
    } else {
        72.0
    };
    let card_w = ((content_w - gap * (cols as f32 - 1.0)) / cols as f32).max(60.0);

    let search_top = TITLEBAR_H + 28.0;
    let cat_top = search_top + 48.0 + 24.0;
    let base_grid_top = cat_top + 40.0 + 28.0;
    let active_bar_top = cat_top + 40.0 + 16.0;
    let active_tags_snapshot = state.home.active_tags.clone();
    let mut active_tag_chips: Vec<(String, f32)> = Vec::new();
    let mut grid_top = base_grid_top;
    if !active_tags_snapshot.is_empty() {
        let mut row_x = 0.0f32;
        let mut rows = 1usize;
        for tag in &active_tags_snapshot {
            let (tw, _) = ui.measure(tag, 13.0, 500, None, false);
            let pw = (tw + 22.0).max(40.0);
            if row_x > 0.0 && row_x + pw > content_w {
                rows += 1;
                row_x = 0.0;
            }
            row_x += pw + 8.0;
            active_tag_chips.push((tag.clone(), pw));
        }
        let bar_h = rows as f32 * 30.0 + (rows.saturating_sub(1)) as f32 * 8.0;
        grid_top = active_bar_top + bar_h + 20.0;
    }

    let viewport = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    let card_px_w = (card_w * ui.scale).round().max(1.0) as u32;

    // Filter indices while keeping the sorted data order.
    let query = state.home.search.trim().to_lowercase();
    let fav_only = state.home.favorites_only;
    let active_cat = state.home.active_category.clone();
    let active_tags = state.home.active_tags.clone();
    let mut indices: Vec<usize> = Vec::new();
    for (i, clip) in state.data.clips.iter().enumerate() {
        if fav_only && !clip.is_favorite {
            continue;
        }
        if let Some(cat) = &active_cat {
            if clip.category.as_deref() != Some(cat.as_str()) {
                continue;
            }
        }
        if !active_tags.is_empty()
            && !active_tags.iter().all(|t| clip.tags.iter().any(|ct| &ct.name == t))
        {
            continue;
        }
        if !query.is_empty() {
            let mut hay = String::new();
            if let Some(t) = &clip.title {
                hay.push_str(t);
            }
            hay.push(' ');
            if let Some(c) = &clip.comment {
                hay.push_str(c);
            }
            hay.push(' ');
            hay.push_str(&clip.url);
            hay.push(' ');
            if let Some(c) = &clip.category {
                hay.push_str(c);
            }
            for t in &clip.tags {
                hay.push(' ');
                hay.push_str(&t.name);
            }
            if !hay.to_lowercase().contains(&query) {
                continue;
            }
        }
        indices.push(i);
    }

    // Layout pass: heuristic text heights keep the first frame cheap. Exact DWrite
    // metrics are filled in on follow-up paints for the cards that are visible.
    let mut items: Vec<CardItem> = Vec::with_capacity(indices.len());
    {
        let data = &state.data;
        let home_ref = &state.home;
        let images = &state.images;
        let mut col_y = vec![grid_top; cols];
        let card_key_w = (card_w * 10.0).round().max(1.0) as u32;
        for (n, &idx) in indices.iter().enumerate() {
            let clip = &data.clips[idx];
            let col = n % cols;
            let x = content_x + col as f32 * (card_w + gap);
            let y = col_y[col];
            let mut key = None;
            let mut source = None;
            let mut image_h = card_w * 9.0 / 16.0;
            if clip.is_folder {
                image_h = 180.0;
            } else if let Some(url) = clip.thumbnail_source_url() {
                if let Some(src) = thumbnail_source(&url) {
                    let req = ImageRequest {
                        source: src.clone(),
                        target_w: card_px_w,
                        target_h: 0,
                        radius: (12.0 * ui.scale).round() as u32,
                        round: RoundMode::All,
                    };
                    let k = req.key();
                    if let Some(img) = images.get(&k) {
                        if img.w > 0 {
                            image_h = card_w * (img.h as f32 / img.w as f32);
                        }
                    }
                    key = Some(k);
                    source = Some(src);
                } else {
                    image_h = 180.0;
                }
            } else {
                image_h = 180.0;
            }
            let title_max_w = (card_w - 20.0).max(20.0);
            let cache_key = (clip.id, card_key_w);
            let metrics = if let Some(m) = home_ref.metrics.get(&cache_key) {
                m.clone()
            } else {
                let title_lines = estimate_lines(clip.display_title(), 14.0, 600, title_max_w).min(2);
                let title_h = title_lines as f32 * TITLE_LINE_H;
                let comment = clip.comment.clone().unwrap_or_default();
                let comment_h = if comment.is_empty() {
                    0.0
                } else {
                    let lines = estimate_lines(&comment, 12.0, 400, title_max_w).min(2);
                    lines as f32 * COMMENT_LINE_H + 3.0
                };
                let tags_h = estimate_tags_area(clip, &home_ref.tag_chip_widths, title_max_w);
                CardMetrics { title_h, comment_h, tags_h, total_h: 0.0 }
            };
            let tags_area_h = metrics.tags_h;
            let total_h = image_h + 14.0 + metrics.title_h + metrics.comment_h + tags_area_h;
            items.push(CardItem {
                idx,
                key,
                source,
                x,
                y,
                image_h,
                title_h: metrics.title_h,
                comment_h: metrics.comment_h,
                tags_area_h,
                total_h,
            });
            col_y[col] = y + total_h + 56.0;
        }
    }
    let max_y = col_y_max(&items);
    let content_h = max_y + 72.0;

    let scroll_id = id_str("home.scroll");
    let offset = ui.scroll_begin(scroll_id, viewport, content_h);
    state.home.scroll = offset;

    let mut actions: Vec<HomeAction> = Vec::new();
    let mut need_repaint = false;

    // ---- Search bar ----
    let search_rect = Rect::new(content_x, search_top - offset, content_w, 48.0);
    let search_style = TextInputStyle {
        font_size: 15.0,
        weight: 350,
        text_color: theme.home_text,
        placeholder_color: theme.home_text.with_alpha(235),
        bg: Color::rgba(32, 34, 49, 222),
        border: Color::rgb(0x363845),
        border_focus: Color::rgb(0x363845),
        radius: 24.0,
        padding_x: 18.0,
        draw_bg: true,
    };
    let search_id = ui.id("home.search");
    {
        let mut text = std::mem::take(&mut state.home.search);
        let r = ui.text_input(search_id, search_rect, &mut text, "Search", &search_style, false);
        state.home.search = text;
        if r.changed {
            need_repaint = true;
        }
    }

    // ---- Categories / favorite pills ----
    let mut pill_entries: Vec<(u8, String)> = vec![(0, "すべて".into()), (1, "お気に入り".into())];
    for cat in &state.data.categories {
        pill_entries.push((2, cat.name.clone()));
    }
    {
        let mut px = content_x;
        let mut py = cat_top - offset;
        for (idx, (kind, label)) in pill_entries.iter().enumerate() {
            let (tw, _) = ui.measure(label, 12.0, 500, None, false);
            let pw = (tw + 28.0).max(40.0);
            if px > content_x && px + pw > content_x + content_w {
                px = content_x;
                py += 50.0;
            }
            let rect = Rect::new(px, py, pw, 40.0);
            let id = hash_id(ui.id("home.pill"), label.as_bytes());
            let resp = ui.interact(rect, id);
            if resp.hovered {
                ui.mark_hand(true);
            }
            let active = match kind {
                0 => state.home.active_category.is_none(),
                1 => state.home.favorites_only,
                _ => state.home.active_category.as_deref() == Some(label.as_str()),
            };
            let mut border = Color::rgba(0, 0, 0, 0);
            let mut fill = Color::rgba(0, 0, 0, 0);
            let mut text_color = Color::rgb(0x9c9c9c);
            if active {
                border = Color::rgb(0xffffff);
                fill = Color::rgba(255, 255, 255, 31);
                text_color = Color::rgb(0xffffff);
            } else if resp.hovered {
                border = Color::rgb(0x9c9c9c);
                fill = Color::rgba(244, 243, 238, 41);
                text_color = Color::rgb(0x9c9c9c);
            }
            if fill.a() > 0 {
                ui.round(rect, 20.0, fill);
            }
            if border.a() > 0 {
                ui.stroke(rect, 20.0, border, 1.0);
            }
            ui.text(
                rect,
                label,
                &TextOpt::new(12.0, 500, text_color).align(HAlign::Center).valign(VAlign::Center),
            );
            if resp.clicked {
                match kind {
                    0 => state.home.active_category = None,
                    1 => state.home.favorites_only = !state.home.favorites_only,
                    _ => state.home.active_category = Some(label.clone()),
                }
                need_repaint = true;
            }
            if resp.right_clicked && *kind == 2 {
                if let Some(sel) = win::popup_menu(ui.hwnd, &["カテゴリを削除"]) {
                    if sel == 0 {
                        if let Some(cat) = state.data.categories.iter().find(|c| &c.name == label) {
                            state.confirm = Some(crate::app::ConfirmDialog {
                                title: "カテゴリを削除".into(),
                                message: format!("カテゴリ「{}」を削除しますか？\nこのカテゴリのクリップは削除されません。", cat.name),
                                confirm_label: "削除".into(),
                                action: ConfirmAction::DeleteCategory(cat.id),
                            });
                            need_repaint = true;
                        }
                    }
                }
            }
            let _ = idx;
            px += pw + 10.0;
        }
    }

    // ---- Selected tag filter bar (below the categories) ----
    if !active_tag_chips.is_empty() {
        let mut px = content_x;
        let mut py = active_bar_top - offset;
        for (tag, pw) in &active_tag_chips {
            if px > content_x && px + *pw > content_x + content_w {
                px = content_x;
                py += 38.0;
            }
            let rect = Rect::new(px, py, *pw, 30.0);
            let id = hash_id(id_str("home.active_tag"), tag.as_bytes());
            let resp = ui.interact(rect, id);
            if resp.hovered {
                ui.mark_hand(true);
                ui.round(rect, 15.0, Color::rgba(255, 255, 255, 26));
            }
            ui.stroke(rect, 15.0, if resp.hovered { Color::rgb(0xffffff) } else { Color::rgba(255, 255, 255, 61) }, 1.0);
            ui.text(
                rect,
                tag,
                &TextOpt::new(13.0, 500, Color::rgb(0xffffff)).align(HAlign::Center).valign(VAlign::Center),
            );
            if resp.clicked {
                state.home.active_tags.retain(|t| t != tag);
                need_repaint = true;
            }
            px += *pw + 8.0;
        }
    }

    // ---- Cards ----
    if items.is_empty() {
        let mid_x = content_x + content_w * 0.5;
        let cy = 250.0 - offset;
        ui.icon(&mut state.images, "sparkle", Rect::new(mid_x - 22.0, cy, 44.0, 44.0), theme.home_muted.with_alpha(200));
        ui.text(
            Rect::new(content_x, cy + 60.0, content_w, 30.0),
            "クリップはまだありません",
            &TextOpt::new(18.0, 600, theme.home_text).align(HAlign::Center),
        );
        ui.text(
            Rect::new(content_x, cy + 94.0, content_w, 22.0),
            "Chrome 拡張機能からクリップを保存してみましょう。",
            &TextOpt::new(13.0, 400, theme.home_muted).align(HAlign::Center),
        );
    } else {
        let do_exact = state.frames >= 2;
        let AppState { data, home, images, .. } = state;
        for item in &items {
            let clip = &data.clips[item.idx];
            let base_y = item.y - offset;
            if base_y + item.total_h < viewport.y || base_y > viewport.bottom() {
                continue;
            }
            // Request images only for visible cards.
            if let (Some(source), Some(key)) = (&item.source, &item.key) {
                if images.get(key).is_none() {
                    let _ = images.request(ImageRequest {
                        source: source.clone(),
                        target_w: card_px_w,
                        target_h: 0,
                        radius: (12.0 * ui.scale).round() as u32,
                        round: RoundMode::All,
                    });
                }
            }
            let base_rect = Rect::new(item.x, base_y, card_w, item.total_h);
            let hovering = ui.hovering(base_rect);
            let y = base_y - if hovering { 2.0 } else { 0.0 };
            let card_id = hash_id(ui.id("home.card"), &clip.id.to_le_bytes());
            let card_resp = ui.interact(Rect::new(item.x, base_y, card_w, item.total_h), card_id);
            if card_resp.hovered {
                ui.mark_hand(true);
            }

            let caption_visible = y + item.image_h + 14.0 < viewport.bottom() - 4.0;

            // Exact metrics for visible cards (once; cached by card width).
            let title_max_w = (card_w - 20.0).max(20.0);
            let cache_key = (clip.id, (card_w * 10.0).round().max(1.0) as u32);
            if do_exact && caption_visible && !home.metrics.contains_key(&cache_key) {
                let title_opt = TextOpt::new(14.0, 600, theme.home_text).wrap(true).line_height(TITLE_LINE_H).max_lines(2);
                let (_, th) = ui.measure_opt(clip.display_title(), &title_opt, title_max_w);
                let exact_title_h = th.min(TITLE_LINE_H * 2.0 + 1.0);
                let comment = clip.comment.clone().unwrap_or_default();
                let exact_comment_h = if comment.is_empty() {
                    0.0
                } else {
                    let comment_opt = TextOpt::new(12.0, 400, theme.home_muted).wrap(true).line_height(COMMENT_LINE_H).max_lines(2);
                    let (_, ch) = ui.measure_opt(&comment, &comment_opt, title_max_w);
                    ch.min(COMMENT_LINE_H * 2.0 + 1.0) + 3.0
                };
                for tag in &clip.tags {
                    if !home.tag_chip_widths.contains_key(&tag.name) {
                        let (tw, _) = ui.measure(&tag.name, 11.0, 400, None, false);
                        home.tag_chip_widths.insert(tag.name.clone(), tw + 20.0);
                    }
                }
                let exact_tags_h = estimate_tags_area(clip, &home.tag_chip_widths, title_max_w);
                let changed = (exact_title_h - item.title_h).abs() > 0.6
                    || (exact_comment_h - item.comment_h).abs() > 0.6
                    || (exact_tags_h - item.tags_area_h).abs() > 0.6;
                home.metrics.insert(
                    cache_key,
                    CardMetrics { title_h: exact_title_h, comment_h: exact_comment_h, tags_h: exact_tags_h, total_h: 0.0 },
                );
                if changed {
                    need_repaint = true;
                }
            }

            // Thumbnail or placeholder.
            let img_rect = Rect::new(item.x, y, card_w, item.image_h);
            let mut drew_image = false;
            if let Some(key) = &item.key {
                if images.get(key).is_some() {
                    ui.image(images, key, img_rect, 1.0);
                    drew_image = true;
                }
            }
            if !drew_image {
                if clip.is_folder {
                    ui.round(img_rect, 12.0, Color::rgb(0x202231));
                    ui.icon(
                        images,
                        "folder",
                        Rect::new(item.x + (card_w - 44.0) * 0.5, y + (item.image_h - 44.0) * 0.5, 44.0, 44.0),
                        theme.muted.with_alpha(200),
                    );
                } else if clip.thumbnail_url.is_some() || clip.is_local() {
                    ui.round(img_rect, 12.0, Color::rgb(0x2a2d40));
                } else if clip.is_local() {
                    ui.round(img_rect, 12.0, Color::rgb(0x202231));
                    ui.icon(
                        images,
                        "clip",
                        Rect::new(item.x + (card_w - 40.0) * 0.5, y + (item.image_h - 40.0) * 0.5, 40.0, 40.0),
                        theme.muted.with_alpha(180),
                    );
                } else {
                    ui.round(img_rect, 12.0, Color::rgb(0x2a2d40));
                    ui.icon(
                        images,
                        "clip",
                        Rect::new(item.x + (card_w - 36.0) * 0.5, y + (item.image_h - 36.0) * 0.5, 36.0, 36.0),
                        theme.muted.with_alpha(160),
                    );
                }
            }

            // Caption (title max 2 lines, comment max 2 lines).
            let cap_x = item.x + 10.0;
            let cap_w = (card_w - 20.0).max(10.0);
            let title_y = y + item.image_h + 14.0;
            let title_rect = Rect::new(cap_x, title_y, cap_w, item.title_h);
            if caption_visible {
            ui.push_clip(title_rect);
            ui.text(
                title_rect,
                clip.display_title(),
                &TextOpt::new(14.0, 600, theme.home_text)
                    .wrap(true)
                    .line_height(TITLE_LINE_H)
                    .max_lines(2),
            );
            ui.pop_clip();
            let mut cursor_y = title_y + item.title_h;
            if !clip.comment.as_deref().unwrap_or("").is_empty() {
                let comment_rect = Rect::new(cap_x, cursor_y + 3.0, cap_w, item.comment_h - 3.0);
                ui.push_clip(comment_rect);
                ui.text(
                    comment_rect,
                    clip.comment.as_deref().unwrap_or(""),
                    &TextOpt::new(12.0, 400, theme.home_muted)
                        .wrap(true)
                        .line_height(COMMENT_LINE_H)
                        .max_lines(2),
                );
                ui.pop_clip();
                cursor_y += item.comment_h;
            }

            // Tags.
            if caption_visible && !clip.tags.is_empty() {
                let tags_top = cursor_y + 10.0;
                let max_w = cap_w;
                let mut tx = 0.0f32;
                let mut ty = 0.0f32;
                for tag in &clip.tags {
                    let chip_w = home
                        .tag_chip_widths
                        .get(&tag.name)
                        .copied()
                        .unwrap_or_else(|| estimate_text_width(&tag.name, 11.0, 400) + 20.0);
                    if tx > 0.0 && tx + chip_w > max_w {
                        tx = 0.0;
                        ty += 27.0;
                    }
                    let chip_rect = Rect::new(cap_x + tx, tags_top + ty, chip_w, 22.0);
                    let tag_id = hash_id(card_id, tag.name.as_bytes());
                    let tr = ui.interact(chip_rect, tag_id);
                    if tr.hovered {
                        ui.mark_hand(true);
                    }
                    let active_tag = home.active_tags.iter().any(|t| t == &tag.name);
                    let (bg, border, col) = if active_tag {
                        (Color::rgba(255, 255, 255, 31), Color::rgb(0xffffff), Color::rgb(0xffffff))
                    } else if tr.hovered {
                        (Color::rgba(255, 255, 255, 15), Color::rgb(0x9c9c9c), Color::rgb(0x9c9c9c))
                    } else {
                        (Color::rgba(0, 0, 0, 0), Color::rgba(255, 255, 255, 41), Color::rgb(0x9c9c9c))
                    };
                    if bg.a() > 0 {
                        ui.round(chip_rect, 11.0, bg);
                    }
                    ui.stroke(chip_rect, 11.0, border, 1.0);
                    ui.text(
                        chip_rect,
                        &tag.name,
                        &TextOpt::new(11.0, 400, col).align(HAlign::Center).valign(VAlign::Center),
                    );
                    if tr.clicked {
                        if let Some(pos) = home.active_tags.iter().position(|t| t == &tag.name) {
                            home.active_tags.remove(pos);
                        } else {
                            home.active_tags.push(tag.name.clone());
                        }
                        need_repaint = true;
                    }
                    tx += chip_w + 5.0;
                }
            }
            }

            // Selection outline.
            let selected = home.selected.contains(&clip.id);
            if selected {
                ui.stroke(
                    Rect::new(item.x - 5.0, y - 5.0, card_w + 10.0, item.total_h + 10.0),
                    14.0,
                    Color::rgb(0xd77a50),
                    2.0,
                );
            }

            // Card click.
            if card_resp.clicked {
                if ui.input.ctrl() || ui.input.shift() {
                    if !home.selected.remove(&clip.id) {
                        home.selected.insert(clip.id);
                    }
                    need_repaint = true;
                } else if !home.selected.is_empty() {
                    home.selected.clear();
                    need_repaint = true;
                } else if clip.is_local() {
                    let path = clip.local_path();
                    actions.push(HomeAction::Open(path.to_string_lossy().to_string()));
                } else if !clip.url.is_empty() {
                    actions.push(HomeAction::Open(clip.url.clone()));
                }
            }

            // Hover actions.
            if hovering {
                let buttons: Vec<(&str, String)> = {
                    let mut v = vec![
                        ("pin", "ピン止め".to_string()),
                        ("clipboard", if clip.is_local() { "ファイルパスをコピー".into() } else { "リンクをコピー".into() }),
                    ];
                    if clip.is_local() {
                        v.push(("folder", "エクスプローラーで表示".into()));
                    }
                    v.push(("star", "お気に入り".into()));
                    v.push(("pencil", "編集".into()));
                    v.push(("trash", "削除".into()));
                    v
                };
                let btn_size = 40.0;
                let btn_gap = 7.0;
                let max_row_w = (card_w - 24.0).max(btn_size);
                let mut rows: Vec<Vec<usize>> = Vec::new();
                let mut current: Vec<usize> = Vec::new();
                let mut used = 0.0f32;
                for (i, _) in buttons.iter().enumerate() {
                    let add = if current.is_empty() { btn_size } else { btn_size + btn_gap };
                    if !current.is_empty() && used + add > max_row_w + 0.01 {
                        rows.push(std::mem::take(&mut current));
                        used = btn_size;
                        current.push(i);
                    } else {
                        current.push(i);
                        used += add;
                    }
                }
                if !current.is_empty() {
                    rows.push(current);
                }
                for (row_idx, row) in rows.iter().enumerate() {
                    let row_w = row.len() as f32 * btn_size + (row.len() as f32 - 1.0).max(0.0) * btn_gap;
                    let mut bx = item.x + card_w - 12.0 - row_w;
                    let by = y + 12.0 + row_idx as f32 * (btn_size + btn_gap);
                    for &bi in row {
                        let (icon_name, tooltip) = &buttons[bi];
                        let rect = Rect::new(bx, by, btn_size, btn_size);
                        let bid = hash_id(card_id, icon_name.as_bytes());
                        let br = ui.interact(rect, bid);
                        if br.hovered {
                            ui.mark_hand(true);
                        }
                        if br.hovered {
                            // simple tooltip above button would be clipped by viewport; draw on hover.
                        }
                        let bg = if br.hovered {
                            Color::rgb(0x18181b)
                        } else {
                            Color::rgba(24, 24, 27, 230)
                        };
                        ui.circle(rect.x + 20.0, rect.y + 20.0, 20.0, bg);
                        let (icon, col) = match *icon_name {
                            "pin" => {
                                let pinned = state.pinned.contains(&format!("clip:{}", clip.id));
                                ("pin", if pinned { Color::rgb(0xd77a50) } else { Color::rgb(0xf4f4f2) })
                            }
                            "star" => {
                                if clip.is_favorite {
                                    ("star_filled", Color::rgb(0xd77a50))
                                } else {
                                    ("star", Color::rgb(0xf4f4f2))
                                }
                            }
                            other => (other, Color::rgb(0xf4f4f2)),
                        };
                        ui.icon(images, icon, Rect::new(rect.x + 12.0, rect.y + 12.0, 16.0, 16.0), col);
                        if br.clicked {
                            match *icon_name {
                                "pin" => actions.push(HomeAction::TogglePin(format!("clip:{}", clip.id))),
                                "clipboard" => {
                                    let value = if clip.is_local() {
                                        clip.local_path().to_string_lossy().to_string()
                                    } else {
                                        clip.url.clone()
                                    };
                                    actions.push(HomeAction::Copy(value, tooltip.clone()));
                                }
                                "folder" => {
                                    let dir = if clip.is_local() {
                                        clip.local_path()
                                    } else {
                                        std::path::PathBuf::from(&clip.url)
                                    };
                                    let p = if dir.is_dir() { dir } else { dir.parent().map(|p| p.to_path_buf()).unwrap_or(dir) };
                                    actions.push(HomeAction::Open(p.to_string_lossy().to_string()));
                                }
                                "star" => actions.push(HomeAction::ToggleFav(clip.id)),
                                "pencil" => actions.push(HomeAction::Edit(clip.id)),
                                "trash" => actions.push(HomeAction::Delete(clip.id)),
                                _ => {}
                            }
                        }
                        bx += btn_size + btn_gap;
                    }
                }
            }
            let _ = &item.tags_area_h;
        }
    }

    ui.scroll_end(scroll_id, viewport, content_h, &theme);

    // ---- Apply deferred actions ----
    for action in actions {
        match action {
            HomeAction::ToggleFav(id) => {
                let _ = crate::db::toggle_favorite(&state.conn, id);
                state.reload_data();
                need_repaint = true;
            }
            HomeAction::Delete(id) => {
                if let Some(clip) = state.data.clips.iter().find(|c| c.id == id) {
                    state.confirm = Some(crate::app::ConfirmDialog {
                        title: "クリップを削除".into(),
                        message: format!("「{}」を削除しますか？", clip.display_title()),
                        confirm_label: "削除".into(),
                        action: ConfirmAction::DeleteClip(id),
                    });
                }
            }
            HomeAction::Edit(id) => {
                if let Some(clip) = state.data.clips.iter().find(|c| c.id == id) {
                    state.edit_clip = Some(EditClipModal {
                        clip_id: clip.id,
                        title: clip.title.clone().unwrap_or_default(),
                        comment: clip.comment.clone().unwrap_or_default(),
                        category: clip.category.clone().unwrap_or_default(),
                        tags: clip.tags.iter().map(|t| t.name.clone()).collect(),
                        tag_input: String::new(),
                        thumbnail_url: clip.thumbnail_url.clone().unwrap_or_default(),
                        project_ids: clip.project_ids.clone(),
                        error: None,
                    });
                }
            }
            HomeAction::TogglePin(key) => {
                if let Some(pos) = state.pinned.iter().position(|k| k == &key) {
                    state.pinned.remove(pos);
                } else {
                    state.pinned.push(key);
                }
                state.save_ui_state();
                need_repaint = true;
            }
            HomeAction::Copy(value, label) => {
                if win::clipboard_set_text(&value) {
                    state.toast(&format!("{label}しました"));
                }
            }
            HomeAction::Open(target) => {
                if target.starts_with("http://") || target.starts_with("https://") {
                    let _ = win::shell_open(&target);
                } else if std::path::Path::new(&target).exists() {
                    let _ = win::shell_open(&target);
                }
            }
            HomeAction::Toast(msg) => state.toast(&msg),
        }
    }
    if need_repaint {
        win::invalidate(ui.hwnd);
    }
    let _ = Page::Home;
}

fn col_y_max(items: &[CardItem]) -> f32 {
    let mut max = TITLEBAR_H + 200.0;
    for it in items {
        let bottom = it.y + it.total_h + 56.0;
        if bottom > max {
            max = bottom;
        }
    }
    max
}
