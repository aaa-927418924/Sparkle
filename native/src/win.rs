use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn clipboard_get_text() -> Option<String> {
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let data = GetClipboardData(CF_UNICODETEXT.0 as u32);
        let result = match data {
            Ok(handle) => {
                let hglobal = windows::Win32::Foundation::HGLOBAL(handle.0);
                let ptr = GlobalLock(hglobal) as *const u16;
                if ptr.is_null() {
                    None
                } else {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 && len < 1_000_000 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    let s = String::from_utf16_lossy(slice);
                    let _ = GlobalUnlock(hglobal);
                    Some(s)
                }
            }
            Err(_) => None,
        };
        let _ = CloseClipboard();
        result
    }
}

pub fn clipboard_set_text(text: &str) -> bool {
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        let hglobal = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let mut ok = false;
        if let Ok(hglobal) = hglobal {
            let ptr = GlobalLock(hglobal) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                let _ = GlobalUnlock(hglobal);
                if SetClipboardData(CF_UNICODETEXT.0 as u32, Some(windows::Win32::Foundation::HANDLE(hglobal.0))).is_ok() {
                    ok = true;
                }
            }
        }
        let _ = CloseClipboard();
        ok
    }
}

pub fn shell_open(target: &str) -> bool {
    unsafe {
        let verb = w!("open");
        let file = wide(target);
        let result = ShellExecuteW(None, verb, PCWSTR(file.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        result.0 as isize > 32
    }
}

pub fn open_folder(path: &str) -> bool {
    shell_open(path)
}

pub fn message_box(title: &str, text: &str) {
    unsafe {
        let t = wide(title);
        let x = wide(text);
        MessageBoxW(None, PCWSTR(x.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONERROR);
    }
}

/// Simple ANSI-agnostic open file dialog using GetOpenFileNameW.
pub fn pick_file(title: &str, filter: &str) -> Option<String> {
    use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    unsafe {
        let mut file_buf = vec![0u16; 4096];
        let filter_wide: Vec<u16> = filter.encode_utf16().chain(std::iter::once(0)).collect();
        let title_wide = wide(title);
        let mut ofn = OPENFILENAMEW::default();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFile = windows::core::PWSTR(file_buf.as_mut_ptr());
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrFilter = PCWSTR(filter_wide.as_ptr());
        ofn.lpstrTitle = PCWSTR(title_wide.as_ptr());
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
        if GetOpenFileNameW(&mut ofn).as_bool() {
            Some(from_wide(&file_buf))
        } else {
            None
        }
    }
}

pub const WM_APP_TRAY: u32 = 0x8004;

pub fn create_app_icon() -> Option<HICON> {
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    let bytes = include_bytes!("../../Icon.png");
    let img = image::load_from_memory(bytes).ok()?.resize_exact(32, 32, image::imageops::FilterType::Lanczos3).to_rgba8();
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 32,
                biHeight: -32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            return None;
        }
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, 32 * 32 * 4);
        for (i, p) in img.pixels().enumerate() {
            let a = p[3] as u32;
            px[i * 4] = (p[2] as u32 * a / 255) as u8;
            px[i * 4 + 1] = (p[1] as u32 * a / 255) as u8;
            px[i * 4 + 2] = (p[0] as u32 * a / 255) as u8;
            px[i * 4 + 3] = a as u8;
        }
        let mask_bits = [0u8; 32 * 32 / 8];
        let mask = CreateBitmap(32, 32, 1, 1, Some(mask_bits.as_ptr() as *const core::ffi::c_void));
        let info = ICONINFO {
            fIcon: windows::core::BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon
    }
}

fn tray_nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid
}

pub fn tray_add(hwnd: HWND, icon: Option<HICON>) {
    let mut nid = tray_nid(hwnd);
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = match icon {
        Some(i) if !i.is_invalid() => i,
        _ => unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() },
    };
    for (i, c) in "Sparkle".encode_utf16().enumerate() {
        if i < nid.szTip.len() - 1 {
            nid.szTip[i] = c;
        }
    }
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn tray_remove(hwnd: HWND) {
    let nid = tray_nid(hwnd);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Show the tray context menu at the cursor. Returns 1 = open, 2 = quit, 0 = dismissed.
pub fn tray_menu(hwnd: HWND) -> u32 {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return 0 };
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Sparkle を開く"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("終了"));
        let mut pt = windows::Win32::Foundation::POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None).0 as u32;
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        cmd
    }
}

