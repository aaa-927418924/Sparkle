use crate::app::{AppState, ConfirmAction};
use crate::db::ClipUpdate;
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::ui::{hash_id, id_str, TextInputStyle, Ui};
use crate::win;

fn modal_button(ui: &mut Ui, rect: Rect, label: &str, primary: bool, danger: bool) -> bool {
    let theme = ui.theme.clone();
    let id = crate::ui::hash_id(id_str("modal.btn"), label.as_bytes());
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    let (bg, border, text) = if primary {
        (if r.hovered { theme.accent } else { theme.accent }, theme.accent, Color::rgb(0x18181b))
    } else if danger {
        (Color::rgba(0, 0, 0, 0), theme.border, theme.danger)
    } else {
        (if r.hovered { theme.surface_hover } else { Color::rgba(0, 0, 0, 0) }, theme.border, theme.text)
    };
    if bg.a() > 0 {
        ui.round(rect, 9.0, bg);
    }
    ui.stroke(rect, 9.0, border, 1.0);
    ui.text(
        rect,
        label,
        &TextOpt::new(13.0, 600, text).align(HAlign::Center).valign(VAlign::Center),
    );
    r.clicked
}

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let escape = ui.input.key_pressed.contains(&0x1B);
    let w = ui.width;
    let h = ui.height;
    if state.confirm.is_some() {
        draw_confirm(ui, state, escape);
    } else if state.edit_clip.is_some() {
        draw_edit_clip(ui, state, escape);
    } else if state.task_modal.is_some() {
        draw_task_modal(ui, state, escape, w, h);
    } else if state.note_rename.is_some() {
        draw_note_rename(ui, state, escape, w, h);
    } else if state.project_modal.is_some() {
        draw_project_modal(ui, state, escape, w, h);
    } else if state.clip_picker.is_some() {
        draw_clip_picker(ui, state, escape, w, h);
    } else if state.pick_modal {
        draw_pick_modal(ui, state, escape, w, h);
    }
    if state.toast.is_some() && state.any_modal_open() {
        super::draw_toast(ui, state);
    }
}

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Day of week with Sunday = 0 (Sakamoto's algorithm).
fn weekday_sun0(y: i32, m: u32, d: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut yy = y;
    if m < 3 {
        yy -= 1;
    }
    let idx = (m.clamp(1, 12) - 1) as usize;
    (((yy + yy / 4 - yy / 100 + yy / 400 + T[idx] + d as i32) % 7) + 7) as u32 % 7
}

fn parse_ymd(s: &str) -> Option<(i32, u32, u32)> {
    let mut it = s.trim().split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    if (1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m) {
        Some((y, m, d))
    } else {
        None
    }
}

fn today_parts() -> (i32, u32, u32) {
    parse_ymd(&super::today_ymd()).unwrap_or((2026, 1, 1))
}

fn format_due_display(due: &str) -> String {
    match parse_ymd(due) {
        Some((y, m, d)) => format!("{y}年{m}月{d}日"),
        None => String::new(),
    }
}

fn draw_task_calendar(ui: &mut Ui, state: &mut AppState, modal: &mut crate::app::TaskModal, rect: Rect, theme: &crate::theme::Theme) -> bool {
    let mut changed = false;
    ui.shadow(rect, 14.0, 12.0, Color::rgba(0, 0, 0, 110));
    ui.round(rect, 14.0, theme.surface_raised);
    ui.stroke(rect, 14.0, theme.border_strong, 1.0);

    let pad = 8.0;
    let inner_x = rect.x + pad;
    let inner_w = rect.w - pad * 2.0;
    let col_w = inner_w / 7.0;
    let header = Rect::new(inner_x, rect.y + pad, inner_w, 30.0);
    ui.text(
        header,
        &format!("{}年{}月", modal.cal_year, modal.cal_month),
        &TextOpt::new(14.0, 600, theme.text).align(HAlign::Center).valign(VAlign::Center),
    );
    let prev_rect = Rect::new(header.x, header.y, 30.0, 30.0);
    let next_rect = Rect::new(header.right() - 30.0, header.y, 30.0, 30.0);
    for (r, id_key, icon, prev) in [
        (prev_rect, "taskmodal.cal.prev", "back", true),
        (next_rect, "taskmodal.cal.next", "forward", false),
    ] {
        let resp = ui.interact(r, id_str(id_key));
        if resp.hovered {
            ui.mark_hand(true);
            ui.round(r, 8.0, theme.surface_hover);
        }
        ui.icon(&mut state.images, icon, Rect::new(r.x + 7.0, r.y + 7.0, 16.0, 16.0), theme.text);
        if resp.clicked {
            if prev {
                if modal.cal_month <= 1 {
                    modal.cal_month = 12;
                    modal.cal_year -= 1;
                } else {
                    modal.cal_month -= 1;
                }
            } else if modal.cal_month >= 12 {
                modal.cal_month = 1;
                modal.cal_year += 1;
            } else {
                modal.cal_month += 1;
            }
            changed = true;
        }
    }

    let wk_y = rect.y + pad + 30.0 + 6.0;
    for (i, label) in ["日", "月", "火", "水", "木", "金", "土"].iter().enumerate() {
        ui.text(
            Rect::new(inner_x + i as f32 * col_w, wk_y, col_w, 18.0),
            label,
            &TextOpt::new(11.0, 600, theme.muted).align(HAlign::Center).valign(VAlign::Center),
        );
    }

    let grid_top = wk_y + 18.0 + 2.0;
    let row_h = 32.0f32;
    let (ty, tm, td) = today_parts();
    let today_str = format!("{:04}-{:02}-{:02}", ty, tm, td);
    let days = days_in_month(modal.cal_year, modal.cal_month);
    let first = weekday_sun0(modal.cal_year, modal.cal_month, 1) as usize;
    for day in 1..=days {
        let idx = first + (day as usize - 1);
        let row = idx / 7;
        let col = idx % 7;
        if row >= 6 {
            break;
        }
        let cell = Rect::new(
            inner_x + col as f32 * col_w + 2.0,
            grid_top + row as f32 * row_h + 1.0,
            col_w - 4.0,
            row_h - 2.0,
        );
        let date_str = format!("{:04}-{:02}-{:02}", modal.cal_year, modal.cal_month, day);
        let did = hash_id(id_str("taskmodal.cal.day"), date_str.as_bytes());
        let resp = ui.interact(cell, did);
        if resp.hovered {
            ui.mark_hand(true);
        }
        let selected = modal.due_date == date_str;
        let is_today = date_str == today_str;
        if selected {
            ui.round(cell, 8.0, theme.accent);
        } else if resp.hovered {
            ui.round(cell, 8.0, theme.surface_hover);
        } else if is_today {
            ui.stroke(cell, 8.0, theme.accent, 1.0);
        }
        let fg = if selected {
            Color::rgb(0x18181b)
        } else if is_today {
            theme.accent
        } else {
            theme.text
        };
        let weight = if selected { 700 } else { 400 };
        ui.text(
            cell,
            &day.to_string(),
            &TextOpt::new(13.0, weight, fg).align(HAlign::Center).valign(VAlign::Center),
        );
        if resp.clicked {
            modal.due_date = date_str;
            modal.calendar_open = false;
            changed = true;
        }
    }

    let footer_y = grid_top + 6.0 * row_h + 6.0;
    let today_rect = Rect::new(inner_x, footer_y, 84.0, 30.0);
    let clear_rect = Rect::new(inner_x + inner_w - 84.0, footer_y, 84.0, 30.0);
    let small_button = |ui: &mut Ui, r: Rect, id: crate::ui::Id, label: &str, accent: bool| -> bool {
        let resp = ui.interact(r, id);
        if resp.hovered {
            ui.mark_hand(true);
            ui.round(r, 8.0, theme.surface_hover);
        }
        ui.stroke(r, 8.0, if resp.hovered { theme.accent } else { theme.border_strong }, 1.0);
        ui.text(
            r,
            label,
            &TextOpt::new(12.0, 600, if accent { theme.accent } else { theme.text })
                .align(HAlign::Center)
                .valign(VAlign::Center),
        );
        resp.clicked
    };
    if small_button(ui, today_rect, id_str("taskmodal.cal.today"), "今日", false) {
        modal.due_date = today_str;
        modal.cal_year = ty;
        modal.cal_month = tm;
        modal.calendar_open = false;
        changed = true;
    }
    if small_button(ui, clear_rect, id_str("taskmodal.cal.clear"), "クリア", true) {
        modal.due_date.clear();
        modal.calendar_open = false;
        changed = true;
    }
    changed
}

fn draw_task_modal(ui: &mut Ui, state: &mut AppState, escape: bool, w: f32, h: f32) {
    let theme = ui.theme.clone();
    let Some(mut modal) = state.task_modal.take() else { return };
    let box_w = 420.0f32.min(w - 32.0);
    let box_h = 372.0f32.min(h - 48.0);
    let bx = ((w - box_w) * 0.5).round();
    let by = ((h - box_h) * 0.5).round().max(36.0);
    let box_rect = Rect::new(bx, by, box_w, box_h);
    let due_rect = Rect::new(bx + 22.0, by + 160.0, 220.0, 38.0);
    let cal_h = 300.0f32;
    let cal_rect = Rect::new(
        bx + 22.0,
        (due_rect.bottom() + 6.0).min(h - cal_h - 8.0).max(8.0),
        box_w - 44.0,
        cal_h,
    );
    let cal_open = modal.calendar_open;
    let mut close = escape && !cal_open;
    let mut close_cal = escape && cal_open;
    let backdrop = ui.interact(Rect::new(0.0, 0.0, w, h), id_str("modal.task.backdrop"));
    if backdrop.clicked {
        if cal_open {
            if !cal_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
                close_cal = true;
            }
        } else if !box_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
            close = true;
        }
    }
    if close {
        state.task_modal = None;
        return;
    }
    ui.fill(Rect::new(0.0, 0.0, w, h), Color::rgba(0, 0, 0, 168));
    ui.shadow(box_rect, 16.0, 16.0, Color::rgba(0, 0, 0, 100));
    ui.round(box_rect, 19.0, theme.surface_raised);
    ui.stroke(box_rect, 19.0, theme.border_strong, 1.0);
    ui.text(
        Rect::new(bx + 22.0, by + 20.0, box_w - 44.0, 26.0),
        "タスクを編集",
        &TextOpt::new(18.0, 700, theme.text),
    );
    let mut style = TextInputStyle::dark(&theme);
    style.bg = theme.bg;
    style.font_size = 14.0;

    // While the calendar is open the modal controls underneath are drawn but
    // not interactive; the calendar overlay handles input.
    let prev_blocked = ui.input_blocked;
    if cal_open {
        ui.input_blocked = true;
        ui.state.focused = None;
    }

    ui.text(Rect::new(bx + 22.0, by + 62.0, box_w - 44.0, 18.0), "タイトル", &TextOpt::new(13.0, 600, theme.muted));
    ui.text_input(
        ui.id("taskmodal.title"),
        Rect::new(bx + 22.0, by + 84.0, box_w - 44.0, 38.0),
        &mut modal.title,
        "",
        &style,
        false,
    );
    ui.text(Rect::new(bx + 22.0, by + 138.0, box_w - 44.0, 18.0), "期限", &TextOpt::new(13.0, 600, theme.muted));
    let due_resp = ui.interact(due_rect, id_str("taskmodal.due"));
    if due_resp.hovered {
        ui.mark_hand(true);
    }
    ui.round(due_rect, 8.0, theme.bg);
    ui.stroke(
        due_rect,
        8.0,
        if due_resp.hovered || modal.calendar_open { theme.accent } else { theme.border },
        1.0,
    );
    let due_label = format_due_display(&modal.due_date);
    if due_label.is_empty() {
        ui.text(
            Rect::new(due_rect.x + 12.0, due_rect.y, due_rect.w - 44.0, due_rect.h),
            "期限を選択",
            &TextOpt::new(14.0, 400, theme.muted).valign(VAlign::Center),
        );
    } else {
        ui.text(
            Rect::new(due_rect.x + 12.0, due_rect.y, due_rect.w - 44.0, due_rect.h),
            &due_label,
            &TextOpt::new(14.0, 500, theme.text).valign(VAlign::Center),
        );
    }
    ui.icon(
        &mut state.images,
        "calendar",
        Rect::new(due_rect.right() - 30.0, due_rect.y + 11.0, 16.0, 16.0),
        if modal.calendar_open { theme.accent } else { theme.muted },
    );
    if due_resp.clicked {
        modal.calendar_open = true;
        if let Some((y, m, _)) = parse_ymd(&modal.due_date) {
            modal.cal_year = y;
            modal.cal_month = m;
        } else {
            let (ty, tm, _) = today_parts();
            modal.cal_year = ty;
            modal.cal_month = tm;
        }
        ui.state.focused = None;
    }

    ui.text(Rect::new(bx + 22.0, by + 214.0, box_w - 44.0, 18.0), "優先度", &TextOpt::new(13.0, 600, theme.muted));
    let stars_rect = Rect::new(bx + 22.0, by + 236.0, box_w - 44.0, 40.0);
    ui.round(stars_rect, 8.0, theme.bg);
    ui.stroke(stars_rect, 8.0, theme.border, 1.0);
    for i in 1..=5i64 {
        let sx = stars_rect.x + 8.0 + (i - 1) as f32 * 34.0;
        let sr = ui.interact(
            Rect::new(sx, stars_rect.y + 2.0, 32.0, 36.0),
            crate::ui::hash_id(id_str("taskmodal.star"), &i.to_le_bytes()),
        );
        if sr.hovered {
            ui.mark_hand(true);
        }
        let on = i <= modal.priority;
        let col = if on { theme.accent } else { theme.muted };
        ui.text(
            Rect::new(sx, stars_rect.y, 32.0, 40.0),
            if on { "★" } else { "☆" },
            &TextOpt::new(22.0, 400, col).align(HAlign::Center).valign(VAlign::Center),
        );
        if sr.clicked {
            modal.priority = if modal.priority == i { 0 } else { i };
        }
    }
    let clear_rect = Rect::new(stars_rect.x + 190.0, stars_rect.y + 8.0, 56.0, 24.0);
    if modal_button(ui, clear_rect, "クリア", false, false) {
        modal.priority = 0;
    }
    if let Some(err) = &modal.error {
        ui.text(Rect::new(bx + 22.0, by + 286.0, box_w - 44.0, 18.0), err, &TextOpt::new(12.0, 500, theme.danger));
    }
    let btn_y = by + box_h - 50.0;
    let cancel = modal_button(ui, Rect::new(bx + box_w - 206.0, btn_y, 84.0, 36.0), "キャンセル", false, false);
    let save = modal_button(ui, Rect::new(bx + box_w - 112.0, btn_y, 90.0, 36.0), "保存", true, false);
    ui.input_blocked = prev_blocked;

    if close_cal {
        modal.calendar_open = false;
    }
    if cancel {
        state.task_modal = None;
        win::invalidate(ui.hwnd);
        return;
    }
    if save {
        let title = modal.title.trim().to_string();
        if title.is_empty() {
            modal.error = Some("タイトルを入力してください。".into());
            state.task_modal = Some(modal);
            win::invalidate(ui.hwnd);
            return;
        }
        let due = modal.due_date.trim().to_string();
        let priority = modal.priority;
        let task_id = modal.task_id;
        let project_id = modal.project_id;
        let res = match task_id {
            Some(id) => crate::db::update_task(&state.conn, id, Some(&title), Some(&due), Some(priority), None),
            None => crate::db::create_task(&state.conn, &title, project_id).map(|_| ()),
        };
        match res {
            Ok(()) => {
                state.task_modal = None;
                state.reload_data();
                win::invalidate(ui.hwnd);
                return;
            }
            Err(e) => {
                modal.error = Some(format!("保存に失敗しました: {e}"));
                state.task_modal = Some(modal);
                win::invalidate(ui.hwnd);
                return;
            }
        }
    }

    let mut changed = close_cal;
    if modal.calendar_open {
        if draw_task_calendar(ui, state, &mut modal, cal_rect, &theme) {
            changed = true;
        }
    }
    state.task_modal = Some(modal);
    if changed {
        win::invalidate(ui.hwnd);
    }
}

