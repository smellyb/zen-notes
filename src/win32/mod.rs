pub mod app;
pub mod dpi;
pub mod richedit;
pub mod sticky_window;
pub mod system;

use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowTextLengthW, GetWindowTextW, SetWindowTextW, GWLP_USERDATA, GWLP_WNDPROC, WM_APP,
};

/// Custom application messages posted between StickyWindow instances and AppController.
pub const WM_APP_TRAY: u32 = WM_APP + 1;
pub const WM_APP_NOTE_CHANGED: u32 = WM_APP + 2;
pub const WM_APP_NOTE_DELETE: u32 = WM_APP + 3;
pub const WM_APP_NOTE_FOCUSED: u32 = WM_APP + 4;

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn copy_wide_into(src: &str, dst: &mut [u16]) {
    dst.fill(0);
    if dst.is_empty() {
        return;
    }
    let max = dst.len() - 1;
    for (slot, unit) in dst.iter_mut().take(max).zip(src.encode_utf16()) {
        *slot = unit;
    }
}

pub fn get_window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }
}

pub fn set_window_text(hwnd: HWND, text: &str) {
    let wide = to_wide(text);
    unsafe {
        SetWindowTextW(hwnd, wide.as_ptr());
    }
}

#[inline]
pub fn loword(v: usize) -> u16 {
    (v & 0xFFFF) as u16
}

#[inline]
pub fn hiword(v: usize) -> u16 {
    ((v >> 16) & 0xFFFF) as u16
}

#[inline]
pub fn get_x_lparam(lp: LPARAM) -> i32 {
    (lp as u32 & 0xFFFF) as i16 as i32
}

#[inline]
pub fn get_y_lparam(lp: LPARAM) -> i32 {
    ((lp as u32 >> 16) & 0xFFFF) as i16 as i32
}

#[inline]
pub fn get_wheel_delta_wparam(wp: WPARAM) -> i16 {
    ((wp >> 16) & 0xFFFF) as u16 as i16
}

#[cfg(target_pointer_width = "64")]
pub unsafe fn set_window_user_data(hwnd: HWND, ptr: isize) -> isize {
    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr)
}

#[cfg(target_pointer_width = "32")]
pub unsafe fn set_window_user_data(hwnd: HWND, ptr: isize) -> isize {
    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongW(hwnd, GWLP_USERDATA, ptr as i32)
        as isize
}

#[cfg(target_pointer_width = "64")]
pub unsafe fn get_window_user_data(hwnd: HWND) -> isize {
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA)
}

#[cfg(target_pointer_width = "32")]
pub unsafe fn get_window_user_data(hwnd: HWND) -> isize {
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongW(hwnd, GWLP_USERDATA) as isize
}

#[cfg(target_pointer_width = "64")]
pub unsafe fn set_window_proc(hwnd: HWND, proc_addr: isize) -> isize {
    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc_addr)
}

#[cfg(target_pointer_width = "32")]
pub unsafe fn set_window_proc(hwnd: HWND, proc_addr: isize) -> isize {
    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongW(
        hwnd,
        GWLP_WNDPROC,
        proc_addr as i32,
    ) as isize
}
