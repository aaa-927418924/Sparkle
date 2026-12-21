use crate::app::{AppState, ConfirmAction, NoteRenameModal, Page, TaskModal, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::ui::{hash_id, id_str, TextInputStyle, Ui};
use crate::win;

enum NoteAction {
    ToggleTask(i64),
    EditTask(i64),
    DeleteTask(i64),
    TogglePin(String),
    RenameNote(i64),
    DeleteNote(i64),
    BatchDuplicate(Vec<i64>),
    BatchDelete(Vec<i64>),
    OpenNote(Option<i64>),
    OpenUrl(String),
    Toast(String),
}

fn format_due(due: &str) -> String {
    let parts: Vec<&str> = due.split('-').collect();
    if parts.len() >= 3 {
        let m = parts[1].trim_start_matches('0');
        let d = parts[2].trim_start_matches('0');
        format!("{m}/{d}")
    } else {
        due.to_string()
    }
}

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let theme = ui.theme.clone();
    let ui_w = ui.width;
    let ui_h = ui.height;
    let sidebar_w = super::sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let content_w = (ui_w - inset - 28.0).max(200.0);
    let top = TITLEBAR_H + 22.0;
    let viewport = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    ui.push_clip(viewport);

    let mut actions: Vec<NoteAction> = Vec::new();
    let mut need_repaint = false;

    // ---- Top bar ----
    let mut bx = inset;
    let statuses = [("all", "すべて"), ("active", "進行中"), ("done", "完了済み")];
    for (key, label) in statuses {
        let rect = Rect::new(bx, top, 104.0, 44.0);
        let id = hash_id(id_str("notes.status"), key.as_bytes());
        if super::toolbar_pill(ui, id, rect, label, state.notes_status == key, &theme) {
            state.notes_status = key.to_string();
            need_repaint = true;
        }
        bx += 104.0 + 6.0;
    }
    bx += 12.0 - 6.0;
    let new_rect = Rect::new(bx, top, 132.0, 44.0);
    if super::primary_pill(ui, id_str("notes.new"), new_rect, "＋ 新規メモ", &theme) {
        state.note_editor.loaded = false;
        state.note_editor.note_id = None;
        state.navigate(Page::NoteEditor(None));
    }

    let two_top = top + 50.0 + 28.0;
    let two_bottom = ui_h - 22.0;
    let col_h = (two_bottom - two_top).max(100.0);
    let task_w = 340.0f32.min((content_w * 0.45).max(270.0)).min(content_w - 200.0);
    let task_x = inset;
    let memo_x = inset + task_w + 34.0;
    let memo_w = (content_w - task_w - 34.0).max(120.0);
    let task_list_x = task_x + 18.0;
    let task_list_w = (task_w - 36.0).max(100.0);

    // ---- Task panel ----
    ui.text(
        Rect::new(task_list_x, two_top + 22.0, task_list_w, 26.0),
        "タスクリスト",
        &TextOpt::new(18.0, 400, theme.text),
    );
    let list_top = two_top + 22.0 + 26.0 + 22.0;
    let input_y = two_bottom - 18.0 - 34.0;
    let list_view = Rect::new(task_list_x, list_top, task_list_w, (input_y - 8.0 - list_top).max(20.0));

    let status = state.notes_status.clone();
    let filter_task = |t: &crate::models::Task, st: &str| match st {
        "all" => true,
        "done" => t.is_done,
        _ => !t.is_done,
    };
    let max_active_priority: i64 = state
        .data
        .tasks
        .iter()
        .filter(|t| !t.is_done)
        .filter_map(|t| t.priority)
        .max()
        .unwrap_or(0);

    let mut task_indices: Vec<usize> = state
        .data
        .tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| filter_task(t, &status))
        .map(|(i, _)| i)
        .collect();
    task_indices.sort_by_key(|&i| {
        let p = state.data.tasks[i].priority.unwrap_or(0);
        (-p, i)
    });

    let row_h = 68.0f32;
    let tasks_content_h = task_indices.len() as f32 * row_h;
    let tasks_scroll = id_str("notes.tasks.scroll");
    let toffset = ui.scroll_begin(tasks_scroll, list_view, tasks_content_h);
    if task_indices.is_empty() {
        ui.text(
            Rect::new(list_view.x, list_view.y + 4.0, list_view.w, 24.0),
            "タスクはまだありません",
            &TextOpt::new(13.0, 400, theme.muted),
        );
    }
    let today = super::today_ymd();
    for (row_i, &ti) in task_indices.iter().enumerate() {
        let task = &state.data.tasks[ti];
        let ry = list_view.y + row_i as f32 * row_h - toffset;
        if ry + row_h < list_view.y - 4.0 || ry > list_view.bottom() + 4.0 {
            continue;
        }
        let row_rect = Rect::new(list_view.x, ry, list_view.w, row_h);
        let row_id = hash_id(id_str("notes.task"), &task.id.to_le_bytes());
        let row_resp = ui.interact(row_rect, row_id);
        let top_priority = !task.is_done && max_active_priority > 0 && task.priority == Some(max_active_priority);
        if top_priority {
            ui.round(
                Rect::new(row_rect.x + 1.0, row_rect.y + 3.0, row_rect.w - 2.0, row_h - 6.0),
                8.0,
                theme.accent_soft.with_alpha(20),
            );
            ui.stroke(
                Rect::new(row_rect.x + 1.0, row_rect.y + 3.0, row_rect.w - 2.0, row_h - 6.0),
                8.0,
                theme.accent,
                1.0,
            );
        }
        if row_resp.hovered {
            ui.mark_hand(true);
        }
        let check_rect = Rect::new(row_rect.x + 9.0, row_rect.y + 6.0, 16.0, 16.0);
        if super::checkbox(ui, hash_id(row_id, b"check"), check_rect, task.is_done, &theme) {
            actions.push(NoteAction::ToggleTask(task.id));
        }
        let body_x = check_rect.right() + 10.0;
        let body_w = (row_rect.right() - 74.0 - body_x).max(40.0);
        let title_color = if task.is_done {
            theme.muted
        } else if top_priority {
            theme.accent
        } else {
            theme.text
        };
        let title_y = row_rect.y + 5.0;
        let title_opt = TextOpt::new(16.0, if top_priority { 700 } else { 400 }, title_color).ellipsis(true);
        ui.text(Rect::new(body_x, title_y, body_w, 22.0), &task.title, &title_opt);
        if task.is_done {
            let (tw, _) = ui.measure(&task.title, 16.0, 400, None, false);
            let strike_w = tw.min(body_w);
            ui.line(body_x, title_y + 11.0, body_x + strike_w, title_y + 11.0, theme.muted, 1.2);
        }
        let mut cy = title_y + 24.0;
        if let Some(p) = task.priority {
            if p > 0 {
                let stars = format!("{}{}", "★".repeat(p as usize), "☆".repeat((5 - p).max(0) as usize));
                ui.text(
                    Rect::new(body_x, cy, 90.0, 14.0),
                    &stars,
                    &TextOpt::new(11.0, 400, theme.accent),
                );
                cy += 14.0;
            }
        }
        if let Some(due) = &task.due_date {
            if !due.trim().is_empty() {
                let overdue = !task.is_done && due.as_str() < today.as_str();
                let due_color = if overdue { theme.accent } else { theme.text };
                ui.icon(&mut state.images, "calendar", Rect::new(body_x, cy + 1.0, 12.0, 12.0), due_color.with_alpha(190));
                ui.text(
                    Rect::new(body_x + 16.0, cy, 80.0, 15.0),
                    &format_due(due),
                    &TextOpt::new(12.0, if overdue { 700 } else { 400 }, due_color),
                );
                cy += 16.0;
            }
        }
        if let Some(clip) = &task.clip {
            let cw = (body_w - 18.0).max(20.0);
            ui.icon(&mut state.images, "clip", Rect::new(body_x, cy + 1.0, 12.0, 12.0), theme.text.with_alpha(190));
            ui.text(
                Rect::new(body_x + 16.0, cy, cw, 15.0),
                clip.display_title(),
                &TextOpt::new(12.0, 400, theme.text.with_alpha(220)).ellipsis(true),
            );
            cy += 16.0;
        }
        for pid in &task.project_ids {
            if let Some(proj) = state.data.projects.iter().find(|p| p.id == *pid) {
                let cw = (body_w - 18.0).max(20.0);
                ui.icon(&mut state.images, "projects", Rect::new(body_x, cy + 1.0, 12.0, 12.0), theme.muted);
                ui.text(
                    Rect::new(body_x + 16.0, cy, cw, 15.0),
                    &proj.name,
                    &TextOpt::new(12.0, 400, theme.muted).ellipsis(true),
                );
                cy += 16.0;
            }
        }
        // Hover actions: edit + delete.
        if row_resp.hovered {
            let edit_rect = Rect::new(row_rect.right() - 62.0, row_rect.y + 8.0, 26.0, 26.0);
            let del_rect = Rect::new(row_rect.right() - 34.0, row_rect.y + 8.0, 26.0, 26.0);
            if super::icon_circle_button(ui, &mut state.images, hash_id(row_id, b"edit"), edit_rect, "pencil", theme.muted, &theme, false) {
                actions.push(NoteAction::EditTask(task.id));
            }
            if super::icon_circle_button(ui, &mut state.images, hash_id(row_id, b"del"), del_rect, "trash", theme.muted, &theme, false) {
                actions.push(NoteAction::DeleteTask(task.id));
            }
        }
    }
    ui.scroll_end(tasks_scroll, list_view, tasks_content_h, &theme);

    // Add task input.
    let add_style = TextInputStyle {
        font_size: 13.0,
        weight: 400,
        text_color: theme.text,
        placeholder_color: theme.muted,
        bg: Color::rgba(0, 0, 0, 0),
        border: Color::rgba(0, 0, 0, 0),
        border_focus: Color::rgba(0, 0, 0, 0),
        radius: 0.0,
        padding_x: 0.0,
        draw_bg: false,
    };
    let add_id = id_str("notes.task.add");
    let add_rect = Rect::new(task_list_x, input_y, task_list_w, 34.0);
    let mut ti = std::mem::take(&mut state.task_input);
    let add_resp = ui.text_input(add_id, add_rect, &mut ti, "＋ タスクを追加 (Enter)", &add_style, false);
    state.task_input = ti;
    if add_resp.changed {
        need_repaint = true;
    }
    if add_resp.submitted {
        let title = state.task_input.trim().to_string();
        if !title.is_empty() {
            let _ = crate::db::create_task(&state.conn, &title, None);
            state.task_input.clear();
            state.reload_data();
            need_repaint = true;
        }
    }

    // ---- Memo column ----
    let cols = (((memo_w + 22.0) / 177.0).floor() as i32).max(1) as usize;
    let card_w = ((memo_w - 22.0 * (cols as f32 - 1.0)) / cols as f32).max(80.0);
    let card_h = 168.0f32;
    let memo_indices: Vec<usize> = state
        .data
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| match status.as_str() {
            "all" => true,
            "done" => n.is_done,
            _ => !n.is_done,
        })
        .map(|(i, _)| i)
        .collect();
    let rows = (memo_indices.len() + cols - 1) / cols;
    let memo_content_h = rows as f32 * (card_h + 22.0) + 18.0;
    let memo_view = Rect::new(memo_x, two_top, memo_w, col_h);
    let memo_scroll = id_str("notes.memo.scroll");
    let moffset = ui.scroll_begin(memo_scroll, memo_view, memo_content_h);

    if memo_indices.is_empty() {
        let cx = memo_view.x + memo_view.w * 0.5;
        let cy = memo_view.y + 120.0;
        ui.icon(&mut state.images, "memo", Rect::new(cx - 28.0, cy, 56.0, 56.0), theme.muted.with_alpha(150));
        ui.text(
            Rect::new(memo_view.x, cy + 68.0, memo_view.w, 24.0),
            "メモはまだありません",
            &TextOpt::new(18.0, 700, theme.text).align(HAlign::Center),
        );
        ui.text(
            Rect::new(memo_view.x, cy + 98.0, memo_view.w, 20.0),
            "「新規メモ」から作ることができます。",
            &TextOpt::new(14.0, 400, theme.muted).align(HAlign::Center),
        );
    } else {
        for (idx, &ni) in memo_indices.iter().enumerate() {
            let note = &state.data.notes[ni];
            let col = idx % cols;
            let row = idx / cols;
            let cx = memo_view.x + col as f32 * (card_w + 22.0);
            let cy = two_top + row as f32 * (card_h + 22.0) - moffset;
            if cy + card_h < two_top - 4.0 || cy > two_top + col_h + 4.0 {
                continue;
            }
            let card_rect = Rect::new(cx, cy, card_w, card_h);
            let card_id = hash_id(id_str("notes.memo"), &note.id.to_le_bytes());
            let card_resp = ui.interact(card_rect, card_id);
            if card_resp.hovered {
                ui.mark_hand(true);
            }
            ui.round(card_rect, 16.0, theme.notes_card);
            ui.stroke(card_rect, 16.0, theme.border, 1.0);
            let selected = state.notes_selected.contains(&note.id);
            if selected {
                ui.stroke(
                    Rect::new(card_rect.x - 2.0, card_rect.y - 2.0, card_rect.w + 4.0, card_rect.h + 4.0),
                    18.0,
                    theme.accent,
                    2.0,
                );
            }
            ui.push_clip(Rect::new(card_rect.x + 12.0, card_rect.y + 6.0, card_rect.w - 24.0, card_rect.h - 12.0));
            let mut content_y = cy + 14.0;
            if let Some(first) = note.clips.first() {
                let mut short: String = first.display_title().chars().take(24).collect();
                if first.display_title().chars().count() > 24 {
                    short.push('…');
                }
                let (tw, _) = ui.measure(&short, 11.0, 500, None, false);
                let chip_w = (tw + 36.0).min(card_w - 28.0);
                let chip_rect = Rect::new(cx + 14.0, content_y - 2.0, chip_w, 22.0);
                let chip_id = hash_id(card_id, b"clip");
                let cr = ui.interact(chip_rect, chip_id);
                if cr.hovered {
                    ui.mark_hand(true);
                }
                ui.round(chip_rect, 11.0, theme.accent_soft);
                ui.icon(&mut state.images, "clip", Rect::new(chip_rect.x + 7.0, chip_rect.y + 5.0, 12.0, 12.0), theme.accent);
                ui.text(
                    Rect::new(chip_rect.x + 22.0, chip_rect.y, chip_w - 26.0, 22.0),
                    &short,
                    &TextOpt::new(11.0, 500, theme.accent).valign(VAlign::Center).ellipsis(true),
                );
                if cr.clicked {
                    actions.push(NoteAction::OpenUrl(first.url.clone()));
                }
                if note.clips.len() > 1 {
                    ui.text(
                        Rect::new(chip_rect.right() + 4.0, chip_rect.y, 30.0, 22.0),
                        &format!("+{}", note.clips.len() - 1),
                        &TextOpt::new(11.0, 400, theme.muted).valign(VAlign::Center),
                    );
                }
                content_y += 24.0;
            }
            let title_opt = TextOpt::new(14.0, 400, theme.notes_text).wrap(true).line_height(18.2).max_lines(2);
            let (_, th) = ui.measure_opt(&note.title, &title_opt, card_w - 28.0);
            let title_h = th.min(36.4);
            ui.text(Rect::new(cx + 14.0, content_y, card_w - 28.0, title_h), &note.title, &title_opt);
            content_y += title_h + 6.0;
            if note.is_done {
                let badge = Rect::new(cx + 14.0, content_y, 54.0, 20.0);
                ui.round(badge, 10.0, Color::rgba(0, 0, 0, 0));
                ui.stroke(badge, 10.0, theme.border, 1.0);
                ui.icon(&mut state.images, "checkbox", Rect::new(badge.x + 4.0, badge.y + 3.5, 13.0, 13.0), theme.muted);
                ui.text(
                    Rect::new(badge.x + 20.0, badge.y, 32.0, 20.0),
                    "完了",
                    &TextOpt::new(11.0, 500, theme.muted).valign(VAlign::Center),
                );
                content_y += 26.0;
            }
            let body = note.body.clone().unwrap_or_default();
            if !body.trim().is_empty() && content_y < cy + card_h - 16.0 {
                let preview_opt = TextOpt::new(12.0, 400, theme.notes_text.with_alpha(210))
                    .wrap(true)
                    .line_height(17.4)
                    .max_lines(5);
                let avail_h = (cy + card_h - 10.0 - content_y).max(12.0);
                ui.text(
                    Rect::new(cx + 14.0, content_y, card_w - 28.0, avail_h),
                    &body,
                    &preview_opt,
                );
            }
            ui.pop_clip();

            // Hover actions.
            if card_resp.hovered {
                let pin_on = state.pinned.contains(&format!("note:{}", note.id));
                let btn_y = cy + 10.0;
                let btn_x0 = cx + card_w - 10.0 - 40.0 * 3.0 - 4.0 * 2.0;
                if super::icon_circle_button(
                    ui,
                    &mut state.images,
                    hash_id(card_id, b"pin"),
                    Rect::new(btn_x0, btn_y, 40.0, 40.0),
                    "pin",
                    if pin_on { theme.accent } else { theme.text },
                    &theme,
                    true,
                ) {
                    actions.push(NoteAction::TogglePin(format!("note:{}", note.id)));
                }
                if super::icon_circle_button(
                    ui,
                    &mut state.images,
                    hash_id(card_id, b"rename"),
                    Rect::new(btn_x0 + 44.0, btn_y, 40.0, 40.0),
                    "pencil",
                    theme.text,
                    &theme,
                    true,
                ) {
                    actions.push(NoteAction::RenameNote(note.id));
                }
                if super::icon_circle_button(
                    ui,
                    &mut state.images,
                    hash_id(card_id, b"del"),
                    Rect::new(btn_x0 + 88.0, btn_y, 40.0, 40.0),
                    "trash",
                    theme.text,
                    &theme,
                    true,
                ) {
                    actions.push(NoteAction::DeleteNote(note.id));
                }
            }
            if card_resp.clicked {
                if ui.input.ctrl() || ui.input.shift() {
                    if !state.notes_selected.remove(&note.id) {
                        state.notes_selected.insert(note.id);
                    }
                    need_repaint = true;
                } else if !state.notes_selected.is_empty() {
                    state.notes_selected.clear();
                    need_repaint = true;
                } else {
                    actions.push(NoteAction::OpenNote(Some(note.id)));
                }
            }
        }
    }
    ui.scroll_end(memo_scroll, memo_view, memo_content_h, &theme);

    // ---- Batch bar ----
    if !state.notes_selected.is_empty() {
        let count = state.notes_selected.len();
        let label = format!("{count}件を選択");
        let (lw, _) = ui.measure(&label, 13.0, 600, None, false);
        let bar_w = lw + 44.0 + 74.0 + 74.0 + 74.0 + 36.0;
        let bar_h = 52.0;
        let bar_x = ((ui_w - bar_w) * 0.5).round();
        let bar_y = ui_h - 24.0 - bar_h;
        let bar = Rect::new(bar_x, bar_y, bar_w, bar_h);
        ui.shadow(bar, 14.0, 10.0, Color::rgba(0, 0, 0, 90));
        ui.round(bar, 14.0, theme.surface_raised);
        ui.stroke(bar, 14.0, theme.border_strong, 1.0);
        ui.text(
            Rect::new(bar.x + 14.0, bar.y, lw + 10.0, bar_h),
            &label,
            &TextOpt::new(13.0, 600, theme.accent).valign(VAlign::Center),
        );
        let mut x = bar.x + 14.0 + lw + 18.0;
        let mkbtn = |ui: &mut Ui, x: f32, label: &str, danger: bool| -> bool {
            let rect = Rect::new(x, bar.y + 8.0, 68.0, 36.0);
            let id = hash_id(id_str("notes.batch.btn"), label.as_bytes());
            let r = ui.interact(rect, id);
            if r.hovered {
                ui.mark_hand(true);
                ui.round(rect, 9.0, theme.surface_hover);
            }
            ui.stroke(rect, 9.0, if r.hovered { theme.accent } else { theme.border_strong }, 1.0);
            ui.text(
                rect,
                label,
                &TextOpt::new(13.0, 600, if danger { theme.danger } else { theme.muted }).align(HAlign::Center).valign(VAlign::Center),
            );
            r.clicked
        };
        if mkbtn(ui, x, "複製", false) {
            actions.push(NoteAction::BatchDuplicate(state.notes_selected.iter().copied().collect()));
        }
        x += 74.0;
        if mkbtn(ui, x, "削除", true) {
            actions.push(NoteAction::BatchDelete(state.notes_selected.iter().copied().collect()));
        }
        x += 74.0;
        if mkbtn(ui, x, "解除", false) {
            state.notes_selected.clear();
            need_repaint = true;
        }
    }

    ui.pop_clip();

    if ui.input.key_pressed.contains(&0x1B) && !state.any_modal_open() && !state.notes_selected.is_empty() {
        state.notes_selected.clear();
        need_repaint = true;
    }

    for action in actions {
        match action {
            NoteAction::ToggleTask(id) => {
                let _ = crate::db::toggle_task(&state.conn, id);
                state.reload_data();
                need_repaint = true;
            }
            NoteAction::EditTask(id) => {
                if let Some(t) = state.data.tasks.iter().find(|t| t.id == id) {
                    state.task_modal = Some(TaskModal::new(
                        Some(t.id),
                        None,
                        t.title.clone(),
                        t.due_date.clone().unwrap_or_default(),
                        t.priority.unwrap_or(0),
                    ));
                }
            }
            NoteAction::DeleteTask(id) => {
                state.confirm = Some(crate::app::ConfirmDialog {
                    title: "タスクを削除".into(),
                    message: "このタスクを削除します。".into(),
                    confirm_label: "削除".into(),
                    action: ConfirmAction::DeleteTask(id),
                });
            }
            NoteAction::TogglePin(key) => {
                if let Some(pos) = state.pinned.iter().position(|k| k == &key) {
                    state.pinned.remove(pos);
                } else {
                    state.pinned.push(key);
                }
                state.save_ui_state();
                need_repaint = true;
            }
            NoteAction::RenameNote(id) => {
                if let Some(n) = state.data.notes.iter().find(|n| n.id == id) {
                    state.note_rename = Some(NoteRenameModal { note_id: n.id, title: n.title.clone(), error: None });
                }
            }
            NoteAction::DeleteNote(id) => {
                if let Some(n) = state.data.notes.iter().find(|n| n.id == id) {
                    state.confirm = Some(crate::app::ConfirmDialog {
                        title: "メモを削除".into(),
                        message: format!("「{}」を削除します。", n.title),
                        confirm_label: "削除".into(),
                        action: ConfirmAction::DeleteNote(id),
                    });
                }
            }
            NoteAction::BatchDuplicate(ids) => {
                let mut count = 0usize;
                for id in ids {
                    if let Some(n) = state.data.notes.iter().find(|n| n.id == id).cloned() {
                        let title = format!("{} のコピー", if n.title.trim().is_empty() { "無題のメモ" } else { n.title.trim() });
                        if let Ok(new_id) = crate::db::create_note(&state.conn, &title, n.body.as_deref().unwrap_or(""), n.project_id) {
                            for c in &n.clips {
                                let _ = state.conn.execute(
                                    "INSERT OR IGNORE INTO note_clips(note_id, clip_id) VALUES (?, ?)",
                                    rusqlite::params![new_id, c.id],
                                );
                            }
                            for pid in &n.project_ids {
                                let _ = state.conn.execute(
                                    "INSERT OR IGNORE INTO project_notes(project_id, note_id) VALUES (?, ?)",
                                    rusqlite::params![pid, new_id],
                                );
                            }
                            count += 1;
                        }
                    }
                }
                state.notes_selected.clear();
                state.reload_data();
                state.toast(&format!("{count}件複製しました"));
                need_repaint = true;
            }
            NoteAction::BatchDelete(ids) => {
                state.confirm = Some(crate::app::ConfirmDialog {
                    title: "メモを削除".into(),
                    message: format!("{}件を削除します。", ids.len()),
                    confirm_label: "削除".into(),
                    action: ConfirmAction::BatchDeleteNotes(ids),
                });
            }
            NoteAction::OpenNote(id) => {
                state.note_editor.loaded = false;
                state.note_editor.note_id = id;
                state.navigate(Page::NoteEditor(id));
            }
            NoteAction::OpenUrl(url) => {
                if !url.is_empty() {
                    let _ = win::shell_open(&url);
                }
            }
            NoteAction::Toast(msg) => state.toast(&msg),
        }
    }
    if need_repaint {
        win::invalidate(ui.hwnd);
    }
    let _ = save_pin_noop;
}

fn save_pin_noop() {}