fn draw_note_rename(ui: &mut Ui, state: &mut AppState, escape: bool, w: f32, h: f32) {
    let theme = ui.theme.clone();
    ui.fill(Rect::new(0.0, 0.0, w, h), Color::rgba(0, 0, 0, 168));
    let box_w = 420.0f32.min(w - 32.0);
    let box_h = 214.0f32;
    let bx = ((w - box_w) * 0.5).round();
    let by = ((h - box_h) * 0.5).round().max(36.0);
    let box_rect = Rect::new(bx, by, box_w, box_h);
    let backdrop = ui.interact(Rect::new(0.0, 0.0, w, h), id_str("modal.note.backdrop"));
    let mut close = escape;
    if backdrop.clicked && !box_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
        close = true;
    }
    ui.shadow(box_rect, 16.0, 16.0, Color::rgba(0, 0, 0, 100));
    ui.round(box_rect, 19.0, theme.surface_raised);
    ui.stroke(box_rect, 19.0, theme.border_strong, 1.0);
    ui.text(
        Rect::new(bx + 22.0, by + 20.0, box_w - 44.0, 26.0),
        "メモ名を変更",
        &TextOpt::new(18.0, 700, theme.text),
    );
    let mut style = TextInputStyle::dark(&theme);
    style.bg = theme.bg;
    style.font_size = 14.0;
    let Some(modal) = state.note_rename.as_mut() else { return };
    ui.text(Rect::new(bx + 22.0, by + 58.0, box_w - 44.0, 18.0), "タイトル", &TextOpt::new(13.0, 600, theme.muted));
    let submit = ui
        .text_input(ui.id("noterename.title"), Rect::new(bx + 22.0, by + 80.0, box_w - 44.0, 38.0), &mut modal.title, "", &style, false)
        .submitted;
    if let Some(err) = &modal.error {
        ui.text(Rect::new(bx + 22.0, by + 124.0, box_w - 44.0, 18.0), err, &TextOpt::new(12.0, 500, theme.danger));
    }
    let btn_y = by + box_h - 50.0;
    let cancel = modal_button(ui, Rect::new(bx + box_w - 206.0, btn_y, 84.0, 36.0), "キャンセル", false, false);
    let save = modal_button(ui, Rect::new(bx + box_w - 112.0, btn_y, 90.0, 36.0), "保存", true, false) || submit;
    if close || cancel {
        state.note_rename = None;
        return;
    }
    if save {
        let Some(modal) = state.note_rename.as_ref() else { return };
        let title = modal.title.trim().to_string();
        if title.is_empty() {
            if let Some(m) = state.note_rename.as_mut() {
                m.error = Some("タイトルを入力してください。".into());
            }
            return;
        }
        let id = modal.note_id;
        match crate::db::update_note(&state.conn, id, Some(&title), None, None) {
            Ok(()) => {
                state.note_rename = None;
                state.reload_data();
                win::invalidate(ui.hwnd);
            }
            Err(e) => {
                if let Some(m) = state.note_rename.as_mut() {
                    m.error = Some(format!("更新に失敗しました: {e}"));
                }
            }
        }
    }
}

