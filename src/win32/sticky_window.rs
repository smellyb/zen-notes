use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    GetStockObject, IntersectClipRect, InvalidateRect, LineTo, MoveToEx, Rectangle, RestoreDC,
    RoundRect, SaveDC, ScreenToClient, SelectObject, SetBkColor, SetBkMode, SetTextColor,
    DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, HBRUSH, HDC, HFONT, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT, VK_TAB,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallWindowProcW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, GetClientRect, GetCursorPos, GetWindowRect, KillTimer, LoadCursorW, MoveWindow,
    PostMessageW, RegisterClassExW, SendMessageW, SetCursor, SetForegroundWindow,
    SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow, TrackPopupMenuEx, CS_DBLCLKS,
    CS_HREDRAW, CS_VREDRAW, EN_CHANGE, EN_KILLFOCUS, ES_AUTOHSCROLL, HMENU, HTBOTTOM,
    HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE,
    IDC_SIZEWE, LWA_ALPHA, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, SW_SHOWNA,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_ACTIVATE, WM_CAPTURECHANGED, WM_CHAR,
    WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE,
    WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_PAINT, WM_PASTE, WM_RBUTTONUP, WM_SETCURSOR,
    WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSEXW, WNDPROC, WS_CHILD, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_DISABLED, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

use crate::model::{
    apply_span_edit, compute_table_col_edges, min_dimensions, normalize_font_size,
    normalize_opacity, now_millis, rebase_spans_after_text_change, selection_has_highlight,
    todo_stats, NoteType, NoteVariant, SpanEdit, StickyNoteData, TableData, TodoItem,
    WindowCapabilities, DEFAULT_FONT_SIZE, MAX_TABLE_COLS, MAX_TABLE_ROWS,
};
use crate::theme::{
    resolve_note_theme, resolve_todo_colors, NoteTheme, Rgb, BACKGROUND_PRESETS, BORDER_NONE_VALUE,
    BORDER_PRESETS, FONT_COLORS, HIGHLIGHT_COLORS, OPACITY_LEVELS, THEMES,
};
use crate::win32::dpi::{
    apply_dwm_border_color, apply_dwm_rounded_corners, apply_fallback_round_region,
    create_ui_font, enumerate_monitor_work_areas, get_window_dpi, scale_px, unscale_px,
};
use crate::win32::richedit::{
    apply_theme_and_spans, create_richedit_control, get_selection, get_text_scroll_info,
    paste_plain_text, read_clipboard_text, read_text, select_all, set_richedit_readonly,
    write_clipboard_text, write_text_and_spans, WM_RICHEDIT_CONTEXT_MENU, WM_RICHEDIT_SCROLLED,
    WM_RICHEDIT_TOGGLE_HIGHLIGHT, WM_RICHEDIT_ZOOM, WM_RICHEDIT_ZOOM_RESET,
};
use crate::win32::system::{confirm_question, pick_color_dialog};
use crate::win32::{
    get_wheel_delta_wparam, get_window_text, get_window_user_data, get_x_lparam, get_y_lparam,
    hiword, loword, set_window_proc, set_window_text, set_window_user_data, to_wide,
    WM_APP_NOTE_CHANGED, WM_APP_NOTE_DELETE, WM_APP_NOTE_FOCUSED,
};

const STICKY_CLASS_NAME: &str = "ZenNotesStickyWindowClass_v2";
const TOOLTIP_CLASS_NAME: &str = "ZenNotesTooltipClass_v2";
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
const EM_SETCUEBANNER_MSG: u32 = 0x1501;

const CTRL_ID_RICHEDIT: usize = 101;
const CTRL_ID_INLINE_EDIT: usize = 102;
const TOOLTIP_TIMER_ID: usize = 201;
const TOOLTIP_DELAY_MS: u32 = 380;

const WM_INLINE_EDIT_COMMIT: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 30;
const WM_INLINE_EDIT_CANCEL: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 31;
const WM_INLINE_EDIT_NAV: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 32;
const WM_INLINE_EDIT_PASTE_TSV: u32 =
    windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 33;

// Menu command IDs
const CMD_RENAME: u32 = 1001;
const CMD_ADD_TODO: u32 = 1002;
const CMD_MODE_TEXT: u32 = 1003;
const CMD_MODE_TODO: u32 = 1004;
const CMD_DELETE_NOTE: u32 = 1005;
const CMD_CLEAR_COMPLETED_TODOS: u32 = 1006;
const CMD_MODE_TABLE: u32 = 1007;
const CMD_TABLE_ADD_ROW: u32 = 1008;
const CMD_TABLE_ADD_COL: u32 = 1009;
const CMD_TABLE_TOGGLE_HEADER: u32 = 1010;
const CMD_TABLE_COPY_TSV: u32 = 1011;

const CMD_HIGHLIGHT_BASE: u32 = 1100;
const CMD_HIGHLIGHT_CLEAR: u32 = 1150;
const CMD_FONT_DEFAULT: u32 = 1200;
const CMD_FONT_BASE: u32 = 1201;
const CMD_FONT_CUSTOM: u32 = 1250;
const CMD_FORMAT_CLEAR: u32 = 1260;

const CMD_THEME_BASE: u32 = 1300;
const CMD_OPACITY_BASE: u32 = 1400;

const CMD_EDIT_CUT: u32 = 1501;
const CMD_EDIT_COPY: u32 = 1502;
const CMD_EDIT_PASTE: u32 = 1503;
const CMD_EDIT_SELECT_ALL: u32 = 1504;

const CMD_BORDER_DEFAULT: u32 = 1600;
const CMD_BORDER_NONE: u32 = 1601;
const CMD_BORDER_CUSTOM: u32 = 1602;
const CMD_BORDER_PRESET_BASE: u32 = 1610;

const CMD_BG_DEFAULT: u32 = 1630;
const CMD_BG_CUSTOM: u32 = 1631;
const CMD_BG_PRESET_BASE: u32 = 1640;

const CMD_HEADER_DEFAULT: u32 = 1660;
const CMD_HEADER_MATCH_BG: u32 = 1661;
const CMD_HEADER_CUSTOM: u32 = 1662;

const CMD_TEXT_DEFAULT: u32 = 1670;
const CMD_TEXT_CUSTOM: u32 = 1671;

const CMD_ACCENT_DEFAULT: u32 = 1680;
const CMD_ACCENT_CUSTOM: u32 = 1681;

const CMD_RESET_CUSTOM_COLORS: u32 = 1690;

const CMD_TODO_FONT_DEFAULT: u32 = 2100;
const CMD_TODO_FONT_BASE: u32 = 2101;
const CMD_TODO_FONT_CUSTOM: u32 = 2150;
const CMD_TODO_HL_BASE: u32 = 2200;
const CMD_TODO_HL_CLEAR: u32 = 2250;
const CMD_TODO_CLEAR_ALL: u32 = 2260;
const CMD_TODO_EDIT_TEXT: u32 = 2270;
const CMD_TODO_DELETE: u32 = 2271;
const CMD_TODO_CLEAR_COMPLETED: u32 = 2272;

const CMD_CELL_EDIT: u32 = 2301;
const CMD_CELL_INSERT_ROW_ABOVE: u32 = 2302;
const CMD_CELL_INSERT_ROW_BELOW: u32 = 2303;
const CMD_CELL_DELETE_ROW: u32 = 2304;
const CMD_CELL_INSERT_COL_LEFT: u32 = 2305;
const CMD_CELL_INSERT_COL_RIGHT: u32 = 2306;
const CMD_CELL_DELETE_COL: u32 = 2307;
const CMD_CELL_TOGGLE_HEADER: u32 = 2308;
const CMD_CELL_RESET_WIDTHS: u32 = 2309;
const CMD_CELL_PASTE_TSV: u32 = 2310;
const CMD_CELL_COPY_TSV: u32 = 2311;
const CMD_CELL_FONT_DEFAULT: u32 = 2320;
const CMD_CELL_FONT_BASE: u32 = 2321;
const CMD_CELL_FONT_CUSTOM: u32 = 2360;
const CMD_CELL_HL_BASE: u32 = 2370;
const CMD_CELL_HL_CLEAR: u32 = 2390;
const CMD_CELL_CLEAR_FORMAT: u32 = 2391;

const HEADER_HEIGHT_LOGICAL: i32 = 36;
const TODO_ROW_HEIGHT_LOGICAL: i32 = 28;
const TABLE_ROW_HEIGHT_LOGICAL: i32 = 26;
const TABLE_FOOTER_HEIGHT_LOGICAL: i32 = 24;
const RESIZE_BORDER_LOGICAL: i32 = 6;
const CONTENT_PAD_X_LOGICAL: i32 = 12;
const CONTENT_PAD_Y_LOGICAL: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeaderButtonId {
    AddTodo,
    Collapse,
    Variant,
    Lock,
    Pin,
    More,
}

#[derive(Clone, Copy)]
struct ButtonRect {
    id: HeaderButtonId,
    rect: RECT,
}

