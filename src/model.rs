use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::theme::{is_valid_theme_key, Rgb, BORDER_NONE_VALUE, DARK_THEME_KEYS};

pub const CURRENT_SCHEMA_VERSION: u32 = 2;
pub const DEFAULT_FONT_SIZE: f32 = 9.5;

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn generate_id(prefix: &str) -> String {
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{}_{seq:04x}", now_millis())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteType {
    Text,
    Todo,
    Table,
}

impl Default for NoteType {
    fn default() -> Self {
        Self::Text
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteVariant {
    Strip,
    Card,
}

impl Default for NoteVariant {
    fn default() -> Self {
        Self::Strip
    }
}

/// Structured rich-text formatting span using UTF-16 code unit offsets (matches Win32 RichEdit).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextSpan {
    pub start: usize,
    pub len: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoItem {
    #[serde(default = "default_todo_id")]
    pub id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
}

fn default_todo_id() -> String {
    generate_id("todo")
}

impl TodoItem {
    pub fn new(text: impl Into<String>, completed: bool) -> Self {
        Self {
            id: default_todo_id(),
            text: text.into(),
            completed,
            color: None,
            highlight: None,
        }
    }
}

pub const MAX_TABLE_ROWS: usize = 50;
pub const MAX_TABLE_COLS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TableCell {
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
}

impl TableCell {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            color: None,
            highlight: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableData {
    #[serde(default = "default_true")]
    pub has_header: bool,
    #[serde(default)]
    pub rows: Vec<Vec<TableCell>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub col_weights: Vec<f32>,
}

impl Default for TableData {
    fn default() -> Self {
        Self::default_starter()
    }
}

impl TableData {
    pub fn default_starter() -> Self {
        Self {
            has_header: true,
            rows: vec![
                vec![
                    TableCell::new("项目"),
                    TableCell::new("状态"),
                    TableCell::new("备注"),
                ],
                vec![TableCell::default(), TableCell::default(), TableCell::default()],
                vec![TableCell::default(), TableCell::default(), TableCell::default()],
            ],
            col_weights: vec![1.0, 1.0, 1.0],
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn col_count(&self) -> usize {
        self.rows.first().map(|r| r.len()).unwrap_or(0)
    }

    pub fn normalize(&mut self) {
        if self.rows.is_empty() {
            *self = Self::default_starter();
            return;
        }
        self.rows.truncate(MAX_TABLE_ROWS);
        let cols = self
            .rows
            .iter()
            .map(|r| r.len())
            .max()
            .unwrap_or(3)
            .clamp(1, MAX_TABLE_COLS);

        for row in &mut self.rows {
            row.truncate(cols);
            while row.len() < cols {
                row.push(TableCell::default());
            }
            for cell in row.iter_mut() {
                cell.color = cell
                    .color
                    .as_deref()
                    .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
                cell.highlight = cell
                    .highlight
                    .as_deref()
                    .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
            }
        }

        let valid_weights = self.col_weights.len() == cols
            && self
                .col_weights
                .iter()
                .all(|w| w.is_finite() && *w > 0.0);
        if valid_weights {
            for w in &mut self.col_weights {
                *w = w.clamp(0.2, 5.0);
            }
        } else {
            self.col_weights = vec![1.0; cols];
        }
    }

    pub fn insert_row(&mut self, at: usize) -> bool {
        if self.rows.len() >= MAX_TABLE_ROWS {
            return false;
        }
        let cols = self.col_count().max(1);
        let idx = at.min(self.rows.len());
        self.rows.insert(idx, vec![TableCell::default(); cols]);
        true
    }

    pub fn delete_row(&mut self, idx: usize) -> bool {
        if self.rows.len() <= 1 || idx >= self.rows.len() {
            return false;
        }
        self.rows.remove(idx);
        true
    }

    pub fn insert_col(&mut self, at: usize) -> bool {
        let cols = self.col_count();
        if cols >= MAX_TABLE_COLS {
            return false;
        }
        let idx = at.min(cols);
        for (r_idx, row) in self.rows.iter_mut().enumerate() {
            let cell = if r_idx == 0 && self.has_header {
                TableCell::new(format!("列{}", cols + 1))
            } else {
                TableCell::default()
            };
            row.insert(idx, cell);
        }
        if self.col_weights.len() == cols {
            self.col_weights.insert(idx, 1.0);
        } else {
            self.col_weights = vec![1.0; cols + 1];
        }
        true
    }

    pub fn delete_col(&mut self, idx: usize) -> bool {
        let cols = self.col_count();
        if cols <= 1 || idx >= cols {
            return false;
        }
        for row in &mut self.rows {
            if idx < row.len() {
                row.remove(idx);
            }
        }
        if idx < self.col_weights.len() {
            self.col_weights.remove(idx);
        }
        if self.col_weights.len() != cols - 1 {
            self.col_weights = vec![1.0; cols - 1];
        }
        true
    }

    pub fn reset_col_weights(&mut self) {
        let cols = self.col_count().max(1);
        self.col_weights = vec![1.0; cols];
    }

    pub fn paste_tsv(&mut self, start_row: usize, start_col: usize, raw: &str) -> bool {
        let cleaned = raw.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines: Vec<&str> = cleaned.split('\n').collect();
        while lines.len() > 1 && lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        if lines.is_empty() {
            return false;
        }

        let parsed: Vec<Vec<&str>> = lines.into_iter().map(|l| l.split('\t').collect()).collect();
        let max_paste_cols = parsed.iter().map(|r| r.len()).max().unwrap_or(0);
        if max_paste_cols == 0 {
            return false;
        }

        let target_rows = (start_row + parsed.len()).min(MAX_TABLE_ROWS);
        let target_cols = (start_col + max_paste_cols).min(MAX_TABLE_COLS);

        let cur_cols = self.col_count().max(1);
        if target_cols > cur_cols {
            let add = target_cols - cur_cols;
            for row in &mut self.rows {
                for _ in 0..add {
                    row.push(TableCell::default());
                }
            }
            self.col_weights.resize(target_cols, 1.0);
        }
        let cols = self.col_count().max(target_cols);
        while self.rows.len() < target_rows {
            self.rows.push(vec![TableCell::default(); cols]);
        }

        let mut changed = false;
        for (dr, p_row) in parsed.iter().enumerate() {
            let r = start_row + dr;
            if r >= self.rows.len() {
                break;
            }
            for (dc, val) in p_row.iter().enumerate() {
                let c = start_col + dc;
                if c >= self.rows[r].len() {
                    break;
                }
                let next = val.trim().to_string();
                if self.rows[r][c].text != next {
                    self.rows[r][c].text = next;
                    changed = true;
                }
            }
        }
        self.normalize();
        changed || target_rows > 0
    }

    pub fn to_tsv(&self) -> String {
        self.rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|c| c.text.replace(['\t', '\r', '\n'], " "))
                    .collect::<Vec<_>>()
                    .join("\t")
            })
            .collect::<Vec<_>>()
            .join("\r\n")
    }
}

/// Computes `cols + 1` pixel X boundaries for a table given relative column weights.
pub fn compute_table_col_edges(weights: &[f32], left: i32, total_width: i32) -> Vec<i32> {
    let cols = weights.len().max(1);
    let safe_w = total_width.max(cols as i32 * 16);
    let sum: f32 = if weights.is_empty() {
        1.0
    } else {
        weights
            .iter()
            .map(|&w| if w.is_finite() && w > 0.0 { w } else { 1.0 })
            .sum::<f32>()
            .max(0.01)
    };

    let mut edges = Vec::with_capacity(cols + 1);
    edges.push(left);
    let mut acc = 0.0f32;
    for i in 0..cols.saturating_sub(1) {
        let w = weights.get(i).copied().filter(|x| x.is_finite() && *x > 0.0).unwrap_or(1.0);
        acc += w;
        let x = left + ((acc / sum) * safe_w as f32).round() as i32;
        edges.push(x);
    }
    edges.push(left + safe_w);

    // Ensure strictly non-overlapping columns with a minimum sensible width.
    let min_col = (safe_w / cols as i32).clamp(12, 24);
    for i in 1..cols {
        let lo = edges[i - 1] + min_col;
        let hi = left + safe_w - ((cols - i) as i32) * min_col;
        edges[i] = edges[i].clamp(lo, hi.max(lo));
    }
    edges
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StickyNoteData {
    #[serde(default = "default_note_id")]
    pub id: String,
    #[serde(default = "default_title")]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<TextSpan>,
    #[serde(rename = "type", default)]
    pub note_type: NoteType,
    #[serde(default)]
    pub todos: Vec<TodoItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<TableData>,
    #[serde(default = "default_coord")]
    pub x: i32,
    #[serde(default = "default_coord")]
    pub y: i32,
    #[serde(default = "default_strip_width")]
    pub width: i32,
    #[serde(default = "default_strip_height")]
    pub height: i32,
    #[serde(default = "default_z_index")]
    pub z_index: i32,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub variant: NoteVariant,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default = "default_true")]
    pub is_pinned: bool,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub is_collapsed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
    #[serde(default = "now_millis")]
    pub created_at: i64,
    #[serde(default = "now_millis")]
    pub updated_at: i64,
}

impl StickyNoteData {
    pub fn has_custom_colors(&self) -> bool {
        self.background_color.is_some()
            || self.header_color.is_some()
            || self.border_color.is_some()
            || self.text_color.is_some()
            || self.accent_color.is_some()
    }