fn draw_project_modal(ui: &mut Ui, state: &mut AppState, escape: bool, w: f32, h: f32) {
    let theme = ui.theme.clone();
    ui.fill(Rect::new(0.0, 0.0, w, h), Color::rgba(0, 0, 0, 168));
    let box_w = 440.0f32.min(w - 32.0);
    let box_h = 336.0f32;
    let bx = ((w - box_w) * 0.5).round();
    let by = ((h - box_h) * 0.5).round().max(36.0);
    let box_rect = Rect::new(bx, by, box_w, box_h);
    let backdrop = ui.interact(Rect::new(0.0, 0.0, w, h), id_str("modal.project.backdrop"));
    let mut close = escape;
    if backdrop.clicked && !box_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
        close = true;
    }
    ui.shadow(box_rect, 16.0, 16.0, Color::rgba(0, 0, 0, 100));
    ui.round(box_rect, 20.0, theme.surface_raised);
    ui.stroke(box_rect, 20.0, theme.border_strong, 1.0);
    let is_new = state.project_modal.as_ref().map(|m| m.project_id.is_none()).unwrap_or(false);
    ui.text(
        Rect::new(bx + 22.0, by + 20.0, box_w - 44.0, 26.0),
        if is_new { "新規プロジェクト" } else { "プロジェクトを編集" },
        &TextOpt::new(18.0, 700, theme.text),
    );
    let mut style = TextInputStyle::dark(&theme);
    style.bg = theme.bg;
    style.font_size = 14.0;
    let Some(modal) = state.project_modal.as_mut() else { return };
    ui.text(Rect::new(bx + 22.0, by + 62.0, box_w - 44.0, 18.0), "プロジェクト名", &TextOpt::new(13.0, 600, theme.muted));
    ui.text_input(ui.id("projectmodal.name"), Rect::new(bx + 22.0, by + 84.0, box_w - 44.0, 38.0), &mut modal.name, "", &style, false);
    ui.text(Rect::new(bx + 22.0, by + 134.0, box_w - 44.0, 18.0), "説明", &TextOpt::new(13.0, 600, theme.muted));
    ui.text_input(ui.id("projectmodal.desc"), Rect::new(bx + 22.0, by + 156.0, box_w - 44.0, 84.0), &mut modal.description, "説明（任意）", &style, true);
    if let Some(err) = &modal.error {
        ui.text(Rect::new(bx + 22.0, by + 246.0, box_w - 44.0, 18.0), err, &TextOpt::new(12.0, 500, theme.danger));
    }
    let btn_y = by + box_h - 50.0;
    let cancel = modal_button(ui, Rect::new(bx + box_w - 206.0, btn_y, 84.0, 36.0), "キャンセル", false, false);
    let save = modal_button(ui, Rect::new(bx + box_w - 112.0, btn_y, 90.0, 36.0), "保存", true, false);
    if close || cancel {
        state.project_modal = None;
        return;
    }
    if save {
        let Some(modal) = state.project_modal.as_ref() else { return };
        let name = modal.name.trim().to_string();
        let description = modal.description.trim().to_string();
        let res = match modal.project_id {
            Some(id) => {
                // Empty title on edit reverts to the previous state (no change).
                if name.is_empty() {
                    state.project_modal = None;
                    win::invalidate(ui.hwnd);
                    return;
                }
                // Always pass the description (even empty) so clearing it persists.
                crate::db::update_project(&state.conn, id, Some(&name), Some(description.as_str()), None)
            }
            None => {
                if name.is_empty() {
                    if let Some(m) = state.project_modal.as_mut() {
                        m.error = Some("プロジェクト名を入力してください。".into());
                    }
                    return;
                }
                let desc_opt = if description.is_empty() { None } else { Some(description.as_str()) };
                crate::db::create_project(&state.conn, &name, desc_opt).map(|_| ())
            }
        };
        match res {
            Ok(()) => {
                state.project_modal = None;
                state.reload_data();
                win::invalidate(ui.hwnd);
            }
            Err(e) => {
                if let Some(m) = state.project_modal.as_mut() {
                    m.error = Some(format!("保存に失敗しました: {e}"));
                }
            }
        }
    }
}

