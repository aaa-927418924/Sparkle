use crate::gfx::Color;
use crate::paths;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

pub const WM_APP_WAKE: u32 = 0x8001;

#[derive(Clone)]
pub struct DecodedImage {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
    pub last_used: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RoundMode {
    None,
    All,
    Top,
    Circle,
}

#[derive(Clone, Debug)]
pub enum ImageSource {
    File(PathBuf),
    Remote(String),
    DataUrl(String),
}

impl ImageSource {
    pub fn cache_key(&self) -> String {
        match self {
            ImageSource::File(p) => format!("f:{}", p.to_string_lossy()),
            ImageSource::Remote(u) => format!("r:{u}"),
            ImageSource::DataUrl(u) => {
                format!("d:{}:{}", u.len(), &paths::sha256_hex(u.as_bytes())[..16])
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImageRequest {
    pub source: ImageSource,
    pub target_w: u32,
    pub target_h: u32,
    pub radius: u32,
    pub round: RoundMode,
}

impl ImageRequest {
    pub fn key(&self) -> String {
        format!(
            "img:{}:{}x{}:r{}:{:?}",
            self.source.cache_key(),
            self.target_w,
            self.target_h,
            self.radius,
            self.round
        )
    }
}

struct Loaded {
    key: String,
    result: Result<(u32, u32, Vec<u8>), String>,
}

pub struct ImageStore {
    entries: HashMap<String, DecodedImage>,
    loading: HashSet<String>,
    failed: HashSet<String>,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    wake_hwnd: isize,
    frame: u64,
}

impl ImageStore {
    pub fn new(wake_hwnd: isize) -> Self {
        let (tx, rx) = channel();
        Self {
            entries: HashMap::new(),
            loading: HashSet::new(),
            failed: HashSet::new(),
            tx,
            rx,
            wake_hwnd,
            frame: 0,
        }
    }

    pub fn next_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(msg) = self.rx.try_recv() {
            self.loading.remove(&msg.key);
            match msg.result {
                Ok((w, h, bgra)) => {
                    self.entries.insert(
                        msg.key.clone(),
                        DecodedImage { w, h, bgra, last_used: self.frame },
                    );
                    self.failed.remove(&msg.key);
                    changed = true;
                }
                Err(err) => {
                    self.failed.insert(msg.key.clone());
                    let _ = std::fs::write(logs_dir().join("image-errors.log"), format!("{}\n{}\n", msg.key, err));
                }
            }
        }
        changed
    }

    pub fn get(&self, key: &str) -> Option<&DecodedImage> {
        self.entries.get(key)
    }

    pub fn touch(&mut self, key: &str) {
        if let Some(img) = self.entries.get_mut(key) {
            img.last_used = self.frame;
        }
    }

    pub fn has_failed(&self, key: &str) -> bool {
        self.failed.contains(key)
    }

    pub fn is_loading(&self, key: &str) -> bool {
        self.loading.contains(key)
    }

    pub fn ensure_icon(&mut self, name: &str, size_px: u32, color: Color) -> String {
        let key = format!("icon:{}:{}:{:08x}", name, size_px, color.0);
        if self.entries.contains_key(&key) {
            if let Some(e) = self.entries.get_mut(&key) {
                e.last_used = self.frame;
            }
        } else if let Some((w, h, bgra)) = crate::icons::render_icon(name, size_px, color) {
            self.entries.insert(key.clone(), DecodedImage { w, h, bgra, last_used: self.frame });
        }
        key
    }

    pub fn insert_icon_rgba(&mut self, key: &str, w: u32, h: u32, bgra: Vec<u8>) {
        self.entries.insert(key.to_string(), DecodedImage { w, h, bgra, last_used: self.frame });
    }

    /// Insert a decoded premultiplied-RGBA image under the exact key an
    /// `ImageRequest` would produce so the next draw reuses it synchronously.
    pub fn insert_image(&mut self, key: String, w: u32, h: u32, rgba_premult: Vec<u8>) {
        self.loading.remove(&key);
        self.failed.remove(&key);
        self.entries.insert(key, DecodedImage { w, h, bgra: rgba_premult, last_used: self.frame });
    }

    pub fn request(&mut self, req: ImageRequest) -> String {
        let key = req.key();
        if self.entries.contains_key(&key) || self.loading.contains(&key) || self.failed.contains(&key) {
            return key;
        }
        self.loading.insert(key.clone());
        let tx = self.tx.clone();
        let wake = self.wake_hwnd;
        let key_send = key.clone();
        std::thread::spawn(move || {
            let result = load_and_process(&req);
            let _ = tx.send(Loaded { key: key_send, result });
            wake_window(wake);
        });
        key
    }

    pub fn evict_if_needed(&mut self, max_entries: usize) -> Vec<String> {
        let mut removed = Vec::new();
        if self.entries.len() <= max_entries {
            return removed;
        }
        let mut keys: Vec<(String, u64)> = self.entries.iter().map(|(k, v)| (k.clone(), v.last_used)).collect();
        keys.sort_by_key(|(_, used)| *used);
        let to_remove = self.entries.len().saturating_sub(max_entries);
        for (key, _) in keys.into_iter().take(to_remove) {
            if key.starts_with("icon:") {
                continue;
            }
            self.entries.remove(&key);
            removed.push(key);
        }
        removed
    }
}

fn logs_dir() -> PathBuf {
    let dir = paths::app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn wake_window(hwnd: isize) {
    unsafe {
        let hwnd = windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void);
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(hwnd),
            WM_APP_WAKE,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        );
    }
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for b in input.bytes() {
        let v = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn decode_data_url(url: &str) -> Option<Vec<u8>> {
    let (meta, data) = url.strip_prefix("data:")?.split_once(',')?;
    if !meta.ends_with(";base64") {
        return None;
    }
    decode_base64(data.trim())
}

fn fetch_bytes(source: &ImageSource) -> Result<Vec<u8>, String> {
    match source {
        ImageSource::File(path) => std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display())),
        ImageSource::DataUrl(url) => decode_data_url(url).ok_or_else(|| "invalid data URL".to_string()),
        ImageSource::Remote(url) => {
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(15)))
                .build()
                .new_agent();
            let mut resp = agent
                .get(url)
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/124 Safari/537.36")
                .header("Accept", "image/avif,image/webp,image/png,image/jpeg,image/*")
                .call()
                .map_err(|e| format!("fetch {url}: {e}"))?;
            let bytes = resp.body_mut().read_to_vec().map_err(|e| format!("body {url}: {e}"))?;
            Ok(bytes)
        }
    }
}

fn load_and_process(req: &ImageRequest) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = fetch_bytes(&req.source)?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("decode: {e}"))?;
    let rgba = img.to_rgba8();
    let (sw, sh) = (rgba.width().max(1), rgba.height().max(1));
    let (tw, th) = if req.target_h == 0 {
        let th = ((req.target_w.max(1) as f32) * (sh as f32) / (sw as f32)).round().max(1.0) as u32;
        (req.target_w.max(1), th.min(4096))
    } else {
        (req.target_w.max(1), req.target_h.max(1))
    };

    // Center-crop to target aspect ratio (object-fit: cover) when both dims given;
    // otherwise preserve the source aspect ratio at the requested width.
    let pixels = if req.target_h == 0 {
        let mut resized = image::imageops::resize(&rgba, tw, th, image::imageops::FilterType::Triangle).into_raw();
        if req.round == RoundMode::Circle || (req.round != RoundMode::None && req.radius > 0) {
            apply_round_mask(&mut resized, tw, th, req.radius as f32, req.round);
        }
        resized
    } else {
        let src_aspect = sw as f32 / sh as f32;
        let dst_aspect = tw as f32 / th as f32;
        let (crop_x, crop_y, crop_w, crop_h) = if src_aspect > dst_aspect {
            let cw = ((sh as f32) * dst_aspect).round().max(1.0) as u32;
            ((sw - cw) / 2, 0, cw.min(sw), sh)
        } else {
            let ch = ((sw as f32) / dst_aspect).round().max(1.0) as u32;
            (0, (sh - ch) / 2, sw, ch.min(sh))
        };
        let cropped = image::imageops::crop_imm(&rgba, crop_x, crop_y, crop_w, crop_h).to_image();
        let resized = if crop_w == tw && crop_h == th {
            cropped
        } else {
            image::imageops::resize(&cropped, tw, th, image::imageops::FilterType::Triangle)
        };
        let mut pixels = resized.into_raw();
        if req.round == RoundMode::Circle || (req.round != RoundMode::None && req.radius > 0) {
            apply_round_mask(&mut pixels, tw, th, req.radius as f32, req.round);
        }
        pixels
    };
    let mut pixels = pixels;

    // Convert RGBA straight to premultiplied RGBA for the software renderer.
    let n = (tw * th) as usize;
    let mut out = vec![0u8; n * 4];
    for i in 0..n {
        let r = pixels[i * 4] as u32;
        let g = pixels[i * 4 + 1] as u32;
        let b = pixels[i * 4 + 2] as u32;
        let a = pixels[i * 4 + 3] as u32;
        out[i * 4] = ((r * a) / 255) as u8;
        out[i * 4 + 1] = ((g * a) / 255) as u8;
        out[i * 4 + 2] = ((b * a) / 255) as u8;
        out[i * 4 + 3] = a as u8;
    }
    Ok((tw, th, out))
}

