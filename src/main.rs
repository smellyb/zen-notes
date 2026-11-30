#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod model;
mod storage;
mod theme;

#[cfg(windows)]
mod win32;

fn main() {
    #[cfg(windows)]
    {
        win32::app::run();
    }

    #[cfg(not(windows))]
    {
        eprintln!("桌面便签 (ZenNotes) 是 Windows 原生桌面程序，请在 Windows 上编译运行。");
    }
}
