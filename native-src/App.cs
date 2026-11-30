using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

namespace ZenNotes
{
    public class AppManager
    {
        private static AppManager _instance;
        public static AppManager Instance
        {
            get
            {
                if (_instance == null) _instance = new AppManager();
                return _instance;
            }
        }

        private static Mutex _appMutex;
        private NotifyIcon _trayIcon;
        private ContextMenuStrip _trayMenu;
        private Icon _trayIconResource;
        private Font _trayBoldFont;
        private NotesContainer _container;
        private readonly List<StickyForm> _openForms = new List<StickyForm>();
        private bool _isAllHidden = false;
        private System.Windows.Forms.Timer _saveTimer;
        private bool _hasPendingSave;
        private bool _saveFailureNotified;
        private string _lastSaveError;

        [DllImport("user32.dll")]
        private static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);

        [DllImport("user32.dll")]
        private static extern bool UnregisterHotKey(IntPtr hWnd, int id);

        private const int HOTKEY_NEW_NOTE = 9001;
        private const int HOTKEY_LOCK_ALL = 9002;
        private const int HOTKEY_TOGGLE_HIDE = 9003;

        private const uint MOD_ALT = 0x0001;
        private const uint MOD_CONTROL = 0x0002;
        private const uint VK_N = 0x4E;
        private const uint VK_L = 0x4C;
        private const uint VK_H = 0x48;