fn draw_confirm(ui: &mut Ui, state: &mut AppState, escape: bool) {
    let theme = ui.theme.clone();
    let w = ui.width;
    let h = ui.height;
    ui.fill(Rect::new(0.0, 0.0, w, h), Color::rgba(0, 0, 0, 168));
    let Some(dialog) = &state.confirm else { return };
    let title = dialog.title.clone();
    let message = dialog.message.clone();
    let confirm_label = dialog.confirm_label.clone();
    let (msg_w, msg_h) = ui.measure(&message, 13.0, 400, Some(340.0), true);
    let box_w = 388.0;
    let box_h = (96.0 + msg_h + 56.0).max(160.0);
    let bx = ((w - box_w) * 0.5).round();
    let by = ((h - box_h) * 0.5).round().max(44.0);
    let box_rect = Rect::new(bx, by, box_w, box_h);
    // Backdrop click closes.
    let backdrop_id = id_str("modal.confirm.backdrop");
    let backdrop = ui.interact(Rect::new(0.0, 0.0, w, h), backdrop_id);
    ui.shadow(box_rect, 16.0, 14.0, Color::rgba(0, 0, 0, 90));
    ui.round(box_rect, 16.0, theme.surface_raised);
    ui.stroke(box_rect, 16.0, theme.border_strong, 1.0);
    ui.text(
        Rect::new(bx + 24.0, by + 22.0, box_w - 48.0, 26.0),
        &title,
        &TextOpt::new(17.0, 700, theme.text),
    );
    ui.text(
        Rect::new(bx + 24.0, by + 58.0, box_w - 48.0, msg_h + 4.0),
        &message,
        &TextOpt::new(13.0, 400, theme.muted).wrap(true).line_height(19.0),
    );
    let btn_y = by + box_h - 48.0;
    let cancel_rect = Rect::new(bx + box_w - 200.0, btn_y, 82.0, 34.0);
    let ok_rect = Rect::new(bx + box_w - 108.0, btn_y, 84.0, 34.0);
    let mut cancel = modal_button(ui, cancel_rect, "キャンセル", false, false);
    let ok = modal_button(ui, ok_rect, &confirm_label, true, confirm_label == "削除");
    if backdrop.clicked && !box_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
        cancel = true;
    }
    if escape {
        cancel = true;
    }
    if cancel {
        state.confirm = None;
        return;
    }
    let _ = msg_w;
    if ok {
        let action = state.confirm.take().map(|d| d.action);
        match action {
            Some(ConfirmAction::DeleteClip(id)) => {
                match crate::db::delete_clip(&state.conn, id) {
                    Ok(()) => {}
                    Err(e) => state.toast(&format!("削除に失敗しました: {e}")),
                }
                state.home.selected.remove(&id);
                if let Some(pos) = state.pinned.iter().position(|k| k == &format!("clip:{id}")) {
                    state.pinned.remove(pos);
                    state.save_ui_state();
                }
                state.reload_data();
            }
            Some(ConfirmAction::DeleteNote(id)) => {
                match crate::db::delete_note(&state.conn, id) {
                    Ok(()) => {}
                    Err(e) => state.toast(&format!("削除に失敗しました: {e}")),
                }
                state.notes_selected.remove(&id);
                if let Some(pos) = state.pinned.iter().position(|k| k == &format!("note:{id}")) {
                    state.pinned.remove(pos);
                    state.save_ui_state();
                }
                state.reload_data();
            }
            Some(ConfirmAction::BatchDeleteNotes(ids)) => {
                let mut failed: Option<String> = None;
                for id in ids {
                    if let Err(e) = crate::db::delete_note(&state.conn, id) {
                        failed.get_or_insert(e.to_string());
                    }
                    state.notes_selected.remove(&id);
                    let key = format!("note:{id}");
                    state.pinned.retain(|k| k != &key);
                }
                state.save_ui_state();
                if let Some(e) = failed {
                    state.toast(&format!("削除に失敗しました: {e}"));
                }
                state.reload_data();
            }
            Some(ConfirmAction::BatchDeleteProjects(ids)) => {
                let mut failed: Option<String> = None;
                for id in ids {
                    if let Err(e) = crate::db::delete_project(&state.conn, id) {
                        failed.get_or_insert(e.to_string());
                    }
                    state.projects_selected.remove(&id);
                    let key = format!("project:{id}");
                    state.pinned.retain(|k| k != &key);
                }
                state.save_ui_state();
                if let Some(e) = failed {
                    state.toast(&format!("削除に失敗しました: {e}"));
                }
                state.reload_data();
            }
            Some(ConfirmAction::DeleteTask(id)) => {
                match crate::db::delete_task(&state.conn, id) {
                    Ok(()) => {}
                    Err(e) => state.toast(&format!("削除に失敗しました: {e}")),
                }
                state.reload_data();
            }
            Some(ConfirmAction::DeleteProject(id)) => {
                match crate::db::delete_project(&state.conn, id) {
                    Ok(()) => {
                        state.toast("プロジェクトを削除しました");
                    }
                    Err(e) => state.toast(&format!("削除に失敗しました: {e}")),
                }
                if let Some(pos) = state.pinned.iter().position(|k| k == &format!("project:{id}")) {
                    state.pinned.remove(pos);
                    state.save_ui_state();
                }
                if matches!(state.nav, crate::app::Page::ProjectDetail(pid) if pid == id) {
                    state.navigate(crate::app::Page::Projects);
                }
                state.reload_data();
            }
            Some(ConfirmAction::DeleteCategory(id)) => {
                if let Some(cat) = state.data.categories.iter().find(|c| c.id == id) {
                    if state.home.active_category.as_deref() == Some(cat.name.as_str()) {
                        state.home.active_category = None;
                    }
                }
                let _ = crate::db::delete_category(&state.conn, id);
                state.reload_data();
            }
            Some(ConfirmAction::DeleteTag(id)) => {
                let _ = crate::db::delete_tag(&state.conn, id);
                state.reload_data();
            }
            Some(ConfirmAction::DeletePinnedKey(key)) => {
                state.unpin_key(&key);
                state.save_ui_state();
            }
            Some(ConfirmAction::DeletePlugin(id)) => {
                match crate::plugins::remove_plugin(&id) {
                    Ok(()) => state.toast("プラグインを削除しました"),
                    Err(e) => state.toast(&e),
                }
                state.plugin_panel_cache = None;
            }
            Some(ConfirmAction::PluginsReload) => {}
            None => {}
        }
        win::invalidate(ui.hwnd);
    }
}

