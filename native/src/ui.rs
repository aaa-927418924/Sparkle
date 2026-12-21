use std::collections::{HashMap, HashSet};
use windows::Win32::Foundation::HWND;

use crate::gfx::{Color, HAlign, Rect, Renderer, TextOpt, VAlign};
use crate::images::ImageStore;
use crate::theme::Theme;
use crate::win;

pub type Id = u64;

pub fn hash_id(seed: u64, bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64 ^ seed;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn id_str(s: &str) -> Id {
    hash_id(0, s.as_bytes())
}

pub fn id_num(s: &str, n: i64) -> Id {
    hash_id(id_str(s), &n.to_le_bytes())
}

#[derive(Debug, Clone)]
pub enum RawEvent {
    MouseMove(i32, i32),
    MouseDown(u8, i32, i32),
    MouseUp(u8, i32, i32),
    DoubleClick(i32, i32),
    Wheel(f32),
    KeyDown(u32),
    KeyUp(u32),
    Char(char),
    ImeComp(Option<String>),
    Focus(bool),
    DropFiles(Vec<String>),
}

#[derive(Default, Clone, Debug)]
pub struct Input {
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub left_down: bool,
    pub left_pressed: bool,
    pub left_released: bool,
    pub right_down: bool,
    pub right_pressed: bool,
    pub right_released: bool,
    pub double_clicked: bool,
    pub wheel: f32,
    pub keys_down: HashSet<u32>,
    pub key_pressed: Vec<u32>,
    pub chars: Vec<char>,
    pub ime_composition: Option<String>,
    pub dropped_files: Vec<String>,
    pub focused: bool,
}

impl Input {
    pub fn ctrl(&self) -> bool {
        self.keys_down.contains(&0x11) || self.keys_down.contains(&0xA2) || self.keys_down.contains(&0xA3)
    }
    pub fn shift(&self) -> bool {
        self.keys_down.contains(&0x10) || self.keys_down.contains(&0xA0) || self.keys_down.contains(&0xA1)
    }
    pub fn alt(&self) -> bool {
        self.keys_down.contains(&0x12) || self.keys_down.contains(&0xA4) || self.keys_down.contains(&0xA5)
    }
    fn clear_transient(&mut self) {
        self.left_pressed = false;
        self.left_released = false;
        self.right_pressed = false;
        self.right_released = false;
        self.double_clicked = false;
        self.wheel = 0.0;
        self.key_pressed.clear();
        self.chars.clear();
    }
    fn apply(&mut self, ev: RawEvent, scale: f32) {
        let s = if scale <= 0.0 { 1.0 } else { scale };
        match ev {
            RawEvent::MouseMove(x, y) => {
                self.mouse_x = x as f32 / s;
                self.mouse_y = y as f32 / s;
            }
            RawEvent::MouseDown(btn, x, y) => {
                self.mouse_x = x as f32 / s;
                self.mouse_y = y as f32 / s;
                if btn == 0 {
                    self.left_down = true;
                    self.left_pressed = true;
                } else {
                    self.right_down = true;
                    self.right_pressed = true;
                }
            }
            RawEvent::MouseUp(btn, x, y) => {
                self.mouse_x = x as f32 / s;
                self.mouse_y = y as f32 / s;
                if btn == 0 {
                    self.left_down = false;
                    self.left_released = true;
                } else {
                    self.right_down = false;
                    self.right_released = true;
                }
            }
            RawEvent::DoubleClick(x, y) => {
                self.mouse_x = x as f32 / s;
                self.mouse_y = y as f32 / s;
                self.double_clicked = true;
                self.left_pressed = true;
                self.left_released = true;
            }
            RawEvent::Wheel(delta) => {
                self.wheel += delta;
            }
            RawEvent::KeyDown(vk) => {
                if self.keys_down.insert(vk) || !self.key_pressed.contains(&vk) {
                    self.key_pressed.push(vk);
                }
            }
            RawEvent::KeyUp(vk) => {
                self.keys_down.remove(&vk);
            }
            RawEvent::Char(ch) => {
                // TranslateMessage also emits WM_CHAR for Backspace/Enter/Tab/Esc;
                // never let control characters reach text widgets.
                if !ch.is_control() {
                    self.chars.push(ch);
                }
            }
            RawEvent::ImeComp(comp) => {
                match comp {
                    Some(s) if !s.is_empty() => self.ime_composition = Some(s),
                    _ => {
                        self.ime_composition = None;
                    }
                }
            }
            RawEvent::Focus(focused) => {
                self.focused = focused;
                if !focused {
                    self.left_down = false;
                    self.right_down = false;
                    self.keys_down.clear();
                }
            }
            RawEvent::DropFiles(paths) => {
                self.dropped_files.extend(paths);
            }
        }
    }
}

#[derive(Default, Clone, Debug)]
pub struct TextEditState {
    pub cursor: usize,
    pub anchor: usize,
    pub scroll_x: f32,
    pub scroll_y: f32,
}

#[derive(Default)]
pub struct UiState {
    pub pressed: Option<Id>,
    pub right_pressed: Option<Id>,
    pub focused: Option<Id>,
    pub hovered: Option<Id>,
    pub text: HashMap<Id, TextEditState>,
    pub scroll: HashMap<Id, f32>,
    pub hand_cursor: bool,
    pub press_pos: (f32, f32),
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Response {
    pub hovered: bool,
    pub clicked: bool,
    pub right_clicked: bool,
    pub double_clicked: bool,
    pub pressed: bool,
}

impl Response {
    pub fn hovered_only(hovered: bool) -> Self {
        Self { hovered, ..Default::default() }
    }
}

pub struct TextInputStyle {
    pub font_size: f32,
    pub weight: u32,
    pub text_color: Color,
    pub placeholder_color: Color,
    pub bg: Color,
    pub border: Color,
    pub border_focus: Color,
    pub radius: f32,
    pub padding_x: f32,
    pub draw_bg: bool,
}

impl TextInputStyle {
    pub fn dark(theme: &Theme) -> Self {
        Self {
            font_size: 14.0,
            weight: 400,
            text_color: theme.text,
            placeholder_color: theme.muted,
            bg: theme.surface_raised,
            border: theme.border,
            border_focus: theme.accent,
            radius: 10.0,
            padding_x: 12.0,
            draw_bg: true,
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct TextInputResponse {
    pub changed: bool,
    pub submitted: bool,
    pub clicked: bool,
    pub focused: bool,
}

pub struct Ui {
    pub renderer: Renderer,
    pub input: Input,
    pub state: UiState,
    pub theme: Theme,
    pub hwnd: HWND,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    clip_stack: Vec<Rect>,
    raw_events: Vec<RawEvent>,
    pub input_blocked: bool,
}

impl Ui {
    pub fn new(hwnd: HWND, width: f32, height: f32, scale: f32) -> Self {
        Self::new_with_font(hwnd, width, height, scale, Renderer::new())
    }

    pub fn new_with_font(hwnd: HWND, width: f32, height: f32, scale: f32, renderer: Renderer) -> Self {
        Self {
            renderer,
            input: Input { focused: true, ..Default::default() },
            state: UiState::default(),
            theme: Theme::dark(),
            hwnd,
            width,
            height,
            scale,
            clip_stack: Vec::new(),
            raw_events: Vec::new(),
            input_blocked: false,
        }
    }

    pub fn push_raw(&mut self, ev: RawEvent) {
        self.raw_events.push(ev);
    }

    pub fn set_size(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale.max(0.5);
    }

    pub fn prepare_frame(&mut self) {
        self.state.hand_cursor = false;
        self.clip_stack.clear();
        let scale = self.scale;
        let events: Vec<RawEvent> = self.raw_events.drain(..).collect();
        for ev in events {
            self.input.apply(ev, scale);
        }
        if self.input.left_pressed {
            self.state.focused = None;
        }
        self.state.hovered = None;
    }

    pub fn end_frame(&mut self) {
        if self.input.left_released {
            self.state.pressed = None;
        }
        if self.input.right_released {
            self.state.right_pressed = None;
        }
        self.input.clear_transient();
        self.clip_stack.clear();
    }

    pub fn id(&self, s: &str) -> Id {
        id_str(s)
    }
    pub fn idn(&self, s: &str, n: i64) -> Id {
        id_num(s, n)
    }

    fn in_clips(&self, x: f32, y: f32) -> bool {
        self.clip_stack.iter().all(|c| c.contains(x, y))
    }

    pub fn hovering(&self, rect: Rect) -> bool {
        rect.contains(self.input.mouse_x, self.input.mouse_y) && self.in_clips(self.input.mouse_x, self.input.mouse_y)
    }

    pub fn interact(&mut self, rect: Rect, id: Id) -> Response {
        if self.input_blocked {
            return Response::default();
        }
        let hovered = self.hovering(rect);
        if hovered && self.input.left_pressed {
            self.state.pressed = Some(id);
            self.state.press_pos = (self.input.mouse_x, self.input.mouse_y);
            self.state.focused = None;
        }
        if hovered && self.input.right_pressed {
            self.state.right_pressed = Some(id);
        }
        let mut clicked = false;
        let mut pressed = false;
        if self.state.pressed == Some(id) {
            pressed = self.input.left_down && hovered;
            if self.input.left_released {
                if hovered {
                    clicked = true;
                }
                self.state.pressed = None;
            }
        }
        let mut right_clicked = false;
        if self.state.right_pressed == Some(id) && self.input.right_released {
            if hovered {
                right_clicked = true;
            }
            self.state.right_pressed = None;
        }
        let double_clicked = hovered && self.input.double_clicked;
        if hovered {
            self.state.hovered = Some(id);
        }
        Response { hovered, clicked, right_clicked, double_clicked, pressed }
    }

    pub fn mark_hand(&mut self, hovered: bool) {
        if hovered {
            self.state.hand_cursor = true;
        }
    }

    pub fn evict_renderer_image(&mut self, key: &str) {
        self.renderer.evict_image(key);
    }

    pub fn push_clip(&mut self, rect: Rect) {
        self.renderer.push_clip(rect);
        self.clip_stack.push(rect);
    }

    pub fn pop_clip(&mut self) {
        self.renderer.pop_clip();
        self.clip_stack.pop();
    }

    // ---- Drawing helpers ----
    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.renderer.fill_rect(rect, color);
    }
    pub fn round(&mut self, rect: Rect, radius: f32, color: Color) {
        self.renderer.fill_round_rect(rect, radius, color);
    }
    pub fn round_corners(&mut self, rect: Rect, radii: [f32; 4], color: Color) {
        self.renderer.fill_round_rect_corners(rect, radii, color);
    }
    pub fn stroke(&mut self, rect: Rect, radius: f32, color: Color, width: f32) {
        self.renderer.stroke_rect(rect, radius, color, width);
    }
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: Color) {
        self.renderer.fill_circle(cx, cy, r, color);
    }
    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: Color, width: f32) {
        self.renderer.draw_line(x1, y1, x2, y2, color, width);
    }
    pub fn text(&mut self, rect: Rect, text: &str, opt: &TextOpt) {
        self.renderer.text(rect, text, opt);
    }
    pub fn measure(&mut self, text: &str, size: f32, weight: u32, max_w: Option<f32>, wrap: bool) -> (f32, f32) {
        self.renderer.measure_text(text, size, weight, max_w, wrap)
    }
    pub fn measure_opt(&mut self, text: &str, opt: &TextOpt, max_w: f32) -> (f32, f32) {
        self.renderer.measure_opt(text, opt, max_w)
    }

    pub fn icon(&mut self, images: &mut ImageStore, name: &str, rect: Rect, color: Color) {
        let px = (rect.w.max(rect.h) * self.scale).round().max(1.0) as u32;
        let key = images.ensure_icon(name, px, color);
        self.image(images, &key, rect, 1.0);
    }

    pub fn image(&mut self, images: &mut ImageStore, key: &str, dest: Rect, opacity: f32) {
        {
            let Some(img) = images.get(key) else { return };
            self.renderer.draw_image(key, &img.bgra, img.w, img.h, dest, opacity);
        }
        images.touch(key);
        // If the renderer had to create a bitmap, its cached key matches `key`.
        let _ = &self.hwnd;
    }

    pub fn shadow(&mut self, rect: Rect, radius: f32, spread: f32, color: Color) {
        // Soft shadow approximation with a few rounded layers.
        let layers = 4;
        for i in (0..layers).rev() {
            let t = (i as f32 + 1.0) / layers as f32;
            let grow = spread * t;
            let alpha = ((color.a() as f32) * (1.0 - t * 0.65) / layers as f32 * 1.6).round() as u8;
            let c = color.with_alpha(alpha);
            self.round(
                Rect::new(rect.x - grow, rect.y - grow + spread * 0.35, rect.w + grow * 2.0, rect.h + grow * 2.0),
                radius + grow,
                c,
            );
        }
    }

    pub fn scroll_begin(&mut self, id: Id, viewport: Rect, content_h: f32) -> f32 {
        let max = (content_h - viewport.h).max(0.0);
        let mut offset = *self.state.scroll.get(&id).unwrap_or(&0.0);
        if !self.input_blocked && self.hovering_raw(viewport) && self.input.wheel.abs() > 0.0001 {
            offset = (offset - self.input.wheel * 64.0).clamp(0.0, max);
            self.input.wheel = 0.0;
        }
        offset = offset.clamp(0.0, max);
        self.state.scroll.insert(id, offset);
        self.push_clip(viewport);
        offset
    }

    fn hovering_raw(&self, rect: Rect) -> bool {
        rect.contains(self.input.mouse_x, self.input.mouse_y) && self.in_clips(self.input.mouse_x, self.input.mouse_y)
    }

    pub fn scroll_end(&mut self, id: Id, viewport: Rect, content_h: f32, theme: &Theme) {
        self.pop_clip();
        if content_h > viewport.h + 0.5 {
            let max = (content_h - viewport.h).max(1.0);
            let offset = *self.state.scroll.get(&id).unwrap_or(&0.0);
            let thumb_h = (viewport.h * viewport.h / content_h).max(28.0);
            let track_h = viewport.h - thumb_h;
            let y = viewport.y + (offset / max) * track_h;
            let bar = Rect::new(viewport.right() - 6.0, y, 4.0, thumb_h);
            let hovered = self.hovering(viewport);
            let alpha = if hovered { 87 } else { 51 };
            self.round(bar, 2.0, Color::rgba(255, 255, 255, alpha));
        }
    }

    pub fn scroll_offset(&self, id: Id) -> f32 {
        *self.state.scroll.get(&id).unwrap_or(&0.0)
    }

    pub fn scroll_set(&mut self, id: Id, offset: f32) {
        self.state.scroll.insert(id, offset);
    }

    pub fn text_input(
        &mut self,
        id: Id,
        rect: Rect,
        text: &mut String,
        placeholder: &str,
        style: &TextInputStyle,
        multiline: bool,
    ) -> TextInputResponse {
        let resp = self.interact(rect, id);
        let mut out = TextInputResponse { clicked: resp.clicked, ..Default::default() };
        if resp.clicked {
            self.state.focused = Some(id);
            // Cursor placement from click x.
            let inner_x = rect.x + style.padding_x;
            let click_x = self.input.mouse_x - inner_x;
            let mut best = 0usize;
            let mut best_dist = f32::INFINITY;
            let boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
            for idx in boundaries {
                let w = self.measure(&text[..idx], style.font_size, style.weight, None, false).0;
                let d = (w - click_x).abs();
                if d < best_dist {
                    best_dist = d;
                    best = idx;
                }
            }
            let st = self.state.text.entry(id).or_default();
            st.cursor = best;
            st.anchor = best;
            out.focused = true;
        }
        let focused = self.state.focused == Some(id);
        out.focused = focused;
        if focused {
            let mut changed = false;
            let keys = self.input.key_pressed.clone();
            let ctrl = self.input.ctrl();
            let mut st = self.state.text.get(&id).cloned().unwrap_or_default();
            st.cursor = st.cursor.min(text.len());
            if !text.is_char_boundary(st.cursor) {
                st.cursor = 0;
            }
            for vk in keys {
                match vk {
                    0x08 => {
                        if st.cursor > 0 {
                            let prev = text[..st.cursor].char_indices().last().map(|(i, _)| i).unwrap_or(0);
                            text.replace_range(prev..st.cursor, "");
                            st.cursor = prev;
                            changed = true;
                        }
                    }
                    0x2E => {
                        if st.cursor < text.len() {
                            let ch = text[st.cursor..].chars().next().map(|c| c.len_utf8()).unwrap_or(0);
                            text.replace_range(st.cursor..st.cursor + ch, "");
                            changed = true;
                        }
                    }
                    0x25 => {
                        if st.cursor > 0 {
                            st.cursor = text[..st.cursor].char_indices().last().map(|(i, _)| i).unwrap_or(0);
                        }
                    }
                    0x27 => {
                        if st.cursor < text.len() {
                            let ch = text[st.cursor..].chars().next().map(|c| c.len_utf8()).unwrap_or(0);
                            st.cursor += ch;
                        }
                    }
                    0x24 => st.cursor = 0,
                    0x23 => st.cursor = text.len(),
                    0x0D => {
                        if multiline {
                            if ctrl {
                                out.submitted = true;
                            } else {
                                text.insert(st.cursor, '\n');
                                st.cursor += 1;
                                changed = true;
                            }
                        } else {
                            out.submitted = true;
                        }
                    }
                    0x1B => {
                        self.state.focused = None;
                    }
                    0x56 if ctrl => {
                        if let Some(paste) = win::clipboard_get_text() {
                            let cleaned: String = if multiline {
                                paste.replace("\r\n", "\n")
                            } else {
                                paste.replace(['\r', '\n'], " ")
                            };
                            text.insert_str(st.cursor, &cleaned);
                            st.cursor += cleaned.len();
                            changed = true;
                        }
                    }
                    _ => {}
                }
            }
            let chars = self.input.chars.clone();
            for ch in chars {
                if ch == '\u{7f}' || (ch as u32) < 0x20 && ch != '\n' {
                    continue;
                }
                if !multiline && ch == '\n' {
                    continue;
                }
                text.insert(st.cursor, ch);
                st.cursor += ch.len_utf8();
                changed = true;
            }
            st.anchor = st.cursor;
            st.cursor = st.cursor.min(text.len());
            self.state.text.insert(id, st.clone());
            out.changed = changed;
        }

        // ---- Draw ----
        if style.draw_bg {
            self.round(rect, style.radius, style.bg);
            let border = if focused { style.border_focus } else { style.border };
            self.stroke(rect, style.radius, border, 1.0);
        }
        let inner = Rect::new(rect.x + style.padding_x, rect.y, (rect.w - style.padding_x * 2.0).max(1.0), rect.h);
        self.push_clip(inner);
        let st = self.state.text.get(&id).cloned().unwrap_or_default();
        if text.is_empty() && self.input.ime_composition.is_none() {
            let opt = TextOpt::new(style.font_size, style.weight, style.placeholder_color).valign(VAlign::Center);
            self.text(Rect::new(inner.x, inner.y, inner.w, inner.h), placeholder, &opt);
        } else {
            let (full_w, _) = self.measure(text, style.font_size, style.weight, None, false);
            let mut scroll_x = if focused { st.scroll_x } else { 0.0 };
            let draw_x = inner.x - scroll_x;
            let opt = TextOpt::new(style.font_size, style.weight, style.text_color).valign(VAlign::Center);
            if multiline {
                // Simple multiline: clip + left aligned top; caller handles height.
                let opt = TextOpt::new(style.font_size, style.weight, style.text_color).wrap(true);
                self.text(Rect::new(draw_x, rect.y + 8.0, inner.w, rect.h - 12.0), text, &opt);
            } else {
                let (w, _) = self.measure(text, style.font_size, style.weight, None, false);
                self.text(Rect::new(draw_x, inner.y, w + 4.0, inner.h), text, &opt);
            }
            if focused {
                let composition = self.input.ime_composition.clone();
                if let Some(comp) = &composition {
                    let (caret_off, _) = self.measure(&text[..st.cursor.min(text.len())], style.font_size, style.weight, None, false);
                    let cx = draw_x + caret_off;
                    let comp_w = self.measure(comp, style.font_size, style.weight, None, false).0;
                    let opt_c = TextOpt::new(style.font_size, style.weight, style.text_color).valign(VAlign::Center);
                    self.text(Rect::new(cx, inner.y, comp_w + 4.0, inner.h), comp, &opt_c);
                    let cy = inner.y + inner.h * 0.5 + style.font_size * 0.55;
                    self.line(cx, cy, cx + comp_w, cy, style.text_color, 1.5);
                }
                let (caret_off, _) = self.measure(&text[..st.cursor.min(text.len())], style.font_size, style.weight, None, false);
                // Update scroll after caret calculation.
                if !multiline {
                    scroll_x = st.scroll_x;
                    let caret_in = caret_off - scroll_x;
                    let mut new_scroll = scroll_x;
                    if caret_in > inner.w - 6.0 {
                        new_scroll = caret_off - inner.w + 8.0;
                    } else if caret_in < 0.0 {
                        new_scroll = caret_off - 2.0;
                    }
                    new_scroll = new_scroll.max(0.0);
                    if (new_scroll - scroll_x).abs() > 0.01 {
                        if let Some(s) = self.state.text.get_mut(&id) {
                            s.scroll_x = new_scroll;
                        }
                        scroll_x = new_scroll;
                    }
                    let draw_x = inner.x - scroll_x;
                    let cx = draw_x + caret_off;
                    let line_h = style.font_size * 1.25;
                    let cy = inner.y + (inner.h - line_h) * 0.5;
                    self.fill(Rect::new(cx, cy, 1.5, line_h), style.text_color);
                }
            }
            let _ = full_w;
        }
        self.pop_clip();
        out
    }
}