        [STAThread]
        public static void Main(string[] args)
        {
            try
            {
                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);

                bool isNewInstance;
                _appMutex = new Mutex(true, "ZenDesktopStickyNotesMutex_v5", out isNewInstance);
                if (!isNewInstance)
                {
                    MessageBox.Show("桌面便签已在运行中，请在右下角系统托盘查看图标。", "桌面便签", MessageBoxButtons.OK, MessageBoxIcon.Information);
                    return;
                }

                AppManager.Instance.Start();
                Application.Run();
            }
            catch (Exception ex)
            {
                MessageBox.Show("启动出错: " + ex.Message + "\n" + ex.StackTrace, "桌面便签错误", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        public void Start()
        {
            try
            {
                // 1. Load Data
                _container = DataManager.LoadData();

                // 2. Setup System Tray
                SetupSystemTray();
                SetupSaveTimer();

                // 3. Open saved notes. An empty list is a valid user state.
                if (_container.notes == null)
                {
                    _container.notes = new List<StickyNoteData>();
                }
                foreach (var note in _container.notes)
                {
                    OpenNoteForm(note);
                }

                // 4. Register Global Hotkeys
                SetupGlobalHotkeys();

                // 5. Flush the debounced save before Windows logs off or shuts down.
                SystemEvents.SessionEnding += delegate(object s, SessionEndingEventArgs e)
                {
                    if (_hasPendingSave) SaveAllNotesNow();
                };
            }
            catch (Exception ex)
            {
                MessageBox.Show("初始化错误: " + ex.Message, "便签初始化", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void SetupSaveTimer()
        {
            _saveTimer = new System.Windows.Forms.Timer { Interval = 750 };
            _saveTimer.Tick += delegate(object s, EventArgs e)
            {
                _saveTimer.Stop();
                if (_hasPendingSave)
                {
                    SaveAllNotesNow();
                }
            };
        }

        private void SetupSystemTray()
        {
            _trayIcon = new NotifyIcon
            {
                Text = "桌面便签 (Zen Notes)",
                Visible = true
            };

            try
            {
                // The icon is embedded at build time so the exe can be shared as a single file.
                using (Stream iconStream = typeof(AppManager).Assembly.GetManifestResourceStream("ZenNotes.app-icon.ico"))
                {
                    if (iconStream != null)
                    {
                        _trayIconResource = new Icon(iconStream, SystemInformation.SmallIconSize);
                        _trayIcon.Icon = _trayIconResource;
                    }
                    else
                    {
                        _trayIcon.Icon = SystemIcons.Application;
                    }
                }
            }
            catch
            {
                _trayIcon.Icon = SystemIcons.Application;
            }

            _trayIcon.DoubleClick += delegate(object s, EventArgs e) { ToggleVisibilityAll(); };

            var contextMenu = new ContextMenuStrip();
            _trayMenu = contextMenu;

            var newStripItem = new ToolStripMenuItem("📌 + 新建长条便签 (Ctrl+Alt+N)", null, delegate(object s, EventArgs e) { CreateNewNote("strip", "text"); });
            _trayBoldFont = new Font(newStripItem.Font, FontStyle.Bold);
            newStripItem.Font = _trayBoldFont;
            contextMenu.Items.Add(newStripItem);

            var newTodoItem = new ToolStripMenuItem("☑️ + 新建待办便签", null, delegate(object s, EventArgs e) { CreateNewNote("strip", "todo"); });
            contextMenu.Items.Add(newTodoItem);

            var newCardItem = new ToolStripMenuItem("🗂️ + 新建卡片便签", null, delegate(object s, EventArgs e) { CreateNewNote("card", "text"); });
            contextMenu.Items.Add(newCardItem);

            contextMenu.Items.Add(new ToolStripSeparator());

            var toggleHideItem = new ToolStripMenuItem("👁️ 显示 / 隐藏全部便签 (Ctrl+Alt+H)", null, delegate(object s, EventArgs e) { ToggleVisibilityAll(); });
            contextMenu.Items.Add(toggleHideItem);

            var lockAllItem = new ToolStripMenuItem("🔒 一键锁定 / 解锁全部 (Ctrl+Alt+L)", null, delegate(object s, EventArgs e) { ToggleLockAll(); });
            contextMenu.Items.Add(lockAllItem);

            contextMenu.Items.Add(new ToolStripSeparator());

            var startupItem = new ToolStripMenuItem("⚙️ 开机自启动");
            startupItem.Checked = DataManager.IsStartupEnabled();
            startupItem.Click += delegate(object s, EventArgs e)
            {
                bool nextVal = !startupItem.Checked;
                string exePath = Application.ExecutablePath;
                DataManager.SetStartup(nextVal, exePath);
                startupItem.Checked = DataManager.IsStartupEnabled();
            };
            contextMenu.Items.Add(startupItem);

            var openDirItem = new ToolStripMenuItem("📁 打开便签存储文件夹", null, delegate(object s, EventArgs e)
            {
                string dir = DataManager.GetDataDirectory();
                System.Diagnostics.Process.Start("explorer.exe", dir);
            });
            contextMenu.Items.Add(openDirItem);

            var exportItem = new ToolStripMenuItem("💾 备份导出便签数据 (JSON)", null, delegate(object s, EventArgs e) { ExportData(); });
            contextMenu.Items.Add(exportItem);

            contextMenu.Items.Add(new ToolStripSeparator());

            var exitItem = new ToolStripMenuItem("❌ 退出桌面便签", null, delegate(object s, EventArgs e) { ExitApplication(); });
            contextMenu.Items.Add(exitItem);

            _trayIcon.ContextMenuStrip = contextMenu;
        }

        private void SetupGlobalHotkeys()
        {
            try
            {
                Application.AddMessageFilter(new GlobalHotkeyFilter(this));
                var failed = new List<string>();
                if (!RegisterHotKey(IntPtr.Zero, HOTKEY_NEW_NOTE, MOD_CONTROL | MOD_ALT, VK_N)) failed.Add("Ctrl+Alt+N");
                if (!RegisterHotKey(IntPtr.Zero, HOTKEY_LOCK_ALL, MOD_CONTROL | MOD_ALT, VK_L)) failed.Add("Ctrl+Alt+L");
                if (!RegisterHotKey(IntPtr.Zero, HOTKEY_TOGGLE_HIDE, MOD_CONTROL | MOD_ALT, VK_H)) failed.Add("Ctrl+Alt+H");
                if (failed.Count > 0 && _trayIcon != null)
                {
                    _trayIcon.ShowBalloonTip(4000, "桌面便签", "以下快捷键已被其他程序占用，暂不可用：" + string.Join("、", failed), ToolTipIcon.Warning);
                }
            }
            catch { }
        }

        public void HandleHotkey(int id)
        {
            if (id == HOTKEY_NEW_NOTE)
            {
                CreateNewNote("strip", "text");
            }
            else if (id == HOTKEY_LOCK_ALL)
            {
                ToggleLockAll();
            }
            else if (id == HOTKEY_TOGGLE_HIDE)
            {
                ToggleVisibilityAll();
            }
        }

        private StickyForm OpenNoteForm(StickyNoteData data)
        {
            var form = new StickyForm(data);
            form.NoteChanged += OnNoteChanged;
            form.NoteDeleted += OnNoteDeleted;
            _openForms.Add(form);
            form.Show();
            return form;
        }

        public void CreateNewNote(string variant, string type)
        {
            string[] colors = new string[] { "dark-gold", "dark-cyan", "dark-emerald", "dark-purple", "dark" };
            var random = new Random();
            string randomColor = colors[random.Next(colors.Length)];

            var screen = Screen.PrimaryScreen.WorkingArea;
            int width = variant == "strip" ? 480 : 320;
            int height = variant == "strip" ? 180 : 260;

            int count = _openForms.Count;
            int x = Math.Min(60 + (count % 8) * 35, screen.Width - width - 40);
            int y = Math.Min(60 + (count % 8) * 35, screen.Height - height - 60);

            long now = (long)(DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).TotalMilliseconds;
            var newNote = new StickyNoteData
            {
                id = "note_" + now + "_" + Guid.NewGuid().ToString("N").Substring(0, 4),
                title = type == "todo" ? "待办任务清单" : (variant == "strip" ? "条状快捷便签" : "桌面记事便签"),
                content = type == "todo" ? "" : "在此记录灵感、待办、备忘事项...",
                type = type,
                todos = new List<TodoItem>(),
                x = x,
                y = y,
                width = width,
                height = height,
                zIndex = 10,
                color = randomColor,
                variant = variant,
                isLocked = false,
                isPinned = true,
                opacity = 0.90,
                isCollapsed = false,
                createdAt = now,
                updatedAt = now
            };

            _container.notes.Add(newNote);
            SaveAllNotesNow();
            StickyForm form = OpenNoteForm(newNote);
            if (_isAllHidden)
            {
                // Creating a note while everything is hidden brings all notes back.
                ToggleVisibilityAll();
            }
            form.BeginQuickEdit();
        }

        private void OnNoteChanged(StickyForm sender)
        {
            RequestSave();
        }

        private void OnNoteDeleted(StickyForm sender)
        {
            _openForms.Remove(sender);
            _container.notes.Remove(sender.NoteData);
            SaveAllNotesNow();
        }

        public void ToggleLockAll()
        {
            bool anyUnlocked = _openForms.Any(delegate(StickyForm f) { return !f.NoteData.isLocked; });
            bool targetLockState = anyUnlocked;

            foreach (var f in _openForms)
            {
                f.NoteData.isLocked = targetLockState;
                f.ApplyLockState();
            }

            SaveAllNotesNow();
            _trayIcon.ShowBalloonTip(1500, "桌面便签", targetLockState ? "🔒 已一键锁定所有便签（防误触保护已开启）" : "🔓 已解锁全部便签（可自由移动与编辑）", ToolTipIcon.Info);
        }

        public void ToggleVisibilityAll()
        {
            _isAllHidden = !_isAllHidden;
            foreach (var f in _openForms)
            {
                f.Visible = !_isAllHidden;
            }
        }

        private void ExportData()
        {
            SaveAllNotesNow();
            using (var dialog = new SaveFileDialog
            {
                Filter = "JSON 备份文件 (*.json)|*.json",
                FileName = string.Format("ZenNotes-Backup-{0:yyyyMMdd}.json", DateTime.Now)
            })
            {
                if (dialog.ShowDialog() == DialogResult.OK)
                {
                    string error;
                    if (DataManager.ExportData(dialog.FileName, _container, out error))
                    {
                        MessageBox.Show("便签数据已成功备份导出！", "导出成功", MessageBoxButtons.OK, MessageBoxIcon.Information);
                    }
                    else
                    {
                        MessageBox.Show("导出失败：" + error, "导出失败", MessageBoxButtons.OK, MessageBoxIcon.Error);
                    }
                }
            }
        }

        private void RequestSave()
        {
            _hasPendingSave = true;
            if (_saveTimer != null)
            {
                _saveTimer.Stop();
                _saveTimer.Start();
            }
        }

        private bool SaveAllNotesNow()
        {
            if (_saveTimer != null)
            {
                _saveTimer.Stop();
            }

            _container.notes = _openForms.Select(delegate(StickyForm f) { return f.NoteData; }).ToList();
            string error;
            bool saved = DataManager.SaveData(_container, out error);
            if (saved)
            {
                _hasPendingSave = false;
                _saveFailureNotified = false;
                _lastSaveError = null;
                return true;
            }

            _hasPendingSave = true;
            _lastSaveError = error;
            if (!_saveFailureNotified && _trayIcon != null)
            {
                _trayIcon.ShowBalloonTip(4000, "便签保存失败", "数据未能写入磁盘，请检查文件权限或磁盘空间。", ToolTipIcon.Error);
                _saveFailureNotified = true;
            }
            return false;
        }

        private void ExitApplication()
        {
            if (!SaveAllNotesNow())
            {
                DialogResult result = MessageBox.Show(
                    "便签数据保存失败：" + _lastSaveError + "\n\n仍要退出程序吗？",
                    "保存失败",
                    MessageBoxButtons.YesNo,
                    MessageBoxIcon.Warning);
                if (result == DialogResult.No)
                {
                    return;
                }
            }

            UnregisterHotKey(IntPtr.Zero, HOTKEY_NEW_NOTE);
            UnregisterHotKey(IntPtr.Zero, HOTKEY_LOCK_ALL);
            UnregisterHotKey(IntPtr.Zero, HOTKEY_TOGGLE_HIDE);

            if (_saveTimer != null)
            {
                _saveTimer.Stop();
                _saveTimer.Dispose();
            }

            if (_trayIcon != null)
            {
                _trayIcon.Visible = false;
                _trayIcon.ContextMenuStrip = null;
                _trayIcon.Dispose();
                _trayIcon = null;
            }

            if (_trayMenu != null)
            {
                _trayMenu.Dispose();
                _trayMenu = null;
            }

            if (_trayIconResource != null)
            {
                _trayIconResource.Dispose();
                _trayIconResource = null;
            }

            if (_trayBoldFont != null)
            {
                _trayBoldFont.Dispose();
                _trayBoldFont = null;
            }

            foreach (var f in _openForms.ToList())
            {
                f.Close();
            }

            if (_appMutex != null)
            {
                _appMutex.ReleaseMutex();
            }

            Application.Exit();
        }

        private class GlobalHotkeyFilter : IMessageFilter
        {
            private const int WM_HOTKEY = 0x0312;
            private readonly AppManager _app;

            public GlobalHotkeyFilter(AppManager app)
            {
                _app = app;
            }

            public bool PreFilterMessage(ref Message m)
            {
                if (m.Msg == WM_HOTKEY)
                {
                    _app.HandleHotkey(m.WParam.ToInt32());
                    return true;
                }
                return false;
            }
        }
    }
}
