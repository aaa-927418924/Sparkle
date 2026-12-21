use crate::app::{AppState, Page, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::ui::{hash_id, id_str, Ui};

const LINE_H: f32 = 24.0;
const PAD_TOP: f32 = 20.0;
const PAD_X: f32 = 24.0;
const FONT_SIZE: f32 = 15.0;

fn line_bounds(body: &str) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (i, ch) in body.char_indices() {
        if ch == '\n' {
            lines.push((start, i));
            start = i + 1;
        }
    }
    lines.push((start, body.len()));
    lines
}

fn measure_mono(ui: &mut Ui, text: &str, size: f32, weight: u32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let opt = TextOpt::new(size, weight, Color::rgb(0xffffff)).mono(true);
    ui.measure_opt(text, &opt, 0.0).0
}

fn cursor_at_mouse(
    ui: &mut Ui,
    body: &str,
    lines: &[(usize, usize)],
    text_x: f32,
    scroll_x: f32,
    scroll_y: f32,
    mx: f32,
    my: f32,
    base: Color,
) -> usize {
    let rel_y = my - TITLEBAR_H + scroll_y - PAD_TOP;
    let line_i = ((rel_y / LINE_H).floor().max(0.0) as usize).min(lines.len().saturating_sub(1));
    let (s, e) = lines[line_i];
    let line_text = &body[s..e];
    let segs = line_segments(line_text, base);
    let rel_x = mx - (text_x - scroll_x);
    let mut best = s;
    let mut best_d = f32::INFINITY;
    for (off, _) in line_text.char_indices().chain(std::iter::once((line_text.len(), ' '))) {
        let w = segs_prefix_width(ui, &segs, off);
        let d = (w - rel_x).abs();
        if d < best_d {
            best_d = d;
            best = s + off;
        }
    }
    best
}

/// Width of `line[..upto]` using the same per-segment weights that are drawn.
/// Markdown markers/headings/bold segments are heavier than plain text, so a
/// flat 400-weight measurement drifts away from the rendered glyphs.
fn segs_prefix_width(ui: &mut Ui, segs: &[Seg], upto: usize) -> f32 {
    let mut x = 0.0;
    let mut pos = 0usize;
    for seg in segs {
        if pos >= upto {
            break;
        }
        let end = pos + seg.text.len();
        if end <= upto {
            x += measure_mono(ui, &seg.text, FONT_SIZE, seg.weight);
        } else {
            let mut cut = upto - pos;
            while cut > 0 && !seg.text.is_char_boundary(cut) {
                cut -= 1;
            }
            x += measure_mono(ui, &seg.text[..cut], FONT_SIZE, seg.weight);
            break;
        }
        pos = end;
    }
    x
}

fn line_prefix_width(ui: &mut Ui, line: &str, upto: usize, base: Color) -> f32 {
    let segs = line_segments(line, base);
    segs_prefix_width(ui, &segs, upto.min(line.len()))
}

fn line_weight_at(line: &str, offset: usize, base: Color) -> u32 {
    let mut pos = 0usize;
    let mut last = 400;
    for seg in line_segments(line, base) {
        last = seg.weight;
        if offset < pos + seg.text.len() {
            return seg.weight;
        }
        pos += seg.text.len();
    }
    last
}

fn prev_boundary(text: &str, cursor: usize) -> usize {
    text[..cursor.min(text.len())].char_indices().last().map(|(i, _)| i).unwrap_or(0)
}

fn next_boundary(text: &str, cursor: usize) -> usize {
    if cursor >= text.len() {
        return text.len();
    }
    cursor + text[cursor..].chars().next().map(|c| c.len_utf8()).unwrap_or(0)
}

fn move_line_cursor(text: &str, cursor: usize, down: bool) -> usize {
    let lb = line_bounds(text);
    let (li, col) = cursor_line_col(&lb, cursor);
    let target = if down {
        if li + 1 >= lb.len() {
            return cursor;
        }
        li + 1
    } else {
        if li == 0 {
            return cursor;
        }
        li - 1
    };
    let (s, e) = lb[target];
    let mut nc = s;
    for (off, ch) in text[s..e].char_indices() {
        if off >= col {
            break;
        }
        nc = s + off + ch.len_utf8();
    }
    nc.min(e)
}

