using System;
using System.Collections.Generic;
using System.Drawing;

namespace ZenNotes
{
    public class TodoItem
    {
        public string id { get; set; }
        public string text { get; set; }
        public bool completed { get; set; }
        public string color { get; set; }     // "#RRGGBB" 文字颜色，null 表示跟随主题
        public string highlight { get; set; } // "#RRGGBB" 荧光底色，null 表示无

        public TodoItem()
        {
            id = Guid.NewGuid().ToString("N").Substring(0, 8);
            text = "";
            completed = false;
        }

        public TodoItem(string text, bool completed)
        {
            id = Guid.NewGuid().ToString("N").Substring(0, 8);
            this.text = text;
            this.completed = completed;
        }

        public TodoItem(string text)
        {
            id = Guid.NewGuid().ToString("N").Substring(0, 8);
            this.text = text;
            this.completed = false;
        }
    }

    public class StickyNoteData
    {
        public string id { get; set; }
        public string title { get; set; }
        public string content { get; set; }
        public string rtf { get; set; } // 富文本内容（字体颜色/荧光笔），content 保留纯文本
        public string type { get; set; } // "text" | "todo"
        public List<TodoItem> todos { get; set; }

        public int x { get; set; }
        public int y { get; set; }
        public int width { get; set; }
        public int height { get; set; }
        public int zIndex { get; set; }

        public string color { get; set; }
        public string variant { get; set; } // "strip" | "card"
        public bool isLocked { get; set; }
        public bool isPinned { get; set; }
        public double opacity { get; set; } // 0.5 ~ 1.0
        public bool isCollapsed { get; set; }

        public long createdAt { get; set; }
        public long updatedAt { get; set; }

        public StickyNoteData()
        {
            long now = (long)(DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).TotalMilliseconds;
            id = "note_" + now + "_" + Guid.NewGuid().ToString("N").Substring(0, 4);
            title = "新便签";
            content = "";
            type = "text";
            todos = new List<TodoItem>();
            x = 100;
            y = 100;
            width = 460;
            height = 175;
            zIndex = 1;
            color = "dark-gold";
            variant = "strip";
            isLocked = false;
            isPinned = true;
            opacity = 0.90;
            isCollapsed = false;
            createdAt = now;
            updatedAt = now;
        }
    }

    public class NoteTheme
    {
        public string Key { get; set; }
        public string Name { get; set; }
        public Color BackgroundColor { get; set; }
        public Color HeaderColor { get; set; }
        public Color BorderColor { get; set; }
        public Color TextColor { get; set; }
        public Color SubTextColor { get; set; }
        public Color AccentColor { get; set; }

    }