fn apply_round_mask(pixels: &mut [u8], w: u32, h: u32, radius: f32, mode: RoundMode) {
    let wf = w as f32;
    let hf = h as f32;
    let r = radius.min(wf * 0.5).min(hf * 0.5);
    for y in 0..h {
        for x in 0..w {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let coverage = if mode == RoundMode::Circle {
                let cx = wf * 0.5;
                let cy = hf * 0.5;
                let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                (wf.min(hf) * 0.5 - dist + 0.5).clamp(0.0, 1.0)
            } else {
                let mut cov = 1.0f32;
                let test_corner = |cx: f32, cy: f32, active: bool| -> f32 {
                    if !active {
                        return 1.0;
                    }
                    let dx = (px - cx).abs();
                    let dy = (py - cy).abs();
                    if dx <= 0.0 || dy <= 0.0 {
                        return 1.0;
                    }
                    let dist = (dx * dx + dy * dy).sqrt();
                    (r - dist + 0.5).clamp(0.0, 1.0)
                };
                // The corner centers are inset by r; compare only inside corner squares.
                let top = py < r;
                let bottom = py > hf - r;
                let left = px < r;
                let right = px > wf - r;
                if top && left {
                    cov *= test_corner(r, r, true);
                } else if top && right {
                    cov *= test_corner(wf - r, r, true);
                } else if bottom && left && mode == RoundMode::All {
                    cov *= test_corner(r, hf - r, true);
                } else if bottom && right && mode == RoundMode::All {
                    cov *= test_corner(wf - r, hf - r, true);
                }
                cov
            };
            if coverage < 0.999 {
                let idx = ((y * w + x) * 4 + 3) as usize;
                pixels[idx] = ((pixels[idx] as f32) * coverage).round() as u8;
            }
        }
    }
}

