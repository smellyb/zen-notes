use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO,
    NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, KillTimer, LoadIconW, PostQuitMessage,
    RegisterClassExW, SetForegroundWindow, SetTimer, ShowWindow, TrackPopupMenuEx,
    TranslateMessage, HICON, IDI_APPLICATION, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG, SW_HIDE,
    SW_SHOWNA, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_ENDSESSION, WM_HOTKEY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCDESTROY, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSEXW, WS_POPUP,
};

use crate::model::{
    create_new_note, ensure_header_on_monitors, now_millis, toggle_lock_all, NoteType, NoteVariant,
    NotesContainer, StickyNoteData, CURRENT_SCHEMA_VERSION,
};
use crate::storage::{
    data_directory, export_json_to, import_json_from, load_data, save_data,
};
use crate::win32::dpi::enumerate_monitor_work_areas;
use crate::win32::sticky_window::{
    begin_quick_edit, bring_window_to_front, clone_note_data, commit_active_inline_edit,
    create_sticky_window, force_close_window, register_sticky_window_class, set_note_locked,
    set_note_z_index,
};
use crate::win32::system::{
    confirm_warning, is_startup_enabled, open_folder_in_explorer, open_json_dialog,
    save_json_dialog, set_startup, show_error, show_info, SingleInstanceGuard,
};
use crate::win32::{
    copy_wide_into, get_window_user_data, set_window_user_data, to_wide, WM_APP_NOTE_CHANGED,
    WM_APP_NOTE_DELETE, WM_APP_NOTE_FOCUSED, WM_APP_TRAY,
};

const HOST_CLASS_NAME: &str = "ZenNotesHostWindowClass_v2";
const MUTEX_NAME: &str = "ZenDesktopStickyNotesMutex_Rust_v2";

const TRAY_ICON_ID: u32 = 1;
const SAVE_TIMER_ID: usize = 100;
const TRAY_CLICK_TIMER_ID: usize = 101;
const SAVE_DEBOUNCE_MS: u32 = 750;
const TRAY_SINGLE_CLICK_DELAY_MS: u32 = 240;

const HOTKEY_NEW_NOTE: i32 = 9001;
const HOTKEY_LOCK_ALL: i32 = 9002;
const HOTKEY_TOGGLE_HIDE: i32 = 9003;

const TRAY_CMD_NEW_STRIP: u32 = 3001;
const TRAY_CMD_NEW_TODO: u32 = 3002;
const TRAY_CMD_NEW_CARD: u32 = 3003;
const TRAY_CMD_TOGGLE_HIDE: u32 = 3004;
const TRAY_CMD_TOGGLE_LOCK: u32 = 3005;
const TRAY_CMD_STARTUP: u32 = 3006;
const TRAY_CMD_OPEN_DIR: u32 = 3007;
const TRAY_CMD_EXPORT: u32 = 3008;
const TRAY_CMD_IMPORT: u32 = 3009;
const TRAY_CMD_EXIT: u32 = 3010;
const TRAY_CMD_NEW_TABLE: u32 = 3011;

struct AppState {
    hinstance: HINSTANCE,
    open_windows: Vec<HWND>,
    is_all_hidden: bool,
    suppress_next_tray_click: bool,
    has_pending_save: bool,
    save_failure_notified: bool,
    last_save_error: Option<String>,
    color_cursor: usize,
    z_counter: i32,
}

fn with_app<R>(host_hwnd: HWND, f: impl FnOnce(&AppState) -> R) -> Option<R> {
    let ptr = unsafe { get_window_user_data(host_hwnd) as *const RefCell<AppState> };
    if ptr.is_null() {
        return None;
    }
    let cell = unsafe { &*ptr };
    let guard = cell.try_borrow().ok()?;
    Some(f(&guard))
}

fn with_app_mut<R>(host_hwnd: HWND, f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    let ptr = unsafe { get_window_user_data(host_hwnd) as *const RefCell<AppState> };
    if ptr.is_null() {
        return None;
    }
    let cell = unsafe { &*ptr };
    let mut guard = cell.try_borrow_mut().ok()?;
    Some(f(&mut guard))
}

