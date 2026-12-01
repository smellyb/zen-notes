use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalFree, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_INSERT, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, GetClientRect, PostMessageW, SendMessageW, ES_AUTOVSCROLL,
    ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, WM_KEYDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PASTE,
    WM_RBUTTONUP, WM_SETREDRAW, WM_VSCROLL, WNDPROC, WS_CHILD, WS_VISIBLE,
};

use crate::model::{normalize_font_size, TextSpan};
use crate::theme::{resolve_span_colors, NoteTheme};
use crate::win32::{
    get_wheel_delta_wparam, get_window_text, get_window_user_data, set_window_proc,
    set_window_text, set_window_user_data, to_wide,
};

pub const EM_EXGETSEL: u32 = 0x0400 + 52;
pub const EM_EXSETSEL: u32 = 0x0400 + 55;
pub const EM_SETBKGNDCOLOR: u32 = 0x0400 + 67;
pub const EM_SETCHARFORMAT: u32 = 0x0400 + 68;
pub const EM_SETEVENTMASK: u32 = 0x0400 + 69;
pub const EM_GETSCROLLPOS: u32 = 0x0400 + 221;
pub const EM_SETSCROLLPOS: u32 = 0x0400 + 222;
pub const EM_LINESCROLL: u32 = 0x00B6;
pub const EM_GETLINECOUNT: u32 = 0x00BA;
pub const EM_LINEINDEX: u32 = 0x00BB;
pub const EM_REPLACESEL: u32 = 0x00C2;
pub const EM_GETFIRSTVISIBLELINE: u32 = 0x00CE;
pub const EM_SETREADONLY: u32 = 0x00CF;
pub const EM_POSFROMCHAR: u32 = 0x00D6;

pub const ENM_CHANGE: u32 = 0x0000_0001;

pub const SCF_SELECTION: usize = 0x0001;
pub const SCF_ALL: usize = 0x0004;

pub const CFM_COLOR: u32 = 0x4000_0000;
pub const CFM_BACKCOLOR: u32 = 0x0400_0000;
pub const CFM_SIZE: u32 = 0x8000_0000;
pub const CFM_FACE: u32 = 0x2000_0000;

const CF_UNICODETEXT: u32 = 13;
const MK_LBUTTON_FLAG: usize = 0x0001;
/// 40 delta units per line => 1 standard mouse wheel detent (120) scrolls 3 lines,
/// while precision touchpads sending smaller deltas accumulate smoothly.
const WHEEL_DELTA_PER_LINE: i32 = 40;

/// Custom notification forwarded from subclassed RichEdit to its StickyWindow parent.
pub const WM_RICHEDIT_TOGGLE_HIGHLIGHT: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 20;
pub const WM_RICHEDIT_CONTEXT_MENU: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 21;
pub const WM_RICHEDIT_ZOOM: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 22;
pub const WM_RICHEDIT_ZOOM_RESET: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 23;
pub const WM_RICHEDIT_SCROLLED: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 24;

/// Exact Win32 `CHARRANGE` ABI.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CharRange {
    pub cp_min: i32,
    pub cp_max: i32,
}

/// Exact Win32 `CHARFORMATW` ABI (92 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CharFormatW {
    pub cb_size: u32,
    pub dw_mask: u32,
    pub dw_effects: u32,
    pub y_height: i32,
    pub y_offset: i32,
    pub cr_text_color: u32,
    pub b_char_set: u8,
    pub b_pitch_and_family: u8,
    pub sz_face_name: [u16; 32],
}

/// Exact Win32 `CHARFORMAT2W` ABI (116 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CharFormat2W {
    pub base: CharFormatW,
    pub w_weight: u16,
    pub s_spacing: i16,
    pub cr_back_color: u32,
    pub lcid: u32,
    pub dw_cookie: u32,
    pub s_style: i16,
    pub w_kerning: u16,
    pub b_underline_type: u8,
    pub b_animation: u8,
    pub b_rev_author: u8,
    pub b_underline_color: u8,
}

impl Default for CharFormat2W {
    fn default() -> Self {
        let mut cf: Self = unsafe { zeroed() };
        cf.base.cb_size = size_of::<Self>() as u32;
        cf
    }
}