/// Delete the selected range if any. Returns true when text changed; always
/// collapses the anchor to the resulting cursor when nothing was selected.
fn delete_selection(text: &mut String, cursor: &mut usize, anchor: &mut usize) -> bool {
    let (s, e) = if *cursor < *anchor { (*cursor, *anchor) } else { (*anchor, *cursor) };
    *cursor = (*cursor).min(text.len());
    *anchor = (*anchor).min(text.len());
    let (s, e) = (s.min(text.len()), e.min(text.len()));
    if s == e {
        *anchor = *cursor;
        return false;
    }
    if !text.is_char_boundary(s) || !text.is_char_boundary(e) {
        *anchor = *cursor;
        return false;
    }
    text.replace_range(s..e, "");
    *cursor = s;
    *anchor = s;
    true
}

fn selected_text(text: &str, cursor: usize, anchor: usize) -> Option<String> {
    let (s, e) = if cursor < anchor { (cursor, anchor) } else { (anchor, cursor) };
    let (s, e) = (s.min(text.len()), e.min(text.len()));
    if s >= e || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
        return None;
    }
    Some(text[s..e].to_string())
}

fn cursor_line_col(lines: &[(usize, usize)], cursor: usize) -> (usize, usize) {
    for (i, &(s, e)) in lines.iter().enumerate() {
        if cursor <= e {
            let c = cursor.saturating_sub(s);
            return (i, c);
        }
    }
    let last = lines.len().saturating_sub(1);
    (last, lines.get(last).map(|&(s, e)| e - s).unwrap_or(0))
}

#[derive(Clone)]
struct Seg {
    text: String,
    color: Color,
    weight: u32,
    underline: bool,
}

fn tokenize_inline(line: &str, base: Color) -> Vec<Seg> {
    let mut segs = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    let mut plain = String::new();
    let flush = |segs: &mut Vec<Seg>, plain: &mut String| {
        if !plain.is_empty() {
            segs.push(Seg { text: std::mem::take(plain), color: base, weight: 400, underline: false });
        }
    };
    while i < chars.len() {
        let ch = chars[i];
        if ch == '`' {
            if let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == '`') {
                flush(&mut segs, &mut plain);
                segs.push(Seg { text: chars[i + 1..end].iter().collect(), color: Color::rgb(0xce9178), weight: 400, underline: false });
                i = end + 1;
                continue;
            }
        }
        if ch == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            if let Some(end) = (i + 2..chars.len().saturating_sub(1)).find(|&j| chars[j] == '*' && chars[j + 1] == '*') {
                flush(&mut segs, &mut plain);
                segs.push(Seg { text: chars[i + 2..end].iter().collect(), color: Color::rgb(0xdcdcaa), weight: 600, underline: false });
                i = end + 2;
                continue;
            }
        }
        if ch == '*' && i + 1 < chars.len() && chars[i + 1] != ' ' {
            if let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == '*') {
                flush(&mut segs, &mut plain);
                segs.push(Seg { text: chars[i + 1..end].iter().collect(), color: Color::rgb(0xc586c0), weight: 400, underline: false });
                i = end + 1;
                continue;
            }
        }
        if ch == '[' {
            if let Some(close) = (i + 1..chars.len()).find(|&j| chars[j] == ']') {
                if close + 1 < chars.len() && chars[close + 1] == '(' {
                    if let Some(end) = (close + 2..chars.len()).find(|&j| chars[j] == ')') {
                        flush(&mut segs, &mut plain);
                        segs.push(Seg { text: chars[i + 1..close].iter().collect(), color: Color::rgb(0x4fc1ff), weight: 400, underline: true });
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        if ch == '<' {
            if let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == '>') {
                flush(&mut segs, &mut plain);
                segs.push(Seg { text: chars[i..=end].iter().collect(), color: Color::rgb(0x4ec9b0), weight: 400, underline: false });
                i = end + 1;
                continue;
            }
        }
        plain.push(ch);
        i += 1;
    }
    flush(&mut segs, &mut plain);
    if segs.is_empty() {
        segs.push(Seg { text: String::new(), color: base, weight: 400, underline: false });
    }
    segs
}

fn line_segments(line: &str, base: Color) -> Vec<Seg> {
    let trimmed = line.trim_start();
    let lead_len = line.len() - trimmed.len();
    let lead = &line[..lead_len];
    if trimmed.starts_with('#') {
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        let rest = &trimmed[hashes..];
        let mut segs = Vec::new();
        if !lead.is_empty() {
            segs.push(Seg { text: lead.to_string(), color: base, weight: 400, underline: false });
        }
        segs.push(Seg { text: "#".repeat(hashes), color: Color::rgb(0xd7ba7d), weight: 600, underline: false });
        segs.push(Seg { text: rest.to_string(), color: Color::rgb(0x569cd6), weight: 600, underline: false });
        return segs;
    }
    if trimmed.starts_with('>') {
        let mut segs = Vec::new();
        if !lead.is_empty() {
            segs.push(Seg { text: lead.to_string(), color: base, weight: 400, underline: false });
        }
        segs.push(Seg { text: trimmed.to_string(), color: Color::rgb(0x6a9955), weight: 400, underline: false });
        return segs;
    }
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        let mut segs = Vec::new();
        if !lead.is_empty() {
            segs.push(Seg { text: lead.to_string(), color: base, weight: 400, underline: false });
        }
        let marker = &trimmed[..1];
        let rest = &trimmed[1..];
        segs.push(Seg { text: marker.to_string(), color: Color::rgb(0xd7ba7d), weight: 600, underline: false });
        segs.extend(tokenize_inline(rest, base).into_iter().enumerate().map(|(i, mut s)| {
            if i == 0 && s.text.starts_with(' ') {
                let _ = &s;
            }
            s
        }));
        return segs;
    }
    if trimmed.chars().all(|c| c == '-' || c == ' ') && trimmed.len() >= 3 && trimmed.contains('-') {
        return vec![Seg { text: line.to_string(), color: Color::rgb(0xd7ba7d), weight: 400, underline: false }];
    }
    tokenize_inline(line, base)
}

