use crate::app::{AppState, ClipPickerModal, ConfirmAction, Page, ProjectModal, TaskModal, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::images::{thumbnail_source, ImageRequest, RoundMode};
use crate::ui::{hash_id, id_str, TextInputStyle, Ui};
use crate::win;

enum ProjAction {
    Open(i64),
    ToggleDone(i64),
    TogglePin(i64),
    Edit(i64),
    Delete(i64),
    New,
    BatchDuplicate(Vec<i64>),
    BatchDelete(Vec<i64>),
    ToggleSelect(i64),
    ChangeFilter(String),
    Back,
    AddClip(i64),
    UnlinkClip(i64, i64),
    OpenClip(i64),
    AddTask(i64),
    ToggleTask(i64),
    EditTask(i64),
    UnlinkTask(i64, i64),
    AddNote(i64),
    UnlinkNote(i64, i64),
    OpenNote(i64),
}

fn linked_clip_ids(state: &AppState, pid: i64) -> Vec<i64> {
    state
        .data
        .clips
        .iter()
        .filter(|c| c.project_ids.contains(&pid) || c.project_id == Some(pid))
        .map(|c| c.id)
        .collect()
}

fn project_linked_counts(state: &AppState, pid: i64) -> (usize, usize, usize) {
    let clips = state
        .data
        .clips
        .iter()
        .filter(|c| c.project_ids.contains(&pid) || c.project_id == Some(pid))
        .count();
    let tasks = state
        .data
        .tasks
        .iter()
        .filter(|t| t.project_ids.contains(&pid) || t.project_id == Some(pid))
        .count();
    let notes = state
        .data
        .notes
        .iter()
        .filter(|n| n.project_ids.contains(&pid) || n.project_id == Some(pid))
        .count();
    (clips, tasks, notes)
}

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let theme = ui.theme.clone();
    let sidebar_w = super::sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let ui_w = ui.width;
    let ui_h = ui.height;
    let content_w = (ui_w - inset - 40.0).max(200.0);
    let top = TITLEBAR_H + 22.0;
    let viewport = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    ui.push_clip(viewport);
    let mut actions: Vec<ProjAction> = Vec::new();
    let mut need_repaint = false;

    // Top bar
    let mut bx = inset;
    let filters = [("all", "すべて"), ("0", "進行中"), ("1", "完了済み")];
    for (key, label) in filters {
        let rect = Rect::new(bx, top, 104.0, 44.0);
        let active = (key == "all" && state.projects_filter == "all")
            || (key == "0" && state.projects_filter != "all" && state.projects_filter != "1")
            || (key == "1" && state.projects_filter == "1");
        let id = hash_id(id_str("projects.filter"), key.as_bytes());
        if super::toolbar_pill(ui, id, rect, label, active, &theme) {
            actions.push(ProjAction::ChangeFilter(key.to_string()));
        }
        bx += 104.0 + 6.0;
    }
    bx += 6.0;
    let (new_w, _) = ui.measure("＋ 新規プロジェクト", 14.0, 600, None, false);
    let new_w = (new_w + 44.0).max(132.0);
    if super::primary_pill(ui, id_str("projects.new"), Rect::new(bx, top, new_w, 44.0), "＋ 新規プロジェクト", &theme) {
        actions.push(ProjAction::New);
    }

    // Filter projects
    let filter = state.projects_filter.clone();
    let projects: Vec<usize> = state
        .data
        .projects
        .iter()
        .enumerate()
        .filter(|(_, p)| match filter.as_str() {
            "1" => p.is_done,
            "all" => true,
            _ => !p.is_done,
        })
        .map(|(i, _)| i)
        .collect();

    let grid_top = top + 44.0 + 28.0;
    let cols = (((content_w + 16.0) / 276.0).floor() as i32).max(1) as usize;
    let card_w = ((content_w - 16.0 * (cols as f32 - 1.0)) / cols as f32).max(200.0);
    let inner_w = card_w - 60.0;

    struct Item {
        idx: usize,
        x: f32,
        y: f32,
        h: f32,
        desc_h: f32,
        has_album: bool,
    }
    let mut items: Vec<Item> = Vec::new();
    let col_h = 0.0f32;
    let mut ys = vec![grid_top; cols];
    for (n, &pi) in projects.iter().enumerate() {
        let p = &state.data.projects[pi];
        let col = n % cols;
        let x = inset + col as f32 * (card_w + 16.0);
        let y = ys[col];
        let (cc, _, _) = project_linked_counts(state, p.id);
        let has_album = cc > 0;
        let desc = p.description.clone().unwrap_or_default();
        let desc_h = if desc.trim().is_empty() {
            0.0
        } else {
            let opt = TextOpt::new(13.0, 400, theme.muted).wrap(true).line_height(18.0).max_lines(2);
            let (_, h) = ui.measure_opt(&desc, &opt, inner_w);
            h.min(36.0) + 10.0
        };
        let h = 18.0 + if has_album { 92.0 + 12.0 } else { 0.0 } + 22.0 + 6.0 + desc_h + 18.0 + 18.0;
        items.push(Item { idx: pi, x, y, h, desc_h, has_album });
        ys[col] = y + h + 16.0;
    }
    let content_h = ys.iter().cloned().fold(grid_top, f32::max) + 84.0;
    let view = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    let scroll_id = id_str("projects.scroll");
    let offset = ui.scroll_begin(scroll_id, view, content_h);
    let _ = col_h;

    if projects.is_empty() {
        let cx = inset + content_w * 0.5;
        ui.text(
            Rect::new(inset, grid_top + 80.0 - offset, content_w, 26.0),
            "プロジェクトはありません",
            &TextOpt::new(18.0, 700, theme.text).align(HAlign::Center),
        );
        ui.text(
            Rect::new(inset, grid_top + 112.0 - offset, content_w, 22.0),
            "「＋ 新規プロジェクト」ボタンでプロジェクトを作成してください。",
            &TextOpt::new(13.0, 400, theme.muted).align(HAlign::Center),
        );
        let _ = cx;
    } else {
        for item in &items {
            let p = &state.data.projects[item.idx];
            let ry = item.y - offset;
            if ry + item.h < viewport.y || ry > viewport.bottom() {
                continue;
            }
            let card = Rect::new(item.x, ry, card_w, item.h);
            let id = hash_id(id_str("projects.card"), &p.id.to_le_bytes());
            let resp = ui.interact(card, id);
            if resp.hovered {
                ui.mark_hand(true);
            }
            ui.round(card, 16.0, theme.surface_raised);
            ui.stroke(card, 16.0, if resp.hovered { theme.border_strong } else { theme.border }, 1.0);
            let dim = if p.is_done { 0.6 } else { 1.0 };
            let tx = card.x + 42.0;
            let tw = (card_w - 60.0).max(40.0);
            let mut cy = ry + 18.0;
            let (cc, tc, nc) = project_linked_counts(state, p.id);
            if item.has_album {
                let album = Rect::new(card.x + 42.0, cy, card_w - 60.0, 92.0);
                ui.round(album, 10.0, theme.bg);
                ui.stroke(album, 10.0, theme.border, 1.0);
                let linked: Vec<i64> = linked_clip_ids(state, p.id);
                let shown = linked.len().min(4);
                let gap = 4.0;
                let aw = album.w - 2.0;
                let ah = album.h - 2.0;
                let ax = album.x + 1.0;
                let ay = album.y + 1.0;
                let mut cells: Vec<Rect> = Vec::new();
                match shown {
                    1 => cells.push(Rect::new(ax, ay, aw, ah)),
                    2 => {
                        let w = (aw - gap) * 0.5;
                        cells.push(Rect::new(ax, ay, w, ah));
                        cells.push(Rect::new(ax + w + gap, ay, w, ah));
                    }
                    3 => {
                        let uw = (aw - gap * 2.0) / 3.35;
                        let w0 = uw * 1.35;
                        cells.push(Rect::new(ax, ay, w0, ah));
                        cells.push(Rect::new(ax + w0 + gap, ay, uw, ah));
                        cells.push(Rect::new(ax + w0 + gap + uw + gap, ay, uw, ah));
                    }
                    _ => {
                        let uw = (aw - gap * 2.0) / 3.45;
                        let w0 = uw * 1.45;
                        cells.push(Rect::new(ax, ay, w0, ah));
                        let rh = (ah - gap) * 0.5;
                        let rx = ax + w0 + gap;
                        cells.push(Rect::new(rx, ay, uw, rh));
                        cells.push(Rect::new(rx + uw + gap, ay, uw, rh));
                        cells.push(Rect::new(rx, ay + rh + gap, uw, rh));
                    }
                }
                for (ci, &cid) in linked.iter().take(4).enumerate() {
                    let Some(crect) = cells.get(ci) else { break };
                    let mut drew = false;
                    if let Some(clip) = state.data.clips.iter().find(|c| c.id == cid) {
                        if let Some(url) = clip.thumbnail_source_url() {
                            if let Some(src) = thumbnail_source(&url) {
                                let req = ImageRequest {
                                    source: src,
                                    target_w: (crect.w * ui.scale).round().max(1.0) as u32,
                                    target_h: (crect.h * ui.scale).round().max(1.0) as u32,
                                    radius: (7.0 * ui.scale).round() as u32,
                                    round: RoundMode::All,
                                };
                                let key = state.images.request(req);
                                if state.images.get(&key).is_some() {
                                    ui.image(&mut state.images, &key, *crect, 1.0);
                                    drew = true;
                                }
                            }
                        }
                    }
                    if !drew {
                        ui.round(*crect, 7.0, Color::rgb(0x2a2d40));
                        if crect.w > 70.0 {
                            ui.text(
                                *crect,
                                "No Image",
                                &TextOpt::new(10.0, 600, theme.muted).align(HAlign::Center).valign(VAlign::Center),
                            );
                        }
                    }
                }
                if linked.len() > 4 {
                    let more = format!("+{}", linked.len() - 4);
                    let (mw, _) = ui.measure(&more, 10.0, 700, None, false);
                    let mrect = Rect::new(album.right() - 10.0 - mw - 12.0, album.bottom() - 10.0 - 18.0, mw + 12.0, 18.0);
                    ui.round(mrect, 9.0, Color::rgba(24, 24, 27, 184));
                    ui.text(mrect, &more, &TextOpt::new(10.0, 700, Color::rgb(0xffffff)).align(HAlign::Center).valign(VAlign::Center));
                }
                cy += 92.0 + 12.0;
            }
            // Done checkbox
            let check_rect = Rect::new(card.x + 14.0, ry + 18.0, 18.0, 18.0);
            if super::checkbox(ui, hash_id(id, b"done"), check_rect, p.is_done, &theme) {
                actions.push(ProjAction::ToggleDone(p.id));
            }
            let title_col = if p.is_done { theme.text.with_alpha(155) } else { theme.text };
            let title_opt = TextOpt::new(16.0, 700, title_col).ellipsis(true);
            ui.text(Rect::new(tx, cy, tw, 22.0), &p.name, &title_opt);
            if p.is_done {
                let (w, _) = ui.measure(&p.name, 16.0, 700, None, false);
                ui.line(tx, cy + 12.0, tx + w.min(tw), cy + 12.0, theme.muted, 1.3);
            }
            cy += 22.0 + 6.0;
            if let Some(desc) = &p.description {
                if !desc.trim().is_empty() {
                    let opt = TextOpt::new(13.0, 400, theme.muted.with_alpha((255.0 * dim) as u8))
                        .wrap(true)
                        .line_height(18.0)
                        .max_lines(2);
                    ui.text(Rect::new(tx, cy, tw, item.desc_h - 10.0), desc, &opt);
                    cy += item.desc_h;
                }
            }
            // Counts
            let counts = [(cc, "clip"), (tc, "checkbox"), (nc, "clipboard")];
            let mut cx = tx;
            for (count, icon) in counts {
                ui.icon(&mut state.images, icon, Rect::new(cx, cy + 2.0, 13.0, 13.0), theme.muted.with_alpha((255.0 * dim) as u8));
                let txt = count.to_string();
                let (w, _) = ui.measure(&txt, 12.0, 400, None, false);
                ui.text(Rect::new(cx + 17.0, cy, w + 4.0, 18.0), &txt, &TextOpt::new(12.0, 400, theme.muted.with_alpha((255.0 * dim) as u8)));
                cx += 17.0 + w + 12.0;
            }
            let selected = state.projects_selected.contains(&p.id);
            if selected {
                ui.stroke(
                    Rect::new(card.x - 2.0, card.y - 2.0, card.w + 4.0, card.h + 4.0),
                    18.0,
                    theme.accent,
                    2.0,
                );
            }
            if resp.hovered {
                let pin_on = state.pinned.contains(&format!("project:{}", p.id));
                let btn_y = ry + 10.0;
                let btn_x0 = card.x + card_w - 10.0 - 40.0 * 3.0 - 4.0 * 2.0;
                if super::icon_circle_button(
                    ui,
                    &mut state.images,
                    hash_id(id, b"pin"),
                    Rect::new(btn_x0, btn_y, 40.0, 40.0),
                    "pin",
                    if pin_on { theme.accent } else { theme.text },
                    &theme,
                    true,
                ) {
                    actions.push(ProjAction::TogglePin(p.id));
                }
                if super::icon_circle_button(
                    ui,
                    &mut state.images,
                    hash_id(id, b"edit"),
                    Rect::new(btn_x0 + 44.0, btn_y, 40.0, 40.0),
                    "pencil",
                    theme.text,
                    &theme,
                    true,
                ) {
                    actions.push(ProjAction::Edit(p.id));
                }
                if super::icon_circle_button(
                    ui,
                    &mut state.images,
                    hash_id(id, b"del"),
                    Rect::new(btn_x0 + 88.0, btn_y, 40.0, 40.0),
                    "trash",
                    theme.text,
                    &theme,
                    true,
                ) {
                    actions.push(ProjAction::Delete(p.id));
                }
            }
            if resp.clicked {
                if ui.input.ctrl() || ui.input.shift() {
                    actions.push(ProjAction::ToggleSelect(p.id));
                } else if !state.projects_selected.is_empty() {
                    state.projects_selected.clear();
                    need_repaint = true;
                } else {
                    actions.push(ProjAction::Open(p.id));
                }
            }
        }
    }
    ui.scroll_end(scroll_id, view, content_h, &theme);

    // Batch bar for selected projects
    if !state.projects_selected.is_empty() {
        let count = state.projects_selected.len();
        let label = format!("{count}件を選択");
        let (lw, _) = ui.measure(&label, 13.0, 600, None, false);
        let bar_w = lw + 44.0 + 74.0 * 3.0 + 36.0;
        let bar_h = 52.0;
        let bar_x = ((ui_w - bar_w) * 0.5).round();
        let bar_y = ui_h - 24.0 - bar_h;
        let bar = Rect::new(bar_x, bar_y, bar_w, bar_h);
        ui.shadow(bar, 14.0, 10.0, Color::rgba(0, 0, 0, 90));
        ui.round(bar, 14.0, theme.surface_raised);
        ui.stroke(bar, 14.0, theme.border_strong, 1.0);
        ui.text(Rect::new(bar.x + 14.0, bar.y, lw + 10.0, bar_h), &label, &TextOpt::new(13.0, 600, theme.accent).valign(VAlign::Center));
        let mut x = bar.x + 14.0 + lw + 18.0;
        for (label, danger) in [("複製", false), ("削除", true), ("解除", false)] {
            let rect = Rect::new(x, bar.y + 8.0, 68.0, 36.0);
            let id = hash_id(id_str("projects.batch.btn"), label.as_bytes());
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
            if r.clicked {
                let ids: Vec<i64> = state.projects_selected.iter().copied().collect();
                match label {
                    "複製" => actions.push(ProjAction::BatchDuplicate(ids)),
                    "削除" => actions.push(ProjAction::BatchDelete(ids)),
                    _ => {
                        state.projects_selected.clear();
                        need_repaint = true;
                    }
                }
            }
            x += 74.0;
        }
    }
    ui.pop_clip();

    for action in actions {
        match action {
            ProjAction::Open(id) => state.navigate(Page::ProjectDetail(id)),
            ProjAction::ToggleDone(id) => {
                if let Some(p) = state.data.projects.iter().find(|p| p.id == id) {
                    let _ = crate::db::update_project(&state.conn, id, None, None, Some(!p.is_done));
                    state.reload_data();
                    need_repaint = true;
                }
            }
            ProjAction::TogglePin(id) => {
                let key = format!("project:{id}");
                if !state.pinned.remove(&key) {
                    state.pinned.insert(key);
                }
                state.save_ui_state();
                need_repaint = true;
            }
            ProjAction::Edit(id) => {
                if let Some(p) = state.data.projects.iter().find(|p| p.id == id) {
                    state.project_modal = Some(ProjectModal {
                        project_id: Some(p.id),
                        name: p.name.clone(),
                        description: p.description.clone().unwrap_or_default(),
                        error: None,
                    });
                }
            }
            ProjAction::Delete(id) => {
                if let Some(p) = state.data.projects.iter().find(|p| p.id == id) {
                    state.confirm = Some(crate::app::ConfirmDialog {
                        title: "プロジェクトを削除".into(),
                        message: format!("「{}」を削除します。\nプロジェクト内のクリップ・タスク・メモは削除されません。", p.name),
                        confirm_label: "削除".into(),
                        action: ConfirmAction::DeleteProject(id),
                    });
                }
            }
            ProjAction::New => {
                state.project_modal = Some(ProjectModal { project_id: None, name: String::new(), description: String::new(), error: None });
            }
            ProjAction::BatchDuplicate(ids) => {
                let mut n = 0;
                for id in ids {
                    if crate::db::duplicate_project(&state.conn, id).ok().flatten().is_some() {
                        n += 1;
                    }
                }
                state.projects_selected.clear();
                state.reload_data();
                state.toast(&format!("{n}件複製しました"));
                need_repaint = true;
            }
            ProjAction::BatchDelete(ids) => {
                state.confirm = Some(crate::app::ConfirmDialog {
                    title: "プロジェクトを削除".into(),
                    message: format!("{}件のプロジェクトを削除します。", ids.len()),
                    confirm_label: "削除".into(),
                    action: ConfirmAction::BatchDeleteProjects(ids),
                });
            }
            ProjAction::ToggleSelect(id) => {
                if !state.projects_selected.remove(&id) {
                    state.projects_selected.insert(id);
                }
                need_repaint = true;
            }
            ProjAction::ChangeFilter(f) => {
                state.projects_filter = f;
                need_repaint = true;
            }
            _ => {}
        }
    }
    if need_repaint {
        win::invalidate(ui.hwnd);
    }
}

