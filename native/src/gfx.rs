use std::collections::HashMap;
use std::time::Instant;

use cosmic_text::{Attrs, Buffer, Color as CtColor, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use tiny_skia::{FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapMut, Rect as SkRect, Stroke, Transform};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.w && y <= self.y + self.h
    }
    pub fn inset(&self, dx: f32, dy: f32) -> Self {
        Self { x: self.x + dx, y: self.y + dy, w: (self.w - dx * 2.0).max(0.0), h: (self.h - dy * 2.0).max(0.0) }
    }
    pub fn shrink(&self, d: f32) -> Self {
        self.inset(d, d)
    }
    pub fn offset(&self, dx: f32, dy: f32) -> Self {
        Self { x: self.x + dx, y: self.y + dy, w: self.w, h: self.h }
    }
    pub fn with_height(&self, h: f32) -> Self {
        Self { h, ..*self }
    }
    pub fn intersect(&self, other: &Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 <= x0 || y1 <= y0 {
            None
        } else {
            Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

impl Color {
    pub const fn rgb(hex: u32) -> Self {
        Color(0xFF00_0000 | (hex & 0x00FF_FFFF))
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }
    pub fn with_alpha(self, alpha: u8) -> Self {
        Color((self.0 & 0x00FF_FFFF) | ((alpha as u32) << 24))
    }
    pub fn alpha_mul(self, factor: f32) -> Self {
        let a = ((self.0 >> 24) & 0xFF) as f32;
        let a = (a * factor.clamp(0.0, 1.0)).round() as u32;
        Color((self.0 & 0x00FF_FFFF) | (a << 24))
    }
    pub fn r(self) -> u8 {
        ((self.0 >> 16) & 0xFF) as u8
    }
    pub fn g(self) -> u8 {
        ((self.0 >> 8) & 0xFF) as u8
    }
    pub fn b(self) -> u8 {
        (self.0 & 0xFF) as u8
    }
    pub fn a(self) -> u8 {
        ((self.0 >> 24) & 0xFF) as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Debug)]
pub struct TextOpt {
    pub size: f32,
    pub weight: u32,
    pub color: Color,
    pub align: HAlign,
    pub valign: VAlign,
    pub wrap: bool,
    pub line_height: Option<f32>,
    pub ellipsis: bool,
    pub max_lines: u32,
    pub mono: bool,
}

impl TextOpt {
    pub fn new(size: f32, weight: u32, color: Color) -> Self {
        Self {
            size,
            weight,
            color,
            align: HAlign::Left,
            valign: VAlign::Top,
            wrap: false,
            line_height: None,
            ellipsis: false,
            max_lines: 0,
            mono: false,
        }
    }
    pub fn align(mut self, a: HAlign) -> Self {
        self.align = a;
        self
    }
    pub fn valign(mut self, v: VAlign) -> Self {
        self.valign = v;
        self
    }
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }
    pub fn line_height(mut self, lh: f32) -> Self {
        self.line_height = Some(lh);
        self
    }
    pub fn ellipsis(mut self, ellipsis: bool) -> Self {
        self.ellipsis = ellipsis;
        self
    }
    pub fn max_lines(mut self, lines: u32) -> Self {
        self.max_lines = lines;
        self
    }
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct TextKey {
    text: String,
    size_tenths: u32,
    weight: u32,
    wrap: bool,
    line_height_tenths: u32,
    max_w_tenths: u32,
    ellipsis: bool,
    max_lines: u32,
    scale_tenths: u32,
    mono: bool,
}

struct CachedBuffer {
    buffer: Buffer,
    width: f32,
    height: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ClipPx {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClipMode {
    NoMask,
    Mask,
    Skip,
}

pub struct Renderer {
    pixmap: Option<Pixmap>,
    hdc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    pixels: *mut u32,
    px_w: i32,
    px_h: i32,
    dpi: f32,
    surface_dpi: f32,
    clip_stack: Vec<Rect>,
    mask_cache: Option<(ClipPx, Mask)>,
    font_system: FontSystem,
    swash: SwashCache,
    layouts: HashMap<TextKey, CachedBuffer>,
    pub scalar_cache: HashMap<String, f32>,
    pub surface_ms: f64,
    pub begin_draw_ms: f64,
    pub end_draw_ms: f64,
}

pub fn load_font_system() -> FontSystem {
    let mut db = fontdb::Database::new();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let fonts_dir = std::path::Path::new(&windir).join("Fonts");
    let mut loaded = 0usize;
    // Memory-mapped loading: metadata parses in ~1 ms total for the whole set,
    // and glyph tables are paged in lazily only for the characters actually
    // drawn (keeps idle RSS low while covering Japanese, symbols, emoji, math,
    // Simplified Chinese and Korean text).
    let families = [
        "segoeui.ttf",
        "seguisb.ttf",
        "YuGothR.ttc",
        "YuGothB.ttc",
        "YuGothM.ttc",
        "consola.ttf",
        "consolab.ttf",
        "seguisym.ttf",
        "seguiemj.ttf",
        "cambria.ttc",
        "msyh.ttc",
        "malgun.ttf",
    ];
    for name in families {
        if db.load_font_file(fonts_dir.join(name)).is_ok() {
            loaded += 1;
        }
    }
    if loaded < 2 {
        db.load_system_fonts();
    }
    db.set_sans_serif_family("Segoe UI");
    FontSystem::new_with_locale_and_db_and_fallback("ja".to_string(), db, SparkleFallback)
}

/// Match WebView2/Chromium on Japanese Windows: Segoe UI for Latin, and
/// "Yu Gothic UI" for Japanese script fallback (not the wider "Yu Gothic").
struct SparkleFallback;

impl cosmic_text::Fallback for SparkleFallback {
    fn common_fallback(&self) -> &'static [&'static str] {
        &[
            "Segoe UI",
            "Yu Gothic UI",
            "Segoe UI Symbol",
            "Segoe UI Emoji",
            "Segoe UI Historic",
            "Cambria Math",
            "Microsoft YaHei",
            "Malgun Gothic",
        ]
    }
    fn forbidden_fallback(&self) -> &'static [&'static str] {
        &[]
    }
    fn script_fallback(&self, script: unicode_script::Script, _locale: &str) -> &'static [&'static str] {
        use unicode_script::Script;
        match script {
            Script::Han | Script::Hiragana | Script::Katakana => &["Yu Gothic UI", "Yu Gothic", "Microsoft YaHei"],
            Script::Hangul => &["Malgun Gothic", "Yu Gothic UI"],
            _ => &["Yu Gothic UI", "Segoe UI Symbol", "Segoe UI Emoji"],
        }
    }
}

impl Renderer {
    pub fn new() -> Self {
        Self::new_with_font(load_font_system())
    }

    pub fn new_with_font(font_system: FontSystem) -> Self {
        Self {
            pixmap: None,
            hdc: HDC(std::ptr::null_mut()),
            bitmap: HBITMAP(std::ptr::null_mut()),
            old: HGDIOBJ(std::ptr::null_mut()),
            pixels: std::ptr::null_mut(),
            px_w: 0,
            px_h: 0,
            dpi: 96.0,
            surface_dpi: 0.0,
            clip_stack: Vec::new(),
            mask_cache: None,
            font_system,
            swash: SwashCache::new(),
            layouts: HashMap::new(),
            scalar_cache: HashMap::new(),
            surface_ms: 0.0,
            begin_draw_ms: 0.0,
            end_draw_ms: 0.0,
        }
    }

    pub fn set_viewport(&mut self, px_w: i32, px_h: i32, dpi: f32) {
        self.px_w = px_w.max(1);
        self.px_h = px_h.max(1);
        self.dpi = if dpi <= 0.0 { 96.0 } else { dpi };
    }

    fn scale(&self) -> f32 {
        (self.dpi / 96.0).max(0.5)
    }

    fn free_surface(&mut self) {
        unsafe {
            self.pixmap = None;
            self.mask_cache = None;
            if !self.hdc.is_invalid() {
                if !self.old.is_invalid() {
                    SelectObject(self.hdc, self.old);
                }
                if !self.bitmap.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
                }
                let _ = DeleteDC(self.hdc);
            }
            self.hdc = HDC(std::ptr::null_mut());
            self.bitmap = HBITMAP(std::ptr::null_mut());
            self.old = HGDIOBJ(std::ptr::null_mut());
            self.pixels = std::ptr::null_mut();
        }
    }

    fn ensure_surface(&mut self) -> bool {
        if self.px_w <= 0 || self.px_h <= 0 {
            return false;
        }
        let size_matches = self
            .pixmap
            .as_ref()
            .map(|p| p.width() == self.px_w as u32 && p.height() == self.px_h as u32)
            .unwrap_or(false);
        if size_matches && (self.surface_dpi - self.dpi).abs() < 0.01 {
            return true;
        }
        let t = Instant::now();
        unsafe {
            if self.pixmap.is_some() {
                self.free_surface();
            }
            let memdc = CreateCompatibleDC(None);
            if memdc.is_invalid() {
                return false;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: self.px_w,
                    biHeight: -self.px_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(Some(memdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) => b,
                Err(_) => {
                    let _ = DeleteDC(memdc);
                    return false;
                }
            };
            let old = SelectObject(memdc, HGDIOBJ(bitmap.0));
            self.hdc = memdc;
            self.bitmap = bitmap;
            self.old = old;
            self.pixels = bits as *mut u32;
            self.pixmap = Pixmap::new(self.px_w as u32, self.px_h as u32);
            self.mask_cache = None;
            self.surface_dpi = self.dpi;
            if self.pixmap.is_none() {
                return false;
            }
        }
        self.surface_ms = t.elapsed().as_secs_f64() * 1000.0;
        true
    }

    pub fn begin_frame(&mut self, _hwnd: HWND, clear: Color) {
        if !self.ensure_surface() {
            return;
        }
        let t = Instant::now();
        if let Some(pm) = self.pixmap.as_mut() {
            // Canvas is always cleared opaque; translucent theme surfaces/wallpaper
            // are composited on top.
            pm.fill(tiny_skia::Color::from_rgba8(clear.r(), clear.g(), clear.b(), 255));
        }
        self.clip_stack.clear();
        self.begin_draw_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    pub fn end_frame(&mut self, window_dc: HDC) {
        let t = Instant::now();
        if let Some(pm) = &self.pixmap {
            let src = pm.data();
            let n = (self.px_w * self.px_h) as usize;
            unsafe {
                let dst = std::slice::from_raw_parts_mut(self.pixels, n);
                let src32 = std::slice::from_raw_parts(src.as_ptr() as *const u32, n);
                for i in 0..n {
                    let s = src32[i];
                    dst[i] = ((s & 0xFF) << 16)
                        | (s & 0xFF00)
                        | ((s >> 16) & 0xFF)
                        | 0xFF00_0000;
                }
                let _ = BitBlt(window_dc, 0, 0, self.px_w, self.px_h, Some(self.hdc), 0, 0, SRCCOPY);
            }
        }
        self.end_draw_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    /// Debug helper: write the current back buffer to a PNG file.
    pub fn save_png(&self, path: &std::path::Path) -> bool {
        let Some(pm) = &self.pixmap else { return false };
        let src = pm.data();
        let w = self.px_w as u32;
        let h = self.px_h as u32;
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        for i in 0..(w as usize * h as usize) {
            let r = src[i * 4] as u32;
            let g = src[i * 4 + 1] as u32;
            let b = src[i * 4 + 2] as u32;
            let a = src[i * 4 + 3] as u32;
            let (ur, ug, ub) = if a == 0 || a == 255 {
                (r, g, b)
            } else {
                ((r * 255 / a).min(255), (g * 255 / a).min(255), (b * 255 / a).min(255))
            };
            rgba[i * 4] = ur as u8;
            rgba[i * 4 + 1] = ug as u8;
            rgba[i * 4 + 2] = ub as u8;
            let bg = 0x1e1e2eu32;
            let br = (bg >> 16) & 0xFF;
            let bgc = (bg >> 8) & 0xFF;
            let bb = bg & 0xFF;
            rgba[i * 4] = ((ur * a + br * (255 - a)) / 255) as u8;
            rgba[i * 4 + 1] = ((ug * a + bgc * (255 - a)) / 255) as u8;
            rgba[i * 4 + 2] = ((ub * a + bb * (255 - a)) / 255) as u8;
            rgba[i * 4 + 3] = 255;
        }
        let Some(img) = image::RgbaImage::from_raw(w, h, rgba) else { return false };
        img.save(path).is_ok()
    }

    // ---------------- Clipping ----------------
    pub fn push_clip(&mut self, rect: Rect) {
        self.clip_stack.push(rect);
    }

    pub fn pop_clip(&mut self) {
        self.clip_stack.pop();
    }

    fn clip_logical(&self) -> Option<Rect> {
        let mut it = self.clip_stack.iter();
        let first = it.next().copied()?;
        let mut acc = first;
        for r in it {
            acc = acc.intersect(r)?;
        }
        Some(acc)
    }

    fn clip_px(&self) -> Option<ClipPx> {
        let s = self.scale();
        let r = self.clip_logical()?;
        let x0 = (r.x * s).floor() as i32;
        let y0 = (r.y * s).floor() as i32;
        let x1 = (r.right() * s).ceil() as i32;
        let y1 = (r.bottom() * s).ceil() as i32;
        Some(ClipPx { x0: x0.clamp(0, self.px_w), y0: y0.clamp(0, self.px_h), x1: x1.clamp(0, self.px_w), y1: y1.clamp(0, self.px_h) })
    }

    fn bounds_px(&self, b: Rect) -> ClipPx {
        let s = self.scale();
        ClipPx {
            x0: (b.x * s).floor() as i32,
            y0: (b.y * s).floor() as i32,
            x1: (b.right() * s).ceil() as i32,
            y1: (b.bottom() * s).ceil() as i32,
        }
    }

    fn clip_mode(&mut self, bounds_logical: Rect) -> ClipMode {
        let bounds = self.bounds_px(bounds_logical);
        if bounds.x1 <= 0 || bounds.y1 <= 0 || bounds.x0 >= self.px_w || bounds.y0 >= self.px_h {
            return ClipMode::Skip;
        }
        let Some(clip) = self.clip_px() else { return ClipMode::NoMask };
        if clip.x1 <= clip.x0 || clip.y1 <= clip.y0 {
            return ClipMode::Skip;
        }
        if bounds.x0 >= clip.x0 && bounds.y0 >= clip.y0 && bounds.x1 <= clip.x1 && bounds.y1 <= clip.y1 {
            return ClipMode::NoMask;
        }
        if bounds.x1 <= clip.x0 || bounds.y1 <= clip.y0 || bounds.x0 >= clip.x1 || bounds.y0 >= clip.y1 {
            return ClipMode::Skip;
        }
        self.ensure_mask(clip);
        ClipMode::Mask
    }

    fn ensure_mask(&mut self, clip: ClipPx) {
        if let Some((key, _)) = &self.mask_cache {
            if *key == clip {
                return;
            }
        }
        let Some(mut mask) = Mask::new(self.px_w as u32, self.px_h as u32) else { return };
        {
            let data = mask.data_mut();
            let w = self.px_w as usize;
            let x0 = clip.x0.max(0) as usize;
            let x1 = clip.x1.max(0) as usize;
            let y0 = clip.y0.max(0) as usize;
            let y1 = clip.y1.max(0) as usize;
            for y in y0..y1 {
                let row = y * w;
                for x in x0..x1 {
                    data[row + x] = 255;
                }
            }
        }
        self.mask_cache = Some((clip, mask));
    }

    // ---------------- Shapes ----------------
    fn rgba_premult(&self, color: Color) -> u32 {
        let a = color.a() as u32;
        let r = (color.r() as u32 * a / 255) & 0xFF;
        let g = (color.g() as u32 * a / 255) & 0xFF;
        let b = (color.b() as u32 * a / 255) & 0xFF;
        r | (g << 8) | (b << 16) | (a << 24)
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color.a() == 0 {
            return;
        }
        let s = self.scale();
        let x0 = (rect.x * s).round() as i32;
        let y0 = (rect.y * s).round() as i32;
        let x1 = ((rect.x + rect.w) * s).round() as i32;
        let y1 = ((rect.y + rect.h) * s).round() as i32;
        let mut x0 = x0.clamp(0, self.px_w);
        let mut y0 = y0.clamp(0, self.px_h);
        let mut x1 = x1.clamp(0, self.px_w);
        let mut y1 = y1.clamp(0, self.px_h);
        if let Some(clip) = self.clip_px() {
            x0 = x0.max(clip.x0);
            y0 = y0.max(clip.y0);
            x1 = x1.min(clip.x1);
            y1 = y1.min(clip.y1);
        }
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let Some(pm) = self.pixmap.as_mut() else { return };
        let pixels = pm.data_mut();
        let w = self.px_w as usize;
        let pw = self.px_w as usize;
        let ph = self.px_h as usize;
        let dst32 = unsafe { std::slice::from_raw_parts_mut(pixels.as_mut_ptr() as *mut u32, pw * ph) };
        if color.a() == 255 {
            let val = self.rgba_premult(color);
            for y in y0 as usize..y1 as usize {
                let row = y * w;
                dst32[row + x0 as usize..row + x1 as usize].fill(val);
            }
        } else {
            let sa = color.a() as u32;
            let inv = 255 - sa;
            let sr = color.r() as u32 * sa / 255;
            let sg = color.g() as u32 * sa / 255;
            let sb = color.b() as u32 * sa / 255;
            for y in y0 as usize..y1 as usize {
                for x in x0 as usize..x1 as usize {
                    let idx = y * w + x;
                    let px = dst32[idx];
                    let dr = px & 0xFF;
                    let dg = (px >> 8) & 0xFF;
                    let db = (px >> 16) & 0xFF;
                    let da = (px >> 24) & 0xFF;
                    let r = (sr + dr * inv / 255).min(255);
                    let g = (sg + dg * inv / 255).min(255);
                    let b = (sb + db * inv / 255).min(255);
                    let a = (sa + da * inv / 255).min(255);
                    dst32[idx] = r | (g << 8) | (b << 16) | (a << 24);
                }
            }
        }
    }

    fn paint_for(color: Color) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color_rgba8(color.r(), color.g(), color.b(), color.a());
        paint.anti_alias = true;
        paint
    }

    pub fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color.a() == 0 {
            return;
        }
        if radius <= 0.01 {
            self.fill_rect(rect, color);
            return;
        }
        let pad = 1.0;
        let bounds = Rect::new(rect.x - pad, rect.y - pad, rect.w + pad * 2.0, rect.h + pad * 2.0);
        let mode = self.clip_mode(bounds);
        if mode == ClipMode::Skip {
            return;
        }
        let Some(path) = rounded_rect_path(rect, radius) else { return };
        let paint = Self::paint_for(color);
        let transform = Transform::from_scale(self.scale(), self.scale());
        let mask = if mode == ClipMode::Mask { self.mask_cache.as_ref().map(|(_, m)| m) } else { None };
        if let Some(pm) = self.pixmap.as_mut() {
            pm.fill_path(&path, &paint, FillRule::Winding, transform, mask);
        }
    }

    /// Fill a rectangle with independent corner radii `[top_left, top_right,
    /// bottom_right, bottom_left]`. Zero disables rounding for that corner.
    pub fn fill_round_rect_corners(&mut self, rect: Rect, radii: [f32; 4], color: Color) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color.a() == 0 {
            return;
        }
        if radii.iter().all(|r| *r <= 0.01) {
            self.fill_rect(rect, color);
            return;
        }
        let pad = 1.0;
        let bounds = Rect::new(rect.x - pad, rect.y - pad, rect.w + pad * 2.0, rect.h + pad * 2.0);
        let mode = self.clip_mode(bounds);
        if mode == ClipMode::Skip {
            return;
        }
        let Some(path) = rounded_rect_path_corners(rect, radii) else { return };
        let paint = Self::paint_for(color);
        let transform = Transform::from_scale(self.scale(), self.scale());
        let mask = if mode == ClipMode::Mask { self.mask_cache.as_ref().map(|(_, m)| m) } else { None };
        if let Some(pm) = self.pixmap.as_mut() {
            pm.fill_path(&path, &paint, FillRule::Winding, transform, mask);
        }
    }

    pub fn stroke_rect(&mut self, rect: Rect, radius: f32, color: Color, width: f32) {
        if rect.w <= 0.0 || rect.h <= 0.0 || width <= 0.0 || color.a() == 0 {
            return;
        }
        let half = width * 0.5;
        let r = Rect::new(rect.x + half, rect.y + half, (rect.w - width).max(0.0), (rect.h - width).max(0.0));
        let pad = half + 1.0;
        let bounds = Rect::new(rect.x - pad, rect.y - pad, rect.w + pad * 2.0, rect.h + pad * 2.0);
        let mode = self.clip_mode(bounds);
        if mode == ClipMode::Skip {
            return;
        }
        let path = if radius <= 0.01 {
            match SkRect::from_xywh(r.x, r.y, r.w.max(0.01), r.h.max(0.01)) {
                Some(sr) => PathBuilder::from_rect(sr),
                None => return,
            }
        } else {
            match rounded_rect_path(r, (radius - half).max(0.0)) {
                Some(p) => p,
                None => return,
            }
        };
        let paint = Self::paint_for(color);
        let stroke = Stroke { width, line_join: LineJoin::Miter, ..Default::default() };
        let transform = Transform::from_scale(self.scale(), self.scale());
        let mask = if mode == ClipMode::Mask { self.mask_cache.as_ref().map(|(_, m)| m) } else { None };
        if let Some(pm) = self.pixmap.as_mut() {
            pm.stroke_path(&path, &paint, &stroke, transform, mask);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: Color) {
        if r <= 0.0 || color.a() == 0 {
            return;
        }
        let bounds = Rect::new(cx - r - 1.0, cy - r - 1.0, r * 2.0 + 2.0, r * 2.0 + 2.0);
        let mode = self.clip_mode(bounds);
        if mode == ClipMode::Skip {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.push_circle(cx, cy, r);
        let Some(path) = pb.finish() else { return };
        let paint = Self::paint_for(color);
        let transform = Transform::from_scale(self.scale(), self.scale());
        let mask = if mode == ClipMode::Mask { self.mask_cache.as_ref().map(|(_, m)| m) } else { None };
        if let Some(pm) = self.pixmap.as_mut() {
            pm.fill_path(&path, &paint, FillRule::Winding, transform, mask);
        }
    }

    pub fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: Color, width: f32) {
        if color.a() == 0 {
            return;
        }
        // Fast path for axis-aligned lines (common for borders/underlines/carets).
        if (x1 - x2).abs() < 0.01 && width > 0.0 {
            self.fill_rect(Rect::new(x1 - width * 0.5, y1.min(y2), width, (y2 - y1).abs()), color);
            return;
        }
        if (y1 - y2).abs() < 0.01 && width > 0.0 {
            self.fill_rect(Rect::new(x1.min(x2), y1 - width * 0.5, (x2 - x1).abs(), width), color);
            return;
        }
        let bounds = Rect::new(x1.min(x2) - width, y1.min(y2) - width, (x1 - x2).abs() + width * 2.0, (y1 - y2).abs() + width * 2.0);
        let mode = self.clip_mode(bounds);
        if mode == ClipMode::Skip {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(x1, y1);
        pb.line_to(x2, y2);
        let Some(path) = pb.finish() else { return };
        let paint = Self::paint_for(color);
        let stroke = Stroke { width, line_cap: LineCap::Butt, line_join: LineJoin::Miter, ..Default::default() };
        let transform = Transform::from_scale(self.scale(), self.scale());
        let mask = if mode == ClipMode::Mask { self.mask_cache.as_ref().map(|(_, m)| m) } else { None };
        if let Some(pm) = self.pixmap.as_mut() {
            pm.stroke_path(&path, &paint, &stroke, transform, mask);
        }
    }

    // ---------------- Text ----------------
    fn text_key(&self, text: &str, opt: &TextOpt, max_w: f32) -> TextKey {
        let wrap_or_trim = opt.wrap || opt.ellipsis || opt.max_lines > 0;
        TextKey {
            text: text.to_string(),
            size_tenths: (opt.size * 10.0).round() as u32,
            weight: opt.weight,
            wrap: opt.wrap,
            line_height_tenths: opt.line_height.map(|h| (h * 10.0).round() as u32).unwrap_or(0),
            max_w_tenths: if wrap_or_trim { (max_w.max(1.0) * 10.0).round() as u32 } else { 0 },
            ellipsis: opt.ellipsis,
            max_lines: opt.max_lines,
            scale_tenths: (self.scale() * 1000.0).round() as u32,
            mono: opt.mono,
        }
    }

    fn ensure_layout(&mut self, key: &TextKey, text: &str, opt: &TextOpt, max_w: f32) -> Option<(f32, f32)> {
        if let Some(e) = self.layouts.get(key) {
            return Some((e.width, e.height));
        }
        let s = self.scale();
        let font_px = opt.size.max(1.0) * s;
        let line_h = opt.line_height.unwrap_or(opt.size * 1.34).max(opt.size) * s;
        let mut buffer = Buffer::new_empty(Metrics::new(font_px, line_h));
        let wrap_on = opt.wrap;
        buffer.set_wrap(if wrap_on { Wrap::WordOrGlyph } else { Wrap::None });
        let constrained = wrap_on || opt.ellipsis || opt.max_lines > 0;
        if constrained {
            buffer.set_size(Some(max_w.max(1.0) * s), None);
        } else {
            buffer.set_size(None, None);
        }
        if opt.ellipsis && !wrap_on {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        } else if opt.max_lines > 0 {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(opt.max_lines as usize)));
        }
        let attrs = Attrs::new()
            .family(Family::Name(if opt.mono { "Consolas" } else { "Segoe UI" }))
            .weight(Weight(opt.weight as u16));
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);
        let mut width = 0.0f32;
        let mut height = 0.0f32;
        let mut line_count = 0usize;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            height = height.max(run.line_top + run.line_height);
            line_count += 1;
        }
        if line_count == 0 {
            height = opt.line_height.unwrap_or(opt.size * 1.34);
        }
        let w = width / s;
        let h = height / s;
        if self.layouts.len() >= 1800 {
            self.layouts.clear();
        }
        self.layouts.insert(key.clone(), CachedBuffer { buffer, width: w, height: h });
        Some((w, h))
    }

    pub fn text(&mut self, rect: Rect, text: &str, opt: &TextOpt) {
        if text.is_empty() || rect.w <= 0.0 {
            return;
        }
        let wrap = opt.wrap;
        let constrained = wrap || opt.ellipsis || opt.max_lines > 0;
        let max_w = if constrained { rect.w } else { 0.0 };
        let key = self.text_key(text, opt, max_w);
        let Some((w, h)) = self.ensure_layout(&key, text, opt, max_w) else { return };
        let ox = if constrained {
            rect.x
        } else {
            match opt.align {
                HAlign::Left => rect.x,
                HAlign::Center => rect.x + (rect.w - w) * 0.5,
                HAlign::Right => rect.right() - w,
            }
        };
        let oy = if wrap {
            rect.y
        } else {
            match opt.valign {
                VAlign::Top => rect.y,
                VAlign::Center => rect.y + (rect.h - h) * 0.5,
                VAlign::Bottom => rect.bottom() - h,
            }
        };
        let Some(mut entry) = self.layouts.remove(&key) else { return };
        let s = self.scale();
        let base_x = (ox * s).round() as i32;
        let base_y = (oy * s).round() as i32;
        let clip = self.clip_px();
        let pw = self.px_w;
        let ph = self.px_h;
        let color = opt.color;
        let ct_color = CtColor::rgba(color.r(), color.g(), color.b(), color.a());
        if let Some(pm) = self.pixmap.as_mut() {
            let pixels = pm.data_mut();
            entry.buffer.draw(&mut self.font_system, &mut self.swash, ct_color, |gx, gy, gw, gh, gcol| {
                blit_glyph(pixels, pw, ph, clip, base_x + gx, base_y + gy, gw, gh, gcol);
            });
        }
        self.layouts.insert(key, entry);
    }

    pub fn text_simple(&mut self, x: f32, y: f32, text: &str, size: f32, weight: u32, color: Color) {
        self.text(Rect::new(x, y, 2000.0, size * 2.0), text, &TextOpt::new(size, weight, color));
    }

    pub fn measure_opt(&mut self, text: &str, opt: &TextOpt, max_w: f32) -> (f32, f32) {
        let constrained = opt.wrap || opt.ellipsis || opt.max_lines > 0;
        let mw = if constrained { max_w } else { 0.0 };
        let key = self.text_key(text, opt, mw);
        self.ensure_layout(&key, text, opt, mw).unwrap_or((0.0, 0.0))
    }

    pub fn measure_text(&mut self, text: &str, size: f32, weight: u32, max_w: Option<f32>, wrap: bool) -> (f32, f32) {
        let opt = TextOpt::new(size, weight, Color::rgb(0xFFFFFF)).wrap(wrap);
        self.measure_opt(text, &opt, max_w.unwrap_or(100000.0))
    }

    // ---------------- Images ----------------
    /// Draw premultiplied RGBA image bytes (1:1 physical pixels, nearest sampling if rounded).
    pub fn draw_image(&mut self, _key: &str, rgba_premult: &[u8], iw: u32, ih: u32, dest: Rect, opacity: f32) {
        if dest.w <= 0.0 || dest.h <= 0.0 || iw == 0 || ih == 0 || opacity <= 0.001 {
            return;
        }
        let s = self.scale();
        let dx0 = (dest.x * s).round() as i32;
        let dy0 = (dest.y * s).round() as i32;
        let dw = (dest.w * s).round().max(1.0) as i32;
        let dh = (dest.h * s).round().max(1.0) as i32;
        let dx1 = dx0 + dw;
        let dy1 = dy0 + dh;
        let clip = self.clip_px();
        let Some(pm) = self.pixmap.as_mut() else { return };
        let pixels = pm.data_mut();
        let pw = self.px_w as usize;
        let mut cx0 = dx0.max(0);
        let mut cy0 = dy0.max(0);
        let mut cx1 = dx1.min(self.px_w);
        let mut cy1 = dy1.min(self.px_h);
        if let Some(clip) = clip {
            cx0 = cx0.max(clip.x0);
            cy0 = cy0.max(clip.y0);
            cx1 = cx1.min(clip.x1);
            cy1 = cy1.min(clip.y1);
        }
        if cx1 <= cx0 || cy1 <= cy0 {
            return;
        }
        let op = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        let src = rgba_premult;
        let expected = (iw as usize) * (ih as usize) * 4;
        if src.len() < expected {
            return;
        }
        for py in cy0..cy1 {
            let sy = (((py - dy0) as i64 * ih as i64) / dh as i64) as usize;
            let sy = sy.min(ih as usize - 1);
            for px in cx0..cx1 {
                let sx = (((px - dx0) as i64 * iw as i64) / dw as i64) as usize;
                let sx = sx.min(iw as usize - 1);
                let si = (sy * iw as usize + sx) * 4;
                let sa = src[si + 3] as u32;
                if sa == 0 {
                    continue;
                }
                let di = (py as usize * pw + px as usize) * 4;
                let sa_eff = sa * op / 255;
                if sa_eff == 0 {
                    continue;
                }
                let inv = 255 - sa_eff;
                let sr = src[si] as u32 * op / 255;
                let sg = src[si + 1] as u32 * op / 255;
                let sb = src[si + 2] as u32 * op / 255;
                let dr = pixels[di] as u32;
                let dg = pixels[di + 1] as u32;
                let db = pixels[di + 2] as u32;
                let da = pixels[di + 3] as u32;
                pixels[di] = (sr + dr * inv / 255).min(255) as u8;
                pixels[di + 1] = (sg + dg * inv / 255).min(255) as u8;
                pixels[di + 2] = (sb + db * inv / 255).min(255) as u8;
                pixels[di + 3] = (sa_eff + da * inv / 255).min(255) as u8;
            }
        }
    }

    pub fn has_bitmap(&self, _key: &str) -> bool {
        true
    }

    pub fn evict_image(&mut self, _key: &str) {}

    pub fn scalar(&mut self, key: &str, default: f32) -> f32 {
        *self.scalar_cache.get(key).unwrap_or(&default)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.free_surface();
    }
}