/// Resolve a clip thumbnailUrl (as stored in the DB) to a loadable source.
pub fn thumbnail_source(url: &str) -> Option<ImageSource> {
    let trimmed = url.trim();
    if let Some(rest) = trimmed.strip_prefix("data:") {
        if rest.starts_with("image/") && rest.contains(";base64,") {
            return Some(ImageSource::DataUrl(trimmed.to_string()));
        }
        return None;
    }
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("/uploads/") {
        return Some(ImageSource::File(paths::uploads_dir().join(rest)));
    }
    let local_prefixes = [
        "http://127.0.0.1:8000/uploads/",
        "http://localhost:8000/uploads/",
        "http://127.0.0.1:",
        "http://localhost:",
    ];
    for p in local_prefixes {
        if let Some(rest) = trimmed.strip_prefix(p) {
            if let Some(idx) = rest.find("/uploads/") {
                return Some(ImageSource::File(paths::uploads_dir().join(&rest[idx + "/uploads/".len()..])));
            }
            if p.ends_with("/uploads/") {
                return Some(ImageSource::File(paths::uploads_dir().join(rest)));
            }
        }
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Some(ImageSource::Remote(trimmed.to_string()));
    }
    let path = Path::new(trimmed);
    if path.exists() {
        return Some(ImageSource::File(path.to_path_buf()));
    }
    None
}
