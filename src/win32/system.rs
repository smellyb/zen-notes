use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, MAX_PATH,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex};
use windows_sys::Win32::UI::Controls::Dialogs::{
    ChooseColorW, GetOpenFileNameW, GetSaveFileNameW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW,
    OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK,
    MB_YESNO, SW_SHOWNORMAL,
};

use crate::theme::Rgb;
use crate::win32::to_wide;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_VALUE_NAME: &str = "ZenDesktopNotes";

/// RAII wrapper for the single-instance Windows mutex.
pub struct SingleInstanceGuard {
    handle: HANDLE,
    owns_mutex: bool,
}

impl SingleInstanceGuard {
    pub fn acquire(name: &str) -> Result<Option<Self>, String> {
        let wide = to_wide(name);
        unsafe {
            let handle = CreateMutexW(ptr::null(), 1, wide.as_ptr());
            if handle.is_null() {
                return Err("创建单实例互斥锁失败".to_string());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return Ok(None);
            }
            Ok(Some(Self {
                handle,
                owns_mutex: true,
            }))
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            if self.owns_mutex && !self.handle.is_null() {
                ReleaseMutex(self.handle);
            }
            if !self.handle.is_null() {
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn current_exe_path() -> Option<PathBuf> {
    let mut buf = vec![0u16; MAX_PATH as usize * 4];
    let len = unsafe { GetModuleFileNameW(ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
}

/// Checks whether autostart is enabled AND points to the current executable path.
pub fn is_startup_enabled() -> bool {
    let Some(exe) = current_exe_path() else {
        return false;
    };
    let expected = format!("\"{}\"", exe.display()).to_lowercase();

    let subkey = to_wide(RUN_SUBKEY);
    let value_name = to_wide(STARTUP_VALUE_NAME);
    let mut hkey: HKEY = ptr::null_mut();

    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut val_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let ok = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            ptr::null(),
            &mut val_type,
            ptr::null_mut(),
            &mut byte_len,
        );
        if ok != 0 || val_type != REG_SZ || byte_len < 2 {
            RegCloseKey(hkey);
            return false;
        }

        let mut buf = vec![0u16; (byte_len as usize + 1) / 2];
        let ok2 = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            ptr::null(),
            &mut val_type,
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        );
        RegCloseKey(hkey);
        if ok2 != 0 {
            return false;
        }
        let trimmed_len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let stored = String::from_utf16_lossy(&buf[..trimmed_len])
            .trim()
            .to_lowercase();
        stored == expected || stored == exe.display().to_string().to_lowercase()
    }
}

pub fn set_startup(enable: bool) -> Result<(), String> {
    let subkey = to_wide(RUN_SUBKEY);
    let value_name = to_wide(STARTUP_VALUE_NAME);
    let mut hkey: HKEY = ptr::null_mut();

    unsafe {
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey);
        if rc != 0 {
            return Err(format!("无法打开开机自启注册表项 (错误码 {rc})"));
        }

        let res = if enable {
            let exe = current_exe_path().ok_or_else(|| "无法获取当前程序路径".to_string())?;
            let quoted = to_wide(&format!("\"{}\"", exe.display()));
            let byte_len = (quoted.len() * size_of::<u16>()) as u32;
            let set_rc = RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                quoted.as_ptr() as *const u8,
                byte_len,
            );
            if set_rc == 0 {
                Ok(())
            } else {
                Err(format!("写入开机自启失败 (错误码 {set_rc})"))
            }
        } else {
            let del_rc = RegDeleteValueW(hkey, value_name.as_ptr());
            // ERROR_FILE_NOT_FOUND (2) is fine when disabling
            if del_rc == 0 || del_rc == 2 {
                Ok(())
            } else {
                Err(format!("取消开机自启失败 (错误码 {del_rc})"))
            }
        };

        RegCloseKey(hkey);
        res
    }
}

/// Safely opens a folder in Windows Explorer, handling spaces and Unicode usernames cleanly.
pub fn open_folder_in_explorer(owner: HWND, dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let verb = to_wide("explore");
    let target = to_wide(&dir.display().to_string());
    unsafe {
        ShellExecuteW(
            owner,
            verb.as_ptr(),
            target.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn show_info(owner: HWND, title: &str, message: &str) {
    let t = to_wide(title);
    let m = to_wide(message);
    unsafe {
        MessageBoxW(owner, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONINFORMATION);
    }
}

pub fn show_error(owner: HWND, title: &str, message: &str) {
    let t = to_wide(title);
    let m = to_wide(message);
    unsafe {
        MessageBoxW(owner, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

pub fn confirm_question(owner: HWND, title: &str, message: &str) -> bool {
    let t = to_wide(title);
    let m = to_wide(message);
    unsafe { MessageBoxW(owner, m.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

pub fn confirm_warning(owner: HWND, title: &str, message: &str) -> bool {
    let t = to_wide(title);
    let m = to_wide(message);
    unsafe { MessageBoxW(owner, m.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONWARNING) == IDYES }
}

pub fn pick_color_dialog(owner: HWND, initial: Rgb) -> Option<Rgb> {
    let mut custom_colors = [0x00FF_FFFFu32; 16];
    let mut cc: CHOOSECOLORW = unsafe { zeroed() };
    cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
    cc.hwndOwner = owner;
    cc.rgbResult = initial.to_colorref();
    cc.lpCustColors = custom_colors.as_mut_ptr();
    cc.Flags = CC_FULLOPEN | CC_RGBINIT;

    let ok = unsafe { ChooseColorW(&mut cc) };
    if ok != 0 {
        Some(Rgb::from_colorref(cc.rgbResult))
    } else {
        None
    }
}

pub fn save_json_dialog(owner: HWND, default_name: &str) -> Option<PathBuf> {
    let filter: Vec<u16> = "JSON 备份文件 (*.json)\0*.json\0所有文件 (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let def_ext = to_wide("json");
    let mut file_buf = vec![0u16; 1024];
    crate::win32::copy_wide_into(default_name, &mut file_buf);

    let mut ofn: OPENFILENAMEW = unsafe { zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrDefExt = def_ext.as_ptr();
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok != 0 {
        let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
        Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..len])))
    } else {
        None
    }
}

pub fn open_json_dialog(owner: HWND) -> Option<PathBuf> {
    let filter: Vec<u16> = "JSON 备份文件 (*.json)\0*.json\0所有文件 (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let mut file_buf = vec![0u16; 1024];

    let mut ofn: OPENFILENAMEW = unsafe { zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok != 0 {
        let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
        Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..len])))
    } else {
        None
    }
}