fn draw_pick_modal(ui: &mut Ui, state: &mut AppState, escape: bool, w: f32, h: f32) {
    let theme = ui.theme.clone();
    ui.fill(Rect::new(0.0, 0.0, w, h), Color::rgba(0, 0, 0, 168));
    let box_w = 460.0f32.min(w - 32.0);
    let box_h = 560.0f32.min(h - 48.0);
    let bx = ((w - box_w) * 0.5).round();
    let by = ((h - box_h) * 0.5).round().max(36.0);
    let box_rect = Rect::new(bx, by, box_w, box_h);
    let backdrop = ui.interact(Rect::new(0.0, 0.0, w, h), id_str("pick.backdrop"));
    let mut close = escape;
    if backdrop.clicked && !box_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
        close = true;
    }
    ui.shadow(box_rect, 16.0, 16.0, Color::rgba(0, 0, 0, 100));
    ui.round(box_rect, 16.0, theme.surface_raised);
    ui.stroke(box_rect, 16.0, theme.border_strong, 1.0);
    ui.text(
        Rect::new(bx + 22.0, by + 20.0, box_w - 70.0, 26.0),
        "おすすめに追加するクリップ",
        &TextOpt::new(18.0, 700, theme.text),
    );
    let close_rect = Rect::new(bx + box_w - 54.0, by + 14.0, 34.0, 34.0);
    if modal_button(ui, close_rect, "×", false, false) {
        close = true;
    }
    let mut style = TextInputStyle::dark(&theme);
    style.bg = theme.bg;
    style.font_size = 13.0;
    let search_rect = Rect::new(bx + 22.0, by + 58.0, box_w - 44.0, 38.0);
    ui.text_input(ui.id("pick.search"), search_rect, &mut state.pick_search, "クリップを検索…", &style, false);
    let list_rect = Rect::new(bx + 22.0, by + 108.0, box_w - 44.0, box_h - 148.0);
    let q = state.pick_search.trim().to_lowercase();
    let picks: Vec<i64> = state.data.profile.picks.clone();
    let candidates: Vec<usize> = state
        .data
        .clips
        .iter()
        .enumerate()
        .filter(|(_, c)| !picks.contains(&c.id))
        .filter(|(_, c)| {
            if q.is_empty() {
                return true;
            }
            let mut hay = String::new();
            hay.push_str(c.title.as_deref().unwrap_or(""));
            hay.push(' ');
            hay.push_str(&c.url);
            hay.push(' ');
            hay.push_str(c.comment.as_deref().unwrap_or(""));
            for t in &c.tags {
                hay.push(' ');
                hay.push_str(&t.name);
            }
            hay.to_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect();
    let row_h = 58.0f32;
    let content_h = candidates.len() as f32 * row_h;
    if ui.hovering(list_rect) && ui.input.wheel.abs() > 0.0001 {
        state.pick_scroll = (state.pick_scroll - ui.input.wheel * 64.0).clamp(0.0, (content_h - list_rect.h).max(0.0));
        ui.input.wheel = 0.0;
    }
    state.pick_scroll = state.pick_scroll.clamp(0.0, (content_h - list_rect.h).max(0.0));
    let scroll = state.pick_scroll;
    ui.push_clip(list_rect);
    if candidates.is_empty() {
        ui.text(
            Rect::new(list_rect.x, list_rect.y + 16.0, list_rect.w, 24.0),
            "該当するクリップがありません",
            &TextOpt::new(13.0, 400, theme.muted).align(HAlign::Center),
        );
    }
    let mut add_id: Option<i64> = None;
    for (n, &ci) in candidates.iter().enumerate() {
        let clip = &state.data.clips[ci];
        let ry = list_rect.y + n as f32 * row_h - scroll;
        if ry + row_h < list_rect.y || ry > list_rect.bottom() {
            continue;
        }
        let row = Rect::new(list_rect.x, ry, list_rect.w, row_h);
        ui.round(row, 9.0, theme.bg);
        ui.stroke(row, 9.0, theme.border, 1.0);
        let thumb = Rect::new(row.x + 8.0, row.y + 7.0, 72.0, 44.0);
        let mut drew = false;
        if let Some(url) = clip.thumbnail_source_url() {
            if let Some(src) = crate::images::thumbnail_source(&url) {
                let req = crate::images::ImageRequest {
                    source: src,
                    target_w: (72.0 * ui.scale).round() as u32,
                    target_h: (44.0 * ui.scale).round() as u32,
                    radius: (6.0 * ui.scale).round() as u32,
                    round: crate::images::RoundMode::All,
                };
                let key = state.images.request(req);
                if state.images.get(&key).is_some() {
                    ui.image(&mut state.images, &key, thumb, 1.0);
                    drew = true;
                }
            }
        }
        if !drew {
            ui.round(thumb, 6.0, theme.surface_raised);
        }
        ui.text(
            Rect::new(row.x + 90.0, row.y + 10.0, row.w - 160.0, 20.0),
            clip.display_title(),
            &TextOpt::new(13.0, 600, theme.text).ellipsis(true),
        );
        ui.text(
            Rect::new(row.x + 90.0, row.y + 31.0, row.w - 160.0, 18.0),
            &clip.url,
            &TextOpt::new(11.0, 400, theme.muted).ellipsis(true),
        );
        let add_rect = Rect::new(row.right() - 66.0, row.y + 14.0, 56.0, 30.0);
        let aid = crate::ui::hash_id(id_str("pick.add"), &clip.id.to_le_bytes());
        let ar = ui.interact(add_rect, aid);
        if ar.hovered {
            ui.mark_hand(true);
        }
        ui.round(add_rect, 15.0, theme.accent_soft);
        ui.text(
            add_rect,
            "追加",
            &TextOpt::new(12.0, 600, theme.accent).align(HAlign::Center).valign(VAlign::Center),
        );
        if ar.clicked {
            add_id = Some(clip.id);
        }
    }
    ui.pop_clip();
    if close {
        state.pick_modal = false;
        return;
    }
    if let Some(cid) = add_id {
        if state.data.profile.picks.len() >= 3 {
            state.toast("おすすめのクリップは3つまで登録できます。");
            state.pick_modal = false;
        } else {
            let _ = crate::db::add_pick(&state.conn, cid);
            state.reload_data();
            state.toast("おすすめに追加しました");
            if state.data.profile.picks.len() >= 3 {
                state.pick_modal = false;
            }
            win::invalidate(ui.hwnd);
        }
    }
}

fn draw_clip_picker(ui: &mut Ui, state: &mut AppState, escape: bool, w: f32, h: f32) {
    let theme = ui.theme.clone();
    ui.fill(Rect::new(0.0, 0.0, w, h), Color::rgba(0, 0, 0, 168));
    let box_w = 860.0f32.min(w - 40.0);
    let box_h = 620.0f32.min(h - 56.0);
    let bx = ((w - box_w) * 0.5).round();
    let by = ((h - box_h) * 0.5).round().max(36.0);
    let box_rect = Rect::new(bx, by, box_w, box_h);
    let backdrop = ui.interact(Rect::new(0.0, 0.0, w, h), id_str("picker.backdrop"));
    let mut close = escape;
    if backdrop.clicked && !box_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
        close = true;
    }
    ui.shadow(box_rect, 16.0, 18.0, Color::rgba(0, 0, 0, 110));
    ui.round(box_rect, 16.0, theme.surface_raised);
    ui.stroke(box_rect, 16.0, theme.border_strong, 1.0);
    ui.text(
        Rect::new(bx + 24.0, by + 20.0, box_w - 80.0, 26.0),
        "クリップを追加",
        &TextOpt::new(20.0, 700, theme.text),
    );
    let close_rect = Rect::new(bx + box_w - 58.0, by + 16.0, 36.0, 36.0);
    if modal_button(ui, close_rect, "×", false, false) {
        close = true;
    }
    let mut style = TextInputStyle::dark(&theme);
    style.bg = theme.bg;
    style.font_size = 13.0;
    let Some(picker) = state.clip_picker.as_mut() else { return };
    let search_rect = Rect::new(bx + 24.0, by + 58.0, box_w - 48.0, 38.0);
    ui.text_input(ui.id("picker.search"), search_rect, &mut picker.search, "タイトル・URL・コメントで検索…", &style, false);
    let q = picker.search.trim().to_lowercase();
    let pid = picker.project_id;
    let list_rect = Rect::new(bx + 24.0, by + 108.0, box_w - 48.0, box_h - 132.0);
    let mut candidates: Vec<usize> = state
        .data
        .clips
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.project_ids.contains(&pid))
        .filter(|(_, c)| {
            if q.is_empty() {
                return true;
            }
            let mut hay = String::new();
            hay.push_str(c.title.as_deref().unwrap_or(""));
            hay.push(' ');
            hay.push_str(c.comment.as_deref().unwrap_or(""));
            hay.push(' ');
            hay.push_str(&c.url);
            hay.to_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect();
    candidates.sort_by_key(|&i| i);
    let row_h = 66.0f32;
    let cols = if list_rect.w > 640.0 { 2 } else { 1 };
    let cell_w = (list_rect.w - 14.0 * (cols as f32 - 1.0)) / cols as f32;
    let rows = (candidates.len() + cols - 1) / cols;
    let content_h = rows as f32 * (row_h + 10.0);
    if ui.hovering(list_rect) && ui.input.wheel.abs() > 0.0001 {
        picker.scroll = (picker.scroll - ui.input.wheel * 64.0).clamp(0.0, (content_h - list_rect.h).max(0.0));
        ui.input.wheel = 0.0;
    }
    picker.scroll = picker.scroll.clamp(0.0, (content_h - list_rect.h).max(0.0));
    let scroll = picker.scroll;
    ui.push_clip(list_rect);
    if candidates.is_empty() {
        ui.text(
            Rect::new(list_rect.x, list_rect.y + 20.0, list_rect.w, 24.0),
            "該当するクリップがありません",
            &TextOpt::new(13.0, 400, theme.muted).align(HAlign::Center),
        );
    }
    let mut to_link: Option<i64> = None;
    for (n, &ci) in candidates.iter().enumerate() {
        let clip = &state.data.clips[ci];
        let col = n % cols;
        let row = n / cols;
        let rx = list_rect.x + col as f32 * (cell_w + 14.0);
        let ry = list_rect.y + row as f32 * (row_h + 10.0) - scroll;
        if ry + row_h < list_rect.y || ry > list_rect.bottom() {
            continue;
        }
        let cell = Rect::new(rx, ry, cell_w, row_h);
        ui.round(cell, 10.0, theme.bg);
        ui.stroke(cell, 10.0, theme.border, 1.0);
        let img_rect = Rect::new(rx + 8.0, ry + 8.0, 88.0, 50.0);
        let mut drew = false;
        if let Some(url) = clip.thumbnail_source_url() {
            if let Some(src) = crate::images::thumbnail_source(&url) {
                let req = crate::images::ImageRequest {
                    source: src,
                    target_w: (88.0 * ui.scale).round() as u32,
                    target_h: (50.0 * ui.scale).round() as u32,
                    radius: (6.0 * ui.scale).round() as u32,
                    round: crate::images::RoundMode::All,
                };
                let key = state.images.request(req);
                if state.images.get(&key).is_some() {
                    ui.image(&mut state.images, &key, img_rect, 1.0);
                    drew = true;
                }
            }
        }
        if !drew {
            ui.round(img_rect, 6.0, theme.surface_raised);
        }
        ui.text(
            Rect::new(rx + 104.0, ry + 8.0, cell_w - 104.0 - 64.0, 20.0),
            clip.display_title(),
            &TextOpt::new(13.0, 600, theme.text).ellipsis(true),
        );
        ui.text(
            Rect::new(rx + 104.0, ry + 30.0, cell_w - 104.0 - 64.0, 18.0),
            clip.url.as_str(),
            &TextOpt::new(11.0, 400, theme.muted).ellipsis(true),
        );
        let add_rect = Rect::new(rx + cell_w - 64.0, ry + 17.0, 54.0, 32.0);
        let aid = crate::ui::hash_id(id_str("picker.add"), &clip.id.to_le_bytes());
        let ar = ui.interact(add_rect, aid);
        if ar.hovered {
            ui.mark_hand(true);
        }
        ui.round(add_rect, 8.0, if ar.hovered { theme.accent } else { theme.accent_soft });
        ui.text(
            add_rect,
            "添付",
            &TextOpt::new(12.0, 600, if ar.hovered { Color::rgb(0x18181b) } else { theme.accent })
                .align(HAlign::Center)
                .valign(VAlign::Center),
        );
        if ar.clicked {
            to_link = Some(clip.id);
        }
    }
    ui.pop_clip();
    if close {
        state.clip_picker = None;
        return;
    }
    if let Some(cid) = to_link {
        let _ = crate::db::set_project_link(&state.conn, "project_clips", pid, cid, true);
        state.reload_data();
        win::invalidate(ui.hwnd);
    }
}

fn draw_edit_clip(ui: &mut Ui, state: &mut AppState, escape: bool) {
    let theme = ui.theme.clone();
    let w = ui.width;
    let h = ui.height;
    ui.fill(Rect::new(0.0, 0.0, w, h), Color::rgba(0, 0, 0, 168));
    let box_w = 468.0f32.min(w - 32.0);
    let box_h = 640.0f32.min(h - 56.0);
    let bx = ((w - box_w) * 0.5).round();
    let by = ((h - box_h) * 0.5).round().max(40.0);
    let box_rect = Rect::new(bx, by, box_w, box_h);
    ui.shadow(box_rect, 16.0, 16.0, Color::rgba(0, 0, 0, 100));
    ui.round(box_rect, 16.0, theme.surface_raised);
    ui.stroke(box_rect, 16.0, theme.border_strong, 1.0);

    let backdrop_id = id_str("modal.edit.backdrop");
    let backdrop = ui.interact(Rect::new(0.0, 0.0, w, h), backdrop_id);
    let mut close = false;
    if backdrop.clicked && !box_rect.contains(ui.input.mouse_x, ui.input.mouse_y) {
        close = true;
    }
    if escape {
        close = true;
    }

    ui.text(
        Rect::new(bx + 24.0, by + 20.0, box_w - 48.0, 26.0),
        "クリップを編集",
        &TextOpt::new(17.0, 700, theme.text),
    );

    let mut label = |ui: &mut Ui, y: f32, text: &str| {
        ui.text(
            Rect::new(bx + 24.0, y, box_w - 48.0, 18.0),
            text,
            &TextOpt::new(12.0, 600, theme.muted),
        );
    };

    let mut field_style = TextInputStyle::dark(&theme);
    field_style.bg = theme.bg;
    field_style.radius = 10.0;
    field_style.font_size = 13.0;

    let Some(modal) = state.edit_clip.as_mut() else { return };
    let content_w = box_w - 48.0;
    let mut y = by + 56.0;
    label(ui, y, "タイトル");
    y += 20.0;
    let title_rect = Rect::new(bx + 24.0, y, content_w, 38.0);
    ui.text_input(ui.id("edit.title"), title_rect, &mut modal.title, "", &field_style, false);
    y += 48.0;

    label(ui, y, "サムネイル");
    y += 20.0;
    let thumb_rect = Rect::new(bx + 24.0, y, 112.0, 64.0);
    ui.round(thumb_rect, 8.0, theme.bg);
    if !modal.thumbnail_url.trim().is_empty() {
        if let Some(src) = crate::images::thumbnail_source(&modal.thumbnail_url) {
            let req = crate::images::ImageRequest {
                source: src,
                target_w: (112.0 * ui.scale).round() as u32,
                target_h: (64.0 * ui.scale).round() as u32,
                radius: 0,
                round: crate::images::RoundMode::All,
            };
            let key = state.images.request(req);
            if state.images.get(&key).is_some() {
                ui.image(&mut state.images, &key, thumb_rect, 1.0);
            }
        }
    }
    let thumb_btn = Rect::new(bx + 24.0 + 124.0, y + 14.0, 170.0, 36.0);
    if modal_button(ui, thumb_btn, "サムネイルを変更", false, false) {
        if let Some(path) = win::pick_file("サムネイル画像を選択", "画像ファイル (*.png;*.jpg;*.jpeg;*.webp;*.gif)\0*.png;*.jpg;*.jpeg;*.webp;*.gif\0\0") {
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let thumb_dir = crate::paths::thumbnails_dir();
                    let _ = std::fs::create_dir_all(&thumb_dir);
                    let name = format!("native-{}.png", &crate::paths::sha256_hex(&bytes)[..16]);
                    let out_path = thumb_dir.join(&name);
                    if img.save(&out_path).is_ok() {
                        modal.thumbnail_url = format!("/uploads/thumbnails/{name}");
                    }
                }
            }
        }
    }
    y += 76.0;

    label(ui, y, "コメント");
    y += 20.0;
    let comment_rect = Rect::new(bx + 24.0, y, content_w, 72.0);
    ui.text_input(ui.id("edit.comment"), comment_rect, &mut modal.comment, "コメント", &field_style, true);
    y += 84.0;

    label(ui, y, "カテゴリ");
    y += 20.0;
    let cat_rect = Rect::new(bx + 24.0, y, content_w - 40.0, 38.0);
    ui.text_input(ui.id("edit.category"), cat_rect, &mut modal.category, "カテゴリを入力", &field_style, false);
    let clear_rect = Rect::new(bx + 24.0 + content_w - 32.0, y + 4.0, 30.0, 30.0);
    if modal_button(ui, clear_rect, "×", false, false) {
        modal.category.clear();
    }
    y += 50.0;

    label(ui, y, "タグ（Enterで追加）");
    y += 20.0;
    // Existing tag chips.
    let mut tx = bx + 24.0;
    let mut ty = y;
    let mut remove_idx: Option<usize> = None;
    for (i, tag) in modal.tags.iter().enumerate() {
        let (tw, _) = ui.measure(tag, 12.0, 500, None, false);
        let cw = tw + 42.0;
        if tx + cw > bx + 24.0 + content_w {
            tx = bx + 24.0;
            ty += 30.0;
        }
        let chip = Rect::new(tx, ty, cw, 26.0);
        ui.round(chip, 13.0, theme.accent_soft);
        ui.text(
            Rect::new(tx + 10.0, ty, tw + 4.0, 26.0),
            tag,
            &TextOpt::new(12.0, 500, theme.text).valign(VAlign::Center),
        );
        let x_rect = Rect::new(tx + cw - 24.0, ty + 3.0, 20.0, 20.0);
        let xr = ui.interact(x_rect, crate::ui::hash_id(id_str("edit.tagx"), tag.as_bytes()));
        if xr.hovered {
            ui.mark_hand(true);
        }
        ui.text(
            x_rect,
            "×",
            &TextOpt::new(13.0, 600, if xr.hovered { theme.text } else { theme.muted }).align(HAlign::Center).valign(VAlign::Center),
        );
        if xr.clicked {
            remove_idx = Some(i);
        }
        tx += cw + 6.0;
    }
    if let Some(i) = remove_idx {
        modal.tags.remove(i);
    }
    let tag_rows = if modal.tags.is_empty() { 0.0 } else { (ty - y) + 32.0 };
    y += tag_rows;
    let tag_input_rect = Rect::new(bx + 24.0, y, content_w, 38.0);
    let tag_resp = ui.text_input(ui.id("edit.taginput"), tag_input_rect, &mut modal.tag_input, "タグを追加", &field_style, false);
    let pressed_enter = ui.input.key_pressed.contains(&0x0D) && ui.state.focused == Some(ui.id("edit.taginput"));
    if (tag_resp.submitted || pressed_enter) && !modal.tag_input.trim().is_empty() {
        let t = modal.tag_input.trim().to_string();
        if !modal.tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
            modal.tags.push(t);
        }
        modal.tag_input.clear();
    }
    y += 52.0;

    if let Some(err) = &modal.error {
        ui.text(
            Rect::new(bx + 24.0, y, content_w, 18.0),
            err,
            &TextOpt::new(12.0, 500, theme.danger),
        );
    }

    let btn_y = by + box_h - 48.0;
    let cancel_rect = Rect::new(bx + box_w - 216.0, btn_y, 86.0, 34.0);
    let save_rect = Rect::new(bx + box_w - 118.0, btn_y, 94.0, 34.0);
    let cancel = modal_button(ui, cancel_rect, "キャンセル", false, false) || close;
    let save = modal_button(ui, save_rect, "保存", true, false);

    if cancel {
        state.edit_clip = None;
        return;
    }
    if save {
        let Some(modal) = state.edit_clip.take() else { return };
        let update = ClipUpdate {
            title: Some(modal.title.trim().to_string()),
            comment: Some(modal.comment.trim().to_string()),
            category: Some(modal.category.trim().to_string()),
            tags: Some(modal.tags.clone()),
            thumbnail_url: Some(modal.thumbnail_url.clone()),
            project_ids: None,
        };
        match crate::db::update_clip(&state.conn, modal.clip_id, &update) {
            Ok(()) => {
                state.reload_data();
                win::invalidate(ui.hwnd);
            }
            Err(e) => {
                let mut m = modal;
                m.error = Some(format!("保存に失敗しました: {e}"));
                state.edit_clip = Some(m);
            }
        }
    }
}
