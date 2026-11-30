/// RGB color value independent of Win32 headers so core logic stays cross-platform testable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Win32 COLORREF is `0x00BBGGRR`.
    pub const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    pub const fn from_colorref(colorref: u32) -> Self {
        Self {
            r: (colorref & 0xFF) as u8,
            g: ((colorref >> 8) & 0xFF) as u8,
            b: ((colorref >> 16) & 0xFF) as u8,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim();
        if s.len() != 7 || !s.starts_with('#') {
            return None;
        }
        let r = u8::from_str_radix(&s[1..3], 16).ok()?;
        let g = u8::from_str_radix(&s[3..5], 16).ok()?;
        let b = u8::from_str_radix(&s[5..7], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn is_light(self) -> bool {
        (self.r as f64) * 0.299 + (self.g as f64) * 0.587 + (self.b as f64) * 0.114 > 150.0
    }

    pub fn blend(self, other: Self, amount: f64) -> Self {
        let t = amount.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 {
            ((a as f64) + ((b as f64) - (a as f64)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NoteTheme {
    pub key: &'static str,
    pub name: &'static str,
    pub background: Rgb,
    pub header: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub sub_text: Rgb,
    pub accent: Rgb,
}

#[derive(Debug, Clone, Copy)]
pub struct NamedColor {
    pub name: &'static str,
    pub rgb: Rgb,
}

/// Dark ink color used automatically over bright fluorescent highlights for legibility.
pub const HIGHLIGHT_INK_COLOR: Rgb = Rgb::new(17, 17, 17);

pub const OPACITY_LEVELS: [f64; 5] = [1.0, 0.9, 0.8, 0.65, 0.5];

pub const DARK_THEME_KEYS: [&str; 5] = [
    "dark-gold",
    "dark-cyan",
    "dark-emerald",
    "dark-purple",
    "dark",
];

pub const THEMES: [NoteTheme; 9] = [
    NoteTheme {
        key: "dark-gold",
        name: "黑金黑曜石 (推荐)",
        background: Rgb::new(24, 24, 28),
        header: Rgb::new(36, 36, 42),
        border: Rgb::new(234, 179, 8),
        text: Rgb::new(244, 244, 245),
        sub_text: Rgb::new(234, 179, 8),
        accent: Rgb::new(234, 179, 8),
    },
    NoteTheme {
        key: "dark-cyan",
        name: "深空冰蓝",
        background: Rgb::new(15, 23, 42),
        header: Rgb::new(30, 41, 59),
        border: Rgb::new(56, 189, 248),
        text: Rgb::new(248, 250, 252),
        sub_text: Rgb::new(148, 163, 184),
        accent: Rgb::new(14, 165, 233),
    },
    NoteTheme {
        key: "dark-emerald",
        name: "暗夜极光绿",
        background: Rgb::new(15, 33, 27),
        header: Rgb::new(22, 51, 41),
        border: Rgb::new(52, 211, 153),
        text: Rgb::new(240, 253, 244),
        sub_text: Rgb::new(134, 239, 172),
        accent: Rgb::new(16, 185, 129),
    },
    NoteTheme {
        key: "dark-purple",
        name: "赛博魅紫",
        background: Rgb::new(26, 20, 46),
        header: Rgb::new(41, 30, 72),
        border: Rgb::new(192, 132, 252),
        text: Rgb::new(250, 245, 255),
        sub_text: Rgb::new(216, 180, 254),
        accent: Rgb::new(168, 85, 247),
    },
    NoteTheme {
        key: "dark",
        name: "纯粹黑曜石",
        background: Rgb::new(28, 28, 30),
        header: Rgb::new(44, 44, 48),
        border: Rgb::new(113, 113, 122),
        text: Rgb::new(244, 244, 245),
        sub_text: Rgb::new(161, 161, 170),
        accent: Rgb::new(129, 140, 248),
    },
    NoteTheme {
        key: "yellow",
        name: "日光暖黄",
        background: Rgb::new(254, 249, 195),
        header: Rgb::new(254, 240, 138),
        border: Rgb::new(250, 204, 21),
        text: Rgb::new(113, 63, 18),
        sub_text: Rgb::new(146, 64, 14),
        accent: Rgb::new(217, 119, 6),
    },
    NoteTheme {
        key: "green",
        name: "薄荷淡绿",
        background: Rgb::new(220, 252, 231),
        header: Rgb::new(187, 247, 208),
        border: Rgb::new(134, 239, 172),
        text: Rgb::new(20, 83, 45),
        sub_text: Rgb::new(22, 101, 52),
        accent: Rgb::new(16, 185, 129),
    },
    NoteTheme {
        key: "blue",
        name: "浅天清蓝",
        background: Rgb::new(224, 242, 254),
        header: Rgb::new(186, 230, 253),
        border: Rgb::new(125, 211, 252),
        text: Rgb::new(12, 74, 110),
        sub_text: Rgb::new(7, 89, 133),
        accent: Rgb::new(14, 165, 233),
    },
    NoteTheme {
        key: "pink",
        name: "樱花浅粉",
        background: Rgb::new(255, 228, 230),
        header: Rgb::new(254, 205, 211),
        border: Rgb::new(253, 164, 175),
        text: Rgb::new(136, 19, 55),
        sub_text: Rgb::new(159, 18, 57),
        accent: Rgb::new(244, 63, 94),
    },
];

pub const HIGHLIGHT_COLORS: [NamedColor; 5] = [
    NamedColor { name: "荧光黄", rgb: Rgb::new(255, 241, 0) },
    NamedColor { name: "荧光绿", rgb: Rgb::new(118, 255, 3) },
    NamedColor { name: "荧光粉", rgb: Rgb::new(255, 102, 204) },
    NamedColor { name: "荧光蓝", rgb: Rgb::new(0, 229, 255) },
    NamedColor { name: "荧光橙", rgb: Rgb::new(255, 165, 0) },
];

pub const FONT_COLORS: [NamedColor; 10] = [
    NamedColor { name: "红色", rgb: Rgb::new(239, 68, 68) },
    NamedColor { name: "橙色", rgb: Rgb::new(249, 115, 22) },
    NamedColor { name: "黄色", rgb: Rgb::new(234, 179, 8) },
    NamedColor { name: "绿色", rgb: Rgb::new(34, 197, 94) },
    NamedColor { name: "青色", rgb: Rgb::new(6, 182, 212) },
    NamedColor { name: "蓝色", rgb: Rgb::new(59, 130, 246) },
    NamedColor { name: "紫色", rgb: Rgb::new(168, 85, 247) },
    NamedColor { name: "粉色", rgb: Rgb::new(236, 72, 153) },
    NamedColor { name: "白色", rgb: Rgb::new(255, 255, 255) },
    NamedColor { name: "黑色", rgb: Rgb::new(0, 0, 0) },
];

pub const BORDER_NONE_VALUE: &str = "none";

pub const BORDER_PRESETS: [NamedColor; 8] = [
    NamedColor { name: "琥珀金", rgb: Rgb::new(234, 179, 8) },
    NamedColor { name: "冰川蓝", rgb: Rgb::new(56, 189, 248) },
    NamedColor { name: "极光绿", rgb: Rgb::new(52, 211, 153) },
    NamedColor { name: "赛博紫", rgb: Rgb::new(192, 132, 252) },
    NamedColor { name: "珊瑚红", rgb: Rgb::new(244, 63, 94) },
    NamedColor { name: "暖日橙", rgb: Rgb::new(251, 146, 60) },
    NamedColor { name: "钛银灰", rgb: Rgb::new(113, 113, 122) },
    NamedColor { name: "纯净白", rgb: Rgb::new(228, 228, 231) },
];

pub const BACKGROUND_PRESETS: [NamedColor; 8] = [
    NamedColor { name: "黑曜石深黑", rgb: Rgb::new(24, 24, 28) },
    NamedColor { name: "深空夜蓝", rgb: Rgb::new(15, 23, 42) },
    NamedColor { name: "森林深绿", rgb: Rgb::new(15, 33, 27) },
    NamedColor { name: "暮夜暗紫", rgb: Rgb::new(26, 20, 46) },
    NamedColor { name: "暖炭深灰", rgb: Rgb::new(39, 39, 42) },
    NamedColor { name: "素雅米白", rgb: Rgb::new(250, 248, 245) },
    NamedColor { name: "日光暖黄", rgb: Rgb::new(254, 249, 195) },
    NamedColor { name: "清透天蓝", rgb: Rgb::new(224, 242, 254) },
];

pub fn get_theme(key: &str) -> &'static NoteTheme {
    THEMES
        .iter()
        .find(|t| t.key == key)
        .unwrap_or(&THEMES[0])
}

pub fn is_valid_theme_key(key: &str) -> bool {
    THEMES.iter().any(|t| t.key == key)
}

/// Computes the effective theme for a note after applying optional per-note color overrides.
/// Returns `(effective_theme, show_border)`. Automatically adapts header & text contrast if the
/// user overrides the background to an opposite lightness without overriding text/header manually.
pub fn resolve_note_theme(
    theme_key: &str,
    custom_bg: Option<&str>,
    custom_header: Option<&str>,
    custom_border: Option<&str>,
    custom_text: Option<&str>,
    custom_accent: Option<&str>,
) -> (NoteTheme, bool) {
    let mut t = *get_theme(theme_key);
    let base_is_light = t.background.is_light();

    if let Some(bg) = custom_bg.and_then(Rgb::from_hex) {
        t.background = bg;
        if custom_header.and_then(Rgb::from_hex).is_none() {
            t.header = if bg.is_light() {
                bg.blend(Rgb::new(0, 0, 0), 0.06)
            } else {
                bg.blend(Rgb::new(255, 255, 255), 0.07)
            };
        }
        if custom_text.and_then(Rgb::from_hex).is_none() && bg.is_light() != base_is_light {
            if bg.is_light() {
                t.text = Rgb::new(24, 24, 27);
                t.sub_text = Rgb::new(100, 116, 139);
            } else {
                t.text = Rgb::new(244, 244, 245);
                t.sub_text = Rgb::new(161, 161, 170);
            }
        }
    }

    if let Some(hdr) = custom_header.and_then(Rgb::from_hex) {
        t.header = hdr;
    }

    let mut show_border = true;
    if let Some(raw_border) = custom_border {
        if raw_border.eq_ignore_ascii_case(BORDER_NONE_VALUE) {
            show_border = false;
        } else if let Some(b) = Rgb::from_hex(raw_border) {
            t.border = b;
        }
    }

    if let Some(txt) = custom_text.and_then(Rgb::from_hex) {
        t.text = txt;
        t.sub_text = txt.blend(t.background, 0.35);
    }

    if let Some(acc) = custom_accent.and_then(Rgb::from_hex) {
        t.accent = acc;
    }

    (t, show_border)
}

/// Computes readable foreground and background colors for a rich-text span under any theme.
/// Switching between light and dark themes automatically recalculates ink contrast over highlights.
pub fn resolve_span_colors(
    custom_fg: Option<&str>,
    highlight: Option<&str>,
    theme: &NoteTheme,
) -> (Rgb, Rgb) {
    let fg_rgb = custom_fg.and_then(Rgb::from_hex).unwrap_or(theme.text);
    let hl_rgb = highlight.and_then(Rgb::from_hex);

    match hl_rgb {
        Some(bg) => {
            let readable_fg = if bg.is_light() && fg_rgb.is_light() {
                HIGHLIGHT_INK_COLOR
            } else {
                fg_rgb
            };
            (readable_fg, bg)
        }
        None => (fg_rgb, theme.background),
    }
}

/// Computes readable foreground and optional highlight background for a todo row.
pub fn resolve_todo_colors(
    completed: bool,
    custom_fg: Option<&str>,
    highlight: Option<&str>,
    theme: &NoteTheme,
) -> (Rgb, Option<Rgb>) {
    let custom = custom_fg.and_then(Rgb::from_hex);
    let hl = highlight.and_then(Rgb::from_hex);

    let mut fg = custom.unwrap_or(theme.text);
    if completed {
        fg = match custom {
            Some(c) => c.blend(theme.background, 0.45),
            None => theme.sub_text,
        };
    }

    if let Some(bg) = hl {
        if bg.is_light() && fg.is_light() {
            fg = HIGHLIGHT_INK_COLOR;
        }
    }

    (fg, hl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hex_and_colorref_roundtrip() {
        let c = Rgb::from_hex("#EAB308").unwrap();
        assert_eq!(c, Rgb::new(234, 179, 8));
        assert_eq!(c.to_hex(), "#EAB308");
        let cr = c.to_colorref();
        assert_eq!(Rgb::from_colorref(cr), c);
        assert!(Rgb::from_hex("invalid").is_none());
    }

    #[test]
    fn dark_theme_highlight_uses_dark_ink() {
        let dark = get_theme("dark-gold");
        let (fg, bg) = resolve_span_colors(None, Some("#FFF100"), dark);
        assert_eq!(bg, Rgb::new(255, 241, 0));
        assert_eq!(fg, HIGHLIGHT_INK_COLOR);
    }

    #[test]
    fn light_theme_to_dark_theme_highlight_stays_readable() {
        let dark = get_theme("dark-cyan");
        let (fg, bg) = resolve_span_colors(None, Some("#76FF03"), dark);
        assert_eq!(bg, Rgb::new(118, 255, 3));
        assert_eq!(fg, HIGHLIGHT_INK_COLOR);
    }

    #[test]
    fn completed_todo_fades_custom_color() {
        let dark = get_theme("dark-gold");
        let (fg, bg) = resolve_todo_colors(true, Some("#EF4444"), None, dark);
        assert!(bg.is_none());
        assert_eq!(fg, Rgb::new(239, 68, 68).blend(dark.background, 0.45));
    }

    #[test]
    fn custom_colors_override_border_bg_and_auto_flip_contrast() {
        let (t1, show1) = resolve_note_theme(
            "dark-gold",
            Some("#FAF8F5"),
            None,
            Some("none"),
            None,
            Some("#0EA5E9"),
        );
        assert!(!show1);
        assert_eq!(t1.background, Rgb::new(250, 248, 245));
        assert!(!t1.text.is_light());
        assert_eq!(t1.accent, Rgb::new(14, 165, 233));

        let (t2, show2) = resolve_note_theme(
            "dark-gold",
            None,
            Some("#111111"),
            Some("#F43F5E"),
            Some("#E2E8F0"),
            None,
        );
        assert!(show2);
        assert_eq!(t2.header, Rgb::new(17, 17, 17));
        assert_eq!(t2.border, Rgb::new(244, 63, 94));
        assert_eq!(t2.text, Rgb::new(226, 232, 240));
    }
}