struct TooltipState {
    text: String,
    bg: Rgb,
    fg: Rgb,
    border: Rgb,
    font: HFONT,
    use_dwm_border: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InlineEditMode {
    Title,
    NewTodo,
    EditTodo(usize),
    EditTableCell(usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableFooterAction {
    AddRow,
    AddCol,
}

#[derive(Clone, Copy)]
struct ColDragState {
    col_idx: usize,
    start_x: i32,
    left_w: f32,
    right_w: f32,
    total_px: i32,
    total_weight: f32,
}

struct InlineEditSubclass {
    prev_proc: isize,
    parent: HWND,
    is_table_cell: bool,
}

struct FontSet {
    title: HFONT,
    header_btn: HFONT,
    stats: HFONT,
    todo: HFONT,
    todo_done: HFONT,
    table_header: HFONT,
    table_cell: HFONT,
    hint: HFONT,
}

impl FontSet {
    fn new(dpi: u32) -> Self {
        Self {
            title: create_ui_font(9.5, true, false, dpi),
            header_btn: create_ui_font(8.5, false, false, dpi),
            stats: create_ui_font(8.5, true, false, dpi),
            todo: create_ui_font(9.0, false, false, dpi),
            todo_done: create_ui_font(9.0, false, true, dpi),
            table_header: create_ui_font(8.8, true, false, dpi),
            table_cell: create_ui_font(8.8, false, false, dpi),
            hint: create_ui_font(8.5, false, false, dpi),
        }
    }

    fn destroy(&mut self) {
        unsafe {
            for f in [
                self.title,
                self.header_btn,
                self.stats,
                self.todo,
                self.todo_done,
                self.table_header,
                self.table_cell,
                self.hint,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
        self.title = ptr::null_mut();
        self.header_btn = ptr::null_mut();
        self.stats = ptr::null_mut();
        self.todo = ptr::null_mut();
        self.todo_done = ptr::null_mut();
        self.table_header = ptr::null_mut();
        self.table_cell = ptr::null_mut();
        self.hint = ptr::null_mut();
    }
}

pub struct StickyWindowState {
    pub host_hwnd: HWND,
    pub hinstance: HINSTANCE,
    pub note: StickyNoteData,
    pub dpi: u32,
    pub use_dwm_corners: bool,
    pub use_dwm_border: bool,
    pub allow_close: bool,
    pub is_syncing_ui: bool,
    pub richedit_hwnd: HWND,
    pub inline_edit_hwnd: HWND,
    inline_edit_mode: Option<InlineEditMode>,
    inline_edit_bg_brush: HBRUSH,
    fonts: FontSet,
    header_buttons: Vec<ButtonRect>,
    hovered_header_btn: Option<HeaderButtonId>,
    hovered_todo_row: Option<usize>,
    hovered_todo_checkbox: Option<usize>,
    hovered_todo_delete: Option<usize>,
    hovered_table_cell: Option<(usize, usize)>,
    hovered_table_action: Option<TableFooterAction>,
    hovered_col_divider: Option<usize>,
    dragging_col_divider: Option<ColDragState>,
    tooltip_hwnd: HWND,
    tooltip_for_btn: Option<HeaderButtonId>,
    tracking_mouse: bool,
    todo_scroll_y: i32,
    table_scroll_y: i32,
    last_highlight_hex: String,
}

impl StickyWindowState {
    fn destroy_gdi(&mut self) {
        self.fonts.destroy();
        if !self.inline_edit_bg_brush.is_null() {
            unsafe {
                DeleteObject(self.inline_edit_bg_brush);
            }
            self.inline_edit_bg_brush = ptr::null_mut();
        }
        if !self.tooltip_hwnd.is_null() {
            unsafe {
                DestroyWindow(self.tooltip_hwnd);
            }
            self.tooltip_hwnd = ptr::null_mut();
        }
    }

    fn inline_edit_colors(&self) -> (Rgb, Rgb) {
        let (theme, _) = resolve_effective_theme(&self.note);
        match self.inline_edit_mode {
            Some(InlineEditMode::Title) => {
                (contrasting_text_on(theme.header, theme.text), theme.header)
            }
            Some(InlineEditMode::EditTableCell(r, c)) => {
                let table = self.note.table.as_ref();
                let has_header = table.is_some_and(|t| t.has_header);
                let is_header = r == 0 && has_header;
                let start_scroll = if has_header { 1 } else { 0 };
                let base_bg = if is_header {
                    theme.header.blend(theme.background, 0.32)
                } else if r.saturating_sub(start_scroll) % 2 == 1 {
                    theme.background.blend(theme.text, 0.035)
                } else {
                    theme.background
                };
                if let Some(cell) = table.and_then(|t| t.rows.get(r)).and_then(|row| row.get(c)) {
                    let (fg, hl) = resolve_todo_colors(
                        false,
                        cell.color.as_deref(),
                        cell.highlight.as_deref(),
                        &theme,
                    );
                    let bg = hl.unwrap_or(base_bg);
                    (contrasting_text_on(bg, fg), bg)
                } else {
                    (contrasting_text_on(base_bg, theme.text), base_bg)
                }
            }
            _ => (contrasting_text_on(theme.background, theme.text), theme.background),
        }
    }

    fn rebuild_inline_brush(&mut self) {
        if !self.inline_edit_bg_brush.is_null() {
            unsafe {
                DeleteObject(self.inline_edit_bg_brush);
            }
        }
        let (_, bg) = self.inline_edit_colors();
        self.inline_edit_bg_brush = unsafe { CreateSolidBrush(bg.to_colorref()) };
    }
}

fn resolve_effective_theme(note: &StickyNoteData) -> (NoteTheme, bool) {
    resolve_note_theme(
        &note.color,
        note.background_color.as_deref(),
        note.header_color.as_deref(),
        note.border_color.as_deref(),
        note.text_color.as_deref(),
        note.accent_color.as_deref(),
    )
}

fn contrasting_text_on(surface: Rgb, preferred: Rgb) -> Rgb {
    if surface.is_light() == preferred.is_light() {
        if surface.is_light() {
            Rgb::new(24, 24, 27)
        } else {
            Rgb::new(244, 244, 245)
        }
    } else {
        preferred
    }
}

pub fn register_sticky_window_class(hinstance: HINSTANCE) -> Result<(), String> {
    let class_name = to_wide(STICKY_CLASS_NAME);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
        lpfnWndProc: Some(sticky_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: ptr::null_mut(),
    };

    let atom = unsafe { RegisterClassExW(&wc) };
    if atom == 0 {
        return Err("注册便签窗口类失败".to_string());
    }

    let tip_class = to_wide(TOOLTIP_CLASS_NAME);
    let tip_wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(tooltip_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: tip_class.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    unsafe {
        RegisterClassExW(&tip_wc);
    }

    Ok(())
}

pub fn create_sticky_window(
    host_hwnd: HWND,
    hinstance: HINSTANCE,
    mut note: StickyNoteData,
) -> Result<HWND, String> {
    let (min_w, min_h) = min_dimensions(note.variant);
    note.width = note.width.max(min_w);
    note.height = note.height.max(min_h);
    note.opacity = normalize_opacity(note.opacity);

    let class_name = to_wide(STICKY_CLASS_NAME);
    let title_w = to_wide(&note.title);
    let ex_style = WS_EX_LAYERED
        | WS_EX_TOOLWINDOW
        | if note.is_pinned { WS_EX_TOPMOST } else { 0 };
    let style = WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;

    let initial_h = if note.is_collapsed {
        HEADER_HEIGHT_LOGICAL + 2
    } else {
        note.height
    };

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            title_w.as_ptr(),
            style,
            note.x,
            note.y,
            note.width,
            initial_h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };

    if hwnd.is_null() {
        return Err("创建便签窗口失败".to_string());
    }

    let dpi = get_window_dpi(hwnd);
    let phys_w = scale_px(note.width, dpi);
    let phys_h = scale_px(initial_h, dpi);
    let use_dwm_corners = apply_dwm_rounded_corners(hwnd);
    let (initial_theme, show_border) = resolve_effective_theme(&note);
    let border_opt = if show_border {
        Some(initial_theme.border.to_colorref())
    } else {
        None
    };
    let use_dwm_border = use_dwm_corners && apply_dwm_border_color(hwnd, border_opt);

    let richedit_hwnd = create_richedit_control(hwnd, hinstance, CTRL_ID_RICHEDIT);

    let state = RefCell::new(StickyWindowState {
        host_hwnd,
        hinstance,
        note,
        dpi,
        use_dwm_corners,
        use_dwm_border,
        allow_close: false,
        is_syncing_ui: true,
        richedit_hwnd,
        inline_edit_hwnd: ptr::null_mut(),
        inline_edit_mode: None,
        inline_edit_bg_brush: ptr::null_mut(),
        fonts: FontSet::new(dpi),
        header_buttons: Vec::new(),
        hovered_header_btn: None,
        hovered_todo_row: None,
        hovered_todo_checkbox: None,
        hovered_todo_delete: None,
        hovered_table_cell: None,
        hovered_table_action: None,
        hovered_col_divider: None,
        dragging_col_divider: None,
        tooltip_hwnd: ptr::null_mut(),
        tooltip_for_btn: None,
        tracking_mouse: false,
        todo_scroll_y: 0,
        table_scroll_y: 0,
        last_highlight_hex: HIGHLIGHT_COLORS[0].rgb.to_hex(),
    });

    let raw = Box::into_raw(Box::new(state));
    unsafe {
        set_window_user_data(hwnd, raw as isize);
        SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            phys_w,
            phys_h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }

    sync_window_visuals(hwnd);

    with_state_mut(hwnd, |st| {
        st.is_syncing_ui = false;
    });

    unsafe {
        ShowWindow(hwnd, SW_SHOWNA);
    }

    Ok(hwnd)
}

fn with_state<R>(hwnd: HWND, f: impl FnOnce(&StickyWindowState) -> R) -> Option<R> {
    let ptr = unsafe { get_window_user_data(hwnd) as *const RefCell<StickyWindowState> };
    if ptr.is_null() {
        return None;
    }
    let cell = unsafe { &*ptr };
    let guard = cell.try_borrow().ok()?;
    Some(f(&guard))
}

fn with_state_mut<R>(hwnd: HWND, f: impl FnOnce(&mut StickyWindowState) -> R) -> Option<R> {
    let ptr = unsafe { get_window_user_data(hwnd) as *const RefCell<StickyWindowState> };
    if ptr.is_null() {
        return None;
    }
    let cell = unsafe { &*ptr };
    let mut guard = cell.try_borrow_mut().ok()?;
    Some(f(&mut guard))
}

pub fn clone_note_data(hwnd: HWND) -> Option<StickyNoteData> {
    with_state(hwnd, |st| st.note.clone())
}

pub fn set_note_locked(hwnd: HWND, locked: bool) {
    commit_active_inline_edit(hwnd);
    with_state_mut(hwnd, |st| {
        st.note.is_locked = locked;
        st.note.updated_at = now_millis();
    });
    sync_window_visuals(hwnd);
}

pub fn set_note_z_index(hwnd: HWND, z_index: i32) {
    with_state_mut(hwnd, |st| {
        st.note.z_index = z_index;
    });
}

pub fn begin_quick_edit(hwnd: HWND) {
    let info = with_state(hwnd, |st| {
        (
            WindowCapabilities::from_note(&st.note),
            st.note.note_type,
            st.richedit_hwnd,
        )
    });
    let Some((caps, note_type, richedit)) = info else {
        return;
    };
    if !caps.can_edit_body {
        return;
    }
    unsafe {
        SetForegroundWindow(hwnd);
    }
    match note_type {
        NoteType::Todo => start_inline_edit(hwnd, InlineEditMode::NewTodo),
        NoteType::Table => {
            let start_row = with_state(hwnd, |st| {
                st.note
                    .table
                    .as_ref()
                    .map(|t| if t.has_header && t.row_count() > 1 { 1 } else { 0 })
                    .unwrap_or(0)
            })
            .unwrap_or(0);
            start_inline_edit(hwnd, InlineEditMode::EditTableCell(start_row, 0));
        }
        NoteType::Text => {
            unsafe {
                SetFocus(richedit);
            }
            select_all(richedit);
        }
    }
}

pub fn commit_active_inline_edit(hwnd: HWND) {
    finish_inline_edit(hwnd, true, false);
}

pub fn force_close_window(hwnd: HWND) {
    hide_header_tooltip(hwnd);
    commit_active_inline_edit(hwnd);
    with_state_mut(hwnd, |st| {
        st.allow_close = true;
    });
    unsafe {
        DestroyWindow(hwnd);
    }
}

pub fn bring_window_to_front(hwnd: HWND) {
    let pinned = with_state(hwnd, |st| st.note.is_pinned).unwrap_or(false);
    unsafe {
        ShowWindow(hwnd, SW_SHOWNA);
        SetWindowPos(
            hwnd,
            if pinned { HWND_TOPMOST } else { HWND_TOP },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

fn notify_host(hwnd: HWND, msg: u32) {
    let host = with_state(hwnd, |st| st.host_hwnd);
    if let Some(host_hwnd) = host {
        if !host_hwnd.is_null() {
            unsafe {
                PostMessageW(host_hwnd, msg, hwnd as WPARAM, 0);
            }
        }
    }
}

fn mark_changed(hwnd: HWND) {
    with_state_mut(hwnd, |st| {
        st.note.updated_at = now_millis();
    });
    notify_host(hwnd, WM_APP_NOTE_CHANGED);
}

fn sync_window_visuals(hwnd: HWND) {
    let snapshot = with_state_mut(hwnd, |st| {
        st.is_syncing_ui = true;
        let caps = WindowCapabilities::from_note(&st.note);
        let (theme, show_border) = resolve_effective_theme(&st.note);
        let alpha = (normalize_opacity(st.note.opacity) * 255.0).round() as u8;
        let font_pt = st.note.font_size.unwrap_or(DEFAULT_FONT_SIZE);
        (
            caps,
            theme,
            show_border,
            alpha,
            font_pt,
            st.note.is_pinned,
            st.note.is_collapsed,
            st.note.note_type,
            st.note.content.clone(),
            st.note.spans.clone(),
            st.richedit_hwnd,
            st.dpi,
            st.use_dwm_corners,
        )
    });

    let Some((
        caps,
        theme,
        show_border,
        alpha,
        font_pt,
        is_pinned,
        is_collapsed,
        note_type,
        content,
        spans,
        richedit,
        dpi,
        use_dwm,
    )) = snapshot
    else {
        return;
    };

    if use_dwm {
        let border_opt = if show_border {
            Some(theme.border.to_colorref())
        } else {
            None
        };
        let ok = apply_dwm_border_color(hwnd, border_opt);
        with_state_mut(hwnd, |st| {
            st.use_dwm_border = ok;
        });
    }

    unsafe {
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
        SetWindowPos(
            hwnd,
            if is_pinned { HWND_TOPMOST } else { HWND_NOTOPMOST },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    set_richedit_readonly(richedit, !caps.can_edit_body);
    let show_richedit = !is_collapsed && note_type == NoteType::Text;
    unsafe {
        ShowWindow(richedit, if show_richedit { SW_SHOW } else { SW_HIDE });
    }
    if show_richedit {
        write_text_and_spans(richedit, &content, &spans, &theme, font_pt);
    }

    layout_children(hwnd, dpi, use_dwm);

    with_state_mut(hwnd, |st| {
        st.is_syncing_ui = false;
    });

    unsafe {
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

fn layout_children(hwnd: HWND, dpi: u32, use_dwm: bool) {
    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;

    if !use_dwm && w > 0 && h > 0 {
        apply_fallback_round_region(hwnd, w, h, dpi);
    }

    let info = with_state_mut(hwnd, |st| {
        st.header_buttons = compute_header_buttons(&st.note, w, dpi);
        let max_scroll = compute_max_todo_scroll(&st.note, h, dpi);
        st.todo_scroll_y = st.todo_scroll_y.clamp(0, max_scroll);
        let max_table_scroll = compute_max_table_scroll(&st.note, h, dpi);
        st.table_scroll_y = st.table_scroll_y.clamp(0, max_table_scroll);
        (st.richedit_hwnd, st.note.is_collapsed, st.note.note_type)
    });

    let Some((richedit, is_collapsed, note_type)) = info else {
        return;
    };

    if !is_collapsed && note_type == NoteType::Text && !richedit.is_null() {
        let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
        let pad_x = scale_px(CONTENT_PAD_X_LOGICAL, dpi);
        let pad_top = scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
        let pad_bottom = scale_px(14, dpi);
        let rx = pad_x;
        let ry = header_h + pad_top;
        let rw = (w - pad_x * 2).max(20);
        let rh = (h - ry - pad_bottom).max(20);
        unsafe {
            MoveWindow(richedit, rx, ry, rw, rh, 1);
        }
    }
}

fn compute_header_buttons(note: &StickyNoteData, client_w: i32, dpi: u32) -> Vec<ButtonRect> {
    let caps = WindowCapabilities::from_note(note);
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let btn_h = scale_px(24, dpi);
    let top = (header_h - btn_h) / 2;
    let gap = scale_px(2, dpi);
    let mut right = client_w - scale_px(8, dpi);

    let mut items: Vec<(HeaderButtonId, i32)> = vec![
        (HeaderButtonId::More, scale_px(24, dpi)),
        (HeaderButtonId::Pin, scale_px(24, dpi)),
        (HeaderButtonId::Lock, scale_px(24, dpi)),
        (HeaderButtonId::Variant, scale_px(36, dpi)),
        (HeaderButtonId::Collapse, scale_px(22, dpi)),
    ];
    if caps.show_add_todo_button || caps.show_add_table_row_button {
        items.push((HeaderButtonId::AddTodo, scale_px(22, dpi)));
    }

    let mut out = Vec::with_capacity(items.len());
    for (id, w) in items {
        let left = right - w;
        out.push(ButtonRect {
            id,
            rect: RECT {
                left,
                top,
                right,
                bottom: top + btn_h,
            },
        });
        right = left - gap;
    }
    out
}

fn compute_max_todo_scroll(note: &StickyNoteData, client_h: i32, dpi: u32) -> i32 {
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let pad_top = scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
    let pad_bottom = scale_px(14, dpi);
    let viewport_h = (client_h - header_h - pad_top - pad_bottom).max(1);
    let row_h = scale_px(TODO_ROW_HEIGHT_LOGICAL, dpi);
    let extra_rows = if note.is_locked { 0 } else { 1 };
    let total_h = (note.todos.len() as i32 + extra_rows) * row_h;
    (total_h - viewport_h).max(0)
}

struct TableMetrics {
    table_left: i32,
    table_right: i32,
    body_top: i32,
    body_bottom: i32,
    scroll_top: i32,
    row_h: i32,
    footer_h: i32,
    start_scroll_row: usize,
    max_scroll: i32,
    col_edges: Vec<i32>,
}

fn compute_max_table_scroll(note: &StickyNoteData, client_h: i32, dpi: u32) -> i32 {
    let Some(table) = note.table.as_ref() else {
        return 0;
    };
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let pad_top = scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
    let body_top = header_h + pad_top;
    let body_bottom = (client_h - scale_px(12, dpi)).max(body_top + 1);
    let row_h = scale_px(TABLE_ROW_HEIGHT_LOGICAL, dpi);
    let pinned_h = if table.has_header && table.row_count() > 0 {
        row_h
    } else {
        0
    };
    let scroll_rows = if table.has_header {
        table.row_count().saturating_sub(1)
    } else {
        table.row_count()
    };
    let footer_h = if note.is_locked {
        0
    } else {
        scale_px(TABLE_FOOTER_HEIGHT_LOGICAL, dpi)
    };
    let viewport_h = (body_bottom - (body_top + pinned_h)).max(1);
    let total_h = scroll_rows as i32 * row_h + footer_h;
    (total_h - viewport_h).max(0)
}

fn compute_table_metrics(
    note: &StickyNoteData,
    table: &TableData,
    client_w: i32,
    client_h: i32,
    dpi: u32,
) -> TableMetrics {
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let pad_x = scale_px(CONTENT_PAD_X_LOGICAL, dpi);
    let pad_top = scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
    let body_top = header_h + pad_top;
    let body_bottom = (client_h - scale_px(12, dpi)).max(body_top + 1);
    let row_h = scale_px(TABLE_ROW_HEIGHT_LOGICAL, dpi);
    let has_pinned = table.has_header && table.row_count() > 0;
    let scroll_top = body_top + if has_pinned { row_h } else { 0 };
    let footer_h = if note.is_locked {
        0
    } else {
        scale_px(TABLE_FOOTER_HEIGHT_LOGICAL, dpi)
    };
    let max_scroll = compute_max_table_scroll(note, client_h, dpi);
    let scrollbar_reserve = if max_scroll > 0 { scale_px(8, dpi) } else { 0 };
    let table_left = pad_x;
    let table_right = (client_w - pad_x - scrollbar_reserve).max(table_left + 40);
    let col_edges = compute_table_col_edges(&table.col_weights, table_left, table_right - table_left);

    TableMetrics {
        table_left,
        table_right,
        body_top,
        body_bottom,
        scroll_top,
        row_h,
        footer_h,
        start_scroll_row: if has_pinned { 1 } else { 0 },
        max_scroll,
        col_edges,
    }
}

fn pt_in_rect(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn paint_window(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = unsafe { zeroed() };
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_null() {
        return;
    }

    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);

    unsafe {
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, mem_bmp);

        let _ = with_state(hwnd, |st| {
            draw_sticky_contents(mem_dc, st, w, h);
        });

        BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(mem_bmp);
        DeleteDC(mem_dc);
        EndPaint(hwnd, &ps);
    }
}

unsafe fn draw_sticky_contents(hdc: HDC, st: &StickyWindowState, w: i32, h: i32) {
    let (theme, show_border) = resolve_effective_theme(&st.note);
    let header_fg = contrasting_text_on(theme.header, theme.text);
    let caps = WindowCapabilities::from_note(&st.note);
    let dpi = st.dpi;
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);

    // 1. Background
    let bg_brush = CreateSolidBrush(theme.background.to_colorref());
    let full_rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    FillRect(hdc, &full_rc, bg_brush);
    DeleteObject(bg_brush);

    // 2. Header bar + subtle bottom divider when expanded and distinct from body
    let header_brush = CreateSolidBrush(theme.header.to_colorref());
    let header_rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: header_h.min(h),
    };
    FillRect(hdc, &header_rc, header_brush);
    DeleteObject(header_brush);

    if !st.note.is_collapsed && h > header_h && theme.header != theme.background {
        let div_rgb = if show_border {
            theme.header.blend(theme.border, 0.22)
        } else {
            theme.header.blend(header_fg, 0.14)
        };
        let div_pen = CreatePen(PS_SOLID, 1, div_rgb.to_colorref());
        let old_p = SelectObject(hdc, div_pen);
        MoveToEx(hdc, 0, header_h - 1, ptr::null_mut());
        LineTo(hdc, w, header_h - 1);
        SelectObject(hdc, old_p);
        DeleteObject(div_pen);
    }

    SetBkMode(hdc, TRANSPARENT as i32);

    // 3. Header buttons
    let buttons_left = st
        .header_buttons
        .iter()
        .map(|b| b.rect.left)
        .min()
        .unwrap_or(w - scale_px(10, dpi));

    let old_font = SelectObject(hdc, st.fonts.header_btn);
    for btn in &st.header_buttons {
        let enabled = match btn.id {
            HeaderButtonId::Collapse => caps.can_collapse,
            HeaderButtonId::Variant => caps.can_toggle_variant,
            HeaderButtonId::More => caps.can_open_menu,
            HeaderButtonId::AddTodo => caps.show_add_todo_button || caps.show_add_table_row_button,
            HeaderButtonId::Lock | HeaderButtonId::Pin => true,
        };

        if st.hovered_header_btn == Some(btn.id) && enabled {
            let hover_rgb = theme.header.blend(header_fg, 0.14);
            let h_brush = CreateSolidBrush(hover_rgb.to_colorref());
            let h_pen = CreatePen(PS_SOLID, 1, hover_rgb.to_colorref());
            let old_b = SelectObject(hdc, h_brush);
            let old_p = SelectObject(hdc, h_pen);
            let rad = scale_px(6, dpi);
            RoundRect(
                hdc,
                btn.rect.left,
                btn.rect.top,
                btn.rect.right,
                btn.rect.bottom,
                rad,
                rad,
            );
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            DeleteObject(h_brush);
            DeleteObject(h_pen);
        }

        let fg = if !enabled {
            header_fg.blend(theme.header, 0.58)
        } else if (btn.id == HeaderButtonId::Lock && st.note.is_locked)
            || (btn.id == HeaderButtonId::Pin && st.note.is_pinned)
            || (btn.id == HeaderButtonId::Collapse && st.note.is_collapsed)
        {
            theme.accent
        } else {
            header_fg
        };
        SetTextColor(hdc, fg.to_colorref());

        let label = match btn.id {
            HeaderButtonId::AddTodo => "+",
            HeaderButtonId::Collapse => {
                if st.note.is_collapsed {
                    "▸"
                } else {
                    "▾"
                }
            }
            HeaderButtonId::Variant => match st.note.variant {
                NoteVariant::Strip => "长条",
                NoteVariant::Card => "卡片",
            },
            HeaderButtonId::Lock => {
                if st.note.is_locked {
                    "锁"
                } else {
                    "开"
                }
            }
            HeaderButtonId::Pin => {
                if st.note.is_pinned {
                    "顶"
                } else {
                    "浮"
                }
            }
            HeaderButtonId::More => "···",
        };
        let mut r = btn.rect;
        let wide = to_wide(label);
        DrawTextW(
            hdc,
            wide.as_ptr(),
            -1,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }

    // 4. Todo progress or Table dimension stats in header
    let mut title_right = buttons_left - scale_px(6, dpi);
    let header_stats = match st.note.note_type {
        NoteType::Todo => {
            let (_, _, _, s) = todo_stats(&st.note.todos);
            s
        }
        NoteType::Table => st
            .note
            .table
            .as_ref()
            .map(|t| format!("{}×{}", t.row_count(), t.col_count()))
            .unwrap_or_default(),
        NoteType::Text => String::new(),
    };
    if !header_stats.is_empty() {
        SelectObject(hdc, st.fonts.stats);
        let stats_fg = contrasting_text_on(theme.header, theme.sub_text);
        SetTextColor(hdc, stats_fg.to_colorref());
        let stats_w = if st.note.note_type == NoteType::Table {
            scale_px(44, dpi)
        } else {
            scale_px(76, dpi)
        };
        let mut stats_rc = RECT {
            left: (title_right - stats_w).max(scale_px(80, dpi)),
            top: 0,
            right: title_right,
            bottom: header_h,
        };
        let wide = to_wide(&header_stats);
        DrawTextW(
            hdc,
            wide.as_ptr(),
            -1,
            &mut stats_rc,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        title_right = stats_rc.left - scale_px(6, dpi);
    }

    // 5. Title text (unless currently editing title inline)
    if st.inline_edit_mode != Some(InlineEditMode::Title) {
        SelectObject(hdc, st.fonts.title);
        SetTextColor(hdc, header_fg.to_colorref());
        let mut title_rc = RECT {
            left: scale_px(12, dpi),
            top: 0,
            right: title_right.max(scale_px(40, dpi)),
            bottom: header_h,
        };
        let title_str = if st.note.title.is_empty() {
            "无标题便签"
        } else {
            &st.note.title
        };
        let wide = to_wide(title_str);
        DrawTextW(
            hdc,
            wide.as_ptr(),
            -1,
            &mut title_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }

    // 6. Body: Todo list, lightweight Table, or subtle text-mode scrollbar thumb
    if !st.note.is_collapsed {
        match st.note.note_type {
            NoteType::Todo => draw_todo_list(hdc, st, w, h),
            NoteType::Table => draw_table(hdc, st, w, h),
            NoteType::Text => draw_text_scrollbar(hdc, st, w, h),
        }
    }

    // 7. Diagonal 6-dot resize grip
    if caps.show_resize_grip {
        let grip_color = theme.sub_text.blend(theme.background, 0.35);
        let brush = CreateSolidBrush(grip_color.to_colorref());
        let pen = CreatePen(PS_SOLID, 1, grip_color.to_colorref());
        let ob = SelectObject(hdc, brush);
        let op = SelectObject(hdc, pen);
        let dot = scale_px(3, dpi).max(2);
        let step = scale_px(4, dpi).max(3);
        let base_x = w - scale_px(6, dpi);
        let base_y = h - scale_px(6, dpi);
        let offsets = [
            (0, 0),
            (-step, 0),
            (0, -step),
            (-step * 2, 0),
            (-step, -step),
            (0, -step * 2),
        ];
        for (ox, oy) in offsets {
            let cx = base_x + ox;
            let cy = base_y + oy;
            Ellipse(hdc, cx - dot / 2, cy - dot / 2, cx + dot / 2 + 1, cy + dot / 2 + 1);
        }
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(brush);
        DeleteObject(pen);
    }

    // 8. Fallback border for Windows 10 (Windows 11 uses native DWMWA_BORDER_COLOR)
    if show_border && !st.use_dwm_border {
        let border_w = scale_px(2, dpi).max(1);
        let border_pen = CreatePen(PS_SOLID, border_w, theme.border.to_colorref());
        let null_brush = GetStockObject(NULL_BRUSH);
        let ob = SelectObject(hdc, null_brush);
        let op = SelectObject(hdc, border_pen);
        let r = if st.use_dwm_corners {
            scale_px(10, dpi)
        } else {
            scale_px(14, dpi)
        };
        RoundRect(hdc, 1, 1, w - 1, h - 1, r, r);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(border_pen);
    }

    SelectObject(hdc, old_font);
}

unsafe fn draw_todo_list(hdc: HDC, st: &StickyWindowState, w: i32, h: i32) {
    let (theme, _) = resolve_effective_theme(&st.note);
    let dpi = st.dpi;
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let pad_x = scale_px(CONTENT_PAD_X_LOGICAL, dpi);
    let pad_top = scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
    let body_top = header_h + pad_top;
    let body_bottom = h - scale_px(12, dpi);
    let row_h = scale_px(TODO_ROW_HEIGHT_LOGICAL, dpi);

    if st.note.todos.is_empty() && st.inline_edit_mode != Some(InlineEditMode::NewTodo) {
        SelectObject(hdc, st.fonts.hint);
        SetTextColor(hdc, theme.sub_text.to_colorref());
        let mut empty_rc = RECT {
            left: pad_x,
            top: body_top,
            right: w - pad_x,
            bottom: body_bottom,
        };
        let hint = to_wide("点击此处或 + 添加待办 · 双击文字可编辑 · 右键可改色");
        DrawTextW(
            hdc,
            hint.as_ptr(),
            -1,
            &mut empty_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        return;
    }

    let max_scroll = compute_max_todo_scroll(&st.note, h, dpi);
    let scrollbar_reserve = if max_scroll > 0 { scale_px(8, dpi) } else { 0 };
    let content_right = w - pad_x - scrollbar_reserve;
    let box_sz = scale_px(14, dpi);
    let del_w = scale_px(22, dpi);

    // Clip todo rows cleanly within the scrollable body viewport
    let saved_dc = SaveDC(hdc);
    IntersectClipRect(hdc, 0, body_top, w, body_bottom);

    for (idx, item) in st.note.todos.iter().enumerate() {
        let y = body_top + (idx as i32) * row_h - st.todo_scroll_y;
        if y + row_h < body_top || y > body_bottom {
            continue;
        }

        // Hover row background
        if st.hovered_todo_row == Some(idx) {
            let hover_bg = theme.background.blend(theme.text, 0.06);
            let hb = CreateSolidBrush(hover_bg.to_colorref());
            let hp = CreatePen(PS_SOLID, 1, hover_bg.to_colorref());
            let ob = SelectObject(hdc, hb);
            let op = SelectObject(hdc, hp);
            let rad = scale_px(5, dpi);
            RoundRect(
                hdc,
                pad_x - scale_px(4, dpi),
                y + 1,
                content_right + scale_px(4, dpi),
                y + row_h - 1,
                rad,
                rad,
            );
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(hb);
            DeleteObject(hp);
        }

        // Checkbox square (accent border on hover)
        let cb_left = pad_x;
        let cb_top = y + (row_h - box_sz) / 2;
        let cb_right = cb_left + box_sz;
        let cb_bottom = cb_top + box_sz;

        let border_col = if item.completed || (!st.note.is_locked && st.hovered_todo_checkbox == Some(idx)) {
            theme.accent
        } else {
            theme.sub_text
        };
        let cb_pen = CreatePen(PS_SOLID, 1, border_col.to_colorref());
        let cb_brush = if item.completed {
            CreateSolidBrush(theme.accent.to_colorref())
        } else {
            CreateSolidBrush(theme.background.to_colorref())
        };
        let ob = SelectObject(hdc, cb_brush);
        let op = SelectObject(hdc, cb_pen);
        RoundRect(hdc, cb_left, cb_top, cb_right, cb_bottom, 3, 3);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(cb_brush);
        DeleteObject(cb_pen);

        if item.completed {
            let tick_color = if theme.accent.is_light() {
                Rgb::new(17, 17, 17)
            } else {
                Rgb::new(255, 255, 255)
            };
            let tick_pen = CreatePen(PS_SOLID, scale_px(2, dpi).max(1), tick_color.to_colorref());
            let op2 = SelectObject(hdc, tick_pen);
            MoveToEx(hdc, cb_left + box_sz / 4, cb_top + box_sz / 2, ptr::null_mut());
            LineTo(hdc, cb_left + box_sz * 5 / 11, cb_bottom - box_sz / 4);
            LineTo(hdc, cb_right - box_sz / 5, cb_top + box_sz / 4);
            SelectObject(hdc, op2);
            DeleteObject(tick_pen);
        }

        // Todo text (skip if currently being edited inline)
        let text_left = cb_right + scale_px(8, dpi);
        let text_right = if st.note.is_locked {
            content_right
        } else {
            content_right - del_w - scale_px(4, dpi)
        };

        if st.inline_edit_mode != Some(InlineEditMode::EditTodo(idx)) {
            let (fg, hl) = resolve_todo_colors(
                item.completed,
                item.color.as_deref(),
                item.highlight.as_deref(),
                &theme,
            );
            SelectObject(
                hdc,
                if item.completed {
                    st.fonts.todo_done
                } else {
                    st.fonts.todo
                },
            );
            let wide = to_wide(&item.text);
            let max_text_right = text_right.max(text_left + 10);

            if let Some(bg) = hl {
                // Fit fluorescent marker snugly to actual text width instead of full row width
                let mut measure_rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                DrawTextW(
                    hdc,
                    wide.as_ptr(),
                    -1,
                    &mut measure_rc,
                    DT_LEFT | DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT,
                );
                let pad_h = scale_px(4, dpi);
                let text_w = (measure_rc.right - measure_rc.left).max(scale_px(8, dpi));
                let hl_left = (text_left - pad_h).max(cb_right + scale_px(3, dpi));
                let hl_right = (text_left + text_w + pad_h).min(max_text_right);
                let hl_top = y + scale_px(3, dpi);
                let hl_bottom = y + row_h - scale_px(3, dpi);
                let hl_brush = CreateSolidBrush(bg.to_colorref());
                let hl_pen = CreatePen(PS_SOLID, 1, bg.to_colorref());
                let ob = SelectObject(hdc, hl_brush);
                let op = SelectObject(hdc, hl_pen);
                let rad = scale_px(5, dpi);
                RoundRect(hdc, hl_left, hl_top, hl_right, hl_bottom, rad, rad);
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                DeleteObject(hl_brush);
                DeleteObject(hl_pen);
            }

            let mut text_rc = RECT {
                left: text_left,
                top: y + scale_px(2, dpi),
                right: max_text_right,
                bottom: y + row_h - scale_px(2, dpi),
            };
            SetTextColor(hdc, fg.to_colorref());
            DrawTextW(
                hdc,
                wide.as_ptr(),
                -1,
                &mut text_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }

        // Delete button on unlocked rows
        if !st.note.is_locked && st.hovered_todo_row == Some(idx) {
            let del_col = if st.hovered_todo_delete == Some(idx) {
                Rgb::new(244, 63, 94)
            } else {
                Rgb::new(220, 38, 38).blend(theme.sub_text, 0.25)
            };
            SelectObject(hdc, st.fonts.header_btn);
            SetTextColor(hdc, del_col.to_colorref());
            let mut del_rc = RECT {
                left: content_right - del_w,
                top: y,
                right: content_right,
                bottom: y + row_h,
            };
            let x_str = to_wide("×");
            DrawTextW(
                hdc,
                x_str.as_ptr(),
                -1,
                &mut del_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
    }

    // "+ 添加新待办事项..." action row at the bottom
    if !st.note.is_locked && st.inline_edit_mode != Some(InlineEditMode::NewTodo) {
        let y = body_top + (st.note.todos.len() as i32) * row_h - st.todo_scroll_y;
        if y + row_h >= body_top && y <= body_bottom {
            SelectObject(hdc, st.fonts.todo);
            let add_col = theme.sub_text.blend(theme.background, 0.25);
            SetTextColor(hdc, add_col.to_colorref());
            let mut add_rc = RECT {
                left: pad_x,
                top: y,
                right: content_right,
                bottom: y + row_h,
            };
            let label = to_wide("+  添加新待办事项...");
            DrawTextW(
                hdc,
                label.as_ptr(),
                -1,
                &mut add_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
    }

    RestoreDC(hdc, saved_dc);

    // Sleek minimal scrollbar thumb when content exceeds viewport height
    if max_scroll > 0 {
        let viewport_h = (body_bottom - body_top).max(1);
        let total_h = viewport_h + max_scroll;
        let track_top = body_top + scale_px(2, dpi);
        let track_bottom = body_bottom - scale_px(6, dpi);
        let track_h = (track_bottom - track_top).max(12);
        let thumb_h = ((viewport_h as i64 * track_h as i64 / total_h as i64) as i32)
            .clamp(scale_px(20, dpi), track_h);
        let travel = (track_h - thumb_h).max(0);
        let thumb_y = track_top + ((st.todo_scroll_y as i64 * travel as i64) / max_scroll as i64) as i32;
        let thumb_w = scale_px(4, dpi).max(3);
        let thumb_right = w - scale_px(4, dpi);
        let thumb_left = thumb_right - thumb_w;

        let thumb_col = theme.sub_text.blend(theme.background, 0.48);
        let tb = CreateSolidBrush(thumb_col.to_colorref());
        let tp = CreatePen(PS_SOLID, 1, thumb_col.to_colorref());
        let ob = SelectObject(hdc, tb);
        let op = SelectObject(hdc, tp);
        RoundRect(hdc, thumb_left, thumb_y, thumb_right, thumb_y + thumb_h, thumb_w, thumb_w);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(tb);
        DeleteObject(tp);
    }
}

unsafe fn draw_text_scrollbar(hdc: HDC, st: &StickyWindowState, w: i32, h: i32) {
    let dpi = st.dpi;
    let font_pt = st.note.font_size.unwrap_or(DEFAULT_FONT_SIZE);
    let Some((first_line, visible_lines, total_lines)) =
        get_text_scroll_info(st.richedit_hwnd, font_pt, dpi)
    else {
        return;
    };

    let (theme, _) = resolve_effective_theme(&st.note);
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let body_top = header_h + scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
    let body_bottom = h - scale_px(12, dpi);
    let track_top = body_top + scale_px(2, dpi);
    let track_bottom = body_bottom - scale_px(6, dpi);
    let track_h = (track_bottom - track_top).max(12);

    let eff_total = total_lines.max(visible_lines + 1);
    let max_first = (eff_total - visible_lines).max(first_line).max(1);
    let clamped_first = first_line.clamp(0, max_first);

    let thumb_h = ((visible_lines as i64 * track_h as i64 / eff_total as i64) as i32)
        .clamp(scale_px(20, dpi), track_h);
    let travel = (track_h - thumb_h).max(0);
    let thumb_y = track_top + ((clamped_first as i64 * travel as i64) / max_first as i64) as i32;
    let thumb_w = scale_px(4, dpi).max(3);
    let thumb_right = w - scale_px(4, dpi);
    let thumb_left = thumb_right - thumb_w;

    let thumb_col = theme.sub_text.blend(theme.background, 0.48);
    let tb = CreateSolidBrush(thumb_col.to_colorref());
    let tp = CreatePen(PS_SOLID, 1, thumb_col.to_colorref());
    let ob = SelectObject(hdc, tb);
    let op = SelectObject(hdc, tp);
    RoundRect(
        hdc,
        thumb_left,
        thumb_y,
        thumb_right,
        thumb_y + thumb_h,
        thumb_w,
        thumb_w,
    );
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(tb);
    DeleteObject(tp);
}

fn invalidate_text_scrollbar(hwnd: HWND) {
    let Some(dpi) = with_state(hwnd, |st| st.dpi) else {
        return;
    };
    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w <= 0 || h <= 0 {
        return;
    }
    let strip = RECT {
        left: (w - scale_px(CONTENT_PAD_X_LOGICAL, dpi)).max(0),
        top: scale_px(HEADER_HEIGHT_LOGICAL, dpi),
        right: w,
        bottom: h,
    };
    unsafe {
        InvalidateRect(hwnd, &strip, 0);
    }
}

struct TablePalette {
    grid: Rgb,
    header_bg: Rgb,
    header_bottom: Rgb,
    zebra_bg: Rgb,
    background: Rgb,
    text: Rgb,
    accent: Rgb,
}

fn table_footer_button_rects(
    m: &TableMetrics,
    table: &TableData,
    scroll_y: i32,
    dpi: u32,
) -> (RECT, RECT) {
    let scroll_rows = table.row_count().saturating_sub(m.start_scroll_row) as i32;
    let footer_top = m.scroll_top + scroll_rows * m.row_h - scroll_y + scale_px(3, dpi);
    let btn_h = (m.footer_h - scale_px(4, dpi)).max(16);
    let btn_w = scale_px(62, dpi);
    let gap = scale_px(8, dpi);
    let add_row_rc = RECT {
        left: m.table_left,
        top: footer_top,
        right: (m.table_left + btn_w).min(m.table_right),
        bottom: footer_top + btn_h,
    };
    let add_col_rc = RECT {
        left: add_row_rc.right + gap,
        top: footer_top,
        right: (add_row_rc.right + gap + btn_w).min(m.table_right),
        bottom: footer_top + btn_h,
    };
    (add_row_rc, add_col_rc)
}

unsafe fn draw_table_row(
    hdc: HDC,
    st: &StickyWindowState,
    table: &TableData,
    m: &TableMetrics,
    pal: &TablePalette,
    row_idx: usize,
    y: i32,
) {
    let dpi = st.dpi;
    let cols = table.col_count();
    let is_header_row = table.has_header && row_idx == 0;
    let row_base_bg = if is_header_row {
        pal.header_bg
    } else if (row_idx.saturating_sub(m.start_scroll_row)) % 2 == 1 {
        pal.zebra_bg
    } else {
        pal.background
    };

    let pad_cell_x = scale_px(7, dpi);
    let grid_pen = CreatePen(PS_SOLID, 1, pal.grid.to_colorref());
    let bottom_pen = if is_header_row {
        CreatePen(PS_SOLID, 1, pal.header_bottom.to_colorref())
    } else {
        ptr::null_mut()
    };

    for c in 0..cols {
        let x0 = m.col_edges[c];
        let x1 = m.col_edges[c + 1];
        let cell = &table.rows[row_idx][c];
        let is_editing = st.inline_edit_mode == Some(InlineEditMode::EditTableCell(row_idx, c));
        let is_hovered = !st.note.is_locked
            && st.dragging_col_divider.is_none()
            && st.hovered_table_cell == Some((row_idx, c));

        let cell_bg = if let Some(hl) = cell.highlight.as_deref().and_then(Rgb::from_hex) {
            hl
        } else if is_hovered && !is_editing {
            row_base_bg.blend(pal.text, 0.08)
        } else {
            row_base_bg
        };

        if cell_bg != pal.background {
            let cell_rc = RECT {
                left: x0,
                top: y,
                right: x1,
                bottom: y + m.row_h,
            };
            let brush = CreateSolidBrush(cell_bg.to_colorref());
            FillRect(hdc, &cell_rc, brush);
            DeleteObject(brush);
        }

        if is_editing {
            let focus_pen = CreatePen(PS_SOLID, scale_px(1, dpi).max(1), pal.accent.to_colorref());
            let old_p = SelectObject(hdc, focus_pen);
            let old_b = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            Rectangle(hdc, x0 + 1, y + 1, x1, y + m.row_h);
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            DeleteObject(focus_pen);
        } else if !cell.text.is_empty() {
            SelectObject(
                hdc,
                if is_header_row {
                    st.fonts.table_header
                } else {
                    st.fonts.table_cell
                },
            );
            let fg = if let Some(custom_fg) = cell.color.as_deref().and_then(Rgb::from_hex) {
                custom_fg
            } else {
                contrasting_text_on(cell_bg, pal.text)
            };
            SetTextColor(hdc, fg.to_colorref());
            let mut text_rc = RECT {
                left: x0 + pad_cell_x,
                top: y,
                right: (x1 - pad_cell_x).max(x0 + pad_cell_x),
                bottom: y + m.row_h,
            };
            let wide = to_wide(&cell.text);
            DrawTextW(
                hdc,
                wide.as_ptr(),
                -1,
                &mut text_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }

        if c + 1 < cols {
            let old_p = SelectObject(hdc, grid_pen);
            MoveToEx(hdc, x1, y, ptr::null_mut());
            LineTo(hdc, x1, y + m.row_h);
            SelectObject(hdc, old_p);
        }
    }

    let active_bottom_pen = if !bottom_pen.is_null() {
        bottom_pen
    } else {
        grid_pen
    };
    let old_p = SelectObject(hdc, active_bottom_pen);
    MoveToEx(hdc, m.table_left, y + m.row_h - 1, ptr::null_mut());
    LineTo(hdc, m.table_right, y + m.row_h - 1);
    SelectObject(hdc, old_p);

    DeleteObject(grid_pen);
    if !bottom_pen.is_null() {
        DeleteObject(bottom_pen);
    }
}

unsafe fn draw_table(hdc: HDC, st: &StickyWindowState, w: i32, h: i32) {
    let Some(table) = st.note.table.as_ref() else {
        return;
    };
    let (theme, _) = resolve_effective_theme(&st.note);
    let dpi = st.dpi;
    let m = compute_table_metrics(&st.note, table, w, h, dpi);

    let grid_col = theme.background.blend(theme.text, 0.16);
    let header_bg = theme.header.blend(theme.background, 0.32);
    let pal = TablePalette {
        grid: grid_col,
        header_bg,
        header_bottom: grid_col.blend(theme.accent, 0.35),
        zebra_bg: theme.background.blend(theme.text, 0.035),
        background: theme.background,
        text: theme.text,
        accent: theme.accent,
    };

    let scroll_rows = table.row_count().saturating_sub(m.start_scroll_row) as i32;
    let visible_table_bottom = (m.scroll_top + scroll_rows * m.row_h - st.table_scroll_y)
        .min(m.body_bottom)
        .max(m.body_top);

    // 1. Scrollable data rows + quick footer buttons
    let saved_dc = SaveDC(hdc);
    IntersectClipRect(hdc, m.table_left, m.scroll_top, m.table_right + 1, m.body_bottom);

    for r in m.start_scroll_row..table.row_count() {
        let y = m.scroll_top + (r - m.start_scroll_row) as i32 * m.row_h - st.table_scroll_y;
        if y + m.row_h < m.scroll_top || y > m.body_bottom {
            continue;
        }
        draw_table_row(hdc, st, table, &m, &pal, r, y);
    }

    if !st.note.is_locked {
        let (add_row_rc, add_col_rc) = table_footer_button_rects(&m, table, st.table_scroll_y, dpi);
        let actions = [
            (
                TableFooterAction::AddRow,
                add_row_rc,
                "+ 新增行",
                table.row_count() < MAX_TABLE_ROWS,
            ),
            (
                TableFooterAction::AddCol,
                add_col_rc,
                "+ 新增列",
                table.col_count() < MAX_TABLE_COLS,
            ),
        ];
        SelectObject(hdc, st.fonts.hint);
        for (action, btn_rc, label, enabled) in actions {
            if !enabled || btn_rc.bottom < m.scroll_top || btn_rc.top > m.body_bottom {
                continue;
            }
            let hovered = st.hovered_table_action == Some(action);
            if hovered {
                let bg = theme.background.blend(theme.accent, 0.14);
                let hb = CreateSolidBrush(bg.to_colorref());
                let hp = CreatePen(PS_SOLID, 1, bg.to_colorref());
                let ob = SelectObject(hdc, hb);
                let op = SelectObject(hdc, hp);
                let rad = scale_px(5, dpi);
                RoundRect(hdc, btn_rc.left, btn_rc.top, btn_rc.right, btn_rc.bottom, rad, rad);
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                DeleteObject(hb);
                DeleteObject(hp);
                SetTextColor(hdc, theme.accent.to_colorref());
            } else {
                SetTextColor(hdc, theme.sub_text.to_colorref());
            }
            let mut trc = btn_rc;
            let wide = to_wide(label);
            DrawTextW(
                hdc,
                wide.as_ptr(),
                -1,
                &mut trc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
    }

    RestoreDC(hdc, saved_dc);

    // 2. Pinned header row (when has_header is enabled)
    if m.start_scroll_row == 1 && !table.rows.is_empty() {
        let saved_hdr = SaveDC(hdc);
        IntersectClipRect(
            hdc,
            m.table_left,
            m.body_top,
            m.table_right + 1,
            m.scroll_top.min(m.body_bottom),
        );
        draw_table_row(hdc, st, table, &m, &pal, 0, m.body_top);
        RestoreDC(hdc, saved_hdr);
    }

    // 3. Clean outer table frame (top, left, right)
    if visible_table_bottom > m.body_top {
        let frame_pen = CreatePen(PS_SOLID, 1, pal.grid.to_colorref());
        let old_p = SelectObject(hdc, frame_pen);
        // Top border
        MoveToEx(hdc, m.table_left, m.body_top, ptr::null_mut());
        LineTo(hdc, m.table_right, m.body_top);
        // Left border
        MoveToEx(hdc, m.table_left, m.body_top, ptr::null_mut());
        LineTo(hdc, m.table_left, visible_table_bottom);
        // Right border
        MoveToEx(hdc, m.table_right - 1, m.body_top, ptr::null_mut());
        LineTo(hdc, m.table_right - 1, visible_table_bottom);
        SelectObject(hdc, old_p);
        DeleteObject(frame_pen);

        // 4. Tactile column-divider highlight when hovering or dragging
        if !st.note.is_locked {
            if let Some(div_idx) = st
                .dragging_col_divider
                .map(|d| d.col_idx)
                .or(st.hovered_col_divider)
            {
                if div_idx + 1 < m.col_edges.len().saturating_sub(1) {
                    let div_x = m.col_edges[div_idx + 1];
                    let div_w = scale_px(2, dpi).max(2);
                    let div_pen = CreatePen(PS_SOLID, div_w, theme.accent.to_colorref());
                    let old_p = SelectObject(hdc, div_pen);
                    MoveToEx(hdc, div_x, m.body_top, ptr::null_mut());
                    LineTo(hdc, div_x, visible_table_bottom);
                    SelectObject(hdc, old_p);
                    DeleteObject(div_pen);
                }
            }
        }
    }

    // 5. Sleek minimal scrollbar thumb when table exceeds viewport height
    if m.max_scroll > 0 {
        let viewport_h = (m.body_bottom - m.scroll_top).max(1);
        let total_h = viewport_h + m.max_scroll;
        let track_top = m.scroll_top + scale_px(2, dpi);
        let track_bottom = m.body_bottom - scale_px(4, dpi);
        let track_h = (track_bottom - track_top).max(12);
        let thumb_h = ((viewport_h as i64 * track_h as i64 / total_h as i64) as i32)
            .clamp(scale_px(20, dpi), track_h);
        let travel = (track_h - thumb_h).max(0);
        let thumb_y =
            track_top + ((st.table_scroll_y as i64 * travel as i64) / m.max_scroll as i64) as i32;
        let thumb_w = scale_px(4, dpi).max(3);
        let thumb_right = w - scale_px(4, dpi);
        let thumb_left = thumb_right - thumb_w;

        let thumb_col = theme.sub_text.blend(theme.background, 0.48);
        let tb = CreateSolidBrush(thumb_col.to_colorref());
        let tp = CreatePen(PS_SOLID, 1, thumb_col.to_colorref());
        let ob = SelectObject(hdc, tb);
        let op = SelectObject(hdc, tp);
        RoundRect(
            hdc,
            thumb_left,
            thumb_y,
            thumb_right,
            thumb_y + thumb_h,
            thumb_w,
            thumb_w,
        );
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(tb);
        DeleteObject(tp);
    }
}

fn start_inline_edit(hwnd: HWND, mode: InlineEditMode) {
    finish_inline_edit(hwnd, true, false);

    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;

    let setup = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        match mode {
            InlineEditMode::Title if !caps.can_edit_title => return None,
            InlineEditMode::NewTodo
            | InlineEditMode::EditTodo(_)
            | InlineEditMode::EditTableCell(_, _)
                if !caps.can_edit_body =>
            {
                return None
            }
            _ => {}
        }

        let dpi = st.dpi;
        let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
        let pad_x = scale_px(CONTENT_PAD_X_LOGICAL, dpi);
        let pad_top = scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
        let row_h = scale_px(TODO_ROW_HEIGHT_LOGICAL, dpi);

        let (rect, initial_text, font, cue) = match mode {
            InlineEditMode::Title => {
                let right = st
                    .header_buttons
                    .iter()
                    .map(|b| b.rect.left)
                    .min()
                    .unwrap_or(w - scale_px(80, dpi))
                    - scale_px(8, dpi);
                (
                    RECT {
                        left: scale_px(10, dpi),
                        top: scale_px(6, dpi),
                        right: right.max(scale_px(80, dpi)),
                        bottom: header_h - scale_px(6, dpi),
                    },
                    st.note.title.clone(),
                    st.fonts.title,
                    None,
                )
            }
            InlineEditMode::NewTodo => {
                let max_scroll = compute_max_todo_scroll(&st.note, h, dpi);
                st.todo_scroll_y = max_scroll;
                let y = header_h + pad_top + (st.note.todos.len() as i32) * row_h - st.todo_scroll_y;
                (
                    RECT {
                        left: pad_x + scale_px(22, dpi),
                        top: y + scale_px(3, dpi),
                        right: w - pad_x,
                        bottom: y + row_h - scale_px(3, dpi),
                    },
                    String::new(),
                    st.fonts.todo,
                    Some("输入待办内容，按 Enter 保存..."),
                )
            }
            InlineEditMode::EditTodo(idx) => {
                let text = st.note.todos.get(idx)?.text.clone();
                let y = header_h + pad_top + (idx as i32) * row_h - st.todo_scroll_y;
                (
                    RECT {
                        left: pad_x + scale_px(22, dpi),
                        top: y + scale_px(3, dpi),
                        right: w - pad_x - scale_px(26, dpi),
                        bottom: y + row_h - scale_px(3, dpi),
                    },
                    text,
                    st.fonts.todo,
                    None,
                )
            }
            InlineEditMode::EditTableCell(r, c) => {
                let table = st.note.table.as_ref()?;
                let cell = table.rows.get(r)?.get(c)?;
                let m = compute_table_metrics(&st.note, table, w, h, dpi);
                if r >= m.start_scroll_row {
                    let rel_top = (r - m.start_scroll_row) as i32 * m.row_h;
                    let rel_bottom = rel_top + m.row_h;
                    let viewport_h = (m.body_bottom - m.scroll_top).max(m.row_h);
                    if rel_top < st.table_scroll_y {
                        st.table_scroll_y = rel_top.clamp(0, m.max_scroll);
                    } else if rel_bottom > st.table_scroll_y + viewport_h {
                        st.table_scroll_y = (rel_bottom - viewport_h).clamp(0, m.max_scroll);
                    }
                }
                let y = if r < m.start_scroll_row {
                    m.body_top
                } else {
                    m.scroll_top + (r - m.start_scroll_row) as i32 * m.row_h - st.table_scroll_y
                };
                let x0 = *m.col_edges.get(c)?;
                let x1 = *m.col_edges.get(c + 1)?;
                let inset_x = scale_px(4, dpi);
                let inset_y = scale_px(3, dpi);
                let font = if table.has_header && r == 0 {
                    st.fonts.table_header
                } else {
                    st.fonts.table_cell
                };
                (
                    RECT {
                        left: x0 + inset_x,
                        top: y + inset_y,
                        right: (x1 - inset_x).max(x0 + inset_x + 16),
                        bottom: (y + m.row_h - inset_y).max(y + inset_y + 14),
                    },
                    cell.text.clone(),
                    font,
                    None,
                )
            }
        };

        st.inline_edit_mode = Some(mode);
        st.rebuild_inline_brush();
        Some((st.hinstance, rect, initial_text, font, cue))
    })
    .flatten();

    let Some((hinstance, rect, initial_text, font, cue)) = setup else {
        return;
    };

    let is_table_cell = matches!(mode, InlineEditMode::EditTableCell(_, _));
    let min_edit_w = if is_table_cell { 20 } else { 40 };
    let class_name = to_wide("EDIT");
    let text_w = to_wide(&initial_text);
    let edit_hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            text_w.as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            rect.left,
            rect.top,
            (rect.right - rect.left).max(min_edit_w),
            (rect.bottom - rect.top).max(16),
            hwnd,
            CTRL_ID_INLINE_EDIT as HMENU,
            hinstance,
            ptr::null(),
        )
    };

    if edit_hwnd.is_null() {
        with_state_mut(hwnd, |st| {
            st.inline_edit_mode = None;
        });
        return;
    }

    unsafe {
        SendMessageW(edit_hwnd, WM_SETFONT, font as WPARAM, 1);
        if let Some(placeholder) = cue {
            let cue_w = to_wide(placeholder);
            SendMessageW(edit_hwnd, EM_SETCUEBANNER_MSG, 1, cue_w.as_ptr() as LPARAM);
        }
        let prev = set_window_proc(edit_hwnd, inline_edit_subclass_proc as isize);
        let sub = Box::new(InlineEditSubclass {
            prev_proc: prev,
            parent: hwnd,
            is_table_cell,
        });
        set_window_user_data(edit_hwnd, Box::into_raw(sub) as isize);
        SendMessageW(edit_hwnd, 0x00B1, 0, -1); // EM_SETSEL select all
        SetFocus(edit_hwnd);
    }

    with_state_mut(hwnd, |st| {
        st.inline_edit_hwnd = edit_hwnd;
    });
    unsafe {
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}

/// Safely commits or cancels the active inline edit without risk of double-commit on blur.
fn finish_inline_edit(hwnd: HWND, commit: bool, continue_adding: bool) {
    let active = with_state_mut(hwnd, |st| {
        let edit = st.inline_edit_hwnd;
        let mode = st.inline_edit_mode.take();
        st.inline_edit_hwnd = ptr::null_mut();
        (edit, mode)
    });

    let Some((edit_hwnd, Some(mode))) = active else {
        return;
    };

    let raw_text = if !edit_hwnd.is_null() {
        let t = get_window_text(edit_hwnd);
        unsafe {
            DestroyWindow(edit_hwnd);
        }
        t
    } else {
        String::new()
    };

    let mut changed = false;
    let mut reopen_new = false;

    if commit {
        let trimmed = raw_text.trim();
        with_state_mut(hwnd, |st| match mode {
            InlineEditMode::Title => {
                let next = if trimmed.is_empty() {
                    "便签".to_string()
                } else {
                    trimmed.to_string()
                };
                if st.note.title != next {
                    st.note.title = next.clone();
                    set_window_text(hwnd, &next);
                    changed = true;
                }
            }
            InlineEditMode::NewTodo => {
                if !trimmed.is_empty() {
                    st.note.todos.push(TodoItem::new(trimmed, false));
                    changed = true;
                    reopen_new = continue_adding;
                }
            }
            InlineEditMode::EditTodo(idx) => {
                if !trimmed.is_empty() {
                    if let Some(todo) = st.note.todos.get_mut(idx) {
                        if todo.text != trimmed {
                            todo.text = trimmed.to_string();
                            changed = true;
                        }
                    }
                }
            }
            InlineEditMode::EditTableCell(r, c) => {
                if let Some(cell) = st
                    .note
                    .table
                    .as_mut()
                    .and_then(|t| t.rows.get_mut(r))
                    .and_then(|row| row.get_mut(c))
                {
                    if cell.text != trimmed {
                        cell.text = trimmed.to_string();
                        changed = true;
                    }
                }
            }
        });
    }

    if changed {
        mark_changed(hwnd);
    }

    unsafe {
        InvalidateRect(hwnd, ptr::null(), 0);
    }

    if reopen_new {
        start_inline_edit(hwnd, InlineEditMode::NewTodo);
    }
}

/// Commits the active table cell editor and moves focus via Enter (1), Tab (2), or Shift+Tab (3).
fn finish_inline_edit_and_nav(hwnd: HWND, nav_dir: usize) {
    let prev_mode = with_state(hwnd, |st| st.inline_edit_mode).flatten();
    finish_inline_edit(hwnd, true, false);

    let Some(InlineEditMode::EditTableCell(r, c)) = prev_mode else {
        return;
    };

    let nav_res = with_state_mut(hwnd, |st| {
        let table = st.note.table.as_mut()?;
        let rows = table.row_count();
        let cols = table.col_count();
        if rows == 0 || cols == 0 {
            return None;
        }
        let mut appended = false;
        let next = match nav_dir {
            1 => {
                // Enter: move down one row; auto-append a new row at the bottom
                if r + 1 < rows {
                    Some((r + 1, c))
                } else if table.insert_row(rows) {
                    appended = true;
                    Some((rows, c))
                } else {
                    None
                }
            }
            2 => {
                // Tab: move right, wrap to next row, or auto-append row at the very last cell
                if c + 1 < cols {
                    Some((r, c + 1))
                } else if r + 1 < rows {
                    Some((r + 1, 0))
                } else if table.insert_row(rows) {
                    appended = true;
                    Some((rows, 0))
                } else {
                    None
                }
            }
            3 => {
                // Shift+Tab: move left, wrapping to previous row's last column
                if c > 0 {
                    Some((r, c - 1))
                } else if r > 0 {
                    Some((r - 1, cols - 1))
                } else {
                    None
                }
            }
            _ => None,
        };
        Some((next, appended))
    })
    .flatten();

    if let Some((next_cell, appended)) = nav_res {
        if appended {
            mark_changed(hwnd);
        }
        if let Some((nr, nc)) = next_cell {
            start_inline_edit(hwnd, InlineEditMode::EditTableCell(nr, nc));
        }
    }
}

fn paste_tsv_into_active_cell(hwnd: HWND) {
    let mode = with_state(hwnd, |st| st.inline_edit_mode).flatten();
    let Some(InlineEditMode::EditTableCell(r, c)) = mode else {
        return;
    };
    let Some(tsv) = read_clipboard_text(hwnd) else {
        return;
    };
    finish_inline_edit(hwnd, false, false);
    paste_tsv_at_cell(hwnd, r, c, &tsv);
}

fn paste_tsv_at_cell(hwnd: HWND, row: usize, col: usize, tsv: &str) {
    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let h = rc.bottom - rc.top;
    let changed = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Table {
            return false;
        }
        let Some(table) = st.note.table.as_mut() else {
            return false;
        };
        let ok = table.paste_tsv(row, col, tsv);
        if ok {
            let max_scroll = compute_max_table_scroll(&st.note, h, st.dpi);
            st.table_scroll_y = st.table_scroll_y.clamp(0, max_scroll);
        }
        ok
    })
    .unwrap_or(false);

    if changed {
        mark_changed(hwnd);
        unsafe {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

unsafe extern "system" fn inline_edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = get_window_user_data(hwnd) as *mut InlineEditSubclass;
    if ptr.is_null() {
        return 0;
    }
    let state = &*ptr;
    let prev: WNDPROC = std::mem::transmute(state.prev_proc);
    let parent = state.parent;
    let is_table_cell = state.is_table_cell;

    match msg {
        WM_KEYDOWN => {
            let vk = wparam as u16;
            if vk == VK_RETURN {
                if is_table_cell {
                    PostMessageW(parent, WM_INLINE_EDIT_NAV, 1, 0);
                } else {
                    PostMessageW(parent, WM_INLINE_EDIT_COMMIT, 1, 0);
                }
                return 0;
            } else if vk == VK_TAB && is_table_cell {
                let shift = (GetKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
                PostMessageW(parent, WM_INLINE_EDIT_NAV, if shift { 3 } else { 2 }, 0);
                return 0;
            } else if vk == VK_ESCAPE {
                PostMessageW(parent, WM_INLINE_EDIT_CANCEL, 0, 0);
                return 0;
            } else if is_table_cell && vk == b'V' as u16 {
                let ctrl = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
                let alt = (GetKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
                if ctrl
                    && !alt
                    && read_clipboard_text(parent)
                        .is_some_and(|clip| clip.contains('\t') || clip.contains('\n'))
                {
                    PostMessageW(parent, WM_INLINE_EDIT_PASTE_TSV, 0, 0);
                    return 0;
                }
            }
        }
        WM_PASTE if is_table_cell => {
            if read_clipboard_text(parent)
                .is_some_and(|clip| clip.contains('\t') || clip.contains('\n'))
            {
                PostMessageW(parent, WM_INLINE_EDIT_PASTE_TSV, 0, 0);
                return 0;
            }
        }
        WM_CHAR => {
            let ch = wparam as u32;
            if ch == 0x0D || ch == 0x1B || (is_table_cell && ch == 0x09) {
                return 0;
            }
        }
        WM_NCDESTROY => {
            set_window_user_data(hwnd, 0);
            let _ = Box::from_raw(ptr);
            return CallWindowProcW(prev, hwnd, msg, wparam, lparam);
        }
        _ => {}
    }

    CallWindowProcW(prev, hwnd, msg, wparam, lparam)
}

fn toggle_collapse(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    let target = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_collapse {
            return None;
        }
        st.note.is_collapsed = !st.note.is_collapsed;
        let logical_h = if st.note.is_collapsed {
            HEADER_HEIGHT_LOGICAL + 2
        } else {
            let (_, min_h) = min_dimensions(st.note.variant);
            st.note.height.max(min_h)
        };
        let phys_w = scale_px(st.note.width, st.dpi);
        let phys_h = scale_px(logical_h, st.dpi);
        st.is_syncing_ui = true;
        Some((phys_w, phys_h))
    })
    .flatten();

    if let Some((pw, ph)) = target {
        unsafe {
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                0,
                0,
                pw,
                ph,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        sync_window_visuals(hwnd);
        mark_changed(hwnd);
    }
}

fn toggle_variant(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    let target = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_toggle_variant {
            return None;
        }
        match st.note.variant {
            NoteVariant::Strip => {
                st.note.variant = NoteVariant::Card;
                st.note.width = st.note.width.min(340).max(280);
                st.note.height = st.note.height.max(260);
            }
            NoteVariant::Card => {
                st.note.variant = NoteVariant::Strip;
                st.note.width = st.note.width.max(480);
                st.note.height = st.note.height.min(185).max(160);
            }
        }
        let pw = scale_px(st.note.width, st.dpi);
        let ph = scale_px(st.note.height, st.dpi);
        st.is_syncing_ui = true;
        Some((pw, ph))
    })
    .flatten();

    if let Some((pw, ph)) = target {
        unsafe {
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                0,
                0,
                pw,
                ph,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        sync_window_visuals(hwnd);
        mark_changed(hwnd);
    }
}

fn toggle_pin(hwnd: HWND) {
    with_state_mut(hwnd, |st| {
        st.note.is_pinned = !st.note.is_pinned;
    });
    sync_window_visuals(hwnd);
    mark_changed(hwnd);
}

fn toggle_lock(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    with_state_mut(hwnd, |st| {
        st.note.is_locked = !st.note.is_locked;
    });
    sync_window_visuals(hwnd);
    mark_changed(hwnd);
}

fn apply_text_format_to_selection(hwnd: HWND, edit: SpanEdit) {
    let updated = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Text {
            return None;
        }
        let (sel_start, sel_end) = get_selection(st.richedit_hwnd);
        if sel_end <= sel_start {
            return None;
        }
        let utf16_len = st.note.content.encode_utf16().count();
        if let SpanEdit::SetHighlight(Some(ref hex)) = edit {
            st.last_highlight_hex = hex.clone();
        }
        st.note.spans = apply_span_edit(&st.note.spans, utf16_len, sel_start, sel_end, edit);
        let (theme, _) = resolve_effective_theme(&st.note);
        let font_pt = st.note.font_size.unwrap_or(DEFAULT_FONT_SIZE);
        Some((st.richedit_hwnd, st.note.spans.clone(), theme, font_pt))
    })
    .flatten();

    if let Some((richedit, spans, theme, font_pt)) = updated {
        apply_theme_and_spans(richedit, &spans, &theme, font_pt);
        mark_changed(hwnd);
    }
}

fn clear_completed_todos(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let h = rc.bottom - rc.top;
    let removed = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Todo {
            return false;
        }
        let before = st.note.todos.len();
        st.note.todos.retain(|t| !t.completed);
        if st.note.todos.len() != before {
            let max_scroll = compute_max_todo_scroll(&st.note, h, st.dpi);
            st.todo_scroll_y = st.todo_scroll_y.clamp(0, max_scroll);
            st.hovered_todo_row = None;
            st.hovered_todo_checkbox = None;
            st.hovered_todo_delete = None;
            true
        } else {
            false
        }
    })
    .unwrap_or(false);

    if removed {
        mark_changed(hwnd);
        unsafe {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

fn adjust_font_size(hwnd: HWND, delta_steps: isize) {
    let updated = with_state_mut(hwnd, |st| {
        if st.note.note_type != NoteType::Text || st.note.is_collapsed || st.note.is_locked {
            return None;
        }
        let current = st.note.font_size.unwrap_or(DEFAULT_FONT_SIZE);
        let next = normalize_font_size(current + (delta_steps as f32) * 0.5);
        if (next - current).abs() < 0.01 {
            return None;
        }
        st.note.font_size = if (next - DEFAULT_FONT_SIZE).abs() < 0.01 {
            None
        } else {
            Some(next)
        };
        let (theme, _) = resolve_effective_theme(&st.note);
        Some((st.richedit_hwnd, st.note.spans.clone(), theme, next))
    })
    .flatten();

    if let Some((richedit, spans, theme, font_pt)) = updated {
        apply_theme_and_spans(richedit, &spans, &theme, font_pt);
        invalidate_text_scrollbar(hwnd);
        mark_changed(hwnd);
    }
}

fn reset_font_size(hwnd: HWND) {
    let updated = with_state_mut(hwnd, |st| {
        if st.note.note_type != NoteType::Text || st.note.is_collapsed || st.note.is_locked {
            return None;
        }
        if st.note.font_size.is_none() {
            return None;
        }
        st.note.font_size = None;
        let (theme, _) = resolve_effective_theme(&st.note);
        Some((
            st.richedit_hwnd,
            st.note.spans.clone(),
            theme,
            DEFAULT_FONT_SIZE,
        ))
    })
    .flatten();

    if let Some((richedit, spans, theme, font_pt)) = updated {
        apply_theme_and_spans(richedit, &spans, &theme, font_pt);
        invalidate_text_scrollbar(hwnd);
        mark_changed(hwnd);
    }
}

fn toggle_selection_highlight(hwnd: HWND) {
    let action = with_state(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Text {
            return None;
        }
        let (sel_start, sel_end) = get_selection(st.richedit_hwnd);
        if sel_end <= sel_start {
            return None;
        }
        if selection_has_highlight(&st.note.spans, sel_start, sel_end) {
            Some(SpanEdit::SetHighlight(None))
        } else {
            Some(SpanEdit::SetHighlight(Some(st.last_highlight_hex.clone())))
        }
    })
    .flatten();

    if let Some(edit) = action {
        apply_text_format_to_selection(hwnd, edit);
    }
}

unsafe fn append_menu_item(menu: HMENU, id: u32, label: &str, checked: bool, enabled: bool) {
    let mut flags = MF_STRING;
    if checked {
        flags |= MF_CHECKED;
    }
    if !enabled {
        flags |= MF_GRAYED;
    }
    let w = to_wide(label);
    AppendMenuW(menu, flags, id as usize, w.as_ptr());
}

unsafe fn build_text_format_submenus(parent: HMENU, can_format: bool, has_sel: bool) {
    let hl_sub = CreatePopupMenu();
    for (idx, c) in HIGHLIGHT_COLORS.iter().enumerate() {
        append_menu_item(hl_sub, CMD_HIGHLIGHT_BASE + idx as u32, c.name, false, can_format && has_sel);
    }
    AppendMenuW(hl_sub, MF_SEPARATOR, 0, ptr::null());
    append_menu_item(hl_sub, CMD_HIGHLIGHT_CLEAR, "清除荧光", false, can_format && has_sel);
    let hl_title = to_wide("荧光笔标记 (Ctrl+Shift+H)");
    AppendMenuW(
        parent,
        MF_POPUP | if can_format { 0 } else { MF_GRAYED },
        hl_sub as usize,
        hl_title.as_ptr(),
    );

    let fg_sub = CreatePopupMenu();
    append_menu_item(fg_sub, CMD_FONT_DEFAULT, "默认（跟随主题）", false, can_format && has_sel);
    AppendMenuW(fg_sub, MF_SEPARATOR, 0, ptr::null());
    for (idx, c) in FONT_COLORS.iter().enumerate() {
        append_menu_item(fg_sub, CMD_FONT_BASE + idx as u32, c.name, false, can_format && has_sel);
    }
    AppendMenuW(fg_sub, MF_SEPARATOR, 0, ptr::null());
    append_menu_item(fg_sub, CMD_FONT_CUSTOM, "自定义颜色...", false, can_format && has_sel);
    let fg_title = to_wide("文字颜色");
    AppendMenuW(
        parent,
        MF_POPUP | if can_format { 0 } else { MF_GRAYED },
        fg_sub as usize,
        fg_title.as_ptr(),
    );

    append_menu_item(
        parent,
        CMD_FORMAT_CLEAR,
        "清除选中文字格式",
        false,
        can_format && has_sel,
    );
}

fn add_table_row_and_edit(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    let new_row = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Table {
            return None;
        }
        let table = st.note.table.get_or_insert_with(TableData::default_starter);
        let idx = table.row_count();
        if table.insert_row(idx) {
            Some(idx)
        } else {
            None
        }
    })
    .flatten();

    if let Some(row_idx) = new_row {
        mark_changed(hwnd);
        start_inline_edit(hwnd, InlineEditMode::EditTableCell(row_idx, 0));
    }
}

fn add_table_col(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    let new_col = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Table {
            return None;
        }
        let table = st.note.table.get_or_insert_with(TableData::default_starter);
        let idx = table.col_count();
        if table.insert_col(idx) {
            Some(idx)
        } else {
            None
        }
    })
    .flatten();

    if let Some(col_idx) = new_col {
        mark_changed(hwnd);
        start_inline_edit(hwnd, InlineEditMode::EditTableCell(0, col_idx));
    }
}

fn toggle_table_header(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let h = rc.bottom - rc.top;
    let changed = with_state_mut(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Table {
            return false;
        }
        if let Some(table) = st.note.table.as_mut() {
            table.has_header = !table.has_header;
            let max_scroll = compute_max_table_scroll(&st.note, h, st.dpi);
            st.table_scroll_y = st.table_scroll_y.clamp(0, max_scroll);
            true
        } else {
            false
        }
    })
    .unwrap_or(false);

    if changed {
        mark_changed(hwnd);
        unsafe {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

fn copy_table_tsv(hwnd: HWND) {
    commit_active_inline_edit(hwnd);
    if let Some(tsv) = with_state(hwnd, |st| st.note.table.as_ref().map(|t| t.to_tsv())).flatten() {
        let _ = write_clipboard_text(hwnd, &tsv);
    }
}

fn show_more_menu(hwnd: HWND, anchor: POINT) {
    let info = with_state(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_open_menu {
            return None;
        }
        let (s, e) = if st.note.note_type == NoteType::Text {
            get_selection(st.richedit_hwnd)
        } else {
            (0, 0)
        };
        let completed_count = st.note.todos.iter().filter(|t| t.completed).count();
        let (table_rows, table_cols, table_has_header) = st
            .note
            .table
            .as_ref()
            .map(|t| (t.row_count(), t.col_count(), t.has_header))
            .unwrap_or((0, 0, true));
        let (eff_theme, _) = resolve_effective_theme(&st.note);
        Some((
            st.note.note_type,
            st.note.color.clone(),
            st.note.opacity,
            st.note.title.clone(),
            caps.can_edit_body,
            e > s,
            completed_count,
            table_rows,
            table_cols,
            table_has_header,
            st.note.background_color.clone(),
            st.note.header_color.clone(),
            st.note.border_color.clone(),
            st.note.text_color.clone(),
            st.note.accent_color.clone(),
            st.note.has_custom_colors(),
            eff_theme.background.to_hex(),
        ))
    })
    .flatten();

    let Some((
        note_type,
        cur_theme,
        cur_opacity,
        title,
        can_format,
        has_sel,
        completed_count,
        table_rows,
        table_cols,
        table_has_header,
        cur_bg_custom,
        cur_header_custom,
        cur_border_custom,
        cur_text_custom,
        cur_accent_custom,
        has_custom_colors,
        eff_bg_hex,
    )) = info
    else {
        return;
    };

    let cmd = unsafe {
        let menu = CreatePopupMenu();
        append_menu_item(menu, CMD_RENAME, "修改便签标题", false, true);
        if note_type == NoteType::Todo {
            append_menu_item(menu, CMD_ADD_TODO, "添加新待办事项", false, true);
            let clear_label = if completed_count > 0 {
                format!("清理已完成待办 ({completed_count})")
            } else {
                "清理已完成待办".to_string()
            };
            append_menu_item(
                menu,
                CMD_CLEAR_COMPLETED_TODOS,
                &clear_label,
                false,
                completed_count > 0,
            );
        } else if note_type == NoteType::Table {
            append_menu_item(
                menu,
                CMD_TABLE_ADD_ROW,
                "新增一行",
                false,
                table_rows < MAX_TABLE_ROWS,
            );
            append_menu_item(
                menu,
                CMD_TABLE_ADD_COL,
                "新增一列",
                false,
                table_cols < MAX_TABLE_COLS,
            );
            append_menu_item(
                menu,
                CMD_TABLE_TOGGLE_HEADER,
                "首行作为表头",
                table_has_header,
                true,
            );
            append_menu_item(
                menu,
                CMD_TABLE_COPY_TSV,
                "复制整表（可粘贴到 Excel）",
                false,
                true,
            );
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_MODE_TEXT, "纯文本记事模式", note_type == NoteType::Text, true);
        append_menu_item(menu, CMD_MODE_TODO, "待办任务清单模式", note_type == NoteType::Todo, true);
        append_menu_item(menu, CMD_MODE_TABLE, "轻量表格模式", note_type == NoteType::Table, true);

        if note_type == NoteType::Text {
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            build_text_format_submenus(menu, can_format, has_sel);
        }

        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let theme_sub = CreatePopupMenu();
        for (idx, t) in THEMES.iter().enumerate() {
            append_menu_item(
                theme_sub,
                CMD_THEME_BASE + idx as u32,
                t.name,
                cur_theme == t.key && !has_custom_colors,
                true,
            );
        }
        let theme_label = to_wide("选择便签色彩主题");
        AppendMenuW(menu, MF_POPUP, theme_sub as usize, theme_label.as_ptr());

        // Independent per-note custom appearance submenu
        let custom_sub = CreatePopupMenu();

        let border_sub = CreatePopupMenu();
        append_menu_item(border_sub, CMD_BORDER_DEFAULT, "跟随主题", cur_border_custom.is_none(), true);
        append_menu_item(
            border_sub,
            CMD_BORDER_NONE,
            "隐藏边框（无边框）",
            cur_border_custom.as_deref() == Some(BORDER_NONE_VALUE),
            true,
        );
        AppendMenuW(border_sub, MF_SEPARATOR, 0, ptr::null());
        for (idx, c) in BORDER_PRESETS.iter().enumerate() {
            let hex = c.rgb.to_hex();
            append_menu_item(
                border_sub,
                CMD_BORDER_PRESET_BASE + idx as u32,
                c.name,
                cur_border_custom.as_deref() == Some(hex.as_str()),
                true,
            );
        }
        AppendMenuW(border_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(border_sub, CMD_BORDER_CUSTOM, "自选边框颜色...", false, true);
        let border_label = to_wide("边框颜色");
        AppendMenuW(custom_sub, MF_POPUP, border_sub as usize, border_label.as_ptr());

        let bg_sub = CreatePopupMenu();
        append_menu_item(bg_sub, CMD_BG_DEFAULT, "跟随主题", cur_bg_custom.is_none(), true);
        AppendMenuW(bg_sub, MF_SEPARATOR, 0, ptr::null());
        for (idx, c) in BACKGROUND_PRESETS.iter().enumerate() {
            let hex = c.rgb.to_hex();
            append_menu_item(
                bg_sub,
                CMD_BG_PRESET_BASE + idx as u32,
                c.name,
                cur_bg_custom.as_deref() == Some(hex.as_str()),
                true,
            );
        }
        AppendMenuW(bg_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(bg_sub, CMD_BG_CUSTOM, "自选背景颜色...", false, true);
        let bg_label = to_wide("背景颜色");
        AppendMenuW(custom_sub, MF_POPUP, bg_sub as usize, bg_label.as_ptr());

        let header_sub = CreatePopupMenu();
        append_menu_item(
            header_sub,
            CMD_HEADER_DEFAULT,
            "跟随背景自动配色",
            cur_header_custom.is_none(),
            true,
        );
        append_menu_item(
            header_sub,
            CMD_HEADER_MATCH_BG,
            "与背景同色（极简一体）",
            cur_header_custom.as_deref() == Some(eff_bg_hex.as_str()),
            true,
        );
        AppendMenuW(header_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(header_sub, CMD_HEADER_CUSTOM, "自选标题栏颜色...", false, true);
        let header_label = to_wide("标题栏颜色");
        AppendMenuW(custom_sub, MF_POPUP, header_sub as usize, header_label.as_ptr());

        let text_sub = CreatePopupMenu();
        append_menu_item(
            text_sub,
            CMD_TEXT_DEFAULT,
            "跟随主题自动适配",
            cur_text_custom.is_none(),
            true,
        );
        AppendMenuW(text_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(text_sub, CMD_TEXT_CUSTOM, "自选默认文字颜色...", false, true);
        let text_label = to_wide("默认文字颜色");
        AppendMenuW(custom_sub, MF_POPUP, text_sub as usize, text_label.as_ptr());

        let accent_sub = CreatePopupMenu();
        append_menu_item(
            accent_sub,
            CMD_ACCENT_DEFAULT,
            "跟随主题",
            cur_accent_custom.is_none(),
            true,
        );
        AppendMenuW(accent_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(accent_sub, CMD_ACCENT_CUSTOM, "自选强调色...", false, true);
        let accent_label = to_wide("强调色（图标 / 勾选框）");
        AppendMenuW(custom_sub, MF_POPUP, accent_sub as usize, accent_label.as_ptr());

        AppendMenuW(custom_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(
            custom_sub,
            CMD_RESET_CUSTOM_COLORS,
            "恢复当前主题默认配色",
            false,
            has_custom_colors,
        );
        let custom_label = to_wide("自定义外观颜色");
        AppendMenuW(menu, MF_POPUP, custom_sub as usize, custom_label.as_ptr());

        let op_sub = CreatePopupMenu();
        for (idx, op) in OPACITY_LEVELS.iter().enumerate() {
            let label = format!("{}% 透明度", (op * 100.0).round() as i32);
            append_menu_item(
                op_sub,
                CMD_OPACITY_BASE + idx as u32,
                &label,
                (cur_opacity - op).abs() < 0.05,
                true,
            );
        }
        let op_label = to_wide("调整便签透明度");
        AppendMenuW(menu, MF_POPUP, op_sub as usize, op_label.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_DELETE_NOTE, "删除此便签", false, true);

        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            anchor.x,
            anchor.y,
            hwnd,
            ptr::null(),
        ) as u32;
        DestroyMenu(menu);
        selected
    };

    handle_menu_command(hwnd, cmd, &title);
}

fn show_richedit_context_menu(hwnd: HWND) {
    let info = with_state(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        let (s, e) = get_selection(st.richedit_hwnd);
        (caps.can_edit_body, e > s, st.note.title.clone())
    });
    let Some((can_format, has_sel, title)) = info else {
        return;
    };

    let mut pt: POINT = unsafe { zeroed() };
    unsafe {
        GetCursorPos(&mut pt);
    }

    let cmd = unsafe {
        let menu = CreatePopupMenu();
        build_text_format_submenus(menu, can_format, has_sel);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_EDIT_CUT, "剪切 (Ctrl+X)", false, can_format && has_sel);
        append_menu_item(menu, CMD_EDIT_COPY, "复制 (Ctrl+C)", false, has_sel);
        append_menu_item(menu, CMD_EDIT_PASTE, "粘贴纯文本 (Ctrl+V)", false, can_format);
        append_menu_item(menu, CMD_EDIT_SELECT_ALL, "全选 (Ctrl+A)", false, true);

        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            hwnd,
            ptr::null(),
        ) as u32;
        DestroyMenu(menu);
        selected
    };

    handle_menu_command(hwnd, cmd, &title);
}

fn handle_menu_command(hwnd: HWND, cmd: u32, title: &str) {
    if cmd == 0 {
        return;
    }

    match cmd {
        CMD_RENAME => start_inline_edit(hwnd, InlineEditMode::Title),
        CMD_ADD_TODO => start_inline_edit(hwnd, InlineEditMode::NewTodo),
        CMD_CLEAR_COMPLETED_TODOS => clear_completed_todos(hwnd),
        CMD_MODE_TEXT => {
            commit_active_inline_edit(hwnd);
            with_state_mut(hwnd, |st| {
                st.note.note_type = NoteType::Text;
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_MODE_TODO => {
            commit_active_inline_edit(hwnd);
            with_state_mut(hwnd, |st| {
                st.note.note_type = NoteType::Todo;
                if st.note.todos.is_empty() {
                    st.note.todos.push(TodoItem::new("第一项任务", false));
                }
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_MODE_TABLE => {
            commit_active_inline_edit(hwnd);
            with_state_mut(hwnd, |st| {
                st.note.note_type = NoteType::Table;
                if st.note.table.is_none() {
                    st.note.table = Some(TableData::default_starter());
                }
                st.table_scroll_y = 0;
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_TABLE_ADD_ROW => add_table_row_and_edit(hwnd),
        CMD_TABLE_ADD_COL => add_table_col(hwnd),
        CMD_TABLE_TOGGLE_HEADER => toggle_table_header(hwnd),
        CMD_TABLE_COPY_TSV => copy_table_tsv(hwnd),
        CMD_DELETE_NOTE => {
            let msg = format!("确定删除便签「{title}」吗？");
            if confirm_question(hwnd, "删除便签", &msg) {
                notify_host(hwnd, WM_APP_NOTE_DELETE);
            }
        }
        CMD_HIGHLIGHT_CLEAR => apply_text_format_to_selection(hwnd, SpanEdit::SetHighlight(None)),
        CMD_FONT_DEFAULT => apply_text_format_to_selection(hwnd, SpanEdit::SetColor(None)),
        CMD_FONT_CUSTOM => {
            let initial = with_state(hwnd, |st| resolve_effective_theme(&st.note).0.text)
                .unwrap_or(Rgb::new(255, 255, 255));
            if let Some(picked) = pick_color_dialog(hwnd, initial) {
                apply_text_format_to_selection(hwnd, SpanEdit::SetColor(Some(picked.to_hex())));
            }
        }
        CMD_FORMAT_CLEAR => apply_text_format_to_selection(hwnd, SpanEdit::ClearAll),
        CMD_EDIT_CUT => {
            if let Some(re) = with_state(hwnd, |st| st.richedit_hwnd) {
                unsafe {
                    SendMessageW(re, 0x0300, 0, 0); // WM_CUT
                }
            }
        }
        CMD_EDIT_COPY => {
            if let Some(re) = with_state(hwnd, |st| st.richedit_hwnd) {
                unsafe {
                    SendMessageW(re, 0x0301, 0, 0); // WM_COPY
                }
            }
        }
        CMD_EDIT_PASTE => {
            if let Some(re) = with_state(hwnd, |st| st.richedit_hwnd) {
                paste_plain_text(re);
            }
        }
        CMD_EDIT_SELECT_ALL => {
            if let Some(re) = with_state(hwnd, |st| st.richedit_hwnd) {
                select_all(re);
            }
        }
        CMD_BORDER_DEFAULT => {
            with_state_mut(hwnd, |st| {
                st.note.border_color = None;
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_BORDER_NONE => {
            with_state_mut(hwnd, |st| {
                st.note.border_color = Some(BORDER_NONE_VALUE.to_string());
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_BORDER_CUSTOM => {
            let initial = with_state(hwnd, |st| resolve_effective_theme(&st.note).0.border)
                .unwrap_or(Rgb::new(234, 179, 8));
            if let Some(picked) = pick_color_dialog(hwnd, initial) {
                with_state_mut(hwnd, |st| {
                    st.note.border_color = Some(picked.to_hex());
                });
                sync_window_visuals(hwnd);
                mark_changed(hwnd);
            }
        }
        CMD_BG_DEFAULT => {
            with_state_mut(hwnd, |st| {
                st.note.background_color = None;
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_BG_CUSTOM => {
            let initial = with_state(hwnd, |st| resolve_effective_theme(&st.note).0.background)
                .unwrap_or(Rgb::new(24, 24, 28));
            if let Some(picked) = pick_color_dialog(hwnd, initial) {
                with_state_mut(hwnd, |st| {
                    st.note.background_color = Some(picked.to_hex());
                });
                sync_window_visuals(hwnd);
                mark_changed(hwnd);
            }
        }
        CMD_HEADER_DEFAULT => {
            with_state_mut(hwnd, |st| {
                st.note.header_color = None;
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_HEADER_MATCH_BG => {
            with_state_mut(hwnd, |st| {
                let (eff, _) = resolve_effective_theme(&st.note);
                st.note.header_color = Some(eff.background.to_hex());
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_HEADER_CUSTOM => {
            let initial = with_state(hwnd, |st| resolve_effective_theme(&st.note).0.header)
                .unwrap_or(Rgb::new(36, 36, 42));
            if let Some(picked) = pick_color_dialog(hwnd, initial) {
                with_state_mut(hwnd, |st| {
                    st.note.header_color = Some(picked.to_hex());
                });
                sync_window_visuals(hwnd);
                mark_changed(hwnd);
            }
        }
        CMD_TEXT_DEFAULT => {
            with_state_mut(hwnd, |st| {
                st.note.text_color = None;
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_TEXT_CUSTOM => {
            let initial = with_state(hwnd, |st| resolve_effective_theme(&st.note).0.text)
                .unwrap_or(Rgb::new(244, 244, 245));
            if let Some(picked) = pick_color_dialog(hwnd, initial) {
                with_state_mut(hwnd, |st| {
                    st.note.text_color = Some(picked.to_hex());
                });
                sync_window_visuals(hwnd);
                mark_changed(hwnd);
            }
        }
        CMD_ACCENT_DEFAULT => {
            with_state_mut(hwnd, |st| {
                st.note.accent_color = None;
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        CMD_ACCENT_CUSTOM => {
            let initial = with_state(hwnd, |st| resolve_effective_theme(&st.note).0.accent)
                .unwrap_or(Rgb::new(234, 179, 8));
            if let Some(picked) = pick_color_dialog(hwnd, initial) {
                with_state_mut(hwnd, |st| {
                    st.note.accent_color = Some(picked.to_hex());
                });
                sync_window_visuals(hwnd);
                mark_changed(hwnd);
            }
        }
        CMD_RESET_CUSTOM_COLORS => {
            with_state_mut(hwnd, |st| {
                st.note.clear_custom_colors();
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        c if (CMD_BORDER_PRESET_BASE..CMD_BORDER_PRESET_BASE + BORDER_PRESETS.len() as u32)
            .contains(&c) =>
        {
            let idx = (c - CMD_BORDER_PRESET_BASE) as usize;
            let hex = BORDER_PRESETS[idx].rgb.to_hex();
            with_state_mut(hwnd, |st| {
                st.note.border_color = Some(hex);
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        c if (CMD_BG_PRESET_BASE..CMD_BG_PRESET_BASE + BACKGROUND_PRESETS.len() as u32)
            .contains(&c) =>
        {
            let idx = (c - CMD_BG_PRESET_BASE) as usize;
            let hex = BACKGROUND_PRESETS[idx].rgb.to_hex();
            with_state_mut(hwnd, |st| {
                st.note.background_color = Some(hex);
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        c if (CMD_HIGHLIGHT_BASE..CMD_HIGHLIGHT_BASE + HIGHLIGHT_COLORS.len() as u32)
            .contains(&c) =>
        {
            let idx = (c - CMD_HIGHLIGHT_BASE) as usize;
            let hex = HIGHLIGHT_COLORS[idx].rgb.to_hex();
            apply_text_format_to_selection(hwnd, SpanEdit::SetHighlight(Some(hex)));
        }
        c if (CMD_FONT_BASE..CMD_FONT_BASE + FONT_COLORS.len() as u32).contains(&c) => {
            let idx = (c - CMD_FONT_BASE) as usize;
            let hex = FONT_COLORS[idx].rgb.to_hex();
            apply_text_format_to_selection(hwnd, SpanEdit::SetColor(Some(hex)));
        }
        c if (CMD_THEME_BASE..CMD_THEME_BASE + THEMES.len() as u32).contains(&c) => {
            let idx = (c - CMD_THEME_BASE) as usize;
            with_state_mut(hwnd, |st| {
                st.note.color = THEMES[idx].key.to_string();
                st.note.clear_custom_colors();
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        c if (CMD_OPACITY_BASE..CMD_OPACITY_BASE + OPACITY_LEVELS.len() as u32).contains(&c) => {
            let idx = (c - CMD_OPACITY_BASE) as usize;
            with_state_mut(hwnd, |st| {
                st.note.opacity = OPACITY_LEVELS[idx];
            });
            sync_window_visuals(hwnd);
            mark_changed(hwnd);
        }
        _ => {}
    }
}

fn show_todo_context_menu(hwnd: HWND, todo_idx: usize) {
    let info = with_state(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body {
            return None;
        }
        let item = st.note.todos.get(todo_idx)?;
        let completed_count = st.note.todos.iter().filter(|t| t.completed).count();
        Some((
            item.color.clone(),
            item.highlight.clone(),
            resolve_effective_theme(&st.note).0.text,
            completed_count,
        ))
    })
    .flatten();

    let Some((cur_fg, cur_hl, default_fg, completed_count)) = info else {
        return;
    };

    let mut pt: POINT = unsafe { zeroed() };
    unsafe {
        GetCursorPos(&mut pt);
    }

    let cmd = unsafe {
        let menu = CreatePopupMenu();
        append_menu_item(menu, CMD_TODO_EDIT_TEXT, "编辑待办文字", false, true);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let fg_sub = CreatePopupMenu();
        append_menu_item(fg_sub, CMD_TODO_FONT_DEFAULT, "默认（跟随主题）", cur_fg.is_none(), true);
        AppendMenuW(fg_sub, MF_SEPARATOR, 0, ptr::null());
        for (idx, c) in FONT_COLORS.iter().enumerate() {
            let hex = c.rgb.to_hex();
            append_menu_item(
                fg_sub,
                CMD_TODO_FONT_BASE + idx as u32,
                c.name,
                cur_fg.as_deref() == Some(hex.as_str()),
                true,
            );
        }
        AppendMenuW(fg_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(fg_sub, CMD_TODO_FONT_CUSTOM, "自定义颜色...", false, true);
        let fg_label = to_wide("文字颜色");
        AppendMenuW(menu, MF_POPUP, fg_sub as usize, fg_label.as_ptr());

        let hl_sub = CreatePopupMenu();
        for (idx, c) in HIGHLIGHT_COLORS.iter().enumerate() {
            let hex = c.rgb.to_hex();
            append_menu_item(
                hl_sub,
                CMD_TODO_HL_BASE + idx as u32,
                c.name,
                cur_hl.as_deref() == Some(hex.as_str()),
                true,
            );
        }
        AppendMenuW(hl_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(hl_sub, CMD_TODO_HL_CLEAR, "清除荧光", false, cur_hl.is_some());
        let hl_label = to_wide("荧光笔标记");
        AppendMenuW(menu, MF_POPUP, hl_sub as usize, hl_label.as_ptr());

        append_menu_item(
            menu,
            CMD_TODO_CLEAR_ALL,
            "清除此项格式",
            false,
            cur_fg.is_some() || cur_hl.is_some(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_TODO_DELETE, "删除此待办", false, true);
        let clear_label = if completed_count > 0 {
            format!("清理已完成待办 ({completed_count})")
        } else {
            "清理已完成待办".to_string()
        };
        append_menu_item(
            menu,
            CMD_TODO_CLEAR_COMPLETED,
            &clear_label,
            false,
            completed_count > 0,
        );

        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            hwnd,
            ptr::null(),
        ) as u32;
        DestroyMenu(menu);
        selected
    };

    if cmd == 0 {
        return;
    }

    match cmd {
        CMD_TODO_EDIT_TEXT => start_inline_edit(hwnd, InlineEditMode::EditTodo(todo_idx)),
        CMD_TODO_DELETE => {
            let mut rc: RECT = unsafe { zeroed() };
            unsafe {
                GetClientRect(hwnd, &mut rc);
            }
            let h = rc.bottom - rc.top;
            with_state_mut(hwnd, |st| {
                if todo_idx < st.note.todos.len() {
                    st.note.todos.remove(todo_idx);
                    let max_scroll = compute_max_todo_scroll(&st.note, h, st.dpi);
                    st.todo_scroll_y = st.todo_scroll_y.clamp(0, max_scroll);
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        CMD_TODO_CLEAR_COMPLETED => clear_completed_todos(hwnd),
        CMD_TODO_FONT_DEFAULT => {
            with_state_mut(hwnd, |st| {
                if let Some(t) = st.note.todos.get_mut(todo_idx) {
                    t.color = None;
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        CMD_TODO_FONT_CUSTOM => {
            let init = cur_fg.as_deref().and_then(Rgb::from_hex).unwrap_or(default_fg);
            if let Some(picked) = pick_color_dialog(hwnd, init) {
                with_state_mut(hwnd, |st| {
                    if let Some(t) = st.note.todos.get_mut(todo_idx) {
                        t.color = Some(picked.to_hex());
                    }
                });
                mark_changed(hwnd);
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
        }
        CMD_TODO_HL_CLEAR => {
            with_state_mut(hwnd, |st| {
                if let Some(t) = st.note.todos.get_mut(todo_idx) {
                    t.highlight = None;
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        CMD_TODO_CLEAR_ALL => {
            with_state_mut(hwnd, |st| {
                if let Some(t) = st.note.todos.get_mut(todo_idx) {
                    t.color = None;
                    t.highlight = None;
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        c if (CMD_TODO_FONT_BASE..CMD_TODO_FONT_BASE + FONT_COLORS.len() as u32).contains(&c) => {
            let hex = FONT_COLORS[(c - CMD_TODO_FONT_BASE) as usize].rgb.to_hex();
            with_state_mut(hwnd, |st| {
                if let Some(t) = st.note.todos.get_mut(todo_idx) {
                    t.color = Some(hex);
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        c if (CMD_TODO_HL_BASE..CMD_TODO_HL_BASE + HIGHLIGHT_COLORS.len() as u32).contains(&c) => {
            let hex = HIGHLIGHT_COLORS[(c - CMD_TODO_HL_BASE) as usize].rgb.to_hex();
            with_state_mut(hwnd, |st| {
                if let Some(t) = st.note.todos.get_mut(todo_idx) {
                    t.highlight = Some(hex);
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone, Copy)]
enum TodoHit {
    Checkbox(usize),
    Text(usize),
    Delete(usize),
    AddRow,
    EmptyArea,
}

fn hit_test_todo(
    st: &StickyWindowState,
    x: i32,
    y: i32,
    client_w: i32,
    client_h: i32,
) -> Option<TodoHit> {
    if st.note.is_collapsed || st.note.note_type != NoteType::Todo {
        return None;
    }
    let dpi = st.dpi;
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let pad_x = scale_px(CONTENT_PAD_X_LOGICAL, dpi);
    let pad_top = scale_px(CONTENT_PAD_Y_LOGICAL, dpi);
    let body_top = header_h + pad_top;
    let body_bottom = (client_h - scale_px(6, dpi)).max(body_top);
    if y < body_top || y > body_bottom {
        return None;
    }
    if st.note.todos.is_empty() {
        return Some(TodoHit::EmptyArea);
    }
    let max_scroll = compute_max_todo_scroll(&st.note, client_h, dpi);
    let scrollbar_reserve = if max_scroll > 0 { scale_px(8, dpi) } else { 0 };
    let content_right = client_w - pad_x - scrollbar_reserve;

    let row_h = scale_px(TODO_ROW_HEIGHT_LOGICAL, dpi);
    let row_idx = ((y - body_top + st.todo_scroll_y) / row_h) as usize;
    if row_idx < st.note.todos.len() {
        let cb_right = pad_x + scale_px(18, dpi);
        let del_left = content_right - scale_px(24, dpi);
        if x >= pad_x - 2 && x <= cb_right {
            Some(TodoHit::Checkbox(row_idx))
        } else if !st.note.is_locked && x >= del_left && x <= content_right + 2 {
            Some(TodoHit::Delete(row_idx))
        } else {
            Some(TodoHit::Text(row_idx))
        }
    } else if row_idx == st.note.todos.len() && !st.note.is_locked {
        Some(TodoHit::AddRow)
    } else {
        Some(TodoHit::EmptyArea)
    }
}

fn show_table_context_menu(hwnd: HWND, row: usize, col: usize) {
    commit_active_inline_edit(hwnd);
    let info = with_state(hwnd, |st| {
        let caps = WindowCapabilities::from_note(&st.note);
        if !caps.can_edit_body || st.note.note_type != NoteType::Table {
            return None;
        }
        let table = st.note.table.as_ref()?;
        let cell = table.rows.get(row)?.get(col)?;
        Some((
            cell.color.clone(),
            cell.highlight.clone(),
            resolve_effective_theme(&st.note).0.text,
            table.row_count(),
            table.col_count(),
            table.has_header,
        ))
    })
    .flatten();

    let Some((cur_fg, cur_hl, default_fg, rows, cols, has_header)) = info else {
        return;
    };

    let has_clip = read_clipboard_text(hwnd).is_some_and(|s| !s.is_empty());

    let mut pt: POINT = unsafe { zeroed() };
    unsafe {
        GetCursorPos(&mut pt);
    }

    let cmd = unsafe {
        let menu = CreatePopupMenu();
        append_menu_item(menu, CMD_CELL_EDIT, "编辑此单元格", false, true);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let fg_sub = CreatePopupMenu();
        append_menu_item(fg_sub, CMD_CELL_FONT_DEFAULT, "默认（跟随主题）", cur_fg.is_none(), true);
        AppendMenuW(fg_sub, MF_SEPARATOR, 0, ptr::null());
        for (idx, c) in FONT_COLORS.iter().enumerate() {
            let hex = c.rgb.to_hex();
            append_menu_item(
                fg_sub,
                CMD_CELL_FONT_BASE + idx as u32,
                c.name,
                cur_fg.as_deref() == Some(hex.as_str()),
                true,
            );
        }
        AppendMenuW(fg_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(fg_sub, CMD_CELL_FONT_CUSTOM, "自定义颜色...", false, true);
        let fg_label = to_wide("单元格文字颜色");
        AppendMenuW(menu, MF_POPUP, fg_sub as usize, fg_label.as_ptr());

        let hl_sub = CreatePopupMenu();
        for (idx, c) in HIGHLIGHT_COLORS.iter().enumerate() {
            let hex = c.rgb.to_hex();
            append_menu_item(
                hl_sub,
                CMD_CELL_HL_BASE + idx as u32,
                c.name,
                cur_hl.as_deref() == Some(hex.as_str()),
                true,
            );
        }
        AppendMenuW(hl_sub, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(hl_sub, CMD_CELL_HL_CLEAR, "清除荧光", false, cur_hl.is_some());
        let hl_label = to_wide("单元格底色高亮");
        AppendMenuW(menu, MF_POPUP, hl_sub as usize, hl_label.as_ptr());

        append_menu_item(
            menu,
            CMD_CELL_CLEAR_FORMAT,
            "清除此单元格格式",
            false,
            cur_fg.is_some() || cur_hl.is_some(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_CELL_INSERT_ROW_ABOVE, "在上方插入行", false, rows < MAX_TABLE_ROWS);
        append_menu_item(menu, CMD_CELL_INSERT_ROW_BELOW, "在下方插入行", false, rows < MAX_TABLE_ROWS);
        append_menu_item(menu, CMD_CELL_DELETE_ROW, "删除当前行", false, rows > 1);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_CELL_INSERT_COL_LEFT, "在左侧插入列", false, cols < MAX_TABLE_COLS);
        append_menu_item(menu, CMD_CELL_INSERT_COL_RIGHT, "在右侧插入列", false, cols < MAX_TABLE_COLS);
        append_menu_item(menu, CMD_CELL_DELETE_COL, "删除当前列", false, cols > 1);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_CELL_TOGGLE_HEADER, "首行作为表头", has_header, true);
        append_menu_item(menu, CMD_CELL_RESET_WIDTHS, "重置等宽列宽", false, true);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        append_menu_item(menu, CMD_CELL_PASTE_TSV, "从此格粘贴表格 (TSV)", false, has_clip);
        append_menu_item(menu, CMD_CELL_COPY_TSV, "复制整表 (TSV)", false, true);

        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            hwnd,
            ptr::null(),
        ) as u32;
        DestroyMenu(menu);
        selected
    };

    if cmd == 0 {
        return;
    }

    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        GetClientRect(hwnd, &mut rc);
    }
    let h = rc.bottom - rc.top;

    match cmd {
        CMD_CELL_EDIT => start_inline_edit(hwnd, InlineEditMode::EditTableCell(row, col)),
        CMD_CELL_INSERT_ROW_ABOVE => {
            let ok = with_state_mut(hwnd, |st| {
                st.note.table.as_mut().is_some_and(|t| t.insert_row(row))
            })
            .unwrap_or(false);
            if ok {
                mark_changed(hwnd);
                start_inline_edit(hwnd, InlineEditMode::EditTableCell(row, col));
            }
        }
        CMD_CELL_INSERT_ROW_BELOW => {
            let ok = with_state_mut(hwnd, |st| {
                st.note.table.as_mut().is_some_and(|t| t.insert_row(row + 1))
            })
            .unwrap_or(false);
            if ok {
                mark_changed(hwnd);
                start_inline_edit(hwnd, InlineEditMode::EditTableCell(row + 1, col));
            }
        }
        CMD_CELL_DELETE_ROW => {
            let ok = with_state_mut(hwnd, |st| {
                let deleted = st.note.table.as_mut().is_some_and(|t| t.delete_row(row));
                if deleted {
                    let max_scroll = compute_max_table_scroll(&st.note, h, st.dpi);
                    st.table_scroll_y = st.table_scroll_y.clamp(0, max_scroll);
                    st.hovered_table_cell = None;
                }
                deleted
            })
            .unwrap_or(false);
            if ok {
                mark_changed(hwnd);
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
        }
        CMD_CELL_INSERT_COL_LEFT => {
            let ok = with_state_mut(hwnd, |st| {
                st.note.table.as_mut().is_some_and(|t| t.insert_col(col))
            })
            .unwrap_or(false);
            if ok {
                mark_changed(hwnd);
                start_inline_edit(hwnd, InlineEditMode::EditTableCell(row, col));
            }
        }
        CMD_CELL_INSERT_COL_RIGHT => {
            let ok = with_state_mut(hwnd, |st| {
                st.note.table.as_mut().is_some_and(|t| t.insert_col(col + 1))
            })
            .unwrap_or(false);
            if ok {
                mark_changed(hwnd);
                start_inline_edit(hwnd, InlineEditMode::EditTableCell(row, col + 1));
            }
        }
        CMD_CELL_DELETE_COL => {
            let ok = with_state_mut(hwnd, |st| {
                let deleted = st.note.table.as_mut().is_some_and(|t| t.delete_col(col));
                if deleted {
                    st.hovered_table_cell = None;
                }
                deleted
            })
            .unwrap_or(false);
            if ok {
                mark_changed(hwnd);
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
        }
        CMD_CELL_TOGGLE_HEADER => toggle_table_header(hwnd),
        CMD_CELL_RESET_WIDTHS => {
            with_state_mut(hwnd, |st| {
                if let Some(table) = st.note.table.as_mut() {
                    table.reset_col_weights();
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        CMD_CELL_PASTE_TSV => {
            if let Some(tsv) = read_clipboard_text(hwnd) {
                paste_tsv_at_cell(hwnd, row, col, &tsv);
            }
        }
        CMD_CELL_COPY_TSV => copy_table_tsv(hwnd),
        CMD_CELL_FONT_DEFAULT => {
            with_state_mut(hwnd, |st| {
                if let Some(cell) = st
                    .note
                    .table
                    .as_mut()
                    .and_then(|t| t.rows.get_mut(row))
                    .and_then(|r| r.get_mut(col))
                {
                    cell.color = None;
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        CMD_CELL_FONT_CUSTOM => {
            let init = cur_fg.as_deref().and_then(Rgb::from_hex).unwrap_or(default_fg);
            if let Some(picked) = pick_color_dialog(hwnd, init) {
                with_state_mut(hwnd, |st| {
                    if let Some(cell) = st
                        .note
                        .table
                        .as_mut()
                        .and_then(|t| t.rows.get_mut(row))
                        .and_then(|r| r.get_mut(col))
                    {
                        cell.color = Some(picked.to_hex());
                    }
                });
                mark_changed(hwnd);
                unsafe {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
        }
        CMD_CELL_HL_CLEAR => {
            with_state_mut(hwnd, |st| {
                if let Some(cell) = st
                    .note
                    .table
                    .as_mut()
                    .and_then(|t| t.rows.get_mut(row))
                    .and_then(|r| r.get_mut(col))
                {
                    cell.highlight = None;
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        CMD_CELL_CLEAR_FORMAT => {
            with_state_mut(hwnd, |st| {
                if let Some(cell) = st
                    .note
                    .table
                    .as_mut()
                    .and_then(|t| t.rows.get_mut(row))
                    .and_then(|r| r.get_mut(col))
                {
                    cell.color = None;
                    cell.highlight = None;
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        c if (CMD_CELL_FONT_BASE..CMD_CELL_FONT_BASE + FONT_COLORS.len() as u32).contains(&c) => {
            let hex = FONT_COLORS[(c - CMD_CELL_FONT_BASE) as usize].rgb.to_hex();
            with_state_mut(hwnd, |st| {
                if let Some(cell) = st
                    .note
                    .table
                    .as_mut()
                    .and_then(|t| t.rows.get_mut(row))
                    .and_then(|r| r.get_mut(col))
                {
                    cell.color = Some(hex);
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        c if (CMD_CELL_HL_BASE..CMD_CELL_HL_BASE + HIGHLIGHT_COLORS.len() as u32).contains(&c) => {
            let hex = HIGHLIGHT_COLORS[(c - CMD_CELL_HL_BASE) as usize].rgb.to_hex();
            with_state_mut(hwnd, |st| {
                if let Some(cell) = st
                    .note
                    .table
                    .as_mut()
                    .and_then(|t| t.rows.get_mut(row))
                    .and_then(|r| r.get_mut(col))
                {
                    cell.highlight = Some(hex);
                }
            });
            mark_changed(hwnd);
            unsafe {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone, Copy)]
enum TableHit {
    Cell(usize, usize),
    ColDivider(usize),
    Action(TableFooterAction),
}

fn hit_test_table(
    st: &StickyWindowState,
    x: i32,
    y: i32,
    client_w: i32,
    client_h: i32,
) -> Option<TableHit> {
    if st.note.is_collapsed || st.note.note_type != NoteType::Table {
        return None;
    }
    let table = st.note.table.as_ref()?;
    let dpi = st.dpi;
    let m = compute_table_metrics(&st.note, table, client_w, client_h, dpi);
    if y < m.body_top || y > m.body_bottom {
        return None;
    }

    let scroll_rows = table.row_count().saturating_sub(m.start_scroll_row) as i32;
    let visible_table_bottom =
        (m.scroll_top + scroll_rows * m.row_h - st.table_scroll_y).min(m.body_bottom);

    // 1. Interior column dividers (priority over cell edges for smooth resizing)
    if !st.note.is_locked && y >= m.body_top && y < visible_table_bottom {
        let tol = scale_px(4, dpi).max(3);
        for i in 0..table.col_count().saturating_sub(1) {
            if (x - m.col_edges[i + 1]).abs() <= tol {
                return Some(TableHit::ColDivider(i));
            }
        }
    }

    // 2. Quick footer action buttons (+ 新增行 / + 新增列)
    if !st.note.is_locked && y >= m.scroll_top && y < m.body_bottom {
        let (add_row_rc, add_col_rc) = table_footer_button_rects(&m, table, st.table_scroll_y, dpi);
        if table.row_count() < MAX_TABLE_ROWS && pt_in_rect(add_row_rc, x, y) {
            return Some(TableHit::Action(TableFooterAction::AddRow));
        }
        if table.col_count() < MAX_TABLE_COLS && pt_in_rect(add_col_rc, x, y) {
            return Some(TableHit::Action(TableFooterAction::AddCol));
        }
    }

    // 3. Cells (pinned header row or scrolled body rows)
    if x < m.table_left || x >= m.table_right {
        return None;
    }

    let row_idx = if m.start_scroll_row == 1 && y >= m.body_top && y < m.scroll_top {
        Some(0)
    } else if y >= m.scroll_top && y < visible_table_bottom {
        let rel = (y - m.scroll_top + st.table_scroll_y) / m.row_h;
        let r = m.start_scroll_row + rel.max(0) as usize;
        if r < table.row_count() {
            Some(r)
        } else {
            None
        }
    } else {
        None
    }?;

    for c in 0..table.col_count() {
        if x >= m.col_edges[c] && x < m.col_edges[c + 1] {
            return Some(TableHit::Cell(row_idx, c));
        }
    }
    None
}

fn header_button_tooltip_text(note: &StickyNoteData, btn: HeaderButtonId) -> &'static str {
    let caps = WindowCapabilities::from_note(note);
    match btn {
        HeaderButtonId::AddTodo => {
            if note.note_type == NoteType::Table {
                "新增一行表格"
            } else {
                "添加新待办事项"
            }
        }
        HeaderButtonId::Collapse => {
            if !caps.can_collapse {
                "便签已锁定 · 先点击「锁」解锁"
            } else if note.is_collapsed {
                "展开便签内容"
            } else {
                "收起为标题条"
            }
        }
        HeaderButtonId::Variant => {
            if note.is_locked {
                "便签已锁定 · 先点击「锁」解锁"
            } else if note.is_collapsed {
                "请先展开便签再切换形态"
            } else {
                match note.variant {
                    NoteVariant::Strip => "长条模式 · 点击切换为卡片",
                    NoteVariant::Card => "卡片模式 · 点击切换为长条",
                }
            }
        }
        HeaderButtonId::Lock => {
            if note.is_locked {
                "已锁定防误触 · 点击解锁"
            } else {
                "已解锁 · 点击锁定防误触"
            }
        }
        HeaderButtonId::Pin => {
            if note.is_pinned {
                "已置顶 · 点击取消置顶"
            } else {
                "未置顶 · 点击置顶显示"
            }
        }
        HeaderButtonId::More => {
            if !caps.can_open_menu {
                "便签已锁定 · 先点击「锁」解锁"
            } else {
                "更多选项（主题 / 透明度 / 模式）"
            }
        }
    }
}

fn hide_header_tooltip(hwnd: HWND) {
    unsafe {
        KillTimer(hwnd, TOOLTIP_TIMER_ID);
    }
    let tip = with_state_mut(hwnd, |st| {
        st.tooltip_for_btn = None;
        let h = st.tooltip_hwnd;
        st.tooltip_hwnd = ptr::null_mut();
        h
    })
    .unwrap_or(ptr::null_mut());

    if !tip.is_null() {
        unsafe {
            DestroyWindow(tip);
        }
    }
}

fn show_header_tooltip(hwnd: HWND, btn: HeaderButtonId) {
    let already_open = with_state(hwnd, |st| {
        st.tooltip_for_btn == Some(btn) && !st.tooltip_hwnd.is_null()
    })
    .unwrap_or(false);
    if already_open {
        return;
    }

    hide_header_tooltip(hwnd);

    let setup = with_state(hwnd, |st| {
        let btn_rect = st.header_buttons.iter().find(|b| b.id == btn)?.rect;
        let (theme, _) = resolve_effective_theme(&st.note);
        let text = header_button_tooltip_text(&st.note, btn).to_string();
        let tip_bg = theme.header.blend(theme.background, 0.25);
        let tip_fg = contrasting_text_on(tip_bg, theme.text);
        Some((
            st.hinstance,
            st.dpi,
            btn_rect,
            text,
            tip_bg,
            tip_fg,
            theme.border,
        ))
    })
    .flatten();

    let Some((hinstance, dpi, btn_rect, text, bg, fg, border)) = setup else {
        return;
    };

    let font = create_ui_font(8.5, false, false, dpi);
    let (tip_w, tip_h) = unsafe {
        let hdc = CreateCompatibleDC(ptr::null_mut());
        let old = SelectObject(hdc, font);
        let mut calc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let wtxt = to_wide(&text);
        DrawTextW(
            hdc,
            wtxt.as_ptr(),
            -1,
            &mut calc,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old);
        DeleteDC(hdc);
        let pad_x = scale_px(10, dpi);
        let pad_y = scale_px(5, dpi);
        (
            (calc.right - calc.left).max(20) + pad_x * 2,
            (calc.bottom - calc.top).max(14) + pad_y * 2,
        )
    };

    let mut anchor_pt = POINT {
        x: (btn_rect.left + btn_rect.right) / 2,
        y: btn_rect.bottom + scale_px(6, dpi),
    };
    unsafe {
        ClientToScreen(hwnd, &mut anchor_pt);
    }

    let mut tx = anchor_pt.x - tip_w / 2;
    let mut ty = anchor_pt.y;

    let monitors = enumerate_monitor_work_areas();
    let work = monitors
        .iter()
        .copied()
        .find(|r| {
            anchor_pt.x >= r.left
                && anchor_pt.x <= r.right
                && anchor_pt.y >= r.top
                && anchor_pt.y <= r.bottom
        })
        .or_else(|| monitors.first().copied());

    if let Some(wa) = work {
        let margin = scale_px(4, dpi);
        if tx + tip_w > wa.right - margin {
            tx = wa.right - margin - tip_w;
        }
        if tx < wa.left + margin {
            tx = wa.left + margin;
        }
        if ty + tip_h > wa.bottom - margin {
            let mut top_pt = POINT {
                x: anchor_pt.x,
                y: btn_rect.top - scale_px(6, dpi),
            };
            unsafe {
                ClientToScreen(hwnd, &mut top_pt);
            }
            ty = (top_pt.y - tip_h).max(wa.top + margin);
        }
    }

    let class_w = to_wide(TOOLTIP_CLASS_NAME);
    let empty_w = to_wide("");
    let tip_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_w.as_ptr(),
            empty_w.as_ptr(),
            WS_POPUP | WS_DISABLED,
            tx,
            ty,
            tip_w,
            tip_h,
            hwnd,
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };

    if tip_hwnd.is_null() {
        unsafe {
            DeleteObject(font);
        }
        return;
    }

    let use_dwm_border = apply_dwm_border_color(tip_hwnd, Some(border.to_colorref()));
    let _ = apply_dwm_rounded_corners(tip_hwnd);

    let tip_state = Box::new(TooltipState {
        text,
        bg,
        fg,
        border,
        font,
        use_dwm_border,
    });

    unsafe {
        set_window_user_data(tip_hwnd, Box::into_raw(tip_state) as isize);
        ShowWindow(tip_hwnd, SW_SHOWNA);
    }

    with_state_mut(hwnd, |st| {
        st.tooltip_hwnd = tip_hwnd;
        st.tooltip_for_btn = Some(btn);
    });
}

unsafe extern "system" fn tooltip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let ptr = get_window_user_data(hwnd) as *const TooltipState;
            if !ptr.is_null() {
                let st = &*ptr;
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);

                let bg_brush = CreateSolidBrush(st.bg.to_colorref());
                FillRect(hdc, &rc, bg_brush);
                DeleteObject(bg_brush);

                if !st.use_dwm_border {
                    let pen = CreatePen(PS_SOLID, 1, st.border.to_colorref());
                    let old_pen = SelectObject(hdc, pen);
                    let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    RoundRect(hdc, 0, 0, rc.right, rc.bottom, 6, 6);
                    SelectObject(hdc, old_brush);
                    SelectObject(hdc, old_pen);
                    DeleteObject(pen);
                }

                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, st.fg.to_colorref());
                let old_font = SelectObject(hdc, st.font);
                let wtxt = to_wide(&st.text);
                DrawTextW(
                    hdc,
                    wtxt.as_ptr(),
                    -1,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                SelectObject(hdc, old_font);
            }
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_NCDESTROY => {
            let ptr = get_window_user_data(hwnd) as *mut TooltipState;
            if !ptr.is_null() {
                set_window_user_data(hwnd, 0);
                let st = Box::from_raw(ptr);
                if !st.font.is_null() {
                    DeleteObject(st.font);
                }
            }
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn handle_nchittest(hwnd: HWND, lparam: LPARAM) -> isize {
    let mut pt = POINT {
        x: get_x_lparam(lparam),
        y: get_y_lparam(lparam),
    };
    let mut rc: RECT = unsafe { zeroed() };
    unsafe {
        ScreenToClient(hwnd, &mut pt);
        GetClientRect(hwnd, &mut rc);
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;

    let info = with_state(hwnd, |st| {
        (WindowCapabilities::from_note(&st.note), st.dpi)
    });
    let Some((caps, dpi)) = info else {
        return HTCLIENT as isize;
    };

    if !caps.can_resize {
        return HTCLIENT as isize;
    }

    let border = scale_px(RESIZE_BORDER_LOGICAL, dpi);
    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, dpi);
    let left = pt.x <= border;
    let right = pt.x >= w - border;
    let bottom = pt.y >= h - border;
    let grip = pt.x >= w - scale_px(18, dpi) && pt.y >= h - scale_px(18, dpi);

    if grip || (right && bottom) {
        return HTBOTTOMRIGHT as isize;
    }
    if left && bottom {
        return HTBOTTOMLEFT as isize;
    }
    if left && pt.y > header_h {
        return HTLEFT as isize;
    }
    if right && pt.y > header_h {
        return HTRIGHT as isize;
    }
    if bottom {
        return HTBOTTOM as isize;
    }
    HTCLIENT as isize
}

unsafe extern "system" fn sticky_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint_window(hwnd);
            return 0;
        }
        WM_ACTIVATE => {
            if loword(wparam) != 0 {
                notify_host(hwnd, WM_APP_NOTE_FOCUSED);
            }
        }
        WM_NCHITTEST => {
            return handle_nchittest(hwnd, lparam);
        }
        WM_SETCURSOR => {
            let hit = loword(lparam as usize) as u32;
            let cursor_id = if hit == HTLEFT as u32 || hit == HTRIGHT as u32 {
                Some(IDC_SIZEWE)
            } else if hit == HTBOTTOM as u32 {
                Some(IDC_SIZENS)
            } else if hit == HTBOTTOMLEFT as u32 {
                Some(IDC_SIZENESW)
            } else if hit == HTBOTTOMRIGHT as u32 {
                Some(IDC_SIZENWSE)
            } else if hit == HTCLIENT as u32 {
                let mut pt: POINT = zeroed();
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);
                with_state(hwnd, |st| {
                    if st.dragging_col_divider.is_some() {
                        return IDC_SIZEWE;
                    }
                    let header_h = scale_px(HEADER_HEIGHT_LOGICAL, st.dpi);
                    if pt.y < header_h {
                        if st
                            .header_buttons
                            .iter()
                            .any(|b| pt_in_rect(b.rect, pt.x, pt.y))
                        {
                            IDC_HAND
                        } else if !st.note.is_locked {
                            IDC_SIZEALL
                        } else {
                            IDC_ARROW
                        }
                    } else if matches!(
                        hit_test_todo(st, pt.x, pt.y, rc.right - rc.left, rc.bottom - rc.top),
                        Some(TodoHit::Checkbox(_))
                            | Some(TodoHit::Delete(_))
                            | Some(TodoHit::AddRow)
                    ) && !st.note.is_locked
                    {
                        IDC_HAND
                    } else if !st.note.is_locked {
                        match hit_test_table(st, pt.x, pt.y, rc.right - rc.left, rc.bottom - rc.top)
                        {
                            Some(TableHit::ColDivider(_)) => IDC_SIZEWE,
                            Some(TableHit::Action(_)) => IDC_HAND,
                            _ => IDC_ARROW,
                        }
                    } else {
                        IDC_ARROW
                    }
                })
            } else {
                None
            };
            if let Some(id) = cursor_id {
                SetCursor(LoadCursorW(ptr::null_mut(), id));
                return 1;
            }
        }
        WM_MOUSEMOVE => {
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;

            let drag_updated = with_state_mut(hwnd, |st| {
                let Some(drag) = st.dragging_col_divider else {
                    return false;
                };
                if let Some(table) = st.note.table.as_mut() {
                    if drag.col_idx + 1 < table.col_weights.len() && drag.total_px > 0 {
                        let dx = x - drag.start_x;
                        let delta_w = (dx as f32 / drag.total_px as f32) * drag.total_weight;
                        let pair_sum = drag.left_w + drag.right_w;
                        let min_w = 0.25_f32.min(pair_sum * 0.4);
                        let new_left = (drag.left_w + delta_w).clamp(min_w, pair_sum - min_w);
                        let new_right = pair_sum - new_left;
                        table.col_weights[drag.col_idx] = new_left;
                        table.col_weights[drag.col_idx + 1] = new_right;
                    }
                }
                true
            })
            .unwrap_or(false);

            if drag_updated {
                InvalidateRect(hwnd, ptr::null(), 0);
                return 0;
            }

            let move_res = with_state_mut(hwnd, |st| {
                if !st.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    st.tracking_mouse = true;
                }

                let prev_btn = st.hovered_header_btn;
                let prev_row = st.hovered_todo_row;
                let prev_cb = st.hovered_todo_checkbox;
                let prev_del = st.hovered_todo_delete;
                let prev_cell = st.hovered_table_cell;
                let prev_tact = st.hovered_table_action;
                let prev_div = st.hovered_col_divider;

                st.hovered_header_btn = st
                    .header_buttons
                    .iter()
                    .find(|b| pt_in_rect(b.rect, x, y))
                    .map(|b| b.id);

                match hit_test_todo(st, x, y, w, h) {
                    Some(TodoHit::Checkbox(i)) => {
                        st.hovered_todo_row = Some(i);
                        st.hovered_todo_checkbox = Some(i);
                        st.hovered_todo_delete = None;
                    }
                    Some(TodoHit::Text(i)) => {
                        st.hovered_todo_row = Some(i);
                        st.hovered_todo_checkbox = None;
                        st.hovered_todo_delete = None;
                    }
                    Some(TodoHit::Delete(i)) => {
                        st.hovered_todo_row = Some(i);
                        st.hovered_todo_checkbox = None;
                        st.hovered_todo_delete = Some(i);
                    }
                    _ => {
                        st.hovered_todo_row = None;
                        st.hovered_todo_checkbox = None;
                        st.hovered_todo_delete = None;
                    }
                }

                match hit_test_table(st, x, y, w, h) {
                    Some(TableHit::Cell(r, c)) => {
                        st.hovered_table_cell = Some((r, c));
                        st.hovered_table_action = None;
                        st.hovered_col_divider = None;
                    }
                    Some(TableHit::Action(act)) => {
                        st.hovered_table_cell = None;
                        st.hovered_table_action = Some(act);
                        st.hovered_col_divider = None;
                    }
                    Some(TableHit::ColDivider(div)) => {
                        st.hovered_table_cell = None;
                        st.hovered_table_action = None;
                        st.hovered_col_divider = Some(div);
                    }
                    None => {
                        st.hovered_table_cell = None;
                        st.hovered_table_action = None;
                        st.hovered_col_divider = None;
                    }
                }

                let btn_changed = prev_btn != st.hovered_header_btn;
                let need_repaint = btn_changed
                    || prev_row != st.hovered_todo_row
                    || prev_cb != st.hovered_todo_checkbox
                    || prev_del != st.hovered_todo_delete
                    || prev_cell != st.hovered_table_cell
                    || prev_tact != st.hovered_table_action
                    || prev_div != st.hovered_col_divider;
                (need_repaint, btn_changed, st.hovered_header_btn)
            });

            if let Some((need_repaint, btn_changed, new_btn)) = move_res {
                if btn_changed {
                    hide_header_tooltip(hwnd);
                    if new_btn.is_some() {
                        SetTimer(hwnd, TOOLTIP_TIMER_ID, TOOLTIP_DELAY_MS, None);
                    }
                }
                if need_repaint {
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            return 0;
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let was_dragging = with_state_mut(hwnd, |st| st.dragging_col_divider.take().is_some())
                .unwrap_or(false);
            if was_dragging {
                if msg == WM_LBUTTONUP {
                    ReleaseCapture();
                }
                mark_changed(hwnd);
                InvalidateRect(hwnd, ptr::null(), 0);
                return 0;
            }
        }
        WM_MOUSELEAVE_MSG => {
            hide_header_tooltip(hwnd);
            with_state_mut(hwnd, |st| {
                st.tracking_mouse = false;
                st.hovered_header_btn = None;
                st.hovered_todo_row = None;
                st.hovered_todo_checkbox = None;
                st.hovered_todo_delete = None;
                st.hovered_table_cell = None;
                st.hovered_table_action = None;
                st.hovered_col_divider = None;
            });
            InvalidateRect(hwnd, ptr::null(), 0);
            return 0;
        }
        WM_TIMER => {
            if wparam == TOOLTIP_TIMER_ID {
                KillTimer(hwnd, TOOLTIP_TIMER_ID);
                if let Some(Some(btn)) = with_state(hwnd, |st| st.hovered_header_btn) {
                    show_header_tooltip(hwnd, btn);
                }
                return 0;
            }
        }
        WM_MOUSEWHEEL => {
            let delta = get_wheel_delta_wparam(wparam) as i32;
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let h = rc.bottom - rc.top;
            let wheel_action = with_state_mut(hwnd, |st| {
                if st.note.is_collapsed {
                    return (false, ptr::null_mut());
                }
                match st.note.note_type {
                    NoteType::Todo => {
                        let step = scale_px(TODO_ROW_HEIGHT_LOGICAL, st.dpi);
                        let max_scroll = compute_max_todo_scroll(&st.note, h, st.dpi);
                        let prev = st.todo_scroll_y;
                        let mut dy = -(delta * step) / 120;
                        if dy == 0 && delta != 0 {
                            dy = if delta > 0 { -1 } else { 1 };
                        }
                        st.todo_scroll_y = (st.todo_scroll_y + dy).clamp(0, max_scroll);
                        (st.todo_scroll_y != prev, ptr::null_mut())
                    }
                    NoteType::Table => {
                        let step = scale_px(TABLE_ROW_HEIGHT_LOGICAL, st.dpi);
                        let max_scroll = compute_max_table_scroll(&st.note, h, st.dpi);
                        let prev = st.table_scroll_y;
                        let mut dy = -(delta * step) / 120;
                        if dy == 0 && delta != 0 {
                            dy = if delta > 0 { -1 } else { 1 };
                        }
                        st.table_scroll_y = (st.table_scroll_y + dy).clamp(0, max_scroll);
                        (st.table_scroll_y != prev, ptr::null_mut())
                    }
                    NoteType::Text => (false, st.richedit_hwnd),
                }
            })
            .unwrap_or((false, ptr::null_mut()));

            if !wheel_action.1.is_null() {
                SendMessageW(wheel_action.1, WM_MOUSEWHEEL, wparam, lparam);
            } else if wheel_action.0 {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_LBUTTONDOWN => {
            hide_header_tooltip(hwnd);
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;

            let hit = with_state(hwnd, |st| {
                let header_h = scale_px(HEADER_HEIGHT_LOGICAL, st.dpi);
                let caps = WindowCapabilities::from_note(&st.note);
                let note_type = st.note.note_type;
                if y < header_h {
                    if let Some(btn) = st.header_buttons.iter().find(|b| pt_in_rect(b.rect, x, y)) {
                        return (Some(btn.id), None, None, caps, note_type, Some(btn.rect));
                    }
                    return (None, None, None, caps, note_type, None);
                }
                (
                    None,
                    hit_test_todo(st, x, y, w, h),
                    hit_test_table(st, x, y, w, h),
                    caps,
                    note_type,
                    None,
                )
            });

            if let Some((btn_opt, todo_opt, table_opt, caps, note_type, btn_rect)) = hit {
                if let Some(btn) = btn_opt {
                    match btn {
                        HeaderButtonId::AddTodo => {
                            if note_type == NoteType::Table {
                                add_table_row_and_edit(hwnd);
                            } else {
                                start_inline_edit(hwnd, InlineEditMode::NewTodo);
                            }
                        }
                        HeaderButtonId::Collapse => toggle_collapse(hwnd),
                        HeaderButtonId::Variant => toggle_variant(hwnd),
                        HeaderButtonId::Lock => toggle_lock(hwnd),
                        HeaderButtonId::Pin => toggle_pin(hwnd),
                        HeaderButtonId::More => {
                            if let Some(br) = btn_rect {
                                let mut pt = POINT {
                                    x: br.left,
                                    y: br.bottom,
                                };
                                ClientToScreen(hwnd, &mut pt);
                                show_more_menu(hwnd, pt);
                            }
                        }
                    }
                    return 0;
                }

                if let Some(todo_hit) = todo_opt {
                    if caps.can_edit_body {
                        match todo_hit {
                            TodoHit::Checkbox(idx) => {
                                with_state_mut(hwnd, |st| {
                                    if let Some(t) = st.note.todos.get_mut(idx) {
                                        t.completed = !t.completed;
                                    }
                                });
                                mark_changed(hwnd);
                                InvalidateRect(hwnd, ptr::null(), 0);
                            }
                            TodoHit::Delete(idx) => {
                                with_state_mut(hwnd, |st| {
                                    if idx < st.note.todos.len() {
                                        st.note.todos.remove(idx);
                                        let max_scroll =
                                            compute_max_todo_scroll(&st.note, h, st.dpi);
                                        st.todo_scroll_y = st.todo_scroll_y.clamp(0, max_scroll);
                                    }
                                });
                                mark_changed(hwnd);
                                InvalidateRect(hwnd, ptr::null(), 0);
                            }
                            TodoHit::AddRow | TodoHit::EmptyArea => {
                                start_inline_edit(hwnd, InlineEditMode::NewTodo);
                            }
                            TodoHit::Text(_) => {}
                        }
                    }
                    return 0;
                }

                if let Some(table_hit) = table_opt {
                    if caps.can_edit_body {
                        match table_hit {
                            TableHit::ColDivider(div_idx) => {
                                commit_active_inline_edit(hwnd);
                                let started = with_state_mut(hwnd, |st| {
                                    let table = st.note.table.as_ref()?;
                                    if div_idx + 1 >= table.col_weights.len() {
                                        return None;
                                    }
                                    let m = compute_table_metrics(&st.note, table, w, h, st.dpi);
                                    let total_px = (m.table_right - m.table_left).max(1);
                                    let total_weight: f32 = table.col_weights.iter().sum();
                                    st.dragging_col_divider = Some(ColDragState {
                                        col_idx: div_idx,
                                        start_x: x,
                                        left_w: table.col_weights[div_idx],
                                        right_w: table.col_weights[div_idx + 1],
                                        total_px,
                                        total_weight: total_weight.max(0.1),
                                    });
                                    Some(())
                                })
                                .flatten()
                                .is_some();
                                if started {
                                    SetCapture(hwnd);
                                }
                            }
                            TableHit::Cell(r, c) => {
                                start_inline_edit(hwnd, InlineEditMode::EditTableCell(r, c));
                            }
                            TableHit::Action(TableFooterAction::AddRow) => {
                                add_table_row_and_edit(hwnd);
                            }
                            TableHit::Action(TableFooterAction::AddCol) => {
                                add_table_col(hwnd);
                            }
                        }
                    }
                    return 0;
                }

                // Header drag surface
                if caps.can_drag {
                    ReleaseCapture();
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
                }
            }
            return 0;
        }
        WM_LBUTTONDBLCLK => {
            hide_header_tooltip(hwnd);
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;

            enum DblAction {
                EditTitle,
                EditTodo(usize),
                AddTodo,
                ResetTableColWidths,
                None,
            }

            let action = with_state(hwnd, |st| {
                let caps = WindowCapabilities::from_note(&st.note);
                let header_h = scale_px(HEADER_HEIGHT_LOGICAL, st.dpi);
                if y < header_h {
                    if st
                        .header_buttons
                        .iter()
                        .any(|b| pt_in_rect(b.rect, x, y))
                    {
                        return DblAction::None;
                    }
                    if caps.can_edit_title {
                        DblAction::EditTitle
                    } else {
                        DblAction::None
                    }
                } else if caps.can_edit_body {
                    match hit_test_todo(st, x, y, w, h) {
                        Some(TodoHit::Text(idx)) => DblAction::EditTodo(idx),
                        Some(TodoHit::EmptyArea) | Some(TodoHit::AddRow) => DblAction::AddTodo,
                        _ => match hit_test_table(st, x, y, w, h) {
                            Some(TableHit::ColDivider(_)) => DblAction::ResetTableColWidths,
                            _ => DblAction::None,
                        },
                    }
                } else {
                    DblAction::None
                }
            })
            .unwrap_or(DblAction::None);

            match action {
                DblAction::EditTitle => start_inline_edit(hwnd, InlineEditMode::Title),
                DblAction::EditTodo(idx) => start_inline_edit(hwnd, InlineEditMode::EditTodo(idx)),
                DblAction::AddTodo => start_inline_edit(hwnd, InlineEditMode::NewTodo),
                DblAction::ResetTableColWidths => {
                    with_state_mut(hwnd, |st| {
                        if let Some(table) = st.note.table.as_mut() {
                            table.reset_col_weights();
                        }
                    });
                    mark_changed(hwnd);
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
                DblAction::None => {}
            }
            return 0;
        }
        WM_RBUTTONUP => {
            hide_header_tooltip(hwnd);
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let hit = with_state(hwnd, |st| {
                (hit_test_todo(st, x, y, w, h), hit_test_table(st, x, y, w, h))
            });
            if let Some((todo_hit, table_hit)) = hit {
                if let Some(TodoHit::Checkbox(idx) | TodoHit::Text(idx) | TodoHit::Delete(idx)) =
                    todo_hit
                {
                    show_todo_context_menu(hwnd, idx);
                } else if let Some(TableHit::Cell(r, c)) = table_hit {
                    show_table_context_menu(hwnd, r, c);
                }
            }
            return 0;
        }
        WM_RICHEDIT_TOGGLE_HIGHLIGHT => {
            toggle_selection_highlight(hwnd);
            return 0;
        }
        WM_RICHEDIT_CONTEXT_MENU => {
            show_richedit_context_menu(hwnd);
            return 0;
        }
        WM_RICHEDIT_ZOOM => {
            adjust_font_size(hwnd, lparam);
            return 0;
        }
        WM_RICHEDIT_ZOOM_RESET => {
            reset_font_size(hwnd);
            return 0;
        }
        WM_RICHEDIT_SCROLLED => {
            invalidate_text_scrollbar(hwnd);
            return 0;
        }
        WM_INLINE_EDIT_COMMIT => {
            finish_inline_edit(hwnd, true, wparam != 0);
            return 0;
        }
        WM_INLINE_EDIT_CANCEL => {
            finish_inline_edit(hwnd, false, false);
            return 0;
        }
        WM_INLINE_EDIT_NAV => {
            finish_inline_edit_and_nav(hwnd, wparam);
            return 0;
        }
        WM_INLINE_EDIT_PASTE_TSV => {
            paste_tsv_into_active_cell(hwnd);
            return 0;
        }
        WM_COMMAND => {
            let ctrl_id = loword(wparam) as usize;
            let code = hiword(wparam) as u32;
            if ctrl_id == CTRL_ID_RICHEDIT && code == EN_CHANGE {
                let updated = with_state_mut(hwnd, |st| {
                    if st.is_syncing_ui {
                        return false;
                    }
                    let new_text = read_text(st.richedit_hwnd);
                    if new_text != st.note.content {
                        st.note.spans =
                            rebase_spans_after_text_change(&st.note.spans, &st.note.content, &new_text);
                        st.note.content = new_text;
                        return true;
                    }
                    false
                })
                .unwrap_or(false);
                if updated {
                    invalidate_text_scrollbar(hwnd);
                    mark_changed(hwnd);
                }
            } else if ctrl_id == CTRL_ID_INLINE_EDIT && code == EN_KILLFOCUS {
                finish_inline_edit(hwnd, true, false);
            }
            return 0;
        }
        WM_CTLCOLOREDIT => {
            let edit_hwnd = lparam as HWND;
            let res = with_state(hwnd, |st| {
                if st.inline_edit_hwnd != edit_hwnd {
                    return None;
                }
                let (fg, bg) = st.inline_edit_colors();
                Some((fg.to_colorref(), bg.to_colorref(), st.inline_edit_bg_brush))
            })
            .flatten();
            if let Some((fg, bg, brush)) = res {
                let hdc = wparam as HDC;
                SetTextColor(hdc, fg);
                SetBkColor(hdc, bg);
                return brush as LRESULT;
            }
        }
        WM_MOVE => {
            let mut wr: RECT = zeroed();
            GetWindowRect(hwnd, &mut wr);
            let changed = with_state_mut(hwnd, |st| {
                if st.is_syncing_ui {
                    return false;
                }
                if st.note.x != wr.left || st.note.y != wr.top {
                    st.note.x = wr.left;
                    st.note.y = wr.top;
                    return true;
                }
                false
            })
            .unwrap_or(false);
            if changed {
                mark_changed(hwnd);
            }
            return 0;
        }
        WM_SIZE => {
            let phys_w = loword(lparam as usize) as i32;
            let phys_h = hiword(lparam as usize) as i32;
            let info = with_state_mut(hwnd, |st| {
                let dpi = st.dpi;
                let use_dwm = st.use_dwm_corners;
                let mut changed = false;
                if !st.is_syncing_ui && !st.note.is_collapsed && phys_w > 0 && phys_h > 0 {
                    let (min_w, min_h) = min_dimensions(st.note.variant);
                    let lw = unscale_px(phys_w, dpi).max(min_w);
                    let lh = unscale_px(phys_h, dpi).max(min_h);
                    if st.note.width != lw || st.note.height != lh {
                        st.note.width = lw;
                        st.note.height = lh;
                        changed = true;
                    }
                }
                (dpi, use_dwm, changed)
            });
            if let Some((dpi, use_dwm, changed)) = info {
                layout_children(hwnd, dpi, use_dwm);
                if changed {
                    mark_changed(hwnd);
                }
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_DPICHANGED => {
            let new_dpi = hiword(wparam) as u32;
            let suggested = *(lparam as *const RECT);
            with_state_mut(hwnd, |st| {
                st.dpi = if new_dpi == 0 { 96 } else { new_dpi };
                st.fonts.destroy();
                st.fonts = FontSet::new(st.dpi);
                st.is_syncing_ui = true;
            });
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            sync_window_visuals(hwnd);
            return 0;
        }
        WM_CLOSE => {
            // Prevent accidental Alt+F4 from orphaning a hidden note; explicit delete/exit sets allow_close.
            let allow = with_state(hwnd, |st| st.allow_close).unwrap_or(false);
            if !allow {
                return 0;
            }
        }
        WM_NCDESTROY => {
            KillTimer(hwnd, TOOLTIP_TIMER_ID);
            let ptr = get_window_user_data(hwnd) as *mut RefCell<StickyWindowState>;
            if !ptr.is_null() {
                set_window_user_data(hwnd, 0);
                let mut boxed = Box::from_raw(ptr);
                boxed.get_mut().destroy_gdi();
            }
            return 0;
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
