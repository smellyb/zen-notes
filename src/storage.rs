use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::model::{
    create_default_notes, normalize_note, now_millis, parse_container_tolerant, NotesContainer,
    CURRENT_SCHEMA_VERSION,
};

pub fn data_directory() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("ZenNotes");
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        return PathBuf::from(home).join(".zen-notes");
    }
    PathBuf::from("ZenNotes")
}

pub fn data_file_path() -> PathBuf {
    data_directory().join("notes.json")
}

pub fn backup_file_path() -> PathBuf {
    data_directory().join("notes.json.bak")
}

pub fn load_data() -> NotesContainer {
    load_data_from(&data_file_path(), &backup_file_path())
}

pub fn load_data_from(primary: &Path, backup: &Path) -> NotesContainer {
    if let Ok(container) = try_read_container(primary) {
        return container;
    }

    // Recover from atomic backup before falling back to starter defaults.
    if let Ok(container) = try_read_container(backup) {
        let _ = save_data_to(primary, backup, &container, true);
        return container;
    }

    // Preserve unreadable file for user inspection before overwriting with defaults.
    if primary.exists() {
        let corrupt_name = format!(
            "{}.corrupt-{}",
            primary.file_name().and_then(|n| n.to_str()).unwrap_or("notes.json"),
            now_millis()
        );
        let corrupt_path = primary.with_file_name(corrupt_name);
        let _ = fs::copy(primary, corrupt_path);
    }

    let defaults = NotesContainer {
        version: CURRENT_SCHEMA_VERSION,
        notes: create_default_notes(),
    };
    let _ = save_data_to(primary, backup, &defaults, false);
    defaults
}

fn try_read_container(path: &Path) -> Result<NotesContainer, String> {
    if !path.exists() {
        return Err("文件不存在".to_string());
    }
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    // Guard against accidentally opening multi-hundred-MB non-note files
    if meta.len() > 64 * 1024 * 1024 {
        return Err("数据文件过大（超过 64 MB）".to_string());
    }
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let trimmed = raw.trim_start_matches('\u{FEFF}');
    parse_container_tolerant(trimmed)
}

pub fn save_data(container: &NotesContainer) -> Result<(), String> {
    save_data_to(&data_file_path(), &backup_file_path(), container, false)
}

pub fn save_data_to(
    primary: &Path,
    backup: &Path,
    container: &NotesContainer,
    preserve_backup: bool,
) -> Result<(), String> {
    if let Some(parent) = primary.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建数据目录: {e}"))?;
    }

    let mut clean = container.clone();
    clean.version = CURRENT_SCHEMA_VERSION;
    for note in &mut clean.notes {
        normalize_note(note);
    }

    let json = serde_json::to_string_pretty(&clean).map_err(|e| format!("序列化失败: {e}"))?;
    let temp_path = primary.with_extension("json.tmp");

    write_and_sync(&temp_path, json.as_bytes())?;

    let replace_result = atomic_replace(&temp_path, primary, if preserve_backup { None } else { Some(backup) });
    if replace_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    replace_result
}

pub fn export_json_to(target: &Path, container: &NotesContainer) -> Result<(), String> {
    let mut clean = container.clone();
    clean.version = CURRENT_SCHEMA_VERSION;
    for note in &mut clean.notes {
        normalize_note(note);
    }
    let json = serde_json::to_string_pretty(&clean).map_err(|e| format!("序列化失败: {e}"))?;
    let temp_path = target.with_extension("tmp");
    write_and_sync(&temp_path, json.as_bytes())?;
    if let Err(err) = atomic_replace(&temp_path, target, None) {
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }
    Ok(())
}

pub fn import_json_from(source: &Path) -> Result<NotesContainer, String> {
    try_read_container(source)
}

fn write_and_sync(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)
        .map_err(|e| format!("无法打开临时文件: {e}"))?;
    file.write_all(bytes)
        .map_err(|e| format!("写入数据失败: {e}"))?;
    file.sync_all()
        .map_err(|e| format!("刷盘同步失败: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn atomic_replace(temp: &Path, target: &Path, backup: Option<&Path>) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{ReplaceFileW, REPLACEFILE_IGNORE_MERGE_ERRORS};

    if !target.exists() {
        return fs::rename(temp, target).map_err(|e| format!("移动数据文件失败: {e}"));
    }

    let to_wide = |p: &Path| -> Vec<u16> {
        p.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };

    let target_w = to_wide(target);
    let temp_w = to_wide(temp);
    let backup_w = backup.map(to_wide);
    let backup_ptr = backup_w
        .as_ref()
        .map(|v| v.as_ptr())
        .unwrap_or(std::ptr::null());

    let ok = unsafe {
        ReplaceFileW(
            target_w.as_ptr(),
            temp_w.as_ptr(),
            backup_ptr,
            REPLACEFILE_IGNORE_MERGE_ERRORS,
            std::ptr::null_mut::<std::ffi::c_void>(),
            std::ptr::null_mut::<std::ffi::c_void>(),
        )
    };
    if ok != 0 {
        Ok(())
    } else {
        // Fallback when backup rotation fails due to transient lock
        if let Some(bak) = backup {
            let _ = fs::copy(target, bak);
        }
        let _ = fs::remove_file(target);
        fs::rename(temp, target).map_err(|e| format!("替换数据文件失败: {e}"))
    }
}

#[cfg(not(windows))]
fn atomic_replace(temp: &Path, target: &Path, backup: Option<&Path>) -> Result<(), String> {
    if target.exists() {
        if let Some(bak) = backup {
            let _ = fs::copy(target, bak);
        }
    }
    fs::rename(temp, target).map_err(|e| format!("替换数据文件失败: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_load_and_recover_from_backup() {
        let dir = std::env::temp_dir().join(format!("zen_notes_test_{}", now_millis()));
        fs::create_dir_all(&dir).unwrap();
        let primary = dir.join("notes.json");
        let backup = dir.join("notes.json.bak");

        // Initial load creates 3 default notes
        let loaded = load_data_from(&primary, &backup);
        assert_eq!(loaded.notes.len(), 3);
        assert!(primary.exists());

        // Second save creates backup
        let mut updated = loaded.clone();
        updated.notes[0].title = "已更新标题".to_string();
        save_data_to(&primary, &backup, &updated, false).unwrap();
        assert!(backup.exists());

        // Corrupt primary; load should seamlessly recover from backup
        fs::write(&primary, "{corrupted json!!!").unwrap();
        let recovered = load_data_from(&primary, &backup);
        assert_eq!(recovered.notes.len(), 3);
        assert_eq!(recovered.notes[0].title, "今日专注");

        let _ = fs::remove_dir_all(&dir);
    }
}