    pub fn clear_custom_colors(&mut self) {
        self.background_color = None;
        self.header_color = None;
        self.border_color = None;
        self.text_color = None;
        self.accent_color = None;
    }
}

fn default_note_id() -> String {
    generate_id("note")
}
fn default_title() -> String {
    "新便签".to_string()
}
fn default_coord() -> i32 {
    80
}
fn default_strip_width() -> i32 {
    460
}
fn default_strip_height() -> i32 {
    180
}
fn default_z_index() -> i32 {
    1
}
fn default_color() -> String {
    "dark-gold".to_string()
}
fn default_true() -> bool {
    true
}
fn default_opacity() -> f64 {
    0.90
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotesContainer {
    #[serde(default = "default_schema_version")]
    pub version: u32,
    #[serde(default)]
    pub notes: Vec<StickyNoteData>,
}

fn default_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

impl Default for NotesContainer {
    fn default() -> Self {
        Self {
            version: CURRENT_SCHEMA_VERSION,
            notes: Vec::new(),
        }
    }
}

/// Pure interaction state machine that eliminates lock/collapse state conflicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowCapabilities {
    pub can_drag: bool,
    pub can_resize: bool,
    pub can_collapse: bool,
    pub can_edit_title: bool,
    pub can_edit_body: bool,
    pub can_toggle_variant: bool,
    pub can_open_menu: bool,
    pub show_resize_grip: bool,
    pub show_add_todo_button: bool,
    pub show_add_table_row_button: bool,
}

impl WindowCapabilities {
    pub fn from_note(note: &StickyNoteData) -> Self {
        let unlocked = !note.is_locked;
        let expanded = !note.is_collapsed;
        Self {
            can_drag: unlocked,
            can_resize: unlocked && expanded,
            can_collapse: unlocked,
            can_edit_title: unlocked,
            can_edit_body: unlocked && expanded,
            can_toggle_variant: unlocked && expanded,
            can_open_menu: unlocked,
            show_resize_grip: unlocked && expanded,
            show_add_todo_button: unlocked && expanded && note.note_type == NoteType::Todo,
            show_add_table_row_button: unlocked && expanded && note.note_type == NoteType::Table,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectI {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let l = self.left.max(other.left);
        let t = self.top.max(other.top);
        let r = self.right.min(other.right);
        let b = self.bottom.min(other.bottom);
        if r > l && b > t {
            Some(Self::new(l, t, r, b))
        } else {
            None
        }
    }
}

pub fn normalize_opacity(value: f64) -> f64 {
    if value.is_nan() || value.is_infinite() {
        return 0.90;
    }
    value.clamp(0.5, 1.0)
}

pub fn normalize_font_size(size: f32) -> f32 {
    if size.is_nan() || size.is_infinite() {
        return DEFAULT_FONT_SIZE;
    }
    ((size.clamp(7.5, 20.0) * 2.0).round()) / 2.0
}

pub fn min_dimensions(variant: NoteVariant) -> (i32, i32) {
    match variant {
        NoteVariant::Strip => (380, 160),
        NoteVariant::Card => (280, 220),
    }
}

pub fn normalize_note(note: &mut StickyNoteData) {
    if note.id.trim().is_empty() {
        note.id = default_note_id();
    }
    if note.title.trim().is_empty() {
        note.title = "无标题便签".to_string();
    }
    if !is_valid_theme_key(&note.color) {
        note.color = "dark-gold".to_string();
    }
    let (min_w, min_h) = min_dimensions(note.variant);
    note.width = note.width.max(min_w);
    note.height = note.height.max(min_h);
    note.opacity = normalize_opacity(note.opacity);
    note.font_size = note.font_size.map(normalize_font_size).filter(|&s| (s - DEFAULT_FONT_SIZE).abs() > 0.01);
    note.background_color = note
        .background_color
        .as_deref()
        .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
    note.header_color = note
        .header_color
        .as_deref()
        .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
    note.border_color = note.border_color.as_deref().and_then(|c| {
        if c.trim().eq_ignore_ascii_case(BORDER_NONE_VALUE) {
            Some(BORDER_NONE_VALUE.to_string())
        } else {
            Rgb::from_hex(c).map(|r| r.to_hex())
        }
    });
    note.text_color = note
        .text_color
        .as_deref()
        .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
    note.accent_color = note
        .accent_color
        .as_deref()
        .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));