fn blit_glyph(pixels: &mut [u8], pw: i32, ph: i32, clip: Option<ClipPx>, x: i32, y: i32, gw: u32, gh: u32, color: CtColor) {
    let src = color.as_rgba();
    let sa = src[3] as u32;
    if sa == 0 {
        return;
    }
    let (cx0, cy0, cx1, cy1) = match clip {
        Some(c) => (c.x0, c.y0, c.x1, c.y1),
        None => (0, 0, pw, ph),
    };
    let sr = src[0] as u32 * sa / 255;
    let sg = src[1] as u32 * sa / 255;
    let sb = src[2] as u32 * sa / 255;
    let inv = 255 - sa;
    for row in 0..gh as i32 {
        let py = y + row;
        if py < cy0 || py >= cy1 || py < 0 || py >= ph {
            continue;
        }
        for col in 0..gw as i32 {
            let px = x + col;
            if px < cx0 || px >= cx1 || px < 0 || px >= pw {
                continue;
            }
            let di = (py as usize * pw as usize + px as usize) * 4;
            pixels[di] = (sr + pixels[di] as u32 * inv / 255).min(255) as u8;
            pixels[di + 1] = (sg + pixels[di + 1] as u32 * inv / 255).min(255) as u8;
            pixels[di + 2] = (sb + pixels[di + 2] as u32 * inv / 255).min(255) as u8;
            pixels[di + 3] = (sa + pixels[di + 3] as u32 * inv / 255).min(255) as u8;
        }
    }
}