struct SubclassState {
    prev_proc: isize,
    parent: HWND,
    wheel_accum: Cell<i32>,
}

pub fn ensure_richedit_loaded() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let dll = to_wide("Msftedit.dll");
        unsafe {
            LoadLibraryW(dll.as_ptr());
        }
    });
}

pub fn create_richedit_control(
    parent: HWND,
    hinstance: HINSTANCE,
    control_id: usize,
) -> HWND {
    ensure_richedit_loaded();
    let class_name = to_wide("RICHEDIT50W");
    let empty = to_wide("");
    let style = WS_CHILD
        | WS_VISIBLE
        | ES_MULTILINE as u32
        | ES_AUTOVSCROLL as u32
        | ES_WANTRETURN as u32
        | ES_NOHIDESEL as u32;

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            empty.as_ptr(),
            style,
            0,
            0,
            100,
            100,
            parent,
            control_id as _,
            hinstance,
            ptr::null(),
        )
    };

    if !hwnd.is_null() {
        unsafe {
            SendMessageW(hwnd, EM_SETEVENTMASK, 0, ENM_CHANGE as isize);
            let prev = set_window_proc(hwnd, richedit_subclass_proc as isize);
            let boxed = Box::new(SubclassState {
                prev_proc: prev,
                parent,
                wheel_accum: Cell::new(0),
            });
            set_window_user_data(hwnd, Box::into_raw(boxed) as isize);
        }
    }

    hwnd
}

pub fn set_richedit_readonly(hwnd: HWND, readonly: bool) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        SendMessageW(hwnd, EM_SETREADONLY, if readonly { 1 } else { 0 }, 0);
    }
}

pub fn get_selection(hwnd: HWND) -> (usize, usize) {
    let mut range = CharRange::default();
    unsafe {
        SendMessageW(hwnd, EM_EXGETSEL, 0, &mut range as *mut CharRange as isize);
    }
    let start = range.cp_min.max(0) as usize;
    let end = range.cp_max.max(start as i32) as usize;
    (start, end)
}

pub fn set_selection(hwnd: HWND, start: usize, end: usize) {
    let range = CharRange {
        cp_min: start as i32,
        cp_max: end as i32,
    };
    unsafe {
        SendMessageW(hwnd, EM_EXSETSEL, 0, &range as *const CharRange as isize);
    }
}

pub fn select_all(hwnd: HWND) {
    let range = CharRange {
        cp_min: 0,
        cp_max: -1,
    };
    unsafe {
        SendMessageW(hwnd, EM_EXSETSEL, 0, &range as *const CharRange as isize);
    }
}

pub fn read_text(hwnd: HWND) -> String {
    get_window_text(hwnd)
}

pub fn get_first_visible_line(hwnd: HWND) -> i32 {
    if hwnd.is_null() {
        return 0;
    }
    (unsafe { SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0) as i32 }).max(0)
}

pub fn get_scroll_pos(hwnd: HWND) -> POINT {
    let mut pt: POINT = unsafe { zeroed() };
    if !hwnd.is_null() {
        unsafe {
            SendMessageW(hwnd, EM_GETSCROLLPOS, 0, &mut pt as *mut POINT as LPARAM);
        }
    }
    pt
}

fn estimate_line_height(
    hwnd: HWND,
    first_line: i32,
    total_lines: i32,
    font_size_pt: f32,
    dpi: u32,
) -> i32 {
    if !hwnd.is_null() && total_lines >= 2 {
        let sample_line = if first_line + 1 < total_lines {
            first_line
        } else {
            total_lines - 2
        };
        let c0 = unsafe { SendMessageW(hwnd, EM_LINEINDEX, sample_line as usize, 0) as i32 };
        let c1 = unsafe { SendMessageW(hwnd, EM_LINEINDEX, (sample_line + 1) as usize, 0) as i32 };
        if c0 >= 0 && c1 > c0 {
            let mut p0: POINT = unsafe { zeroed() };
            let mut p1: POINT = unsafe { zeroed() };
            unsafe {
                SendMessageW(
                    hwnd,
                    EM_POSFROMCHAR,
                    &mut p0 as *mut POINT as WPARAM,
                    c0 as LPARAM,
                );
                SendMessageW(
                    hwnd,
                    EM_POSFROMCHAR,
                    &mut p1 as *mut POINT as WPARAM,
                    c1 as LPARAM,
                );
            }
            let dy = p1.y - p0.y;
            if (8..=200).contains(&dy) {
                return dy;
            }
        }
    }

    let eff_dpi = if dpi == 0 { 96 } else { dpi } as f32;
    ((normalize_font_size(font_size_pt) * eff_dpi / 72.0) * 1.35)
        .round()
        .max(12.0) as i32
}

