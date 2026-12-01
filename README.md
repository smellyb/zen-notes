# 桌面便签 (ZenNotes) — 纯 Rust 原生 Windows 版

一款面向 Windows 10/11 的极简轻量桌面便签工具，使用纯 Rust 与原生 Win32 API（`windows-sys`）编写，单文件便携运行，零额外运行时依赖。

## 核心特性

- **双形态 × 三模式**：支持**长条便签 / 卡片便签**与**富文本记事 / 待办清单 / 轻量表格**随时切换；标题栏提供独立收起/展开按钮（`▾/▸`）与悬停说明浮窗，双击标题栏任意空白处即可直接改名。
- **结构化富文本标注（Schema v2）**：支持 5 种荧光笔高亮（`Ctrl+Shift+H` 一键开关）、10 种预设文字色 + 自定义取色器、`Ctrl + 滚轮` 字号缩放（`Ctrl + 0` 恢复默认）与顺滑滚轮/触控板滚动；粘贴纯文本防样式污染，切换深浅主题时自动重算对比度。
- **高效待办清单**：支持右上角 `+` 或末尾快捷行连续回车录入、**双击已有待办文字直接行内编辑**、文字紧贴式圆角荧光笔高亮、右键单独配色与**一键清理已完成待办**，溢出时自动显示细长滚动条与标题栏完成进度。
- **独立轻量表格模式**：原生 GDI 自绘网格与自适应主题配色，支持**单击单元格编辑**、`Tab / Shift+Tab / Enter` 连续跳格与末尾自动增行、**列分隔线拖拽调宽**（双击重置等宽）、**首行表头吸顶开关**、单格文字色/底色高亮、右键增删行列，以及与 Excel / 表格软件互通的 **TSV 一键复制与多格粘贴**。
- **防误触保护与自由配色**：独立锁定/置顶控制、5 档透明度调节、9 套深/浅色主题，并支持在 `···` →「自定义外观颜色」中独立调整每张便签的**边框颜色（含无边框）**、**背景颜色**、**标题栏颜色（含与背景同色一体）**、**默认文字颜色**与**强调色**（自动保障文字对比度）。
- **现代 Windows 原生体验**：`PerMonitorV2` 多屏高 DPI 自适应、Windows 11 原生 DWM 圆角与 `DWMWA_BORDER_COLOR` 边框（Windows 10 自动回退圆角裁剪）、单实例互斥锁、系统托盘（支持一键新建长条/待办/表格/卡片便签、单击唤起置前 / 双击一键显隐）与全局快捷键。
- **高可靠数据持久化**：数据存储在 `%APPDATA%\ZenNotes\notes.json`，采用临时文件刷盘 + Win32 `ReplaceFileW` 原子替换与 `.bak` 备份自恢复机制；支持 JSON 备份导出/导入，并容错迁移旧版 v1 `notes.json`（保留纯文本与待办列表）。

## 快捷键

| 快捷键 | 功能 |
| --- | --- |
| `Ctrl + Alt + N` | 全局新建长条便签 |
| `Ctrl + Alt + L` | 全局一键锁定 / 解锁全部便签 |
| `Ctrl + Alt + H` | 全局显示 / 隐藏全部便签 |
| `Ctrl + Shift + H` | 文本便签中为选中内容切换荧光高亮 |
| `Ctrl + 滚轮` | 文本便签内按 0.5pt 缩放字号（7.5–20pt） |
| `Ctrl + 0` | 文本便签恢复默认字号（9.5pt） |
| `Tab / Shift + Tab / Enter` | 表格便签中快速切换单元格，末尾自动新增一行 |
| `Ctrl + V`（表格编辑时） | 粘贴 Excel / TSV 多行多列自动展开填充 |

## 本地编译（Windows）

需要安装 [Rust 工具链](https://rustup.rs/)（推荐 `x86_64-pc-windows-msvc`）：

```powershell
# 运行单元测试
cargo test

# 静态检查
cargo clippy --all-targets

# 编译发布版单文件 EXE（输出位于 target\release\zen-notes.exe）
cargo build --release
```

也可以直接推送代码到 GitHub，通过 `.github/workflows/build-exe.yml` 在 `windows-latest` 上自动编译并下载 `桌面便签.exe` 构建产物。

## 项目结构

```text
├── Cargo.toml                 # Rust 依赖与体积优化发布配置
├── build.rs                   # 嵌入应用图标与 PerMonitorV2 / Common Controls v6 清单
├── app-icon.ico               # 应用与托盘图标
├── .github/workflows/
│   └── build-exe.yml          # Windows 自动测试、Clippy 与 EXE 打包流水线
└── src/
    ├── main.rs                # 程序入口（Release 隐藏控制台窗口）
    ├── theme.rs               # 9 套主题、色板与深浅背景对比度计算
    ├── model.rs               # Schema v2 数据模型、Span 区间引擎与窗口能力状态机
    ├── storage.rs             # 原子落盘、.bak 容灾恢复与 JSON 导入导出
    └── win32/
        ├── mod.rs             # UTF-16 转换、窗口指针与自定义消息定义
        ├── dpi.rs             # PerMonitorV2 DPI 缩放、字体创建、DWM 圆角与多屏工作区
        ├── richedit.rs        # Msftedit (RICHEDIT50W) 子类化与无闪烁批量着色
        ├── system.rs          # 单实例互斥锁、开机自启注册表、安全目录打开与系统对话框
        ├── sticky_window.rs   # 无边框自绘便签窗口、待办滚动列表与行内编辑
        └── app.rs             # 隐藏宿主窗口、托盘菜单、全局快捷键与防抖保存调度
```