pub fn run() {
    let _mutex_guard = match SingleInstanceGuard::acquire(MUTEX_NAME) {
        Ok(Some(g)) => g,
        Ok(None) => {
            show_info(
                ptr::null_mut(),
                "桌面便签",
                "桌面便签已在运行中，请在右下角系统托盘查看图标。",
            );
            return;
        }
        Err(err) => {
            show_error(ptr::null_mut(), "桌面便签错误", &err);
            return;
        }
    };

    let hinstance = unsafe { GetModuleHandleW(ptr::null()) };
    if let Err(err) = register_sticky_window_class(hinstance) {
        show_error(ptr::null_mut(), "启动失败", &err);
        return;
    }

    let host_class = to_wide(HOST_CLASS_NAME);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(host_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: ptr::null_mut(),
        hCursor: ptr::null_mut(),
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: host_class.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    if unsafe { RegisterClassExW(&wc) } == 0 {
        show_error(ptr::null_mut(), "启动失败", "注册宿主窗口类失败");
        return;
    }

    // Hidden top-level window receives WM_HOTKEY, tray callbacks, WM_TIMER, and WM_QUERYENDSESSION.
    let title = to_wide("ZenNotesHost");
    let host_hwnd = unsafe {
        CreateWindowExW(
            0,
            host_class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        )
    };
    if host_hwnd.is_null() {
        show_error(ptr::null_mut(), "启动失败", "创建宿主窗口失败");
        return;
    }

    let tray_icon = unsafe {
        let embedded = LoadIconW(hinstance, 1usize as *const u16);
        if embedded.is_null() {
            LoadIconW(ptr::null_mut(), IDI_APPLICATION)
        } else {
            embedded
        }
    };

    let mut container = load_data();
    // Restore stacking order by zIndex ascending so higher zIndex notes appear on top.
    container.notes.sort_by_key(|n| n.z_index);
    let max_z = container
        .notes
        .iter()
        .map(|n| n.z_index)
        .max()
        .unwrap_or(10);

    let state = RefCell::new(AppState {
        hinstance,
        open_windows: Vec::new(),
        is_all_hidden: false,
        suppress_next_tray_click: false,
        has_pending_save: false,
        save_failure_notified: false,
        last_save_error: None,
        color_cursor: container.notes.len(),
        z_counter: max_z,
    });
    let raw = Box::into_raw(Box::new(state));
    unsafe {
        set_window_user_data(host_hwnd, raw as isize);
    }

    add_tray_icon(host_hwnd, tray_icon);
    register_global_hotkeys(host_hwnd);

    let monitors = enumerate_monitor_work_areas();
    for mut note in container.notes {
        let (x, y) = ensure_header_on_monitors(note.x, note.y, note.width, note.height, &monitors);
        note.x = x;
        note.y = y;
        open_note_window(host_hwnd, note);
    }

    let mut msg: MSG = unsafe { zeroed() };
    unsafe {
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn open_note_window(host_hwnd: HWND, note: StickyNoteData) -> Option<HWND> {
    let hinstance = with_app(host_hwnd, |st| st.hinstance)?;
    match create_sticky_window(host_hwnd, hinstance, note) {
        Ok(hwnd) => {
            with_app_mut(host_hwnd, |st| {
                st.open_windows.push(hwnd);
            });
            Some(hwnd)
        }
        Err(err) => {
            show_error(host_hwnd, "打开便签失败", &err);
            None
        }
    }
}

fn collect_all_notes(host_hwnd: HWND, commit_edits: bool) -> NotesContainer {
    let hwnds = with_app(host_hwnd, |st| st.open_windows.clone()).unwrap_or_default();
    if commit_edits {
        for &h in &hwnds {
            commit_active_inline_edit(h);
        }
    }
    let notes: Vec<StickyNoteData> = hwnds.into_iter().filter_map(clone_note_data).collect();
    NotesContainer {
        version: CURRENT_SCHEMA_VERSION,
        notes,
    }
}

fn request_debounced_save(host_hwnd: HWND) {
    with_app_mut(host_hwnd, |st| {
        st.has_pending_save = true;
    });
    unsafe {
        KillTimer(host_hwnd, SAVE_TIMER_ID);
        SetTimer(host_hwnd, SAVE_TIMER_ID, SAVE_DEBOUNCE_MS, None);
    }
}

fn save_all_notes_now(host_hwnd: HWND, commit_edits: bool) -> bool {
    unsafe {
        KillTimer(host_hwnd, SAVE_TIMER_ID);
    }
    let container = collect_all_notes(host_hwnd, commit_edits);
    match save_data(&container) {
        Ok(()) => {
            with_app_mut(host_hwnd, |st| {
                st.has_pending_save = false;
                st.save_failure_notified = false;
                st.last_save_error = None;
            });
            true
        }
        Err(err) => {
            let should_notify = with_app_mut(host_hwnd, |st| {
                st.has_pending_save = true;
                st.last_save_error = Some(err.clone());
                let notify = !st.save_failure_notified;
                st.save_failure_notified = true;
                notify
            })
            .unwrap_or(false);
            if should_notify {
                show_tray_balloon(
                    host_hwnd,
                    "便签保存失败",
                    "数据未能写入磁盘，请检查文件权限或磁盘空间。",
                    NIIF_ERROR,
                );
            }
            false
        }
    }
}

fn create_new_sticky(host_hwnd: HWND, variant: NoteVariant, note_type: NoteType) {
    let existing = collect_all_notes(host_hwnd, false).notes;
    let monitors = enumerate_monitor_work_areas();
    let primary = monitors[0];
    let cursor = with_app_mut(host_hwnd, |st| {
        let c = st.color_cursor;
        st.color_cursor = st.color_cursor.wrapping_add(1);
        c
    })
    .unwrap_or(0);

    let new_note = create_new_note(variant, note_type, &existing, primary, cursor);

    // Open the window FIRST so it is in `open_windows` before saving immediately.
    let created_hwnd = open_note_window(host_hwnd, new_note);
    save_all_notes_now(host_hwnd, false);

    let was_hidden = with_app(host_hwnd, |st| st.is_all_hidden).unwrap_or(false);
    if was_hidden {
        toggle_visibility_all(host_hwnd);
    }
    if let Some(hwnd) = created_hwnd {
        begin_quick_edit(hwnd);
    }
}

fn toggle_visibility_all(host_hwnd: HWND) {
    let info = with_app_mut(host_hwnd, |st| {
        st.is_all_hidden = !st.is_all_hidden;
        (st.is_all_hidden, st.open_windows.clone())
    });
    if let Some((hidden, hwnds)) = info {
        let cmd = if hidden { SW_HIDE } else { SW_SHOWNA };
        for h in hwnds {
            unsafe {
                ShowWindow(h, cmd);
            }
        }
    }
}

fn bring_all_notes_to_front(host_hwnd: HWND) {
    let hwnds = with_app_mut(host_hwnd, |st| {
        st.is_all_hidden = false;
        st.open_windows.clone()
    })
    .unwrap_or_default();

    for &h in &hwnds {
        bring_window_to_front(h);
    }
    if let Some(&last) = hwnds.last() {
        unsafe {
            SetForegroundWindow(last);
        }
    }
}

fn toggle_lock_all_windows(host_hwnd: HWND) {
    let hwnds = with_app(host_hwnd, |st| st.open_windows.clone()).unwrap_or_default();
    if hwnds.is_empty() {
        return;
    }
    let mut notes: Vec<StickyNoteData> = hwnds.iter().copied().filter_map(clone_note_data).collect();
    let locked = toggle_lock_all(&mut notes);
    for h in hwnds {
        set_note_locked(h, locked);
    }
    save_all_notes_now(host_hwnd, false);
    show_tray_balloon(
        host_hwnd,
        "桌面便签",
        if locked {
            "已一键锁定全部便签（防误触保护已开启）"
        } else {
            "已解锁全部便签（可自由移动与编辑）"
        },
        NIIF_INFO,
    );
}

fn handle_export(host_hwnd: HWND) {
    save_all_notes_now(host_hwnd, true);
    let default_name = format!("ZenNotes-Backup-{}.json", now_millis() / 1000);
    if let Some(path) = save_json_dialog(host_hwnd, &default_name) {
        let container = collect_all_notes(host_hwnd, true);
        match export_json_to(&path, &container) {
            Ok(()) => show_info(host_hwnd, "导出成功", "便签数据已成功备份导出！"),
            Err(err) => show_error(host_hwnd, "导出失败", &format!("导出失败：{err}")),
        }
    }
}

fn handle_import(host_hwnd: HWND) {
    let Some(path) = open_json_dialog(host_hwnd) else {
        return;
    };
    let imported = match import_json_from(&path) {
        Ok(c) => c,
        Err(err) => {
            show_error(host_hwnd, "导入失败", &format!("读取备份文件失败：{err}"));
            return;
        }
    };

    let old_hwnds = with_app_mut(host_hwnd, |st| {
        st.is_all_hidden = false;
        std::mem::take(&mut st.open_windows)
    })
    .unwrap_or_default();
    for h in old_hwnds {
        force_close_window(h);
    }

    let monitors = enumerate_monitor_work_areas();
    let count = imported.notes.len();
    for mut note in imported.notes {
        let (x, y) = ensure_header_on_monitors(note.x, note.y, note.width, note.height, &monitors);
        note.x = x;
        note.y = y;
        open_note_window(host_hwnd, note);
    }
    save_all_notes_now(host_hwnd, false);
    show_info(host_hwnd, "导入成功", &format!("已成功导入 {count} 条便签。"));
}

fn exit_application(host_hwnd: HWND) {
    if !save_all_notes_now(host_hwnd, true) {
        let err_text = with_app(host_hwnd, |st| st.last_save_error.clone())
            .flatten()
            .unwrap_or_else(|| "未知错误".to_string());
        let proceed = confirm_warning(
            host_hwnd,
            "保存失败",
            &format!("便签数据保存失败：{err_text}\n\n仍要退出程序吗？"),
        );
        if !proceed {
            return;
        }
    }

    unsafe {
        UnregisterHotKey(host_hwnd, HOTKEY_NEW_NOTE);
        UnregisterHotKey(host_hwnd, HOTKEY_LOCK_ALL);
        UnregisterHotKey(host_hwnd, HOTKEY_TOGGLE_HIDE);
        KillTimer(host_hwnd, SAVE_TIMER_ID);
        KillTimer(host_hwnd, TRAY_CLICK_TIMER_ID);
    }

    remove_tray_icon(host_hwnd);

    let hwnds = with_app_mut(host_hwnd, |st| std::mem::take(&mut st.open_windows))
        .unwrap_or_default();
    for h in hwnds {
        force_close_window(h);
    }

    unsafe {
        DestroyWindow(host_hwnd);
        PostQuitMessage(0);
    }
}

fn add_tray_icon(host_hwnd: HWND, icon: HICON) {
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = host_hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = icon;
    copy_wide_into("桌面便签 (ZenNotes) · 单击唤起 / 双击显隐", &mut nid.szTip);
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(host_hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = host_hwnd;
    nid.uID = TRAY_ICON_ID;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_balloon(host_hwnd: HWND, title: &str, message: &str, info_flags: u32) {
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = host_hwnd;
    nid.uID = TRAY_ICON_ID;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = info_flags;
    copy_wide_into(title, &mut nid.szInfoTitle);
    copy_wide_into(message, &mut nid.szInfo);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn register_global_hotkeys(host_hwnd: HWND) {
    let mut failed: Vec<&str> = Vec::new();
    unsafe {
        if RegisterHotKey(host_hwnd, HOTKEY_NEW_NOTE, MOD_CONTROL | MOD_ALT, b'N' as u32) == 0 {
            failed.push("Ctrl+Alt+N");
        }
        if RegisterHotKey(host_hwnd, HOTKEY_LOCK_ALL, MOD_CONTROL | MOD_ALT, b'L' as u32) == 0 {
            failed.push("Ctrl+Alt+L");
        }
        if RegisterHotKey(host_hwnd, HOTKEY_TOGGLE_HIDE, MOD_CONTROL | MOD_ALT, b'H' as u32) == 0 {
            failed.push("Ctrl+Alt+H");
        }
    }
    if !failed.is_empty() {
        show_tray_balloon(
            host_hwnd,
            "桌面便签",
            &format!("以下快捷键已被其他程序占用，暂不可用：{}", failed.join("、")),
            NIIF_WARNING,
        );
    }
}

fn show_tray_menu(host_hwnd: HWND) {
    let startup_checked = is_startup_enabled();
    let mut pt: POINT = unsafe { zeroed() };
    unsafe {
        GetCursorPos(&mut pt);
    }

    let cmd = unsafe {
        let menu = CreatePopupMenu();
        let add = |id: u32, text: &str, checked: bool| {
            let w = to_wide(text);
            let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
            AppendMenuW(menu, flags, id as usize, w.as_ptr());
        };

        add(TRAY_CMD_NEW_STRIP, "+ 新建长条便签 (Ctrl+Alt+N)", false);
        add(TRAY_CMD_NEW_TODO, "+ 新建待办便签", false);
        add(TRAY_CMD_NEW_TABLE, "+ 新建表格便签", false);
        add(TRAY_CMD_NEW_CARD, "+ 新建卡片便签", false);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        add(TRAY_CMD_TOGGLE_HIDE, "显示 / 隐藏全部便签 (Ctrl+Alt+H)", false);
        add(TRAY_CMD_TOGGLE_LOCK, "一键锁定 / 解锁全部 (Ctrl+Alt+L)", false);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        add(TRAY_CMD_STARTUP, "开机自启动", startup_checked);
        add(TRAY_CMD_OPEN_DIR, "打开便签存储文件夹", false);
        add(TRAY_CMD_EXPORT, "备份导出便签数据 (JSON)", false);
        add(TRAY_CMD_IMPORT, "导入便签备份 (JSON)", false);
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        add(TRAY_CMD_EXIT, "退出桌面便签", false);

        SetForegroundWindow(host_hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            host_hwnd,
            ptr::null(),
        ) as u32;
        DestroyMenu(menu);
        selected
    };

    match cmd {
        TRAY_CMD_NEW_STRIP => create_new_sticky(host_hwnd, NoteVariant::Strip, NoteType::Text),
        TRAY_CMD_NEW_TODO => create_new_sticky(host_hwnd, NoteVariant::Strip, NoteType::Todo),
        TRAY_CMD_NEW_TABLE => create_new_sticky(host_hwnd, NoteVariant::Strip, NoteType::Table),
        TRAY_CMD_NEW_CARD => create_new_sticky(host_hwnd, NoteVariant::Card, NoteType::Text),
        TRAY_CMD_TOGGLE_HIDE => toggle_visibility_all(host_hwnd),
        TRAY_CMD_TOGGLE_LOCK => toggle_lock_all_windows(host_hwnd),
        TRAY_CMD_STARTUP => {
            if let Err(err) = set_startup(!startup_checked) {
                show_error(host_hwnd, "开机自启动设置失败", &err);
            }
        }
        TRAY_CMD_OPEN_DIR => open_folder_in_explorer(host_hwnd, &data_directory()),
        TRAY_CMD_EXPORT => handle_export(host_hwnd),
        TRAY_CMD_IMPORT => handle_import(host_hwnd),
        TRAY_CMD_EXIT => exit_application(host_hwnd),
        _ => {}
    }
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_NEW_NOTE => create_new_sticky(hwnd, NoteVariant::Strip, NoteType::Text),
                HOTKEY_LOCK_ALL => toggle_lock_all_windows(hwnd),
                HOTKEY_TOGGLE_HIDE => toggle_visibility_all(hwnd),
                _ => {}
            }
            return 0;
        }
        WM_APP_TRAY => {
            let event = (lparam as u32) & 0xFFFF;
            if event == WM_RBUTTONUP {
                KillTimer(hwnd, TRAY_CLICK_TIMER_ID);
                show_tray_menu(hwnd);
            } else if event == WM_LBUTTONDBLCLK {
                KillTimer(hwnd, TRAY_CLICK_TIMER_ID);
                with_app_mut(hwnd, |st| {
                    st.suppress_next_tray_click = true;
                });
                toggle_visibility_all(hwnd);
            } else if event == WM_LBUTTONUP {
                let suppressed = with_app_mut(hwnd, |st| {
                    let s = st.suppress_next_tray_click;
                    st.suppress_next_tray_click = false;
                    s
                })
                .unwrap_or(false);
                if !suppressed {
                    KillTimer(hwnd, TRAY_CLICK_TIMER_ID);
                    SetTimer(hwnd, TRAY_CLICK_TIMER_ID, TRAY_SINGLE_CLICK_DELAY_MS, None);
                }
            }
            return 0;
        }
        WM_APP_NOTE_CHANGED => {
            request_debounced_save(hwnd);
            return 0;
        }
        WM_APP_NOTE_FOCUSED => {
            let note_hwnd = wparam as HWND;
            let next_z = with_app_mut(hwnd, |st| {
                st.z_counter += 1;
                st.z_counter
            });
            if let Some(z) = next_z {
                set_note_z_index(note_hwnd, z);
            }
            return 0;
        }
        WM_APP_NOTE_DELETE => {
            let note_hwnd = wparam as HWND;
            with_app_mut(hwnd, |st| {
                st.open_windows.retain(|&h| h != note_hwnd);
            });
            force_close_window(note_hwnd);
            save_all_notes_now(hwnd, false);
            return 0;
        }
        WM_TIMER => {
            if wparam == SAVE_TIMER_ID {
                KillTimer(hwnd, SAVE_TIMER_ID);
                let pending = with_app(hwnd, |st| st.has_pending_save).unwrap_or(false);
                if pending {
                    save_all_notes_now(hwnd, false);
                }
            } else if wparam == TRAY_CLICK_TIMER_ID {
                KillTimer(hwnd, TRAY_CLICK_TIMER_ID);
                bring_all_notes_to_front(hwnd);
            }
            return 0;
        }
        WM_QUERYENDSESSION | WM_ENDSESSION => {
            save_all_notes_now(hwnd, true);
            return 1;
        }
        WM_NCDESTROY => {
            let ptr = get_window_user_data(hwnd) as *mut RefCell<AppState>;
            if !ptr.is_null() {
                set_window_user_data(hwnd, 0);
                let _ = Box::from_raw(ptr);
            }
            return 0;
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