pub fn scroll_lines(hwnd: HWND, delta_lines: i32) {
    if hwnd.is_null() || delta_lines == 0 {
        return;
    }
    let before_pt = get_scroll_pos(hwnd);
    unsafe {
        SendMessageW(hwnd, EM_LINESCROLL, 0, delta_lines as isize);
    }
    let after_pt = get_scroll_pos(hwnd);
    if after_pt.y == before_pt.y {
        let total_lines = (unsafe { SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0) as i32 }).max(1);
        let first_line = get_first_visible_line(hwnd);
        let step_px = estimate_line_height(hwnd, first_line, total_lines, 9.5, 96);
        let target_y = (before_pt.y + delta_lines * step_px).max(0);
        if target_y != before_pt.y {
            let mut next_pt = POINT {
                x: before_pt.x,
                y: target_y,
            };
            unsafe {
                SendMessageW(hwnd, EM_SETSCROLLPOS, 0, &mut next_pt as *mut POINT as LPARAM);
            }
        }
    }
}

/// Returns `(first_visible_line, visible_lines, total_lines)` when the RichEdit
/// content overflows its viewport (or is currently scrolled below line 0).
pub fn get_text_scroll_info(hwnd: HWND, font_size_pt: f32, dpi: u32) -> Option<(i32, i32, i32)> {
    if hwnd.is_null() {
        return None;
    }
    let total_lines = (unsafe { SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0) as i32 }).max(1);
    let first_line = get_first_visible_line(hwnd);
    if total_lines <= 1 && first_line == 0 {
        return None;
    }

    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let client_h = (rc.bottom - rc.top).max(1);
    let line_h = estimate_line_height(hwnd, first_line, total_lines, font_size_pt, dpi);
    let visible_lines = (client_h / line_h).max(1);
    if total_lines <= visible_lines && first_line == 0 {
        return None;
    }

    Some((first_line, visible_lines, total_lines))
}

fn accumulate_wheel_lines(prev_accum: i32, delta: i32) -> (i32, i32) {
    let mut accum = prev_accum;
    if (accum > 0 && delta < 0) || (accum < 0 && delta > 0) {
        accum = 0;
    }
    accum += delta;
    let lines = accum / WHEEL_DELTA_PER_LINE;
    let remainder = accum % WHEEL_DELTA_PER_LINE;
    (lines, remainder)
}

pub fn write_text_and_spans(
    hwnd: HWND,
    text: &str,
    spans: &[TextSpan],
    theme: &NoteTheme,
    font_size_pt: f32,
) {
    if hwnd.is_null() {
        return;
    }
    let prev_first_line = get_first_visible_line(hwnd);
    let same_text = read_text(hwnd) == text;
    unsafe {
        SendMessageW(hwnd, WM_SETREDRAW, 0, 0);
    }
    if !same_text {
        set_window_text(hwnd, text);
    }
    apply_theme_and_spans(hwnd, spans, theme, font_size_pt);
    if same_text && prev_first_line > 0 {
        let cur = get_first_visible_line(hwnd);
        if cur != prev_first_line {
            scroll_lines(hwnd, prev_first_line - cur);
        }
    }
    unsafe {
        SendMessageW(hwnd, WM_SETREDRAW, 1, 0);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, ptr::null(), 1);
    }
}