    for todo in &mut note.todos {
        if todo.id.trim().is_empty() {
            todo.id = default_todo_id();
        }
        todo.color = todo.color.as_deref().and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
        todo.highlight = todo
            .highlight
            .as_deref()
            .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
    }

    if note.note_type == NoteType::Table && note.table.is_none() {
        note.table = Some(TableData::default_starter());
    }
    if let Some(ref mut table) = note.table {
        table.normalize();
    }

    let utf16_len = note.content.encode_utf16().count();
    note.spans = normalize_spans(&note.spans, utf16_len);
}

/// Fault-tolerant JSON parser: filters out `null` elements, upgrades v1 notes to v2 (dropping RTF),
/// and normalizes bounds, colors, and spans.
pub fn parse_container_tolerant(json: &str) -> Result<NotesContainer, String> {
    let raw: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("JSON 解析失败: {e}"))?;
    let obj = raw
        .as_object()
        .ok_or_else(|| "数据根节点必须为 JSON 对象".to_string())?;
    let raw_notes = obj
        .get("notes")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "缺少有效的 notes 数组".to_string())?;

    let mut notes = Vec::with_capacity(raw_notes.len());
    for item in raw_notes {
        if item.is_null() || !item.is_object() {
            continue;
        }
        // Filter null entries inside nested todos before deserializing
        let mut cleaned = item.clone();
        if let Some(todos_val) = cleaned.get_mut("todos") {
            if let Some(arr) = todos_val.as_array_mut() {
                arr.retain(|t| t.is_object());
            } else {
                *todos_val = serde_json::Value::Array(Vec::new());
            }
        }
        if let Ok(mut note) = serde_json::from_value::<StickyNoteData>(cleaned) {
            normalize_note(&mut note);
            notes.push(note);
        }
    }

    Ok(NotesContainer {
        version: CURRENT_SCHEMA_VERSION,
        notes,
    })
}

