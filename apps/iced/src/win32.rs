//! Window geometry helpers for the frameless shell.
//!
//! The shell draws its own caption, so maximizing has to fit the monitor work
//! area itself (`maximize` / `restore`), rounded corners come from DWM
//! (`round_corners`), and links open through `ShellExecuteW` (`open_url`).

use raw_window_handle::RawWindowHandle;
use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfo {
    size: u32,
    _monitor: Rect,
    work: Rect,
    _flags: u32,
}

#[link(name = "user32")]
extern "system" {
    fn MonitorFromWindow(hwnd: *mut c_void, flags: u32) -> *mut c_void;
    fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
    fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    fn SetWindowPos(
        hwnd: *mut c_void,
        after: *mut c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut c_void,
        attribute: u32,
        value: *const c_void,
        size: u32,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: *mut c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> *mut c_void;
}

const MONITOR_DEFAULTTONEAREST: u32 = 2;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
/// `DWMWA_WINDOW_CORNER_PREFERENCE` (Windows 11 22000+).
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: i32 = 2;

fn hwnd(window: &dyn iced::window::Window) -> Option<*mut c_void> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as *mut c_void),
        _ => None,
    }
}

/// Opens an http(s) URL in the default browser. ShellExecute keeps the
/// launch silent, unlike spawning a console process.
pub fn open_url(url: &str) {
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let operation = wide("open");
    let file = wide(url);
    // SAFETY: both UTF-16 buffers are NUL-terminated for the call.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

/// Windows 11 rounds every top-level window; a frameless one is otherwise
/// square. Windows 10 rejects the attribute, which is fine.
pub fn round_corners(window: &dyn iced::window::Window) {
    if let Some(hwnd) = hwnd(window) {
        let preference = DWMWCP_ROUND;
        // SAFETY: hwnd belongs to the live iced window.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &preference as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
}

/// Fits the window to the monitor work area and returns the old rect so it
/// can be restored. winit's own maximize doubles the size on high-DPI
/// frameless windows, so the title bar drives this instead.
pub fn maximize(window: &dyn iced::window::Window) -> Option<[i32; 4]> {
    let hwnd = hwnd(window)?;
    let mut current = Rect::default();
    // SAFETY: hwnd belongs to the live iced window.
    unsafe {
        if GetWindowRect(hwnd, &mut current) == 0 {
            return None;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() {
            return None;
        }
        let mut info = MonitorInfo {
            size: std::mem::size_of::<MonitorInfo>() as u32,
            _monitor: Rect::default(),
            work: Rect::default(),
            _flags: 0,
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let work = info.work;
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            work.left,
            work.top,
            work.right - work.left,
            work.bottom - work.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    Some([current.left, current.top, current.right, current.bottom])
}

pub fn restore(window: &dyn iced::window::Window, rect: [i32; 4]) {
    if let Some(hwnd) = hwnd(window) {
        // SAFETY: hwnd belongs to the live iced window.
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                rect[0],
                rect[1],
                rect[2] - rect[0],
                rect[3] - rect[1],
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}