/// Applies base theme background, font, and batch-applies all structured `TextSpan`s
/// with WM_SETREDRAW suppressed so large documents update instantaneously without flicker.
pub fn apply_theme_and_spans(
    hwnd: HWND,
    spans: &[TextSpan],
    theme: &NoteTheme,
    font_size_pt: f32,
) {
    if hwnd.is_null() {
        return;
    }

    let (saved_start, saved_end) = get_selection(hwnd);
    let twips = (normalize_font_size(font_size_pt) * 20.0).round() as i32;

    unsafe {
        SendMessageW(hwnd, WM_SETREDRAW, 0, 0);
        SendMessageW(hwnd, EM_SETBKGNDCOLOR, 0, theme.background.to_colorref() as isize);

        // Apply base font & default text/background colors across entire control.
        let mut base_cf = CharFormat2W::default();
        base_cf.base.dw_mask = CFM_COLOR | CFM_BACKCOLOR | CFM_SIZE | CFM_FACE;
        base_cf.base.dw_effects = 0;
        base_cf.base.y_height = twips;
        base_cf.base.cr_text_color = theme.text.to_colorref();
        base_cf.cr_back_color = theme.background.to_colorref();
        crate::win32::copy_wide_into("Microsoft YaHei UI", &mut base_cf.base.sz_face_name);
        SendMessageW(
            hwnd,
            EM_SETCHARFORMAT,
            0, // SCF_DEFAULT: ensures empty notes immediately use the updated font size
            &base_cf as *const CharFormat2W as isize,
        );
        SendMessageW(
            hwnd,
            EM_SETCHARFORMAT,
            SCF_ALL,
            &base_cf as *const CharFormat2W as isize,
        );

        // Apply merged structured spans in one batch pass.
        for sp in spans {
            if sp.len == 0 {
                continue;
            }
            let (fg, bg) =
                resolve_span_colors(sp.color.as_deref(), sp.highlight.as_deref(), theme);
            let range = CharRange {
                cp_min: sp.start as i32,
                cp_max: (sp.start + sp.len) as i32,
            };
            SendMessageW(hwnd, EM_EXSETSEL, 0, &range as *const CharRange as isize);

            let mut cf = CharFormat2W::default();
            cf.base.dw_mask = CFM_COLOR | CFM_BACKCOLOR;
            cf.base.dw_effects = 0;
            cf.base.cr_text_color = fg.to_colorref();
            cf.cr_back_color = bg.to_colorref();
            SendMessageW(
                hwnd,
                EM_SETCHARFORMAT,
                SCF_SELECTION,
                &cf as *const CharFormat2W as isize,
            );
        }

        // Restore caret / selection
        let restore = CharRange {
            cp_min: saved_start as i32,
            cp_max: saved_end as i32,
        };
        SendMessageW(hwnd, EM_EXSETSEL, 0, &restore as *const CharRange as isize);
        SendMessageW(hwnd, WM_SETREDRAW, 1, 0);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, ptr::null(), 1);
    }
}

/// Reads Unicode plain text (`CF_UNICODETEXT`) from the Windows clipboard.
pub fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    if hwnd.is_null() {
        return None;
    }
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            return None;
        }
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let text = if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                GlobalUnlock(handle);
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        CloseClipboard();
        text
    }
}

/// Writes Unicode plain text (`CF_UNICODETEXT`) to the Windows clipboard.
pub fn write_clipboard_text(hwnd: HWND, text: &str) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let wide = to_wide(text);
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(hmem);
        let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
        if !ok {
            GlobalFree(hmem);
        }
        CloseClipboard();
        ok
    }
}

/// Pastes only Unicode plain text from the clipboard, preventing foreign fonts/images/RTF.
pub fn paste_plain_text(hwnd: HWND) {
    if let Some(plain) = read_clipboard_text(hwnd) {
        let wide = to_wide(&plain);
        unsafe {
            SendMessageW(hwnd, EM_REPLACESEL, 1, wide.as_ptr() as isize);
        }
    }
}