pub fn draw(ui: &mut Ui, state: &mut AppState, _id: Option<i64>) {
    let theme = ui.theme.clone();
    let nav_id = match &state.nav {
        Page::NoteEditor(id) => *id,
        _ => None,
    };
    if !state.note_editor.loaded || state.note_editor.note_id != nav_id {
        let (title, body, clip_ids, is_done) = match nav_id {
            Some(id) => state
                .data
                .notes
                .iter()
                .find(|n| n.id == id)
                .map(|n| (n.title.clone(), n.body.clone().unwrap_or_default(), n.clips.iter().map(|c| c.id).collect(), n.is_done))
                .unwrap_or_else(|| ("無題のメモ".into(), String::new(), Vec::new(), false)),
            None => ("無題のメモ".into(), String::new(), Vec::new(), false),
        };
        let ed = &mut state.note_editor;
        ed.note_id = nav_id;
        ed.title = title;
        ed.cursor = body.len();
        ed.sel_anchor = body.len();
        ed.dragging = false;
        ed.body = body;
        ed.clip_ids = clip_ids;
        ed.is_done = is_done;
        ed.loaded = true;
        ed.dirty = false;
        ed.save_blocked = false;
        ed.status.clear();
        ed.scroll = 0.0;
        ed.scroll_x = 0.0;
    }

    let sidebar_w = super::sidebar_width(state);
    let ui_w = ui.width;
    let ui_h = ui.height;
    let editor_area = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    ui.fill(editor_area, theme.bg);

    let body = state.note_editor.body.clone();
    let lines = line_bounds(&body);
    let digit_count = lines.len().to_string().len().max(2);
    let ch_w = measure_mono(ui, "0", FONT_SIZE, 400).max(6.0);
    let gutter_w = digit_count as f32 * ch_w + 40.0;
    let canvas_x = sidebar_w + gutter_w;
    let canvas_w = (ui_w - canvas_x).max(80.0);
    let text_x = canvas_x + PAD_X;
    let text_w = (canvas_w - PAD_X * 2.0).max(40.0);
    let base_color = theme.text;
    let content_h = PAD_TOP * 2.0 + lines.len() as f32 * LINE_H;
    // Widest line for horizontal scroll (same segment weights as rendering).
    let mut max_line_w = 0.0f32;
    for &(s, e) in &lines {
        let segs = line_segments(&body[s..e], base_color);
        let w = segs_prefix_width(ui, &segs, body[s..e].len());
        if w > max_line_w {
            max_line_w = w;
        }
    }
    let max_scroll = (content_h - editor_area.h).max(0.0);
    let max_scroll_x = (max_line_w - text_w).max(0.0);

    let editor_id = id_str("note.editor");
    let area_for_wheel = Rect::new(canvas_x, TITLEBAR_H, canvas_w, editor_area.h);
    let hovering_editor = ui.hovering(area_for_wheel) || ui.hovering(Rect::new(sidebar_w, TITLEBAR_H, gutter_w, editor_area.h));
    if hovering_editor && ui.input.wheel.abs() > 0.0001 {
        if ui.input.shift() {
            state.note_editor.scroll_x = (state.note_editor.scroll_x - ui.input.wheel * 60.0).clamp(0.0, max_scroll_x + 40.0);
        } else {
            state.note_editor.scroll = (state.note_editor.scroll - ui.input.wheel * 72.0).clamp(0.0, max_scroll);
        }
        ui.input.wheel = 0.0;
    }
    state.note_editor.scroll = state.note_editor.scroll.clamp(0.0, max_scroll);
    state.note_editor.scroll_x = state.note_editor.scroll_x.clamp(0.0, max_scroll_x + 40.0);

    let click_rect = Rect::new(canvas_x, TITLEBAR_H, canvas_w, editor_area.h);
    let mut want_focus = false;
    if ui.hovering(click_rect) && ui.input.left_pressed {
        want_focus = true;
        ui.state.focused = Some(editor_id);
        let pos = cursor_at_mouse(
            ui,
            &body,
            &lines,
            text_x,
            state.note_editor.scroll_x,
            state.note_editor.scroll,
            ui.input.mouse_x,
            ui.input.mouse_y,
            base_color,
        );
        state.note_editor.cursor = pos;
        if !ui.input.shift() {
            state.note_editor.sel_anchor = pos;
        }
        state.note_editor.dragging = true;
    } else if state.note_editor.dragging && ui.input.left_down {
        let pos = cursor_at_mouse(
            ui,
            &body,
            &lines,
            text_x,
            state.note_editor.scroll_x,
            state.note_editor.scroll,
            ui.input.mouse_x,
            ui.input.mouse_y,
            base_color,
        );
        state.note_editor.cursor = pos;
    } else if !ui.input.left_down {
        state.note_editor.dragging = false;
    }

    let focused = ui.state.focused == Some(editor_id);
    let mut changed = false;
    let mut submit_save = false;
    if focused {
        let keys = ui.input.key_pressed.clone();
        let ctrl = ui.input.ctrl();
        let shift = ui.input.shift();
        let mut cursor = state.note_editor.cursor.min(body.len());
        if !body.is_char_boundary(cursor) {
            cursor = 0;
        }
        let mut anchor = state.note_editor.sel_anchor.min(body.len());
        if !body.is_char_boundary(anchor) {
            anchor = cursor;
        }
        let mut text = body.clone();
        for vk in keys {
            match vk {
                0x53 if ctrl => {
                    submit_save = true;
                }
                0x41 if ctrl => {
                    cursor = text.len();
                    anchor = 0;
                }
                0x43 if ctrl => {
                    if let Some(sel) = selected_text(&text, cursor, anchor) {
                        let _ = crate::win::clipboard_set_text(&sel);
                    }
                }
                0x58 if ctrl => {
                    if let Some(sel) = selected_text(&text, cursor, anchor) {
                        let _ = crate::win::clipboard_set_text(&sel);
                        if delete_selection(&mut text, &mut cursor, &mut anchor) {
                            changed = true;
                        }
                    }
                }
                0x08 => {
                    if delete_selection(&mut text, &mut cursor, &mut anchor) {
                        changed = true;
                    } else if cursor > 0 {
                        let prev = prev_boundary(&text, cursor);
                        text.replace_range(prev..cursor, "");
                        cursor = prev;
                        anchor = cursor;
                        changed = true;
                    }
                }
                0x2E => {
                    if delete_selection(&mut text, &mut cursor, &mut anchor) {
                        changed = true;
                    } else if cursor < text.len() {
                        let next = next_boundary(&text, cursor);
                        text.replace_range(cursor..next, "");
                        anchor = cursor;
                        changed = true;
                    }
                }
                0x25 | 0x27 | 0x26 | 0x28 | 0x24 | 0x23 => {
                    match vk {
                        0x25 => {
                            if cursor > 0 {
                                cursor = prev_boundary(&text, cursor);
                            }
                        }
                        0x27 => {
                            cursor = next_boundary(&text, cursor);
                        }
                        0x24 => {
                            let lb = line_bounds(&text);
                            let (li, _) = cursor_line_col(&lb, cursor);
                            cursor = lb[li].0;
                        }
                        0x23 => {
                            let lb = line_bounds(&text);
                            let (li, _) = cursor_line_col(&lb, cursor);
                            cursor = lb[li].1;
                        }
                        0x26 => cursor = move_line_cursor(&text, cursor, false),
                        0x28 => cursor = move_line_cursor(&text, cursor, true),
                        _ => {}
                    }
                    if !shift {
                        anchor = cursor;
                    }
                }
                0x0D => {
                    delete_selection(&mut text, &mut cursor, &mut anchor);
                    text.insert(cursor, '\n');
                    cursor += 1;
                    anchor = cursor;
                    changed = true;
                }
                0x09 => {
                    delete_selection(&mut text, &mut cursor, &mut anchor);
                    text.insert_str(cursor, "    ");
                    cursor += 4;
                    anchor = cursor;
                    changed = true;
                }
                0x1B => {
                    ui.state.focused = None;
                }
                0x56 if ctrl => {
                    if let Some(paste) = crate::win::clipboard_get_text() {
                        delete_selection(&mut text, &mut cursor, &mut anchor);
                        let cleaned = paste.replace("\r\n", "\n").replace('\r', "\n");
                        text.insert_str(cursor, &cleaned);
                        cursor += cleaned.len();
                        anchor = cursor;
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        let chars = ui.input.chars.clone();
        for ch in chars {
            if ch.is_control() || ch == '\r' || ch == '\u{7f}' {
                continue;
            }
            delete_selection(&mut text, &mut cursor, &mut anchor);
            if ch == '\t' {
                text.insert_str(cursor, "    ");
                cursor += 4;
            } else {
                text.insert(cursor, ch);
                cursor += ch.len_utf8();
            }
            anchor = cursor;
            changed = true;
        }
        if changed {
            state.note_editor.body = text;
            state.note_editor.cursor = cursor;
            state.note_editor.sel_anchor = anchor;
            state.note_editor.dirty = true;
            state.note_editor.last_edit = std::time::Instant::now();
            state.note_editor.status.clear();
        } else {
            state.note_editor.cursor = cursor;
            state.note_editor.sel_anchor = anchor;
        }
    }
    if submit_save {
        state.save_note_editor();
        state.note_editor.status = "保存済み".into();
    } else if state.note_editor.dirty && state.note_editor.last_edit.elapsed() >= std::time::Duration::from_millis(650) {
        state.save_note_editor();
        crate::win::invalidate(ui.hwnd);
    }

    let body = state.note_editor.body.clone();
    let lines = line_bounds(&body);
    let scroll_y = state.note_editor.scroll;
    let scroll_x = state.note_editor.scroll_x;
    let cursor = state.note_editor.cursor.min(body.len());
    let sel_anchor = state.note_editor.sel_anchor.min(body.len());

    // Gutter
    let gutter_rect = Rect::new(sidebar_w, TITLEBAR_H, gutter_w, editor_area.h);
    ui.push_clip(gutter_rect);
    let first_line = ((scroll_y - PAD_TOP) / LINE_H).floor().max(0.0) as usize;
    let last_line = (((scroll_y + editor_area.h) / LINE_H).ceil() as usize).min(lines.len());
    for i in first_line..last_line {
        let y = TITLEBAR_H + PAD_TOP + i as f32 * LINE_H - scroll_y;
        let num = (i + 1).to_string();
        ui.text(
            Rect::new(sidebar_w + 16.0, y, gutter_w - 28.0, LINE_H),
            &num,
            &TextOpt::new(FONT_SIZE, 400, Color::rgb(0x858585)).align(HAlign::Right).mono(true),
        );
    }
    ui.pop_clip();

    // Canvas
    let canvas_rect = Rect::new(canvas_x, TITLEBAR_H, canvas_w, editor_area.h);
    ui.push_clip(canvas_rect);
    // Text selection highlight (rgba(86,156,214,0.34)).
    if focused {
        let (sel_start, sel_end) = if sel_anchor < cursor { (sel_anchor, cursor) } else { (cursor, sel_anchor) };
        if sel_start < sel_end {
            for i in first_line..last_line {
                let (s, e) = lines[i];
                if sel_end < s || sel_start > e {
                    continue;
                }
                let a = sel_start.clamp(s, e);
                let b = sel_end.clamp(s, e);
                if a > b || !body.is_char_boundary(a) || !body.is_char_boundary(b) {
                    continue;
                }
                let y = TITLEBAR_H + PAD_TOP + i as f32 * LINE_H - scroll_y;
                let line_text = &body[s..e];
                let segs = line_segments(line_text, base_color);
                let x1 = text_x - scroll_x + segs_prefix_width(ui, &segs, a - s);
                let mut x2 = text_x - scroll_x + segs_prefix_width(ui, &segs, b - s);
                if sel_end > e && b == e {
                    x2 += ch_w;
                }
                if x2 > x1 {
                    ui.fill(Rect::new(x1, y + 2.0, x2 - x1, LINE_H - 2.0), Color::rgba(86, 156, 214, 87));
                }
            }
        }
    }
    if state.note_editor.body.is_empty() {
        let placeholder = "Markdown を入力…";
        ui.text(
            Rect::new(text_x, TITLEBAR_H + PAD_TOP, text_w, LINE_H),
            placeholder,
            &TextOpt::new(FONT_SIZE, 400, theme.muted).mono(true),
        );
    }
    for i in first_line..last_line {
        let (s, e) = lines[i];
        let line_text = &body[s..e];
        let y = TITLEBAR_H + PAD_TOP + i as f32 * LINE_H - scroll_y;
        let mut x = text_x - scroll_x;
        if line_text.is_empty() {
            continue;
        }
        for seg in line_segments(line_text, base_color) {
            if seg.text.is_empty() {
                continue;
            }
            let w = measure_mono(ui, &seg.text, FONT_SIZE, seg.weight);
            if x + w >= canvas_x - 20.0 && x <= canvas_x + canvas_w + 20.0 {
                let opt = TextOpt::new(FONT_SIZE, seg.weight, seg.color).mono(true);
                ui.text(Rect::new(x, y, w + 4.0, LINE_H), &seg.text, &opt);
                if seg.underline {
                    ui.line(x, y + 19.0, x + w, y + 19.0, seg.color, 1.0);
                }
            }
            x += w;
        }
    }
    // Caret + IME composition
    if focused {
        let lb = &lines;
        let (li, _col) = cursor_line_col(lb, cursor);
        let (s, e) = lb[li];
        let line_text = &body[s..e];
        let in_line = cursor.saturating_sub(s).min(line_text.len());
        let prefix_w = line_prefix_width(ui, line_text, in_line, base_color);
        let caret_weight = line_weight_at(line_text, in_line, base_color);
        let cx = text_x - scroll_x + prefix_w;
        let cy = TITLEBAR_H + PAD_TOP + li as f32 * LINE_H - scroll_y;
        let comp = ui.input.ime_composition.clone();
        if let Some(comp) = &comp {
            if !comp.is_empty() {
                let cw = measure_mono(ui, comp, FONT_SIZE, caret_weight);
                ui.text(
                    Rect::new(cx, cy, cw + 4.0, LINE_H),
                    comp,
                    &TextOpt::new(FONT_SIZE, caret_weight, theme.text).mono(true),
                );
                ui.line(cx, cy + 20.0, cx + cw, cy + 20.0, theme.text, 1.5);
            }
        }
        if comp.as_deref().unwrap_or("").is_empty() {
            ui.fill(Rect::new(cx, cy + 2.0, 1.5, 20.0), theme.text);
        }
    }
    ui.pop_clip();

    // Scrollbars
    if max_scroll > 0.5 {
        let track_h = editor_area.h - 8.0;
        let thumb_h = (editor_area.h * editor_area.h / content_h).max(34.0);
        let y = TITLEBAR_H + 4.0 + (scroll_y / max_scroll) * (track_h - thumb_h).max(0.0);
        ui.round(
            Rect::new(ui_w - 8.0, y, 5.0, thumb_h),
            2.5,
            Color::rgba(255, 255, 255, 38),
        );
    }
    if max_scroll_x > 0.5 {
        let thumb_w = (canvas_w * canvas_w / (max_line_w + 48.0)).max(34.0);
        let x = canvas_x + 4.0 + (scroll_x / max_scroll_x) * (canvas_w - thumb_w - 8.0).max(0.0);
        ui.round(
            Rect::new(x, ui_h - 10.0, thumb_w, 4.0),
            2.0,
            Color::rgba(255, 255, 255, 38),
        );
    }
    let _ = VAlign::Top;
    let _ = hash_id;
    if want_focus {
        crate::win::invalidate(ui.hwnd);
    }
}