    public static class ThemeManager
    {
        public static readonly Dictionary<string, NoteTheme> Themes = new Dictionary<string, NoteTheme>
        {
            // === 纯黑桌面专属高端暗黑系列 ===
            {
                "dark-gold", new NoteTheme
                {
                    Key = "dark-gold",
                    Name = "✨ 黑金黑曜石 (推荐)",
                    BackgroundColor = Color.FromArgb(24, 24, 28),
                    HeaderColor = Color.FromArgb(36, 36, 42),
                    BorderColor = Color.FromArgb(234, 179, 8),
                    TextColor = Color.FromArgb(244, 244, 245),
                    SubTextColor = Color.FromArgb(234, 179, 8),
                    AccentColor = Color.FromArgb(234, 179, 8)
                }
            },
            {
                "dark-cyan", new NoteTheme
                {
                    Key = "dark-cyan",
                    Name = "🌌 深空冰蓝",
                    BackgroundColor = Color.FromArgb(15, 23, 42),
                    HeaderColor = Color.FromArgb(30, 41, 59),
                    BorderColor = Color.FromArgb(56, 189, 248),
                    TextColor = Color.FromArgb(248, 250, 252),
                    SubTextColor = Color.FromArgb(148, 163, 184),
                    AccentColor = Color.FromArgb(14, 165, 233)
                }
            },
            {
                "dark-emerald", new NoteTheme
                {
                    Key = "dark-emerald",
                    Name = "🌲 暗夜极光绿",
                    BackgroundColor = Color.FromArgb(15, 33, 27),
                    HeaderColor = Color.FromArgb(22, 51, 41),
                    BorderColor = Color.FromArgb(52, 211, 153),
                    TextColor = Color.FromArgb(240, 253, 244),
                    SubTextColor = Color.FromArgb(134, 239, 172),
                    AccentColor = Color.FromArgb(16, 185, 129)
                }
            },
            {
                "dark-purple", new NoteTheme
                {
                    Key = "dark-purple",
                    Name = "🔮 赛博魅紫",
                    BackgroundColor = Color.FromArgb(26, 20, 46),
                    HeaderColor = Color.FromArgb(41, 30, 72),
                    BorderColor = Color.FromArgb(192, 132, 252),
                    TextColor = Color.FromArgb(250, 245, 255),
                    SubTextColor = Color.FromArgb(216, 180, 254),
                    AccentColor = Color.FromArgb(168, 85, 247)
                }
            },
            {
                "dark", new NoteTheme
                {
                    Key = "dark",
                    Name = "🌑 纯粹黑曜石",
                    BackgroundColor = Color.FromArgb(28, 28, 30),
                    HeaderColor = Color.FromArgb(44, 44, 48),
                    BorderColor = Color.FromArgb(113, 113, 122),
                    TextColor = Color.FromArgb(244, 244, 245),
                    SubTextColor = Color.FromArgb(161, 161, 170),
                    AccentColor = Color.FromArgb(129, 140, 248)
                }
            },

            // === 经典明亮系列 ===
            {
                "yellow", new NoteTheme
                {
                    Key = "yellow",
                    Name = "☀️ 日光暖黄",
                    BackgroundColor = Color.FromArgb(254, 249, 195),
                    HeaderColor = Color.FromArgb(254, 240, 138),
                    BorderColor = Color.FromArgb(250, 204, 21),
                    TextColor = Color.FromArgb(113, 63, 18),
                    SubTextColor = Color.FromArgb(146, 64, 14),
                    AccentColor = Color.FromArgb(217, 119, 6)
                }
            },
            {
                "green", new NoteTheme
                {
                    Key = "green",
                    Name = "🌿 薄荷淡绿",
                    BackgroundColor = Color.FromArgb(220, 252, 231),
                    HeaderColor = Color.FromArgb(187, 247, 208),
                    BorderColor = Color.FromArgb(134, 239, 172),
                    TextColor = Color.FromArgb(20, 83, 45),
                    SubTextColor = Color.FromArgb(22, 101, 52),
                    AccentColor = Color.FromArgb(16, 185, 129)
                }
            },
            {
                "blue", new NoteTheme
                {
                    Key = "blue",
                    Name = "💧 浅天清蓝",
                    BackgroundColor = Color.FromArgb(224, 242, 254),
                    HeaderColor = Color.FromArgb(186, 230, 253),
                    BorderColor = Color.FromArgb(125, 211, 252),
                    TextColor = Color.FromArgb(12, 74, 110),
                    SubTextColor = Color.FromArgb(7, 89, 133),
                    AccentColor = Color.FromArgb(14, 165, 233)
                }
            },
            {
                "pink", new NoteTheme
                {
                    Key = "pink",
                    Name = "🌸 樱花浅粉",
                    BackgroundColor = Color.FromArgb(255, 228, 230),
                    HeaderColor = Color.FromArgb(254, 205, 211),
                    BorderColor = Color.FromArgb(253, 164, 175),
                    TextColor = Color.FromArgb(136, 19, 55),
                    SubTextColor = Color.FromArgb(159, 18, 57),
                    AccentColor = Color.FromArgb(244, 63, 94)
                }
            }
        };

        public static NoteTheme GetTheme(string colorKey)
        {
            if (string.IsNullOrEmpty(colorKey) || !Themes.ContainsKey(colorKey))
                return Themes["dark-gold"];
            return Themes[colorKey];
        }
    }
}
