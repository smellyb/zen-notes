using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;
using Microsoft.Win32;

namespace ZenNotes
{
    public class NotesContainer
    {
        public int version { get; set; }
        public List<StickyNoteData> notes { get; set; }
        public bool runOnStartup { get; set; }

        public NotesContainer()
        {
            version = 1;
            notes = new List<StickyNoteData>();
            runOnStartup = false;
        }
    }

    public static class DataManager
    {
        private static readonly string AppDataFolder = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), 
            "ZenNotes"
        );
        private static readonly string DataFilePath = Path.Combine(AppDataFolder, "notes.json");
        private static readonly string BackupFilePath = Path.Combine(AppDataFolder, "notes.json.bak");
        // Rich text (RTF) content is much larger than plain text, so lift the 2MB default limit.
        private static readonly JavaScriptSerializer Serializer = new JavaScriptSerializer { MaxJsonLength = int.MaxValue };

        static DataManager()
        {
            try
            {
                if (!Directory.Exists(AppDataFolder))
                {
                    Directory.CreateDirectory(AppDataFolder);
                }
            }
            catch { }
        }

        public static string GetDataDirectory()
        {
            return AppDataFolder;
        }

        public static NotesContainer LoadData()
        {
            NotesContainer container;
            if (TryLoadData(DataFilePath, out container))
            {
                NormalizeContainer(container);
                return container;
            }

            // Recover from the previous atomic-save backup before creating defaults.
            if (TryLoadData(BackupFilePath, out container))
            {
                NormalizeContainer(container);
                string ignoredError;
                SaveData(container, out ignoredError, true);
                return container;
            }

            // Neither file is readable. Keep a copy of the unreadable data before the
            // defaults overwrite it (the save below would also rotate it into the backup).
            try
            {
                if (File.Exists(DataFilePath))
                {
                    File.Copy(DataFilePath, DataFilePath + ".corrupt-" + DateTime.Now.ToString("yyyyMMddHHmmss"), true);
                }
            }
            catch { }

            var defaultContainer = new NotesContainer();
            defaultContainer.notes = CreateDefaultNotes();
            string defaultError;
            SaveData(defaultContainer, out defaultError);
            return defaultContainer;
        }

        private static bool TryLoadData(string path, out NotesContainer container)
        {
            container = null;
            try
            {
                if (!File.Exists(path))
                {
                    return false;
                }

                string json = File.ReadAllText(path, Encoding.UTF8);
                container = Serializer.Deserialize<NotesContainer>(json);
                return container != null && container.notes != null;
            }
            catch (Exception ex)
            {
                Console.WriteLine("Error loading data from " + path + ": " + ex.Message);
                container = null;
                return false;
            }
        }

        private static void NormalizeContainer(NotesContainer container)
        {
            if (container.notes == null)
            {
                container.notes = new List<StickyNoteData>();
            }

            foreach (var note in container.notes)
            {
                if (note == null)
                {
                    continue;
                }

                note.opacity = NormalizeOpacity(note.opacity);
                if (note.todos == null)
                {
                    note.todos = new List<TodoItem>();
                }
            }
        }

        public static double NormalizeOpacity(double value)
        {
            if (double.IsNaN(value) || double.IsInfinity(value))
            {
                return 0.90;
            }

            return Math.Max(0.4, Math.Min(1.0, value));
        }

        public static bool SaveData(NotesContainer container, out string error)
        {
            return SaveData(container, out error, false);
        }

        private static bool SaveData(NotesContainer container, out string error, bool preserveBackup)
        {
            error = null;
            string tempPath = DataFilePath + ".tmp";

            try
            {
                if (!Directory.Exists(AppDataFolder))
                {
                    Directory.CreateDirectory(AppDataFolder);
                }

                NormalizeContainer(container);
                string json = Serializer.Serialize(container);

                using (var stream = new FileStream(
                    tempPath,
                    FileMode.Create,
                    FileAccess.Write,
                    FileShare.None,
                    4096,
                    FileOptions.WriteThrough))
                {
                    using (var writer = new StreamWriter(stream, new UTF8Encoding(true)))
                    {
                        writer.Write(json);
                        writer.Flush();
                        stream.Flush(true);
                    }
                }

                if (File.Exists(DataFilePath))
                {
                    File.Replace(
                        tempPath,
                        DataFilePath,
                        preserveBackup ? null : BackupFilePath,
                        true);
                }
                else
                {
                    File.Move(tempPath, DataFilePath);
                }

                return true;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                Console.WriteLine("Error saving data: " + ex.Message);
                return false;
            }
            finally
            {
                try
                {
                    if (File.Exists(tempPath))
                    {
                        File.Delete(tempPath);
                    }
                }
                catch
                {
                    // A leftover temp file is harmless and will be replaced by the next save.
                }
            }
        }

        public static bool ExportData(string targetPath, NotesContainer container, out string error)
        {
            error = null;
            try
            {
                NormalizeContainer(container);
                string json = Serializer.Serialize(container);
                File.WriteAllText(targetPath, json, Encoding.UTF8);
                return true;
            }
            catch (Exception ex)
            {
                error = ex.Message;
                Console.WriteLine("Error exporting data: " + ex.Message);
                return false;
            }
        }

        public static List<StickyNoteData> CreateDefaultNotes()
        {
            var list = new List<StickyNoteData>();
            long now = (long)(DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).TotalMilliseconds;

            // Note 1: Long Strip Todo (黑金黑曜石)
            var note1 = new StickyNoteData
            {
                id = "note_default_1",
                title = "今日专注 ⚡",
                content = "",
                type = "todo",
                todos = new List<TodoItem>
                {
                    new TodoItem("黑金黑曜石主题：针对纯黑背景深度调优，沉稳不刺眼", true),
                    new TodoItem("双击标题可就地修改便签名称，单击拖拽随意放置", false),
                    new TodoItem("在列表末尾直接点击「+ 添加新待办事项」极速录入", false)
                },
                x = 80,
                y = 80,
                width = 480,
                height = 180,
                zIndex = 10,
                color = "dark-gold",
                variant = "strip",
                isLocked = false,
                isPinned = true,
                opacity = 0.90,
                createdAt = now,
                updatedAt = now
            };

            // Note 2: Locked Info Card (深空冰蓝)
            var note2 = new StickyNoteData
            {
                id = "note_default_2",
                title = "已锁定防误触便签 🔒",
                content = "这是一张已锁定的便签：\n• 纯黑桌面极致融合，护眼沉浸\n• 锁定后防误拖、防误勾、防误删\n• 右下角经典抓手圆点自由拉伸尺寸\n\n👉 点击右上角【已锁】挂锁按钮即可随时解锁。",
                type = "text",
                x = 580,
                y = 80,
                width = 330,
                height = 250,
                zIndex = 5,
                color = "dark-cyan",
                variant = "card",
                isLocked = true,
                isPinned = false,
                opacity = 0.90,
                createdAt = now,
                updatedAt = now
            };

            // Note 3: Inspiration Strip (暗夜极光绿)
            var note3 = new StickyNoteData
            {
                id = "note_default_3",
                title = "灵感备忘条 💡",
                content = "轻量原生运行，无浏览器依赖。\n全局快捷键：Ctrl+Alt+N 新建，Ctrl+Alt+L 一键全锁，Ctrl+Alt+H 显隐全部。",
                type = "text",
                x = 80,
                y = 280,
                width = 460,
                height = 155,
                zIndex = 8,
                color = "dark-emerald",
                variant = "strip",
                isLocked = false,
                isPinned = false,
                opacity = 0.90,
                createdAt = now,
                updatedAt = now
            };

            list.Add(note1);
            list.Add(note2);
            list.Add(note3);
            return list;
        }

        public static bool IsStartupEnabled()
        {
            try
            {
                using (var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", false))
                {
                    if (key != null)
                    {
                        var val = key.GetValue("ZenDesktopNotes");
                        return val != null;
                    }
                }
            }
            catch { }
            return false;
        }

        public static void SetStartup(bool enable, string exePath)
        {
            try
            {
                using (var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true))
                {
                    if (key != null)
                    {
                        if (enable)
                        {
                            key.SetValue("ZenDesktopNotes", "\"" + exePath + "\"");
                        }
                        else
                        {
                            key.DeleteValue("ZenDesktopNotes", false);
                        }
                    }
                }
            }
            catch { }
        }
    }
}