pub fn create_default_notes() -> Vec<StickyNoteData> {
    let now = now_millis();
    vec![
        StickyNoteData {
            id: "note_default_1".to_string(),
            title: "今日专注".to_string(),
            content: String::new(),
            spans: Vec::new(),
            note_type: NoteType::Todo,
            todos: vec![
                TodoItem::new("黑金黑曜石主题：针对纯黑背景深度调优，沉稳不刺眼", true),
                TodoItem::new("双击标题可改名，双击已有待办文字可直接编辑", false),
                TodoItem::new("点击末尾「+ 添加新待办事项」连续极速录入", false),
            ],
            table: None,
            x: 80,
            y: 80,
            width: 480,
            height: 205,
            z_index: 10,
            color: "dark-gold".to_string(),
            variant: NoteVariant::Strip,
            is_locked: false,
            is_pinned: true,
            opacity: 0.90,
            is_collapsed: false,
            font_size: None,
            background_color: None,
            header_color: None,
            border_color: None,
            text_color: None,
            accent_color: None,
            created_at: now,
            updated_at: now,
        },
        StickyNoteData {
            id: "note_default_2".to_string(),
            title: "已锁定防误触便签".to_string(),
            content: "这是一张已锁定的便签：\r\n• 纯 Rust 原生运行，零额外运行时依赖\r\n• 锁定后防误拖、防误折、防误勾、防误删\r\n• 右下角抓手圆点自由拉伸尺寸\r\n\r\n点击右上角挂锁按钮即可随时解锁。".to_string(),
            spans: Vec::new(),
            note_type: NoteType::Text,
            todos: Vec::new(),
            table: None,
            x: 584,
            y: 80,
            width: 340,
            height: 255,
            z_index: 5,
            color: "dark-cyan".to_string(),
            variant: NoteVariant::Card,
            is_locked: true,
            is_pinned: false,
            opacity: 0.90,
            is_collapsed: false,
            font_size: None,
            background_color: None,
            header_color: None,
            border_color: None,
            text_color: None,
            accent_color: None,
            created_at: now,
            updated_at: now,
        },
        StickyNoteData {
            id: "note_default_3".to_string(),
            title: "灵感备忘条".to_string(),
            content: "选中文字右键可改色或荧光标记（Ctrl+Shift+H），Ctrl+滚轮可缩放字号。\r\n全局快捷键：Ctrl+Alt+N 新建，Ctrl+Alt+L 全锁，Ctrl+Alt+H 显隐全部。".to_string(),
            spans: Vec::new(),
            note_type: NoteType::Text,
            todos: Vec::new(),
            table: None,
            x: 80,
            y: 305,
            width: 480,
            height: 170,
            z_index: 8,
            color: "dark-emerald".to_string(),
            variant: NoteVariant::Strip,
            is_locked: false,
            is_pinned: false,
            opacity: 0.90,
            is_collapsed: false,
            font_size: None,
            background_color: None,
            header_color: None,
            border_color: None,
            text_color: None,
            accent_color: None,
            created_at: now,
            updated_at: now,
        },
    ]
}

