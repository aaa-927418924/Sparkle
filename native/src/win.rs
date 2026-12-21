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