fn rounded_rect_path_corners(rect: Rect, radii: [f32; 4]) -> Option<Path> {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return None;
    }
    let max_r = (rect.w * 0.5).min(rect.h * 0.5);
    let tl = radii[0].clamp(0.0, max_r);
    let tr = radii[1].clamp(0.0, max_r);
    let br = radii[2].clamp(0.0, max_r);
    let bl = radii[3].clamp(0.0, max_r);
    let (x0, y0, x1, y1) = (rect.x, rect.y, rect.x + rect.w, rect.y + rect.h);
    let k = 0.55228475;
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + tl, y0);
    pb.line_to(x1 - tr, y0);
    if tr > 0.01 {
        pb.cubic_to(x1 - tr + k * tr, y0, x1, y0 + tr - k * tr, x1, y0 + tr);
    }
    pb.line_to(x1, y1 - br);
    if br > 0.01 {
        pb.cubic_to(x1, y1 - br + k * br, x1 - br + k * br, y1, x1 - br, y1);
    }
    pb.line_to(x0 + bl, y1);
    if bl > 0.01 {
        pb.cubic_to(x0 + bl - k * bl, y1, x0, y1 - bl + k * bl, x0, y1 - bl);
    }
    pb.line_to(x0, y0 + tl);
    if tl > 0.01 {
        pb.cubic_to(x0, y0 + tl - k * tl, x0 + tl - k * tl, y0, x0 + tl, y0);
    }
    pb.close();
    pb.finish()
}

fn rounded_rect_path(rect: Rect, radius: f32) -> Option<Path> {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return None;
    }
    let r = radius.max(0.0).min(rect.w * 0.5).min(rect.h * 0.5);
    if r <= 0.01 {
        return SkRect::from_xywh(rect.x, rect.y, rect.w, rect.h).map(PathBuilder::from_rect);
    }
    let x = rect.x;
    let y = rect.y;
    let w = rect.w;
    let h = rect.h;
    let k = 0.55228475 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

// Keep unused imports referenced for future API compatibility.
#[allow(dead_code)]
fn _unused(_: Option<PixmapMut<'_>>) {}