pub fn create_new_note(
    variant: NoteVariant,
    note_type: NoteType,
    existing: &[StickyNoteData],
    primary_work_area: RectI,
    color_cursor: usize,
) -> StickyNoteData {
    let color = DARK_THEME_KEYS[color_cursor % DARK_THEME_KEYS.len()].to_string();
    let (width, height) = match (note_type, variant) {
        (NoteType::Table, NoteVariant::Strip) => (480, 215),
        (NoteType::Table, NoteVariant::Card) => (360, 260),
        (_, NoteVariant::Strip) => (480, 185),
        (_, NoteVariant::Card) => (330, 260),
    };
    let count = existing.len() as i32;
    let max_x = (primary_work_area.right - width - 40).max(primary_work_area.left + 20);
    let max_y = (primary_work_area.bottom - height - 60).max(primary_work_area.top + 20);
    let x = (primary_work_area.left + 60 + (count % 8) * 34).min(max_x);
    let y = (primary_work_area.top + 60 + (count % 8) * 34).min(max_y);
    let max_z = existing.iter().map(|n| n.z_index).max().unwrap_or(10);
    let now = now_millis();

    let title = match (note_type, variant) {
        (NoteType::Todo, _) => "待办任务清单",
        (NoteType::Table, _) => "轻量表格便签",
        (NoteType::Text, NoteVariant::Strip) => "条状快捷便签",
        (NoteType::Text, NoteVariant::Card) => "桌面记事便签",
    };
    let content = match note_type {
        NoteType::Todo | NoteType::Table => "",
        NoteType::Text => "在此记录灵感、待办、备忘事项...",
    };
    let table = if note_type == NoteType::Table {
        Some(TableData::default_starter())
    } else {
        None
    };

    StickyNoteData {
        id: default_note_id(),
        title: title.to_string(),
        content: content.to_string(),
        spans: Vec::new(),
        note_type,
        todos: Vec::new(),
        table,
        x,
        y,
        width,
        height,
        z_index: max_z + 1,
        color,
        variant,
        is_locked: false,
        is_pinned: true,
        opacity: 0.90,
        is_collapsed: false,
        font_size: None,
        background_color: None,
        header_color: None,
        border_color: None,
        text_color: None,
        accent_color: None,
        created_at: now,
        updated_at: now,
    }
}

/// Ensures at least part of the note's 36px header is visible on one of the connected monitors.
pub fn ensure_header_on_monitors(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    monitors: &[RectI],
) -> (i32, i32) {
    if monitors.is_empty() {
        return (x, y);
    }
    let header = RectI::new(x, y, x + width, y + 36);
    for &mon in monitors {
        if let Some(vis) = mon.intersect(header) {
            if vis.width() >= 80 && vis.height() >= 20 {
                return (x, y);
            }
        }
    }
    let primary = monitors[0];
    let clamped_x = (primary.left + 60)
        .min(primary.right - width)
        .max(primary.left);
    let clamped_y = (primary.top + 60)
        .min(primary.bottom - height)
        .max(primary.top);
    (clamped_x, clamped_y)
}

pub fn todo_stats(todos: &[TodoItem]) -> (usize, usize, usize, String) {
    let total = todos.len();
    let completed = todos.iter().filter(|t| t.completed).count();
    let percent = if total > 0 {
        ((completed as f64 / total as f64) * 100.0).round() as usize
    } else {
        0
    };
    let label = if total > 0 {
        format!("{completed}/{total} ({percent}%)")
    } else {
        String::new()
    };
    (completed, total, percent, label)
}

pub fn toggle_lock_all(notes: &mut [StickyNoteData]) -> bool {
    let any_unlocked = notes.iter().any(|n| !n.is_locked);
    let now = now_millis();
    for note in notes.iter_mut() {
        note.is_locked = any_unlocked;
        note.updated_at = now;
    }
    any_unlocked
}

