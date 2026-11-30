use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr;

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, CreateRoundRectRgn, EnumDisplayMonitors, GetMonitorInfoW, SetWindowRgn,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, FF_SWISS, FW_BOLD,
    FW_NORMAL, HDC, HFONT, HMONITOR, MONITORINFO, OUT_TT_PRECIS,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;

use crate::model::RectI;
use crate::win32::to_wide;

pub const BASE_DPI: u32 = 96;

pub fn get_window_dpi(hwnd: HWND) -> u32 {
    if hwnd.is_null() {
        return BASE_DPI;
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        BASE_DPI
    } else {
        dpi
    }
}

#[inline]
pub fn scale_px(logical_px: i32, dpi: u32) -> i32 {
    ((logical_px as i64 * dpi as i64) + (BASE_DPI as i64 / 2)) as i32 / BASE_DPI as i32
}

#[inline]
pub fn unscale_px(physical_px: i32, dpi: u32) -> i32 {
    if dpi == 0 {
        return physical_px;
    }
    ((physical_px as i64 * BASE_DPI as i64) + (dpi as i64 / 2)) as i32 / dpi as i32
}

/// Applies native Windows 11 DWM rounded corners (hardware anti-aliased + soft shadow).
/// Returns `true` on Windows 11+; on Windows 10 the caller falls back to a rounded GDI region.
pub fn apply_dwm_rounded_corners(hwnd: HWND) -> bool {
    let pref = DWMWCP_ROUND;
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const _ as *const c_void,
            std::mem::size_of_val(&pref) as u32,
        )
    };
    hr >= 0
}

/// Sets the native Windows 11 DWM window border color (`DWMWA_BORDER_COLOR = 34`) so the border
/// aligns seamlessly with DWM's rounded corners without double-edge artifacts.
/// Passing `None` hides the border cleanly using `DWMWA_COLOR_NONE` (`0xFFFF_FFFE`).
pub fn apply_dwm_border_color(hwnd: HWND, colorref: Option<u32>) -> bool {
    const DWMWA_BORDER_COLOR_ATTR: u32 = 34;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    let value = colorref.unwrap_or(DWMWA_COLOR_NONE);
    let hr = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR_ATTR,
            &value as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        )
    };
    hr >= 0
}

pub fn apply_fallback_round_region(hwnd: HWND, width: i32, height: i32, dpi: u32) {
    let radius = scale_px(14, dpi).max(8);
    unsafe {
        let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius);
        if !rgn.is_null() {
            // SetWindowRgn takes ownership of `rgn` when it succeeds.
            if SetWindowRgn(hwnd, rgn, 1) == 0 {
                windows_sys::Win32::Graphics::Gdi::DeleteObject(rgn);
            }
        }
    }
}

pub fn create_ui_font(point_size: f32, bold: bool, strikeout: bool, dpi: u32) -> HFONT {
    let height = -((point_size * dpi as f32 / 72.0).round() as i32);
    let face = to_wide("Microsoft YaHei UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_NORMAL as i32 },
            0,
            0,
            if strikeout { 1 } else { 0 },
            DEFAULT_CHARSET as u32,
            OUT_TT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH as u32) | (FF_SWISS as u32),
            face.as_ptr(),
        )
    }
}

pub fn enumerate_monitor_work_areas() -> Vec<RectI> {
    let mut monitors: Vec<RectI> = Vec::new();

    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data as *mut Vec<RectI>);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut info) != 0 {
            let r = RectI::new(
                info.rcWork.left,
                info.rcWork.top,
                info.rcWork.right,
                info.rcWork.bottom,
            );
            // Put primary monitor (MONITORINFOF_PRIMARY = 1) first so fallback uses primary.
            if (info.dwFlags & 1) != 0 {
                list.insert(0, r);
            } else {
                list.push(r);
            }
        }
        1
    }

    unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(callback),
            &mut monitors as *mut Vec<RectI> as LPARAM,
        );
    }

    if monitors.is_empty() {
        monitors.push(RectI::new(0, 0, 1280, 720));
    }
    monitors
}
