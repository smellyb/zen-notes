# 桌面便签

Windows 原生 C# WinForms 桌面便签工具。项目只维护这一套实现，不依赖 Electron、Chromium、Node.js 或 Rust。

## 功能

- 文本便签和待办清单
- 选中文字设置字体颜色（预设色 / 自定义颜色），右键正文或点「···」菜单
- 荧光笔标记选中文字（黄/绿/粉/蓝/橙），`Ctrl + Shift + H` 快速标记/取消
- 待办事项右键可单独设置整条的文字颜色和荧光标记
- 无边框独立便签窗口
- 拖拽移动和边缘缩放
- 双击标题栏空白处折叠/展开便签
- 锁定防误触、置顶显示
- 多种颜色主题和透明度
- 系统托盘、显示/隐藏全部
- 全局快捷键：
  - `Ctrl + Alt + N`：新建长条便签
  - `Ctrl + Alt + L`：锁定/解锁全部便签
  - `Ctrl + Alt + H`：显示/隐藏全部便签
- 开机自启动
- JSON 数据导出

## 构建

要求 Windows 已安装 .NET Framework 4.x。项目使用系统自带的 `csc.exe` 编译，不需要安装 Node.js 或 Rust。

在项目根目录执行：

```powershell
.\build-native.ps1
```

生成文件：

```text
ZenNotes-Desktop\桌面便签.exe
```

## 运行和数据

直接双击 `ZenNotes-Desktop\桌面便签.exe` 运行。便签数据会实时保存到：

```text
%APPDATA%\ZenNotes\notes.json
```

删除全部便签后，空列表会被正常保存，重启不会自动恢复默认便签。首次运行或数据文件损坏时才会创建默认便签。

程序只面向 Windows，实际内存占用会随系统版本、便签数量和便签内容变化。