/// Clamps, sanitizes, sorts, and merges adjacent spans with identical styles.
pub fn normalize_spans(spans: &[TextSpan], text_utf16_len: usize) -> Vec<TextSpan> {
    if text_utf16_len == 0 || spans.is_empty() {
        return Vec::new();
    }

    // Collect boundary points for non-overlapping decomposition
    let mut points: Vec<usize> = Vec::with_capacity(spans.len() * 2);
    let mut valid_spans: Vec<(usize, usize, Option<String>, Option<String>)> = Vec::new();

    for sp in spans {
        if sp.len == 0 || sp.start >= text_utf16_len {
            continue;
        }
        let end = sp.start.saturating_add(sp.len).min(text_utf16_len);
        if end <= sp.start {
            continue;
        }
        let color = sp
            .color
            .as_deref()
            .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
        let highlight = sp
            .highlight
            .as_deref()
            .and_then(|c| Rgb::from_hex(c).map(|r| r.to_hex()));
        if color.is_none() && highlight.is_none() {
            continue;
        }
        points.push(sp.start);
        points.push(end);
        valid_spans.push((sp.start, end, color, highlight));
    }

    if valid_spans.is_empty() {
        return Vec::new();
    }

    points.sort_unstable();
    points.dedup();

    let mut result: Vec<TextSpan> = Vec::new();
    for pair in points.windows(2) {
        let seg_start = pair[0];
        let seg_end = pair[1];
        if seg_end <= seg_start {
            continue;
        }
        let mut fg: Option<String> = None;
        let mut hl: Option<String> = None;
        for (s, e, c, h) in &valid_spans {
            if *s <= seg_start && *e >= seg_end {
                if c.is_some() {
                    fg = c.clone();
                }
                if h.is_some() {
                    hl = h.clone();
                }
            }
        }
        if fg.is_none() && hl.is_none() {
            continue;
        }
        if let Some(last) = result.last_mut() {
            if last.start + last.len == seg_start && last.color == fg && last.highlight == hl {
                last.len += seg_end - seg_start;
                continue;
            }
        }
        result.push(TextSpan {
            start: seg_start,
            len: seg_end - seg_start,
            color: fg,
            highlight: hl,
        });
    }

    result
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanEdit {
    SetColor(Option<String>),
    SetHighlight(Option<String>),
    ClearAll,
}

/// Applies a formatting mutation to `[sel_start, sel_end)` and returns merged normalized spans.
pub fn apply_span_edit(
    existing: &[TextSpan],
    text_utf16_len: usize,
    sel_start: usize,
    sel_end: usize,
    edit: SpanEdit,
) -> Vec<TextSpan> {
    let start = sel_start.min(text_utf16_len);
    let end = sel_end.min(text_utf16_len);
    if end <= start {
        return normalize_spans(existing, text_utf16_len);
    }

    let base = normalize_spans(existing, text_utf16_len);
    let mut points = vec![start, end];
    for sp in &base {
        points.push(sp.start);
        points.push(sp.start + sp.len);
    }
    points.sort_unstable();
    points.dedup();

    let mut next: Vec<TextSpan> = Vec::new();
    for pair in points.windows(2) {
        let seg_s = pair[0];
        let seg_e = pair[1];
        if seg_e <= seg_s {
            continue;
        }
        let existing_seg = base
            .iter()
            .find(|sp| sp.start <= seg_s && sp.start + sp.len >= seg_e);
        let mut color = existing_seg.and_then(|sp| sp.color.clone());
        let mut highlight = existing_seg.and_then(|sp| sp.highlight.clone());

        if seg_s >= start && seg_e <= end {
            match &edit {
                SpanEdit::SetColor(c) => {
                    color = c.as_deref().and_then(|h| Rgb::from_hex(h).map(|r| r.to_hex()));
                }
                SpanEdit::SetHighlight(h) => {
                    highlight = h.as_deref().and_then(|x| Rgb::from_hex(x).map(|r| r.to_hex()));
                }
                SpanEdit::ClearAll => {
                    color = None;
                    highlight = None;
                }
            }
        }

        if color.is_none() && highlight.is_none() {
            continue;
        }
        if let Some(last) = next.last_mut() {
            if last.start + last.len == seg_s && last.color == color && last.highlight == highlight {
                last.len += seg_e - seg_s;
                continue;
            }
        }
        next.push(TextSpan {
            start: seg_s,
            len: seg_e - seg_s,
            color,
            highlight,
        });
    }

    next
}

/// Checks whether `[sel_start, sel_end)` already carries a fluorescent highlight.
pub fn selection_has_highlight(spans: &[TextSpan], sel_start: usize, sel_end: usize) -> bool {
    if sel_end <= sel_start {
        return false;
    }
    spans.iter().any(|sp| {
        sp.highlight.is_some() && sp.start < sel_end && sp.start + sp.len > sel_start
    })
}

/// Adjusts span offsets after a single contiguous plain-text edit (typing, deletion, paste).
pub fn rebase_spans_after_text_change(
    spans: &[TextSpan],
    old_text: &str,
    new_text: &str,
) -> Vec<TextSpan> {
    if spans.is_empty() {
        return Vec::new();
    }
    let old_u16: Vec<u16> = old_text.encode_utf16().collect();
    let new_u16: Vec<u16> = new_text.encode_utf16().collect();
    if old_u16 == new_u16 {
        return normalize_spans(spans, new_u16.len());
    }

    let mut prefix = 0usize;
    let min_len = old_u16.len().min(new_u16.len());
    while prefix < min_len && old_u16[prefix] == new_u16[prefix] {
        prefix += 1;
    }

    let mut suffix = 0usize;
    while suffix < (old_u16.len() - prefix)
        && suffix < (new_u16.len() - prefix)
        && old_u16[old_u16.len() - 1 - suffix] == new_u16[new_u16.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let old_edit_end = old_u16.len() - suffix;
    let new_edit_end = new_u16.len() - suffix;
    let delta: isize = new_edit_end as isize - old_edit_end as isize;

    let mut rebased = Vec::with_capacity(spans.len());
    for sp in spans {
        let s = sp.start;
        let e = sp.start + sp.len;
        if e <= prefix {
            rebased.push(sp.clone());
        } else if s >= old_edit_end {
            let new_s = (s as isize + delta).max(0) as usize;
            rebased.push(TextSpan {
                start: new_s,
                len: sp.len,
                color: sp.color.clone(),
                highlight: sp.highlight.clone(),
            });
        } else {
            // Span overlaps the edited region: keep prefix/suffix portions outside deletion
            let new_s = s.min(prefix);
            let new_e = if e > old_edit_end {
                (e as isize + delta).max(new_s as isize) as usize
            } else {
                new_edit_end.max(new_s)
            };
            if new_e > new_s {
                rebased.push(TextSpan {
                    start: new_s,
                    len: new_e - new_s,
                    color: sp.color.clone(),
                    highlight: sp.highlight.clone(),
                });
            }
        }
    }

    normalize_spans(&rebased, new_u16.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tolerant_parser_filters_nulls_and_migrates_v1_notes() {
        let v1_json = r##"{
            "version": 1,
            "runOnStartup": true,
            "notes": [
                null,
                {
                    "id": "old_1",
                    "title": "   ",
                    "content": "hello",
                    "rtf": "{\\rtf1 legacy}",
                    "type": "todo",
                    "todos": [null, {"id": "t1", "text": "task", "completed": true, "color": "#EF4444", "highlight": "bad"}],
                    "width": 50,
                    "height": 20,
                    "color": "nonexistent",
                    "variant": "card",
                    "opacity": 0.1
                }
            ]
        }"##;
        let container = parse_container_tolerant(v1_json).unwrap();
        assert_eq!(container.version, CURRENT_SCHEMA_VERSION);
        assert_eq!(container.notes.len(), 1);
        let n = &container.notes[0];
        assert_eq!(n.title, "无标题便签");
        assert_eq!(n.color, "dark-gold");
        assert_eq!(n.width, 280);
        assert_eq!(n.height, 220);
        assert_eq!(n.opacity, 0.5);
        assert_eq!(n.todos.len(), 1);
        assert_eq!(n.todos[0].color.as_deref(), Some("#EF4444"));
        assert_eq!(n.todos[0].highlight, None);
    }

    #[test]
    fn capabilities_prevent_lock_and_collapse_conflicts() {
        let mut note = create_default_notes().remove(0);
        note.is_collapsed = true;
        note.is_locked = false;
        let caps = WindowCapabilities::from_note(&note);
        assert!(caps.can_drag);
        assert!(caps.can_collapse);
        assert!(!caps.can_resize);
        assert!(!caps.show_resize_grip);
        assert!(!caps.can_toggle_variant);

        note.is_locked = true;
        let locked_caps = WindowCapabilities::from_note(&note);
        assert!(!locked_caps.can_drag);
        assert!(!locked_caps.can_collapse);
        assert!(!locked_caps.can_resize);
        assert!(!locked_caps.can_open_menu);
    }

    #[test]
    fn span_editing_splits_merges_and_clears_cleanly() {
        let len = 10;
        let s1 = apply_span_edit(&[], len, 2, 8, SpanEdit::SetHighlight(Some("#FFF100".into())));
        assert_eq!(s1.len(), 1);
        assert_eq!((s1[0].start, s1[0].len), (2, 6));

        let s2 = apply_span_edit(&s1, len, 4, 6, SpanEdit::SetColor(Some("#EF4444".into())));
        assert_eq!(s2.len(), 3);
        assert_eq!(s2[1].color.as_deref(), Some("#EF4444"));
        assert_eq!(s2[1].highlight.as_deref(), Some("#FFF100"));

        let s3 = apply_span_edit(&s2, len, 4, 6, SpanEdit::ClearAll);
        assert_eq!(s3.len(), 2);
        assert_eq!((s3[0].start, s3[0].len), (2, 2));
        assert_eq!((s3[1].start, s3[1].len), (6, 2));
    }

    #[test]
    fn rebase_spans_shifts_offsets_on_insert_and_delete() {
        let spans = vec![TextSpan {
            start: 5,
            len: 4,
            color: Some("#EF4444".into()),
            highlight: None,
        }];
        let after_insert = rebase_spans_after_text_change(&spans, "hello world", "XXhello world");
        assert_eq!(after_insert[0].start, 7);
        assert_eq!(after_insert[0].len, 4);

        let after_delete = rebase_spans_after_text_change(&after_insert, "XXhello world", "hello world");
        assert_eq!(after_delete[0].start, 5);
        assert_eq!(after_delete[0].len, 4);
    }

    #[test]
    fn ensure_header_recovers_offscreen_note() {
        let monitors = [RectI::new(0, 0, 1920, 1080)];
        let (x, y) = ensure_header_on_monitors(3500, 120, 480, 180, &monitors);
        assert_eq!((x, y), (60, 60));

        let (ok_x, ok_y) = ensure_header_on_monitors(200, 120, 480, 180, &monitors);
        assert_eq!((ok_x, ok_y), (200, 120));
    }

    #[test]
    fn font_size_normalization_clamps_and_rounds_to_half_points() {
        assert_eq!(normalize_font_size(3.0), 7.5);
        assert_eq!(normalize_font_size(25.0), 20.0);
        assert_eq!(normalize_font_size(11.26), 11.5);
        assert_eq!(normalize_font_size(f32::NAN), DEFAULT_FONT_SIZE);

        let json = r##"{"version": 2, "notes": [{"fontSize": 9.5}, {"fontSize": 13.2}]}"##;
        let container = parse_container_tolerant(json).unwrap();
        assert_eq!(container.notes[0].font_size, None);
        assert_eq!(container.notes[1].font_size, Some(13.0));
    }

    #[test]
    fn custom_color_fields_normalize_and_preserve_border_none() {
        let json = r##"{
            "version": 2,
            "notes": [{
                "backgroundColor": "#1e293b",
                "headerColor": "invalid",
                "borderColor": "NONE",
                "textColor": "#f8fafc",
                "accentColor": "#38bdf8"
            }]
        }"##;
        let container = parse_container_tolerant(json).unwrap();
        let n = &container.notes[0];
        assert_eq!(n.background_color.as_deref(), Some("#1E293B"));
        assert_eq!(n.header_color, None);
        assert_eq!(n.border_color.as_deref(), Some("none"));
        assert_eq!(n.text_color.as_deref(), Some("#F8FAFC"));
        assert_eq!(n.accent_color.as_deref(), Some("#38BDF8"));
        assert!(n.has_custom_colors());
    }

    #[test]
    fn table_note_normalizes_jagged_rows_and_handles_tsv_roundtrip() {
        let json = r##"{
            "version": 2,
            "notes": [{
                "type": "table",
                "table": {
                    "hasHeader": true,
                    "rows": [
                        [{"text": "A"}, {"text": "B", "color": "#ef4444", "highlight": "nope"}],
                        [{"text": "1"}]
                    ],
                    "colWeights": [1.0]
                }
            }]
        }"##;
        let container = parse_container_tolerant(json).unwrap();
        let table = container.notes[0].table.as_ref().unwrap();
        assert_eq!(table.row_count(), 2);
        assert_eq!(table.col_count(), 2);
        assert_eq!(table.col_weights, vec![1.0, 1.0]);
        assert_eq!(table.rows[0][1].color.as_deref(), Some("#EF4444"));
        assert_eq!(table.rows[0][1].highlight, None);

        let mut t = table.clone();
        assert!(t.paste_tsv(1, 0, "X\tY\tZ\r\n10\t20\t30\r\n"));
        assert_eq!(t.row_count(), 3);
        assert_eq!(t.col_count(), 3);
        assert_eq!(t.rows[1][2].text, "Z");
        assert_eq!(t.rows[2][0].text, "10");
        assert_eq!(t.to_tsv(), "A\tB\t\r\nX\tY\tZ\r\n10\t20\t30");

        let edges = compute_table_col_edges(&[1.0, 2.0, 1.0], 10, 400);
        assert_eq!(edges, vec![10, 110, 310, 410]);
    }
}