/// Show a Win32 popup menu at the cursor. Returns the 0-based selected index.
pub fn popup_menu(hwnd: HWND, items: &[&str]) -> Option<usize> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for (i, label) in items.iter().enumerate() {
            let w = wide(label);
            let _ = AppendMenuW(menu, MF_STRING, i + 1, PCWSTR(w.as_ptr()));
        }
        let mut pt = windows::Win32::Foundation::POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None).0 as u32;
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        if cmd >= 1 {
            Some((cmd - 1) as usize)
        } else {
            None
        }
    }
}

pub fn pick_save_file(title: &str, default_name: &str, filter: &str) -> Option<String> {
    use windows::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    unsafe {
        let mut file_buf = vec![0u16; 4096];
        for (i, ch) in default_name.encode_utf16().enumerate() {
            if i < file_buf.len() - 1 {
                file_buf[i] = ch;
            }
        }
        let filter_wide: Vec<u16> = filter.encode_utf16().chain(std::iter::once(0)).collect();
        let title_wide = wide(title);
        let mut ofn = OPENFILENAMEW::default();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFile = windows::core::PWSTR(file_buf.as_mut_ptr());
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrFilter = PCWSTR(filter_wide.as_ptr());
        ofn.lpstrTitle = PCWSTR(title_wide.as_ptr());
        ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;
        if GetSaveFileNameW(&mut ofn).as_bool() {
            Some(from_wide(&file_buf))
        } else {
            None
        }
    }
}

pub fn set_hand_cursor(hand: bool) {
    unsafe {
        let id = if hand { IDC_HAND } else { IDC_ARROW };
        if let Ok(cur) = LoadCursorW(None, id) {
            SetCursor(Some(cur));
        }
    }
}

pub fn set_autostart_enabled(enabled: bool) {
    use windows::Win32::System::Registry::*;
    unsafe {
        let run_key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let mut key = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            run_key,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            None,
            &mut key,
            None,
        )
        .is_ok()
        {
            let name = wide("Sparkle");
            if enabled {
                let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                let val = wide(&format!("\"{}\"", exe));
                let bytes = std::slice::from_raw_parts(val.as_ptr() as *const u8, val.len() * 2);
                let _ = RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes));
            } else {
                let _ = RegDeleteValueW(key, PCWSTR(name.as_ptr()));
            }
            let _ = RegCloseKey(key);
        }
    }
}

pub fn is_autostart_enabled() -> bool {
    use windows::Win32::System::Registry::*;
    unsafe {
        let run_key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, run_key, Some(0), KEY_QUERY_VALUE, &mut key).is_ok() {
            let name = wide("Sparkle");
            let ok = RegQueryValueExW(key, PCWSTR(name.as_ptr()), None, None, None, None).is_ok();
            let _ = RegCloseKey(key);
            ok
        } else {
            false
        }
    }
}

pub fn run_message_loop() {
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub fn post_app_message(hwnd: HWND, msg: u32, wparam: WPARAM) {
    unsafe {
        let _ = PostMessageW(Some(hwnd), msg, wparam, LPARAM(0));
    }
}

pub fn invalidate(hwnd: HWND) {
    // Defer via a posted message: InvalidateRect called inside WM_PAINT (while
    // page code handles a click) would otherwise be cleared by EndPaint.
    crate::win::post_app_message(hwnd, crate::images::WM_APP_WAKE, windows::Win32::Foundation::WPARAM(0));
}

pub fn set_timer(hwnd: HWND, id: usize, ms: u32) {
    unsafe {
        let _ = SetTimer(Some(hwnd), id, ms, None);
    }
}

pub fn kill_timer(hwnd: HWND, id: usize) {
    unsafe {
        let _ = KillTimer(Some(hwnd), id);
    }
}

pub fn activate_existing_window(class_name: &str) -> bool {
    unsafe {
        let cls = wide(class_name);
        if let Ok(hwnd) = FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) {
            if !hwnd.is_invalid() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                return true;
            }
        }
        false
    }
}

pub struct SingleInstance {
    pub handle: windows::Win32::Foundation::HANDLE,
    pub already_running: bool,
}

pub fn acquire_single_instance(name: &str) -> SingleInstance {
    unsafe {
        let name_wide = wide(name);
        let handle = CreateMutexW(None, false, PCWSTR(name_wide.as_ptr())).unwrap_or_default();
        let already = GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
        SingleInstance { handle, already_running: already }
    }
}

pub fn os_string(bytes: Vec<u16>) -> OsString {
    OsString::from_wide(&bytes)
}

pub fn path_from_shell_item(_: &std::path::Path) -> Vec<u16> {
    Vec::new()
}

pub fn exe_dir() -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|x| x.to_path_buf())).unwrap_or_default()
}

pub fn cstring_bytes(s: &str) -> Vec<u8> {
    std::ffi::OsStr::new(s).as_encoded_bytes().to_vec()
}