unsafe extern "system" fn richedit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = get_window_user_data(hwnd) as *mut SubclassState;
    if state_ptr.is_null() {
        return 0;
    }
    let state = &*state_ptr;
    let prev_proc: WNDPROC = std::mem::transmute(state.prev_proc);
    let parent = state.parent;

    match msg {
        WM_PASTE => {
            paste_plain_text(hwnd);
            return 0;
        }
        WM_KEYDOWN => {
            let ctrl = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
            let shift = (GetKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
            let alt = (GetKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
            let vk = wparam as u16;

            if (ctrl && !alt && !shift && vk == b'V' as u16)
                || (shift && !ctrl && !alt && vk == VK_INSERT)
            {
                paste_plain_text(hwnd);
                return 0;
            }
            if ctrl && shift && !alt && vk == b'H' as u16 {
                SendMessageW(parent, WM_RICHEDIT_TOGGLE_HIGHLIGHT, 0, 0);
                return 0;
            }
            if ctrl && !alt && !shift && (vk == b'0' as u16 || vk == 0x60) {
                SendMessageW(parent, WM_RICHEDIT_ZOOM_RESET, 0, 0);
                return 0;
            }

            let before_line = get_first_visible_line(hwnd);
            let res = CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam);
            if get_first_visible_line(hwnd) != before_line {
                PostMessageW(parent, WM_RICHEDIT_SCROLLED, 0, 0);
            }
            return res;
        }
        WM_MOUSEWHEEL => {
            let ctrl = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
            let delta = get_wheel_delta_wparam(wparam) as i32;
            if ctrl {
                if delta != 0 {
                    let dir = if delta > 0 { 1isize } else { -1isize };
                    SendMessageW(parent, WM_RICHEDIT_ZOOM, 0, dir);
                }
                return 0;
            }
            if delta != 0 {
                let (lines, remainder) = accumulate_wheel_lines(state.wheel_accum.get(), delta);
                state.wheel_accum.set(remainder);
                if lines != 0 {
                    let before_line = get_first_visible_line(hwnd);
                    let before_y = get_scroll_pos(hwnd).y;
                    scroll_lines(hwnd, -lines);
                    if get_first_visible_line(hwnd) != before_line
                        || get_scroll_pos(hwnd).y != before_y
                    {
                        PostMessageW(parent, WM_RICHEDIT_SCROLLED, 0, 0);
                    }
                }
            }
            return 0;
        }
        WM_MOUSEMOVE => {
            if (wparam & MK_LBUTTON_FLAG) != 0 {
                let before_line = get_first_visible_line(hwnd);
                let res = CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam);
                if get_first_visible_line(hwnd) != before_line {
                    PostMessageW(parent, WM_RICHEDIT_SCROLLED, 0, 0);
                }
                return res;
            }
        }
        WM_VSCROLL => {
            let before_line = get_first_visible_line(hwnd);
            let res = CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam);
            if get_first_visible_line(hwnd) != before_line {
                PostMessageW(parent, WM_RICHEDIT_SCROLLED, 0, 0);
            }
            return res;
        }
        WM_RBUTTONUP => {
            SendMessageW(parent, WM_RICHEDIT_CONTEXT_MENU, 0, lparam);
            return 0;
        }
        windows_sys::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
            set_window_user_data(hwnd, 0);
            let _ = Box::from_raw(state_ptr);
            return CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam);
        }
        _ => {}
    }

    CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charformat2w_abi_size_is_116_bytes() {
        assert_eq!(size_of::<CharFormatW>(), 92);
        assert_eq!(size_of::<CharFormat2W>(), 116);
        assert_eq!(size_of::<CharRange>(), 8);
    }

    #[test]
    fn wheel_accumulator_handles_mouse_and_touchpad_deltas() {
        // Standard 120-unit mouse detent scrolls 3 lines with zero remainder.
        assert_eq!(accumulate_wheel_lines(0, -120), (-3, 0));
        assert_eq!(accumulate_wheel_lines(0, 120), (3, 0));

        // Sub-detent precision touchpad deltas accumulate until threshold (40).
        let (l1, r1) = accumulate_wheel_lines(0, -25);
        assert_eq!((l1, r1), (0, -25));
        let (l2, r2) = accumulate_wheel_lines(r1, -25);
        assert_eq!((l2, r2), (-1, -10));

        // Direction reversal discards stale remainder immediately.
        assert_eq!(accumulate_wheel_lines(r2, 40), (1, 0));
    }
}