pub fn draw_detail(ui: &mut Ui, state: &mut AppState, id: i64) {
    let theme = ui.theme.clone();
    let sidebar_w = super::sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let ui_w = ui.width;
    let ui_h = ui.height;
    let content_w = (ui_w - inset - 40.0).max(200.0);
    let viewport = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    let Some(project) = state.data.projects.iter().find(|p| p.id == id).cloned() else {
        super::placeholder_page(ui, state, "プロジェクト");
        return;
    };
    ui.push_clip(viewport);
    let mut actions: Vec<ProjAction> = Vec::new();
    let mut need_repaint = false;

    let clips: Vec<usize> = state
        .data
        .clips
        .iter()
        .enumerate()
        .filter(|(_, c)| c.project_ids.contains(&id) || c.project_id == Some(id))
        .map(|(i, _)| i)
        .collect();
    let tasks: Vec<usize> = state
        .data
        .tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.project_ids.contains(&id) || t.project_id == Some(id))
        .map(|(i, _)| i)
        .collect();
    let notes: Vec<usize> = state
        .data
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.project_ids.contains(&id) || n.project_id == Some(id))
        .map(|(i, _)| i)
        .collect();

    // Pre-compute scroll content height.
    let desc = project.description.clone().unwrap_or_default();
    let desc_h = if desc.trim().is_empty() {
        0.0
    } else {
        let (_, h) = ui.measure(&desc, 14.0, 400, Some(content_w - 40.0), true);
        h.min(66.0) + 18.0
    };
    let header_h = 52.0 + desc_h;
    let sec_title_h = 44.0;
    let clip_cols = if content_w > 980.0 { 4 } else { 3 };
    let clip_card_w = ((content_w - 16.0 * (clip_cols as f32 - 1.0)) / clip_cols as f32).max(150.0);
    let clip_img_h = clip_card_w * 9.0 / 16.0;
    let clip_card_h = clip_img_h + 92.0;
    let clips_h = if clips.is_empty() {
        34.0
    } else {
        let rows = (clips.len() + clip_cols - 1) / clip_cols;
        rows as f32 * (clip_card_h + 16.0)
    };
    let tasks_h = if tasks.is_empty() { 40.0 } else { 28.0 + tasks.len() as f32 * 46.0 };
    let memo_cols = (((content_w + 16.0) / 256.0).floor() as i32).max(1) as usize;
    let memo_card_w = ((content_w - 16.0 * (memo_cols as f32 - 1.0)) / memo_cols as f32).max(180.0);
    let memo_card_h = 118.0f32;
    let memos_h = if notes.is_empty() {
        34.0
    } else {
        let rows = (notes.len() + memo_cols - 1) / memo_cols;
        rows as f32 * (memo_card_h + 16.0)
    };
    let total_h = TITLEBAR_H + 22.0 + header_h + sec_title_h + clips_h + 24.0 + sec_title_h + tasks_h + 24.0 + sec_title_h + memos_h + 72.0;

    let scroll_id = hash_id(id_str("project.detail.scroll"), &id.to_le_bytes());
    let offset = ui.scroll_begin(scroll_id, viewport, total_h);

    // ---- Header ----
    let mut y = TITLEBAR_H + 22.0 - offset;
    let back_rect = Rect::new(inset, y + 2.0, 72.0, 28.0);
    let back_id = id_str("detail.back");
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
        actions.push(ProjAction::Back);
    }
    let title_x = inset + 82.0;
    let (tw, _) = ui.measure(&project.name, 26.0, 650, Some(360.0), false);
    let title_rect = Rect::new(title_x, y, (content_w - 420.0).clamp(120.0, 420.0), 36.0);
    ui.text(
        title_rect,
        &project.name,
        &TextOpt::new(26.0, 650, if project.is_done { theme.muted } else { theme.text }).valign(VAlign::Center).ellipsis(true),
    );
    if project.is_done {
        let w = tw.min(title_rect.w);
        ui.line(title_x, y + 19.0, title_x + w, y + 19.0, theme.muted, 1.5);
    }
    // Right side controls
    let mut rx = inset + content_w;
    let del_rect = Rect::new(rx - 62.0, y + 2.0, 62.0, 34.0);
    rx -= 70.0;
    let edit_rect = Rect::new(rx - 62.0, y + 2.0, 62.0, 34.0);
    rx -= 72.0;
    let done_rect = Rect::new(rx - 62.0, y + 8.0, 18.0, 18.0);
    let done_label = Rect::new(rx - 38.0, y + 2.0, 40.0, 32.0);
    ui.text(done_label, "完了", &TextOpt::new(13.0, 400, theme.muted).valign(VAlign::Center));
    if super::checkbox(ui, hash_id(id_str("detail.done"), &id.to_le_bytes()), done_rect, project.is_done, &theme) {
        actions.push(ProjAction::ToggleDone(id));
    }
    let mk_ghost = |ui: &mut Ui, rect: Rect, label: &str, color: Color| -> bool {
        let rid = hash_id(id_str("detail.btn"), label.as_bytes());
        let r = ui.interact(rect, rid);
        if r.hovered {
            ui.mark_hand(true);
            ui.round(rect, 9.0, theme.surface_hover);
        }
        ui.stroke(rect, 9.0, if r.hovered { theme.accent } else { theme.border_strong }, 1.0);
        ui.text(rect, label, &TextOpt::new(13.0, 600, color).align(HAlign::Center).valign(VAlign::Center));
        r.clicked
    };
    if mk_ghost(ui, edit_rect, "編集", theme.muted) {
        actions.push(ProjAction::Edit(id));
    }
    if mk_ghost(ui, del_rect, "削除", theme.danger) {
        actions.push(ProjAction::Delete(id));
    }
    let _ = tw;
    y += 42.0;
    if !desc.trim().is_empty() {
        ui.text(
            Rect::new(inset, y, content_w - 20.0, desc_h - 10.0),
            &desc,
            &TextOpt::new(14.0, 400, theme.muted).wrap(true).line_height(20.0).max_lines(3),
        );
        y += desc_h - 10.0;
    }
    y += 18.0;

    // ---- Clips section ----
    let sec_btn = |ui: &mut Ui, rect: Rect, label: &str, icon: Option<&str>, images: &mut crate::images::ImageStore| -> bool {
        let rid = hash_id(id_str("detail.secbtn"), label.as_bytes());
        let r = ui.interact(rect, rid);
        if r.hovered {
            ui.mark_hand(true);
            ui.round(rect, 11.0, theme.surface_hover);
        }
        ui.stroke(rect, 11.0, if r.hovered { theme.accent } else { theme.border_strong }, 1.0);
        let mut tx = rect.x + 14.0;
        if let Some(ic) = icon {
            ui.icon(images, ic, Rect::new(tx, rect.y + 12.0, 16.0, 16.0), theme.muted);
            tx += 22.0;
        }
        ui.text(
            Rect::new(tx, rect.y, rect.right() - tx - 6.0, rect.h),
            label,
            &TextOpt::new(13.0, 600, theme.muted).valign(VAlign::Center),
        );
        r.clicked
    };

    // Clips header
    ui.text(Rect::new(inset, y, content_w - 140.0, 24.0), "クリップ", &TextOpt::new(16.0, 700, theme.text));
    let add_clip_rect = Rect::new(inset + content_w - 116.0, y - 6.0, 116.0, 40.0);
    if sec_btn(ui, add_clip_rect, "＋ クリップ", None, &mut state.images) {
        actions.push(ProjAction::AddClip(id));
    }
    y += 38.0;
    if clips.is_empty() {
        ui.text(
            Rect::new(inset, y, content_w, 26.0),
            "このプロジェクトにクリップはありません",
            &TextOpt::new(13.0, 400, theme.muted).align(HAlign::Center),
        );
        y += 34.0;
    } else {
        for (n, &ci) in clips.iter().enumerate() {
            let clip = &state.data.clips[ci];
            let col = n % clip_cols;
            let row = n / clip_cols;
            let cx = inset + col as f32 * (clip_card_w + 16.0);
            let cy = y + row as f32 * (clip_card_h + 16.0);
            if cy + clip_card_h < viewport.y + offset - 40.0 || cy > viewport.bottom() + offset + 40.0 {
                continue;
            }
            let card = Rect::new(cx, cy, clip_card_w, clip_card_h);
            let cid = hash_id(id_str("detail.clip"), &clip.id.to_le_bytes());
            let r = ui.interact(card, cid);
            if r.hovered {
                ui.mark_hand(true);
            }
            ui.round(card, 16.0, theme.surface_raised);
            ui.stroke(card, 16.0, if r.hovered { theme.border_strong } else { theme.border }, 1.0);
            let img_rect = Rect::new(cx + 1.0, cy + 1.0, clip_card_w - 2.0, clip_img_h);
            let mut drew = false;
            if let Some(url) = clip.thumbnail_source_url() {
                if let Some(src) = thumbnail_source(&url) {
                    let req = ImageRequest {
                        source: src,
                        target_w: (img_rect.w * ui.scale).round().max(1.0) as u32,
                        target_h: (img_rect.h * ui.scale).round().max(1.0) as u32,
                        radius: (15.0 * ui.scale).round() as u32,
                        round: RoundMode::All,
                    };
                    let key = state.images.request(req);
                    if state.images.get(&key).is_some() {
                        ui.image(&mut state.images, &key, img_rect, 1.0);
                        drew = true;
                    }
                }
            }
            if !drew {
                ui.round(img_rect, 15.0, Color::rgb(0x2a2d40));
            }
            let tx = cx + 12.0;
            let tw = (clip_card_w - 24.0).max(40.0);
            let title_opt = TextOpt::new(14.0, 600, theme.text).wrap(true).line_height(18.2).max_lines(2);
            let (_, th) = ui.measure_opt(clip.display_title(), &title_opt, tw);
            let title_h = th.min(36.4);
            ui.text(Rect::new(tx, cy + clip_img_h + 10.0, tw, title_h), clip.display_title(), &title_opt);
            if let Some(comment) = &clip.comment {
                if !comment.trim().is_empty() {
                    let rest_h = clip_card_h - clip_img_h - 10.0 - title_h - 6.0 - 6.0;
                    if rest_h > 12.0 {
                        let opt = TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(16.0).max_lines(2);
                        ui.text(
                            Rect::new(tx, cy + clip_img_h + 10.0 + title_h + 4.0, tw, rest_h),
                            comment,
                            &opt,
                        );
                    }
                }
            }
            if r.hovered {
                let un = Rect::new(cx + clip_card_w - 40.0, cy + 8.0, 32.0, 32.0);
                let uid = hash_id(cid, b"unlink");
                let ur = ui.interact(un, uid);
                if ur.hovered {
                    ui.mark_hand(true);
                }
                ui.circle(un.x + 16.0, un.y + 16.0, 16.0, if ur.hovered { theme.accent } else { Color::rgba(24, 24, 27, 220) });
                ui.icon(
                    &mut state.images,
                    "close",
                    Rect::new(un.x + 10.0, un.y + 10.0, 12.0, 12.0),
                    if ur.hovered { Color::rgb(0x18181b) } else { theme.text },
                );
                if ur.clicked {
                    actions.push(ProjAction::UnlinkClip(id, clip.id));
                }
            }
            if r.clicked {
                actions.push(ProjAction::OpenClip(clip.id));
            }
        }
        y += ((clips.len() + clip_cols - 1) / clip_cols) as f32 * (clip_card_h + 16.0);
    }
    y += 24.0;

    // ---- Tasks section ----
    ui.text(Rect::new(inset, y, content_w - 140.0, 24.0), "タスク", &TextOpt::new(16.0, 700, theme.text));
    let add_task_rect = Rect::new(inset + content_w - 106.0, y - 6.0, 106.0, 40.0);
    if sec_btn(ui, add_task_rect, "＋ タスク", None, &mut state.images) {
        actions.push(ProjAction::AddTask(id));
    }
    y += 38.0;
    if tasks.is_empty() {
        ui.text(Rect::new(inset, y, content_w, 26.0), "タスクはありません", &TextOpt::new(13.0, 400, theme.muted));
        y += 40.0;
    } else {
        let panel = Rect::new(inset, y - 4.0, content_w, 16.0 + tasks.len() as f32 * 46.0);
        ui.round(panel, 14.0, theme.surface_raised);
        ui.stroke(panel, 14.0, theme.border, 1.0);
        let mut ty = y + 4.0;
        for &ti in &tasks {
            let task = &state.data.tasks[ti];
            let row = Rect::new(inset + 8.0, ty, content_w - 16.0, 44.0);
            let rid = hash_id(id_str("detail.task"), &task.id.to_le_bytes());
            let rr = ui.interact(row, rid);
            if rr.hovered {
                ui.mark_hand(true);
                ui.round(row, 8.0, theme.accent_soft.with_alpha(22));
            }
            let check = Rect::new(row.x + 8.0, row.y + 14.0, 16.0, 16.0);
            if super::checkbox(ui, hash_id(rid, b"check"), check, task.is_done, &theme) {
                actions.push(ProjAction::ToggleTask(task.id));
            }
            let title_col = if task.is_done { theme.muted } else { theme.text };
            ui.text(
                Rect::new(row.x + 34.0, row.y, (row.w - 160.0).max(60.0), 44.0),
                &task.title,
                &TextOpt::new(14.0, 400, title_col).valign(VAlign::Center).ellipsis(true),
            );
            if task.is_done {
                let (w, _) = ui.measure(&task.title, 14.0, 400, None, false);
                let tx = row.x + 34.0;
                ui.line(tx, row.y + 23.0, tx + w.min(row.w - 170.0), row.y + 23.0, theme.muted, 1.1);
            }
            if let Some(p) = task.priority {
                if p > 0 {
                    ui.text(
                        Rect::new(row.right() - 168.0, row.y, 44.0, 44.0),
                        &"★".repeat(p as usize),
                        &TextOpt::new(10.0, 400, theme.accent).valign(VAlign::Center),
                    );
                }
            }
            if let Some(due) = &task.due_date {
                if due.len() >= 10 {
                    ui.text(
                        Rect::new(row.right() - 118.0, row.y, 62.0, 44.0),
                        &due[5..10],
                        &TextOpt::new(12.0, 400, theme.muted).valign(VAlign::Center),
                    );
                }
            }
            let un = Rect::new(row.right() - 40.0, row.y + 8.0, 30.0, 28.0);
            if super::icon_circle_button(ui, &mut state.images, hash_id(rid, b"unlink"), un, "close", theme.muted, &theme, false) {
                actions.push(ProjAction::UnlinkTask(id, task.id));
            }
            ty += 46.0;
        }
        y += 16.0 + tasks.len() as f32 * 46.0 + 4.0;
    }
    y += 24.0;

    // ---- Memos section ----
    ui.text(Rect::new(inset, y, content_w - 140.0, 24.0), "メモ", &TextOpt::new(16.0, 700, theme.text));
    let add_note_rect = Rect::new(inset + content_w - 96.0, y - 6.0, 96.0, 40.0);
    if sec_btn(ui, add_note_rect, "＋ メモ", Some("clipboard"), &mut state.images) {
        actions.push(ProjAction::AddNote(id));
    }
    y += 38.0;
    if notes.is_empty() {
        ui.text(Rect::new(inset, y, content_w, 26.0), "メモはありません", &TextOpt::new(13.0, 400, theme.muted));
    } else {
        for (n, &ni) in notes.iter().enumerate() {
            let note = &state.data.notes[ni];
            let col = n % memo_cols;
            let row = n / memo_cols;
            let cx = inset + col as f32 * (memo_card_w + 16.0);
            let cy = y + row as f32 * (memo_card_h + 16.0);
            if cy + memo_card_h < viewport.y + offset - 40.0 || cy > viewport.bottom() + offset + 40.0 {
                continue;
            }
            let card = Rect::new(cx, cy, memo_card_w, memo_card_h);
            let nid = hash_id(id_str("detail.note"), &note.id.to_le_bytes());
            let r = ui.interact(card, nid);
            if r.hovered {
                ui.mark_hand(true);
            }
            ui.round(card, 16.0, theme.surface_raised);
            ui.stroke(card, 16.0, if r.hovered { theme.border_strong } else { theme.border }, 1.0);
            let title_opt = TextOpt::new(15.0, 700, theme.text).ellipsis(true);
            ui.text(Rect::new(cx + 14.0, cy + 14.0, memo_card_w - 28.0, 22.0), &note.title, &title_opt);
            let body = note.body.clone().unwrap_or_default();
            if !body.trim().is_empty() {
                let opt = TextOpt::new(13.0, 400, theme.muted).wrap(true).line_height(18.5).max_lines(4);
                let body_rect = Rect::new(cx + 14.0, cy + 40.0, memo_card_w - 28.0, memo_card_h - 52.0);
                ui.push_clip(body_rect);
                ui.text(body_rect, &body, &opt);
                ui.pop_clip();
            }
            if r.hovered {
                let un = Rect::new(cx + memo_card_w - 42.0, cy + 8.0, 32.0, 32.0);
                if super::icon_circle_button(ui, &mut state.images, hash_id(nid, b"unlink"), un, "close", theme.muted, &theme, true) {
                    actions.push(ProjAction::UnlinkNote(id, note.id));
                }
            }
            if r.clicked {
                actions.push(ProjAction::OpenNote(note.id));
            }
        }
    }
    ui.scroll_end(scroll_id, viewport, total_h, &theme);
    ui.pop_clip();

    for action in actions {
        match action {
            ProjAction::Back => {
                state.navigate(Page::Projects);
            }
            ProjAction::ToggleDone(pid) => {
                if let Some(p) = state.data.projects.iter().find(|p| p.id == pid) {
                    let _ = crate::db::update_project(&state.conn, pid, None, None, Some(!p.is_done));
                    state.reload_data();
                    need_repaint = true;
                }
            }
            ProjAction::Edit(pid) => {
                if let Some(p) = state.data.projects.iter().find(|p| p.id == pid) {
                    state.project_modal = Some(ProjectModal {
                        project_id: Some(p.id),
                        name: p.name.clone(),
                        description: p.description.clone().unwrap_or_default(),
                        error: None,
                    });
                }
            }
            ProjAction::Delete(pid) => {
                if let Some(p) = state.data.projects.iter().find(|p| p.id == pid) {
                    state.confirm = Some(crate::app::ConfirmDialog {
                        title: "プロジェクトを削除".into(),
                        message: format!("「{}」を削除します。\nプロジェクト内のクリップ・タスク・メモは削除されません。", p.name),
                        confirm_label: "削除".into(),
                        action: ConfirmAction::DeleteProject(pid),
                    });
                }
            }
            ProjAction::AddClip(pid) => {
                state.clip_picker = Some(ClipPickerModal { project_id: pid, search: String::new(), scroll: 0.0 });
            }
            ProjAction::UnlinkClip(pid, cid) => {
                let _ = crate::db::set_project_link(&state.conn, "project_clips", pid, cid, false);
                state.reload_data();
                need_repaint = true;
            }
            ProjAction::OpenClip(cid) => {
                if let Some(c) = state.data.clips.iter().find(|c| c.id == cid) {
                    if !c.url.is_empty() {
                        let _ = win::shell_open(&c.url);
                    }
                }
            }
            ProjAction::AddTask(pid) => {
                state.task_modal = Some(TaskModal {
                    task_id: None,
                    project_id: Some(pid),
                    title: String::new(),
                    due_date: String::new(),
                    priority: 0,
                    error: None,
                });
            }
            ProjAction::ToggleTask(tid) => {
                let _ = crate::db::toggle_task(&state.conn, tid);
                state.reload_data();
                need_repaint = true;
            }
            ProjAction::EditTask(_) => {}
            ProjAction::UnlinkTask(pid, tid) => {
                let _ = crate::db::set_project_link(&state.conn, "project_tasks", pid, tid, false);
                state.reload_data();
                need_repaint = true;
            }
            ProjAction::AddNote(pid) => {
                if let Ok(nid) = crate::db::create_note(&state.conn, "無題のメモ", "", Some(pid)) {
                    state.reload_data();
                    state.note_editor.loaded = false;
                    state.note_editor.note_id = Some(nid);
                    state.navigate(Page::NoteEditor(Some(nid)));
                }
            }
            ProjAction::UnlinkNote(pid, nid) => {
                let _ = crate::db::set_project_link(&state.conn, "project_notes", pid, nid, false);
                state.reload_data();
                need_repaint = true;
            }
            ProjAction::OpenNote(nid) => {
                state.note_editor.loaded = false;
                state.note_editor.note_id = Some(nid);
                state.navigate(Page::NoteEditor(Some(nid)));
            }
            _ => {}
        }
    }
    if need_repaint {
        win::invalidate(ui.hwnd);
    }
    let _ = TextInputStyle::dark(&theme);
}
