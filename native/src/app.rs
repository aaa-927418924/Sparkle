#![allow(static_mut_refs)]

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::time::Instant;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::db;
use crate::gfx::{Color, Rect};
use crate::images::{ImageStore, WM_APP_WAKE};
use crate::models::AppData;
use crate::pages;
use crate::plugins::PluginPanel;
use crate::theme::Theme;
use crate::ui::{RawEvent, Ui};
use crate::win;

pub const TITLEBAR_H: f32 = 32.0;
pub const SIDEBAR_W: f32 = 240.0;
pub const SIDEBAR_W_COLLAPSED: f32 = 76.0;
pub const MAIN_GAP: f32 = 44.0;
pub const MIN_WINDOW_W: f32 = 960.0;
pub const MIN_WINDOW_H: f32 = 640.0;
const WM_APP_TICK: u32 = 0x8002;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Notes,
    Projects,
    ProjectDetail(i64),
    Settings,
    Profile,
    NoteEditor(Option<i64>),
    Plugin(String),
}

impl Page {
    pub fn nav_key(&self) -> Option<&'static str> {
        match self {
            Page::Home => Some("home"),
            Page::Notes => Some("memo"),
            Page::Projects | Page::ProjectDetail(_) => Some("projects"),
            Page::Settings => Some("settings"),
            Page::Profile => Some("profile"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CardMetrics {
    pub title_h: f32,
    pub comment_h: f32,
    pub tags_h: f32,
    pub total_h: f32,
}

#[derive(Default)]
pub struct HomeState {
    pub search: String,
    pub active_category: Option<String>,
    pub favorites_only: bool,
    pub active_tags: Vec<String>,
    pub selected: HashSet<i64>,
    pub metrics: HashMap<(i64, u32), CardMetrics>,
    pub tag_chip_widths: HashMap<String, f32>,
    pub sort_mode: String,
    pub recent_opened: HashMap<i64, i64>,
    pub scroll: f32,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    DeleteClip(i64),
    DeleteNote(i64),
    BatchDeleteNotes(Vec<i64>),
    BatchDeleteProjects(Vec<i64>),
    DeleteTask(i64),
    DeleteProject(i64),
    DeleteCategory(i64),
    DeleteTag(i64),
    DeletePinnedKey(String),
    DeletePlugin(String),
    PluginsReload,
}

pub struct ConfirmDialog {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
}

pub struct EditClipModal {
    pub clip_id: i64,
    pub title: String,
    pub comment: String,
    pub category: String,
    pub tags: Vec<String>,
    pub tag_input: String,
    pub thumbnail_url: String,
    pub project_ids: Vec<i64>,
    pub error: Option<String>,
}

pub struct TaskModal {
    pub task_id: Option<i64>,
    pub project_id: Option<i64>,
    pub title: String,
    pub due_date: String,
    pub priority: i64,
    pub error: Option<String>,
    pub calendar_open: bool,
    pub cal_year: i32,
    pub cal_month: u32,
}

fn parse_year_month(s: &str) -> Option<(i32, u32)> {
    let mut it = s.trim().split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    if (1..=12).contains(&m) {
        Some((y, m))
    } else {
        None
    }
}

impl TaskModal {
    pub fn new(task_id: Option<i64>, project_id: Option<i64>, title: String, due_date: String, priority: i64) -> Self {
        let (cal_year, cal_month) = parse_year_month(&due_date).unwrap_or_else(crate::pages::today_year_month);
        Self {
            task_id,
            project_id,
            title,
            due_date,
            priority,
            error: None,
            calendar_open: false,
            cal_year,
            cal_month,
        }
    }
}

pub struct ClipPickerModal {
    pub project_id: i64,
    pub search: String,
    pub scroll: f32,
}

pub struct NoteRenameModal {
    pub note_id: i64,
    pub title: String,
    pub error: Option<String>,
}

pub struct ProjectModal {
    pub project_id: Option<i64>,
    pub name: String,
    pub description: String,
    pub error: Option<String>,
}

pub struct NoteEditorState {
    pub note_id: Option<i64>,
    pub title: String,
    pub body: String,
    pub clip_ids: Vec<i64>,
    pub is_done: bool,
    pub loaded: bool,
    pub dirty: bool,
    pub last_edit: Instant,
    pub saved_at: Option<Instant>,
    pub status: String,
    pub scroll: f32,
    pub scroll_x: f32,
    pub cursor: usize,
    pub sel_anchor: usize,
    pub dragging: bool,
    pub save_blocked: bool,
}

pub struct Toast {
    pub message: String,
    pub until: Instant,
}

pub struct AppState {
    pub conn: rusqlite::Connection,
    pub data: AppData,
    pub images: ImageStore,
    pub nav: Page,
    pub history: Vec<Page>,
    pub history_index: usize,
    pub sidebar_collapsed: bool,
    pub dark: bool,
    pub maximized: bool,
    pub home: HomeState,
    pub pinned: Vec<String>,
    pub confirm: Option<ConfirmDialog>,
    pub edit_clip: Option<EditClipModal>,
    pub task_modal: Option<TaskModal>,
    pub note_rename: Option<NoteRenameModal>,
    pub project_modal: Option<ProjectModal>,
    pub note_editor: NoteEditorState,
    pub notes_status: String,
    pub notes_selected: HashSet<i64>,
    pub projects_filter: String,
    pub projects_selected: HashSet<i64>,
    pub disabled_plugins: HashSet<String>,
    pub plugin_panel_cache: Option<(String, Result<PluginPanel, String>)>,
    pub clip_picker: Option<ClipPickerModal>,
    pub settings_category: String,
    pub settings_heights: HashMap<String, f32>,
    pub settings_open_select: Option<String>,
    pub settings_status: String,
    pub profile_editing_name: bool,
    pub profile_name_input: String,
    pub pick_modal: bool,
    pub pick_search: String,
    pub pick_scroll: f32,
    pub task_input: String,
    pub toast: Option<Toast>,
    pub prev_nav: Option<Page>,
    pub need_reload: bool,
    pub startup_ms: Option<f64>,
    pub focus_once: bool,
    pub frames: u64,
    /// Decoded, cropped, straight-RGBA wallpaper base cached for fast blur
    /// re-renders while the blur slider is dragged: (source key, w, h, rgba).
    pub wallpaper_base: Option<(String, u32, u32, Vec<u8>)>,
}

impl AppState {
    pub fn reload_data(&mut self) {
        if let Ok(data) = db::load_all(&self.conn) {
            self.data = data;
            self.home.metrics.clear();
        }
    }

    pub fn is_pinned(&self, kind: &str, id: i64) -> bool {
        let key = format!("{kind}:{id}");
        self.pinned.iter().any(|k| k == &key)
    }

    pub fn toggle_pin(&mut self, kind: &str, id: i64) {
        let key = format!("{kind}:{id}");
        if let Some(pos) = self.pinned.iter().position(|k| k == &key) {
            self.pinned.remove(pos);
        } else {
            self.pinned.push(key);
        }
    }

    pub fn unpin_key(&mut self, key: &str) -> bool {
        if let Some(pos) = self.pinned.iter().position(|k| k == key) {
            self.pinned.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn navigate(&mut self, page: Page) {
        if self.nav == page {
            return;
        }
        self.prev_nav = Some(self.nav.clone());
        self.history.truncate(self.history_index + 1);
        self.history.push(page.clone());
        self.history_index = self.history.len().saturating_sub(1);
        self.nav = page;
    }

    pub fn go_back(&mut self) {
        if self.history_index > 0 {
            self.history_index -= 1;
            self.prev_nav = Some(self.nav.clone());
            self.nav = self.history[self.history_index].clone();
        }
    }

    pub fn go_forward(&mut self) {
        if self.history_index + 1 < self.history.len() {
            self.history_index += 1;
            self.prev_nav = Some(self.nav.clone());
            self.nav = self.history[self.history_index].clone();
        }
    }

    pub fn can_back(&self) -> bool {
        self.history_index > 0
    }
    pub fn can_forward(&self) -> bool {
        self.history_index + 1 < self.history.len()
    }

    pub fn toast(&mut self, msg: &str) {
        self.toast = Some(Toast { message: msg.to_string(), until: Instant::now() + std::time::Duration::from_millis(2200) });
    }

    pub fn save_note_editor(&mut self) -> bool {
        if !self.note_editor.loaded || self.note_editor.save_blocked {
            return false;
        }
        let title = {
            let t = self.note_editor.title.trim();
            if t.is_empty() { "無題のメモ".to_string() } else { t.to_string() }
        };
        let body = self.note_editor.body.clone();
        let res = match self.note_editor.note_id {
            Some(id) => crate::db::update_note(&self.conn, id, Some(&title), Some(&body), None),
            None => match crate::db::create_note(&self.conn, &title, &body, None) {
                Ok(id) => {
                    self.note_editor.note_id = Some(id);
                    self.nav = Page::NoteEditor(Some(id));
                    if let Some(last) = self.history.last_mut() {
                        *last = Page::NoteEditor(Some(id));
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            },
        };
        match res {
            Ok(()) => {
                self.note_editor.title = title;
                self.note_editor.dirty = false;
                self.note_editor.saved_at = Some(Instant::now());
                self.note_editor.status = "保存済み".into();
                self.reload_data();
                true
            }
            Err(e) => {
                self.note_editor.save_blocked = true;
                self.note_editor.status = format!("保存エラー: {e}");
                false
            }
        }
    }

    pub fn save_ui_state(&self) {
        let val = serde_json::json!({
            "pinned": self.pinned,
            "sidebar_collapsed": self.sidebar_collapsed,
            "disabled_plugins": self.disabled_plugins.iter().cloned().collect::<Vec<_>>(),
        });
        let dir = crate::paths::app_data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("native-state.json");
        let _ = std::fs::write(path, serde_json::to_string_pretty(&val).unwrap_or_default());
    }

    pub fn any_modal_open(&self) -> bool {
        self.confirm.is_some()
            || self.edit_clip.is_some()
            || self.task_modal.is_some()
            || self.note_rename.is_some()
            || self.project_modal.is_some()
            || self.clip_picker.is_some()
            || self.pick_modal
    }

    pub fn setting(&self, key: &str, default: &str) -> String {
        self.data.settings.get(key).cloned().filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string())
    }

    pub fn setting_bool(&self, key: &str, default: bool) -> bool {
        match self.data.settings.get(key).map(|s| s.as_str()) {
            Some("true") | Some("1") => true,
            Some("false") | Some("0") => false,
            _ => default,
        }
    }
}

pub struct App {
    pub hwnd: HWND,
    pub ui: Ui,
    pub state: AppState,
    pub px_w: i32,
    pub px_h: i32,
    pub scale: f32,
    pub start: Instant,
    pub wrote_startup: bool,
    pub dragging_scroll: Option<(u64, f32, f32)>,
    pub timer_active: bool,
    pub quitting: bool,
    pub stage_log: Vec<(String, f64)>,
}

static mut APP_PTR: *mut App = std::ptr::null_mut();

fn scale_from_dpi(dpi: u32) -> f32 {
    (dpi as f32) / 96.0
}

unsafe fn work_area() -> RECT {
    let mut r = RECT::default();
    let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut RECT as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    if r.right <= r.left || r.bottom <= r.top {
        r = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
    }
    r
}

pub fn run_app() -> Result<(), String> {
    let start = Instant::now();
    // Single instance: focus the existing window instead of opening a duplicate.
    let single_instance = win::acquire_single_instance("SparkleNative_SingleInstance_v1");
    if single_instance.already_running {
        win::activate_existing_window("SparkleNativeWindow");
        return Ok(());
    }
    // Font/fontdb initialization runs in parallel with window creation + DB read + show.
    let font_handle = std::thread::spawn(crate::gfx::load_font_system);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let dpi = GetDpiForSystem();
        let scale = scale_from_dpi(dpi);
        let work = work_area();
        let desired_w = 1494.0 * scale;
        let desired_h = 781.0 * scale;
        let max_w = (work.right - work.left) as f32 - 48.0 * scale;
        let max_h = (work.bottom - work.top) as f32 - 48.0 * scale;
        let outer_w = desired_w.min(max_w).max(720.0).round() as i32;
        let outer_h = desired_h.min(max_h).max(560.0).round() as i32;
        let outer_x = work.left + ((work.right - work.left) - outer_w) / 2;
        let outer_y = work.top + ((work.bottom - work.top) - outer_h) / 2;

        let class_name = w!("SparkleNativeWindow");
        let title: Vec<u16> = "Sparkle".encode_utf16().chain(std::iter::once(0)).collect();
        let hinstance: HINSTANCE = GetModuleHandleW(None).map_err(|e| e.to_string())?.into();
        let app_icon = win::create_app_icon();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            hIcon: app_icon.unwrap_or_default(),
            hIconSm: app_icon.unwrap_or_default(),
            lpszClassName: class_name,
            hbrBackground: CreateSolidBrush(COLORREF(0x00312220)),
            hCursor: LoadCursorW(None, IDC_ARROW).map_err(|e| e.to_string())?,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_ACCEPTFILES,
            class_name,
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN,
            outer_x,
            outer_y,
            outer_w,
            outer_h,
            None,
            None,
            Some(hinstance),
            None,
        )
        .map_err(|e| e.to_string())?;
        if let Some(icon) = app_icon {
            unsafe {
                let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon.0 as isize)));
                let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(icon.0 as isize)));
            }
        }
        // Windows 11 rounded corners + dark title bar hint (no-op on older builds).
        unsafe {
            use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
            let pref = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const c_void,
                std::mem::size_of_val(&pref) as u32,
            );
            let dark_mode: u32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_mode as *const _ as *const c_void,
                std::mem::size_of_val(&dark_mode) as u32,
            );
        }
        let mut stage_log: Vec<(String, f64)> = Vec::new();
        let mut mark = |name: &str, stage_log: &mut Vec<(String, f64)>| {
            stage_log.push((name.to_string(), (start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
        };
        mark("window_created", &mut stage_log);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let client_w = (rc.right - rc.left).max(1);
        let client_h = (rc.bottom - rc.top).max(1);

        // Initial data load happens before the first paint. It is a single SQLite
        // open + batched read, keeping the first frame well under 50 ms.
        let conn = db::open_connection().map_err(|e| format!("DB open failed: {e}"))?;
        mark("db_open", &mut stage_log);
        db::init_db(&conn).map_err(|e| format!("DB init failed: {e}"))?;
        mark("db_init", &mut stage_log);
        let _ = db::reset_legacy_remote_access_once(&conn);
        let _ = db::delete_unused_tags(&conn);
        let data = db::load_all(&conn).map_err(|e| format!("DB load failed: {e}"))?;
        mark("db_load", &mut stage_log);
        let mut pinned: Vec<String> = Vec::new();
        let mut disabled_plugins = HashSet::new();
        let mut collapsed_saved = false;
        // Native state file stores UI-only state that used to live in localStorage.
        if let Ok(text) = std::fs::read_to_string(native_state_path()) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(arr) = v.get("pinned").and_then(|p| p.as_array()) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            if !pinned.iter().any(|k| k == s) {
                                pinned.push(s.to_string());
                            }
                        }
                    }
                }
                if let Some(arr) = v.get("disabled_plugins").and_then(|p| p.as_array()) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            disabled_plugins.insert(s.to_string());
                        }
                    }
                }
                collapsed_saved = v.get("sidebar_collapsed").and_then(|c| c.as_bool()).unwrap_or(false);
            }
        }
        let mut theme = crate::plugins::resolve_theme(&data.settings, &disabled_plugins);
        // Show the window immediately with its dark backing brush; the content is
        // painted after font loading + DB read complete (font loads in parallel).
        let _ = ShowWindow(hwnd, SW_SHOW);
        mark("window_shown", &mut stage_log);
        let images = ImageStore::new(hwnd.0 as isize);
        let font_system = font_handle.join().unwrap_or_else(|_| crate::gfx::load_font_system());
        let mut ui = Ui::new_with_font(
            hwnd,
            client_w as f32 / scale,
            client_h as f32 / scale,
            scale,
            crate::gfx::Renderer::new_with_font(font_system),
        );
        mark("ui_new", &mut stage_log);
        ui.theme = theme.clone();
        let mut state = AppState {
            conn,
            data,
            images,
            nav: Page::Home,
            history: vec![Page::Home],
            history_index: 0,
            sidebar_collapsed: collapsed_saved,
            dark: theme.dark,
            maximized: false,
            home: HomeState { sort_mode: "date_desc".into(), ..Default::default() },
            pinned,
            confirm: None,
            edit_clip: None,
            task_modal: None,
            note_rename: None,
            project_modal: None,
            note_editor: NoteEditorState {
                note_id: None,
                title: String::new(),
                body: String::new(),
                clip_ids: Vec::new(),
                is_done: false,
                loaded: false,
                dirty: false,
                last_edit: Instant::now(),
                saved_at: None,
                status: String::new(),
                scroll: 0.0,
                scroll_x: 0.0,
                cursor: 0,
                sel_anchor: 0,
                dragging: false,
                save_blocked: false,
            },
            notes_status: "active".into(),
            notes_selected: HashSet::new(),
            projects_filter: "active".into(),
            projects_selected: HashSet::new(),
            disabled_plugins,
            plugin_panel_cache: None,
            clip_picker: None,
            settings_category: "general".into(),
            settings_heights: HashMap::new(),
            settings_open_select: None,
            settings_status: String::new(),
            profile_editing_name: false,
            profile_name_input: String::new(),
            pick_modal: false,
            pick_search: String::new(),
            pick_scroll: 0.0,
            task_input: String::new(),
            toast: None,
            prev_nav: None,
            need_reload: false,
            startup_ms: None,
            focus_once: true,
            frames: 0,
            wallpaper_base: None,
        };
        // One-time upgrade of legacy downscaled PNG wallpaper renders to the
        // new full-resolution Gaussian-blurred BMP pipeline.
        if state.setting("appearance_theme", "catppuccin") == "custom"
            && !state.setting("custom_wallpaper", "").is_empty()
            && !state.setting("custom_wallpaper_render", "").ends_with(".bmp")
        {
            let _ = crate::pages::settings::prepare_custom_wallpaper(
                &mut state,
                Some((client_w as f32 / scale, client_h as f32 / scale, scale)),
            );
            theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
        }
        ui.theme = theme;
        let app = Box::new(App {
            hwnd,
            ui,
            state,
            px_w: client_w,
            px_h: client_h,
            scale,
            start,
            wrote_startup: false,
            dragging_scroll: None,
            timer_active: false,
            quitting: false,
            stage_log,
        });
        let ptr = Box::into_raw(app);
        APP_PTR = ptr;
        let app_ref = &mut *ptr;
        app_ref.ui.hwnd = hwnd;
        win::tray_add(hwnd, app_icon);
        app_ref.stage_log.push(("app_boxed".into(), (start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
        let _ = DragAcceptFiles(hwnd, true);
        let _ = InvalidateRect(Some(hwnd), None, false);
        let _ = UpdateWindow(hwnd);
        win::run_message_loop();
        let _ = Box::from_raw(ptr);
        APP_PTR = std::ptr::null_mut();
        drop(single_instance);
    }
    Ok(())
}

fn native_state_path() -> std::path::PathBuf {
    crate::paths::app_data_dir().join("native-state.json")
}

impl App {
    pub fn save_ui_state(&self) {
        self.state.save_ui_state();
    }

    fn logical_size(&self) -> (f32, f32) {
        (self.px_w as f32 / self.scale, self.px_h as f32 / self.scale)
    }

    fn paint(&mut self, hdc: HDC) {
        let (lw, lh) = self.logical_size();
        let dropped: Vec<String> = std::mem::take(&mut self.ui.input.dropped_files);
        if !dropped.is_empty() {
            let mut inserted = 0usize;
            for path in dropped {
                if let Ok(Some(_)) = db::import_local_path(&self.state.conn, std::path::Path::new(&path)) {
                    inserted += 1;
                }
            }
            if inserted > 0 {
                self.state.reload_data();
                self.state.home.metrics.clear();
                self.state.toast(&format!("{inserted}件をクリップに追加しました"));
            }
        }
        self.ui.set_size(lw, lh, self.scale);
        self.ui.prepare_frame();
        self.state.frames = self.state.frames.wrapping_add(1);
        let trace_frame = self.state.frames <= 4;
        let dpi = self.scale * 96.0;
        self.state.images.next_frame();
        let _ = self.state.images.poll();
        if trace_frame {
            self.stage_log.push((format!("f{}_after_poll", self.state.frames), (self.start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
        }
        if let Some(t) = &self.state.toast {
            if Instant::now() >= t.until {
                self.state.toast = None;
                if self.timer_active {
                    self.timer_active = false;
                    win::kill_timer(self.hwnd, 1);
                }
            }
        }
        let theme = self.ui.theme.clone();
        self.ui.renderer.set_viewport(self.px_w, self.px_h, dpi);
        if trace_frame {
            self.stage_log.push((format!("f{}_before_begin", self.state.frames), (self.start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
        }
        self.ui.renderer.begin_frame(self.hwnd, theme.bg);
        if trace_frame {
            self.stage_log.push((format!("f{}_after_begin", self.state.frames), (self.start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
        }
        pages::draw(&mut self.ui, &mut self.state);
        if trace_frame {
            self.stage_log.push((format!("f{}_after_draw", self.state.frames), (self.start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
        }
        self.ui.renderer.end_frame(hdc);
        if self.state.frames <= 150 {
            if let Ok(dir) = std::env::var("SPARKLE_NATIVE_DUMP_DIR") {
                let p = std::path::Path::new(&dir).join(format!("frame_{:03}.png", self.state.frames));
                let _ = self.ui.renderer.save_png(&p);
            }
        }
        if trace_frame {
            self.stage_log.push((format!("f{}_after_end", self.state.frames), (self.start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
        }
        self.ui.end_frame();
        let removed = self.state.images.evict_if_needed(180);
        for key in removed {
            self.ui.renderer.evict_image(&key);
        }
        win::set_hand_cursor(self.ui.state.hand_cursor);
        // NOTE: follow-up refinement paints are scheduled by the WM_PAINT handler
        // after EndPaint; invalidating inside BeginPaint/EndPaint would be cleared.

        if self.state.frames == 1 {
            // Start the loopback Chrome-extension API only after the first frame.
            crate::api_server::start(self.hwnd.0 as isize);
        }
        if !self.wrote_startup {
            self.wrote_startup = true;
            let ms = self.start.elapsed().as_secs_f64() * 1000.0;
            self.state.startup_ms = Some(ms);
            if let Ok(path) = std::env::var("SPARKLE_NATIVE_STARTUP_OUT") {
                let _ = std::fs::write(path, format!("{:.3}", ms));
            }
        }
        if let Ok(path) = std::env::var("SPARKLE_NATIVE_TRACE_OUT") {
            if self.state.frames <= 4 || self.state.frames == 10 {
                self.stage_log.push(("trace_write".into(), (self.start.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0));
                self.stage_log.push(("surface_ms".into(), self.ui.renderer.surface_ms));
                self.stage_log.push(("begin_draw_ms".into(), self.ui.renderer.begin_draw_ms));
                self.stage_log.push(("end_draw_ms".into(), self.ui.renderer.end_draw_ms));
                self.stage_log.push(("icon_render_ms".into(), crate::icons::icon_render_ms()));
                let body = self
                    .stage_log
                    .iter()
                    .map(|(k, v)| serde_json::json!({"stage": k, "ms": v}))
                    .collect::<Vec<_>>();
                let _ = std::fs::write(path, serde_json::to_string_pretty(&body).unwrap_or_default());
            }
        }
        // Request a follow-up paint if a toast or note autosave is active.
        let need_timer = self
            .state
            .toast
            .as_ref()
            .map(|t| Instant::now() < t.until)
            .unwrap_or(false)
            || (matches!(self.state.nav, Page::NoteEditor(_)) && self.state.note_editor.dirty);
        if need_timer {
            if !self.timer_active {
                self.timer_active = true;
                win::set_timer(self.hwnd, 1, 80);
            }
        } else if self.timer_active {
            self.timer_active = false;
            win::kill_timer(self.hwnd, 1);
        }
    }
}

unsafe fn client_to_logical(hwnd: HWND, x: i32, y: i32) -> (i32, i32) {
    let mut pt = POINT { x, y };
    let _ = ScreenToClient(hwnd, &mut pt);
    (pt.x, pt.y)
}

unsafe fn rect_contains_pt(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

unsafe fn hit_test(app: &App, lparam: LPARAM) -> LRESULT {
    let sx = (lparam.0 & 0xFFFF) as i16 as i32;
    let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    let mut pt = POINT { x: sx, y: sy };
    let _ = ScreenToClient(app.hwnd, &mut pt);
    let (lx, ly) = (pt.x as f32 / app.scale, pt.y as f32 / app.scale);
    let (w, h) = (app.px_w as f32 / app.scale, app.px_h as f32 / app.scale);
    if app.state.maximized {
        return LRESULT(HTCLIENT as isize);
    }
    let border = 6.0;
    let left = lx < border;
    let right = lx > w - border;
    let top = ly < border;
    let bottom = ly > h - border;
    if top && left {
        return LRESULT(HTTOPLEFT as isize);
    }
    if top && right {
        return LRESULT(HTTOPRIGHT as isize);
    }
    if bottom && left {
        return LRESULT(HTBOTTOMLEFT as isize);
    }
    if bottom && right {
        return LRESULT(HTBOTTOMRIGHT as isize);
    }
    if left {
        return LRESULT(HTLEFT as isize);
    }
    if right {
        return LRESULT(HTRIGHT as isize);
    }
    if top {
        return LRESULT(HTTOP as isize);
    }
    if bottom {
        return LRESULT(HTBOTTOM as isize);
    }
    // Native caption drag on the title bar excluding the history/toggle and window buttons.
    if ly < TITLEBAR_H {
        if lx >= 122.0 && lx < w - 140.0 {
            return LRESULT(HTCAPTION as isize);
        }
    }
    LRESULT(HTCLIENT as isize)
}

unsafe fn restore_from_tray(hwnd: HWND) {
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = ShowWindow(hwnd, SW_RESTORE);
    let _ = SetForegroundWindow(hwnd);
}

unsafe fn handle_tray(app: &mut App, lparam: LPARAM) {
    let ev = (lparam.0 & 0xFFFF) as u32;
    match ev {
        WM_LBUTTONUP | WM_LBUTTONDBLCLK => restore_from_tray(app.hwnd),
        WM_RBUTTONUP | WM_CONTEXTMENU => match win::tray_menu(app.hwnd) {
            1 => restore_from_tray(app.hwnd),
            2 => {
                app.quitting = true;
                let _ = PostMessageW(Some(app.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            _ => {}
        },
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCALCSIZE {
        if wparam.0 != 0 {
            return LRESULT(0);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if APP_PTR.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *APP_PTR;
    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_NCHITTEST => hit_test(app, lparam),
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            let scale = app.scale;
            mmi.ptMinTrackSize.x = (MIN_WINDOW_W * scale).round() as i32;
            mmi.ptMinTrackSize.y = (MIN_WINDOW_H * scale).round() as i32;
            let work = work_area();
            mmi.ptMaxPosition.x = work.left;
            mmi.ptMaxPosition.y = work.top;
            mmi.ptMaxSize.x = work.right - work.left;
            mmi.ptMaxSize.y = work.bottom - work.top;
            LRESULT(0)
        }
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as i32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as i32;
            if w > 0 && h > 0 {
                app.px_w = w;
                app.px_h = h;
                let dpi = GetDpiForWindow(hwnd);
                app.scale = scale_from_dpi(if dpi > 0 { dpi } else { 96 });
                app.ui.set_size(w as f32 / app.scale, h as f32 / app.scale, app.scale);
                app.state.maximized = IsZoomed(hwnd).as_bool();
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            app.scale = scale_from_dpi(dpi);
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            app.paint(hdc);
            let _ = EndPaint(hwnd, &ps);
            // Bound the initial progressive-refinement paints (exact metrics,
            // async images). Must run after EndPaint so the invalidation sticks.
            if app.state.frames <= 3 {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            app.ui.push_raw(RawEvent::MouseMove((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (lx, ly) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            let _ = SetFocus(Some(hwnd));
            app.ui.push_raw(RawEvent::MouseDown(0, lx, ly));
            let _ = SetCapture(hwnd);
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (lx, ly) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            app.ui.push_raw(RawEvent::MouseUp(0, lx, ly));
            let _ = ReleaseCapture();
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (lx, ly) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            app.ui.push_raw(RawEvent::DoubleClick(lx, ly));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let (lx, ly) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            app.ui.push_raw(RawEvent::MouseDown(1, lx, ly));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (lx, ly) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
            app.ui.push_raw(RawEvent::MouseUp(1, lx, ly));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
            app.ui.push_raw(RawEvent::Wheel(delta));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            app.ui.push_raw(RawEvent::KeyDown(wparam.0 as u32));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_KEYUP => {
            app.ui.push_raw(RawEvent::KeyUp(wparam.0 as u32));
            LRESULT(0)
        }
        WM_CHAR => {
            let code = wparam.0 as u32;
            if let Some(ch) = char::from_u32(code) {
                app.ui.push_raw(RawEvent::Char(ch));
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_IME_COMPOSITION => {
            let flags = lparam.0 as u32;
            let himc = ImmGetContext(hwnd);
            if !himc.is_invalid() {
                if flags & GCS_RESULTSTR.0 as u32 != 0 {
                    let len = ImmGetCompositionStringW(himc, GCS_RESULTSTR, None, 0);
                    if len > 0 {
                        let mut buf = vec![0u16; (len as usize) / 2];
                        let copied = ImmGetCompositionStringW(himc, GCS_RESULTSTR, Some(buf.as_mut_ptr() as *mut c_void), len as u32);
                        let n = (copied.max(0) as usize) / 2;
                        let s = String::from_utf16_lossy(&buf[..n]);
                        for ch in s.chars() {
                            app.ui.push_raw(RawEvent::Char(ch));
                        }
                    }
                    app.ui.push_raw(RawEvent::ImeComp(None));
                } else if flags & GCS_COMPSTR.0 as u32 != 0 {
                    let len = ImmGetCompositionStringW(himc, GCS_COMPSTR, None, 0);
                    if len > 0 {
                        let mut buf = vec![0u16; (len as usize) / 2];
                        let copied = ImmGetCompositionStringW(himc, GCS_COMPSTR, Some(buf.as_mut_ptr() as *mut c_void), len as u32);
                        let n = (copied.max(0) as usize) / 2;
                        let s = String::from_utf16_lossy(&buf[..n]);
                        app.ui.push_raw(RawEvent::ImeComp(Some(s)));
                    } else {
                        app.ui.push_raw(RawEvent::ImeComp(None));
                    }
                }
                ImmReleaseContext(hwnd, himc);
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_IME_ENDCOMPOSITION => {
            app.ui.push_raw(RawEvent::ImeComp(None));
            let _ = InvalidateRect(Some(hwnd), None, false);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SETFOCUS => {
            app.ui.push_raw(RawEvent::Focus(true));
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            app.ui.push_raw(RawEvent::Focus(false));
            LRESULT(0)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut c_void);
            let count = DragQueryFileW(hdrop, 0xFFFFFFFF, None);
            let mut files = Vec::new();
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                let mut buf = vec![0u16; (len + 1) as usize];
                let copied = DragQueryFileW(hdrop, i, Some(&mut buf));
                if copied > 0 {
                    files.push(String::from_utf16_lossy(&buf[..copied as usize]));
                }
            }
            DragFinish(hdrop);
            if !files.is_empty() {
                app.ui.push_raw(RawEvent::DropFiles(files));
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_APP_WAKE | WM_APP_TICK => {
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        crate::api_server::WM_APP_DATA => {
            app.state.reload_data();
            app.state.home.metrics.clear();
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_TIMER => {
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let hit = (lparam.0 & 0xFFFF) as u32;
            if hit == HTCLIENT {
                win::set_hand_cursor(app.ui.state.hand_cursor);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SYSCOMMAND => {
            // Allow SC_MOVE / SC_SIZE so the custom caption and resize borders work.
            // Only swallow the keyboard system menu (Alt+Space).
            let cmd = (wparam.0 & 0xFFF0) as u32;
            if cmd == SC_KEYMENU {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_MOUSEACTIVATE => LRESULT(1), // MA_ACTIVATE: activate and still deliver the click
        WM_NCLBUTTONDBLCLK => {
            let hit = (wparam.0 & 0xFFFF) as u32;
            if hit == 2 {
                if IsZoomed(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                }
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        crate::win::WM_APP_TRAY => {
            handle_tray(app, lparam);
            LRESULT(0)
        }
        WM_CLOSE => {
            if app.state.setting_bool("close_to_tray", true) && !app.quitting {
                if app.state.note_editor.dirty {
                    app.state.save_note_editor();
                }
                app.save_ui_state();
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            win::tray_remove(hwnd);
            if app.state.note_editor.dirty {
                app.state.save_note_editor();
            }
            app.save_ui_state();
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn client_logical(app: &App) -> (f32, f32) {
    (app.px_w as f32 / app.scale, app.px_h as f32 / app.scale)
}

pub fn color_alpha(c: Color, a: u8) -> Color {
    c.with_alpha(a)
}

pub fn screen_rect_logical(app: &App) -> Rect {
    Rect::new(0.0, 0.0, app.px_w as f32 / app.scale, app.px_h as f32 / app.scale)
}

pub fn handle_drop_placeholder(_: &[String]) {}

pub fn ensure_round_rect(r: Rect, radius: f32) -> Rect {
    let _ = radius;
    r
}

pub fn layout_helpers_left_unused() {
    let _ = client_logical;
    let _ = client_to_logical;
    let _ = rect_contains_pt;
    let _ = screen_rect_logical;
    let _ = color_alpha;
    let _ = ensure_round_rect;
    let _ = handle_drop_placeholder;
}

pub fn app_hwnd(app_ptr: *mut App) -> HWND {
    unsafe { (*app_ptr).hwnd }
}

pub fn invalidate_app(app: &App) {
    win::invalidate(app.hwnd);
}
