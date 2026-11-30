using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Windows.Forms;

namespace ZenNotes
{
    public class StickyForm : Form
    {
        public StickyNoteData NoteData { get; private set; }
        public event Action<StickyForm> NoteChanged;
        public event Action<StickyForm> NoteDeleted;

        [DllImport("user32.dll")]
        public static extern bool ReleaseCapture();

        [DllImport("user32.dll")]
        public static extern int SendMessage(IntPtr hWnd, int Msg, int wParam, int lParam);

        [DllImport("user32.dll", CharSet = CharSet.Auto)]
        private static extern int SendMessage(IntPtr hWnd, int msg, int wParam, [MarshalAs(UnmanagedType.LPWStr)] string lParam);

        [DllImport("gdi32.dll")]
        public static extern bool DeleteObject(IntPtr hObject);

        [DllImport("gdi32.dll", EntryPoint = "CreateRoundRectRgn")]
        private static extern IntPtr CreateRoundRectRgn(
            int nLeftRect, int nTopRect, int nRightRect, int nBottomRect,
            int nWidthEllipse, int nHeightEllipse
        );

        private const int WM_NCLBUTTONDOWN = 0xA1;
        private const int HTCAPTION = 0x2;
        private const int WM_NCHITTEST = 0x84;
        private const int HTLEFT = 10;
        private const int HTRIGHT = 11;
        private const int HTTOP = 12;
        private const int HTTOPLEFT = 13;
        private const int HTTOPRIGHT = 14;
        private const int HTBOTTOM = 15;
        private const int HTBOTTOMLEFT = 16;
        private const int HTBOTTOMRIGHT = 17;
        private const int RESIZE_BORDER_WIDTH = 6;
        private const int EM_SETCUEBANNER = 0x1501;
        private const int WM_SETREDRAW = 0x000B;

        // UI Controls
        private Panel _headerPanel;
        private Panel _headerLeftPanel;
        private FlowLayoutPanel _headerRightPanel;
        private Label _titleLabel;
        private TextBox _titleEditBox;
        private Button _addTodoHeaderBtn;
        private Button _lockBtn;
        private Button _pinBtn;
        private Button _variantBtn;
        private Button _moreBtn;
        private ContextMenuStrip _moreMenu;
        private Label _todoStatsLabel;

        private Panel _contentPanel;
        private RichTextBox _contentTextBox;
        private ContextMenuStrip _contentMenu;
        private ContextMenuStrip _todoMenu;
        private string _appliedThemeKey;
        private Color _lastHighlightColor = HighlightColors[0].Value;

        private static readonly KeyValuePair<string, Color>[] HighlightColors = new KeyValuePair<string, Color>[]
        {
            new KeyValuePair<string, Color>("荧光黄", Color.FromArgb(255, 241, 0)),
            new KeyValuePair<string, Color>("荧光绿", Color.FromArgb(118, 255, 3)),
            new KeyValuePair<string, Color>("荧光粉", Color.FromArgb(255, 102, 204)),
            new KeyValuePair<string, Color>("荧光蓝", Color.FromArgb(0, 229, 255)),
            new KeyValuePair<string, Color>("荧光橙", Color.FromArgb(255, 165, 0))
        };

        private static readonly KeyValuePair<string, Color>[] FontColors = new KeyValuePair<string, Color>[]
        {
            new KeyValuePair<string, Color>("红色", Color.FromArgb(239, 68, 68)),
            new KeyValuePair<string, Color>("橙色", Color.FromArgb(249, 115, 22)),
            new KeyValuePair<string, Color>("黄色", Color.FromArgb(234, 179, 8)),
            new KeyValuePair<string, Color>("绿色", Color.FromArgb(34, 197, 94)),
            new KeyValuePair<string, Color>("青色", Color.FromArgb(6, 182, 212)),
            new KeyValuePair<string, Color>("蓝色", Color.FromArgb(59, 130, 246)),
            new KeyValuePair<string, Color>("紫色", Color.FromArgb(168, 85, 247)),
            new KeyValuePair<string, Color>("粉色", Color.FromArgb(236, 72, 153)),
            new KeyValuePair<string, Color>("白色", Color.FromArgb(255, 255, 255)),
            new KeyValuePair<string, Color>("黑色", Color.FromArgb(0, 0, 0))
        };

        // Text drawn on a fluorescent highlight in dark themes switches to this ink so it stays readable.
        private static readonly Color HighlightInkColor = Color.FromArgb(17, 17, 17);
        private static readonly Dictionary<int, Bitmap> SwatchCache = new Dictionary<int, Bitmap>();
        private Panel _todoContainer;
        private Panel _todoListScrollPanel;
        private Control _resizeGrip;

        // Reuse the small set of fonts used by this note instead of creating
        // new GDI font handles whenever the todo list is rebuilt.
        private Font _formFont;
        private Font _headerButtonFont;
        private Font _statsFont;
        private Font _titleFont;
        private Font _titleEditFont;
        private Font _contentFont;
        private Font _todoHintFont;
        private Font _todoRowFont;
        private Font _todoCompletedFont;
        private Font _todoDeleteFont;
        private Font _todoInputFont;
        private readonly ToolTip _toolTip = new ToolTip();
        private bool _resourcesDisposed;

        private bool _isUpdatingUi = false;
        private bool _isDeleting = false;
        private bool _isAddingTodoInline = false;

        public StickyForm(StickyNoteData data)
        {
            NoteData = data;

            _formFont = new Font("Microsoft YaHei UI", 9f, FontStyle.Regular);
            _headerButtonFont = new Font("Microsoft YaHei UI", 8.5f, FontStyle.Regular);
            _statsFont = new Font("Microsoft YaHei UI", 8.5f, FontStyle.Bold);
            _titleFont = new Font("Microsoft YaHei UI", 9.5f, FontStyle.Bold);
            _titleEditFont = new Font("Microsoft YaHei UI", 9f, FontStyle.Bold);
            _contentFont = new Font("Microsoft YaHei UI", 9.5f, FontStyle.Regular);
            _todoHintFont = new Font("Microsoft YaHei UI", 8.5f, FontStyle.Regular);
            _todoRowFont = new Font("Microsoft YaHei UI", 9f, FontStyle.Regular);
            _todoCompletedFont = new Font("Microsoft YaHei UI", 9f, FontStyle.Strikeout);
            _todoDeleteFont = new Font("Microsoft YaHei UI", 8f, FontStyle.Regular);
            _todoInputFont = new Font("Microsoft YaHei UI", 9.5f, FontStyle.Regular);

            // Form Basic Setup
            FormBorderStyle = FormBorderStyle.None;
            ShowInTaskbar = false;
            DoubleBuffered = true;
            SetStyle(ControlStyles.ResizeRedraw | ControlStyles.OptimizedDoubleBuffer | ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint, true);

            StartPosition = FormStartPosition.Manual;
            Location = new Point(NoteData.x, NoteData.y);
            
            int initialW = NoteData.width;
            int initialH = NoteData.height;
            if (NoteData.variant == "strip")
            {
                initialW = Math.Max(460, initialW);
                initialH = Math.Max(170, initialH);
            }
            else
            {
                initialW = Math.Max(300, initialW);
                initialH = Math.Max(260, initialH);
            }
            Size = new Size(initialW, initialH);
            EnsureHeaderOnScreen();

            TopMost = NoteData.isPinned;
            NoteData.opacity = DataManager.NormalizeOpacity(NoteData.opacity);
            Opacity = NoteData.opacity;

            BuildUI();
            ApplyTheme();
            ApplyLockState();
            ApplyCollapseState();

            LocationChanged += delegate(object s, EventArgs e)
            {
                if (!_isUpdatingUi)
                {
                    NoteData.x = Location.X;
                    NoteData.y = Location.Y;
                    NotifyDataChanged();
                }
            };

            SizeChanged += delegate(object s, EventArgs e)
            {
                UpdateFormRegion();
                if (!_isUpdatingUi && !NoteData.isCollapsed)
                {
                    NoteData.width = Width;
                    NoteData.height = Height;
                    NotifyDataChanged();
                }
            };
        }

        // A note saved on a monitor that is no longer connected would otherwise
        // open off-screen with no way to drag it back.
        private void EnsureHeaderOnScreen()
        {
            var header = new Rectangle(Left, Top, Width, 36);
            foreach (var screen in Screen.AllScreens)
            {
                Rectangle visible = Rectangle.Intersect(screen.WorkingArea, header);
                if (visible.Width >= 80 && visible.Height >= 20) return;
            }

            Rectangle area = Screen.PrimaryScreen.WorkingArea;
            Location = new Point(
                Math.Max(area.Left, Math.Min(area.Left + 60, area.Right - Width)),
                Math.Max(area.Top, Math.Min(area.Top + 60, area.Bottom - Height)));
            NoteData.x = Location.X;
            NoteData.y = Location.Y;
        }

        // Puts the caret where the user wants to type right after creating a note.
        public void BeginQuickEdit()
        {
            if (NoteData.isLocked || NoteData.isCollapsed) return;
            Activate();
            if (NoteData.type == "todo")
            {
                StartAddingNewTodoRow();
            }
            else
            {
                _contentTextBox.Focus();
                _contentTextBox.SelectAll();
            }
        }

        protected override CreateParams CreateParams
        {
            get
            {
                CreateParams cp = base.CreateParams;
                // WS_EX_TOOLWINDOW (0x80): Exclude from Alt+Tab switcher & Win+Tab Task View
                cp.ExStyle |= 0x00000080;
                return cp;
            }
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (!_isDeleting && e.CloseReason == CloseReason.UserClosing)
            {
                e.Cancel = true;
                Hide();
            }
            base.OnFormClosing(e);
        }

        private void NotifyDataChanged()
        {
            long now = (long)(DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).TotalMilliseconds;
            NoteData.updatedAt = now;
            if (NoteChanged != null) NoteChanged(this);
        }

        private void UpdateFormRegion()
        {
            try
            {
                IntPtr hRgn = CreateRoundRectRgn(0, 0, Width + 1, Height + 1, 16, 16);
                if (hRgn != IntPtr.Zero)
                {
                    Region previousRegion = Region;
                    Region = Region.FromHrgn(hRgn);
                    if (previousRegion != null)
                    {
                        previousRegion.Dispose();
                    }
                    DeleteObject(hRgn);
                }
            }
            catch { }
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            base.OnPaint(e);
            var theme = ThemeManager.GetTheme(NoteData.color);
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;

            // Draw subtle rounded border
            using (var pen = new Pen(theme.BorderColor, 2f))
            {
                var rect = new Rectangle(1, 1, Width - 3, Height - 3);
                using (var path = GetRoundRectPath(rect, 8))
                {
                    e.Graphics.DrawPath(pen, path);
                }
            }
        }

        private GraphicsPath GetRoundRectPath(Rectangle rect, int radius)
        {
            var path = new GraphicsPath();
            int d = radius * 2;
            path.AddArc(rect.X, rect.Y, d, d, 180, 90);
            path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
            path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
            path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        private void BuildUI()
        {
            Font = _formFont;

            // =========================================================================
            // 1. HEADER PANEL (Top 36px - Strictly for Move)
            // =========================================================================
            _headerPanel = new Panel
            {
                Dock = DockStyle.Top,
                Height = 36,
                Padding = new Padding(10, 4, 6, 4),
                Cursor = Cursors.SizeAll
            };
            _headerPanel.MouseDown += OnHeaderMouseDown;
            _headerPanel.MouseMove += OnHeaderMouseMove;
            _headerPanel.MouseUp += OnHeaderMouseUp;

            // Header Right Buttons Flow
            _headerRightPanel = new FlowLayoutPanel
            {
                Dock = DockStyle.Right,
                AutoSize = true,
                FlowDirection = FlowDirection.RightToLeft,
                WrapContents = false,
                Height = 28,
                Margin = new Padding(0),
                Cursor = Cursors.SizeAll
            };
            AttachHeaderDragSurface(_headerRightPanel);

            // More Menu Button
            _moreBtn = CreateHeaderButton("···", "更多选项与主题设置");
            _moreBtn.Click += delegate(object s, EventArgs e) { ShowMoreMenu(); };
            _headerRightPanel.Controls.Add(_moreBtn);

            // Pin Button
            _pinBtn = CreateHeaderButton(NoteData.isPinned ? "📌" : "📍", "置顶在最前 / 常规桌面");
            _pinBtn.Click += delegate(object s, EventArgs e) { TogglePin(); };
            _headerRightPanel.Controls.Add(_pinBtn);

            // Lock Button
            _lockBtn = CreateHeaderButton(NoteData.isLocked ? "🔒" : "🔓", "锁定/解锁便签");
            _lockBtn.Click += delegate(object s, EventArgs e) { ToggleLock(); };
            _headerRightPanel.Controls.Add(_lockBtn);

            // Variant Button
            _variantBtn = CreateHeaderButton(NoteData.variant == "strip" ? "长条" : "卡片", "切换为长条/卡片形态");
            _variantBtn.Click += delegate(object s, EventArgs e) { ToggleVariant(); };
            _headerRightPanel.Controls.Add(_variantBtn);

            // Header Add Todo Button
            _addTodoHeaderBtn = CreateHeaderButton("➕", "添加新待办任务");
            _addTodoHeaderBtn.Click += delegate(object s, EventArgs e) { StartAddingNewTodoRow(); };
            _addTodoHeaderBtn.Visible = NoteData.type == "todo" && !NoteData.isLocked;
            _headerRightPanel.Controls.Add(_addTodoHeaderBtn);

            // Todo Stats Label
            _todoStatsLabel = new Label
            {
                AutoSize = true,
                Font = _statsFont,
                Margin = new Padding(0, 5, 4, 0),
                Visible = false,
                Cursor = Cursors.SizeAll
            };
            AttachHeaderDragSurface(_todoStatsLabel);
            _headerRightPanel.Controls.Add(_todoStatsLabel);

            _headerPanel.Controls.Add(_headerRightPanel);

            // Header Left: Title Label / EditBox
            _headerLeftPanel = new Panel
            {
                Dock = DockStyle.Fill,
                Padding = new Padding(2, 2, 4, 2),
                Cursor = Cursors.SizeAll
            };
            AttachHeaderDragSurface(_headerLeftPanel);

            _titleLabel = new Label
            {
                Text = string.IsNullOrEmpty(NoteData.title) ? "无标题便签" : NoteData.title,
                Font = _titleFont,
                Dock = DockStyle.Fill,
                TextAlign = ContentAlignment.MiddleLeft,
                AutoEllipsis = true,
                Cursor = Cursors.SizeAll
            };
            _titleLabel.MouseDown += delegate(object s, MouseEventArgs e)
            {
                if (e.Clicks == 2)
                {
                    if (!NoteData.isLocked)
                    {
                        StartEditTitle();
                    }
                    return;
                }
                OnHeaderMouseDown(s, e);
            };
            _titleLabel.MouseMove += OnHeaderMouseMove;
            _titleLabel.MouseUp += OnHeaderMouseUp;
            _headerLeftPanel.Controls.Add(_titleLabel);

            _titleEditBox = new TextBox
            {
                Text = NoteData.title,
                Font = _titleEditFont,
                Dock = DockStyle.Fill,
                Visible = false,
                BorderStyle = BorderStyle.FixedSingle
            };
            _titleEditBox.KeyDown += delegate(object s, KeyEventArgs e)
            {
                if (e.KeyCode == Keys.Enter)
                {
                    FinishEditTitle();
                    e.SuppressKeyPress = true;
                }
                else if (e.KeyCode == Keys.Escape)
                {
                    _titleEditBox.Text = NoteData.title;
                    CancelEditTitle();
                    e.SuppressKeyPress = true;
                }
            };
            _titleEditBox.Leave += delegate(object s, EventArgs e) { FinishEditTitle(); };
            _headerLeftPanel.Controls.Add(_titleEditBox);

            _headerPanel.Controls.Add(_headerLeftPanel);

            // =========================================================================
            // 2. CONTENT PANEL (Dock = Fill, Strictly Below Header)
            // =========================================================================
            _contentPanel = new Panel
            {
                Dock = DockStyle.Fill,
                Padding = new Padding(12, 8, 12, 10)
            };
            _contentPanel.MouseDown += HandleBorderResizeMouseDown;
            _contentPanel.MouseMove += HandleBorderResizeMouseMove;

            // Mode 1: Text Note
            // Content is loaded by ApplyTheme so the theme colors are in place first.
            _contentTextBox = new RichTextBox
            {
                Multiline = true,
                BorderStyle = BorderStyle.None,
                ScrollBars = RichTextBoxScrollBars.None,
                DetectUrls = false,
                Dock = DockStyle.Fill,
                Font = _contentFont
            };
            _contentTextBox.TextChanged += delegate(object s, EventArgs e)
            {
                if (!_isUpdatingUi)
                {
                    SaveContent();
                    NotifyDataChanged();
                }
            };
            _contentTextBox.KeyDown += OnContentKeyDown;
            _contentMenu = new ContextMenuStrip();
            _contentMenu.Opening += delegate(object s, System.ComponentModel.CancelEventArgs e)
            {
                ToolStripItem[] oldItems = _contentMenu.Items.Cast<ToolStripItem>().ToArray();
                _contentMenu.Items.Clear();
                foreach (var oldItem in oldItems) oldItem.Dispose();
                AddContentMenuItems(_contentMenu.Items, true);
            };
            _contentTextBox.ContextMenuStrip = _contentMenu;

            // Shared right-click menu for todo rows; the row's TodoItem travels in the checkbox Tag.
            _todoMenu = new ContextMenuStrip();
            _todoMenu.Opening += delegate(object s, System.ComponentModel.CancelEventArgs e)
            {
                ToolStripItem[] oldItems = _todoMenu.Items.Cast<ToolStripItem>().ToArray();
                _todoMenu.Items.Clear();
                foreach (var oldItem in oldItems) oldItem.Dispose();
                var item = _todoMenu.SourceControl == null ? null : _todoMenu.SourceControl.Tag as TodoItem;
                if (item == null)
                {
                    e.Cancel = true;
                    return;
                }
                AddTodoMenuItems(_todoMenu.Items, item);
            };
            _contentPanel.Controls.Add(_contentTextBox);

            // Mode 2: Todo Checklist Container
            _todoContainer = new Panel
            {
                Dock = DockStyle.Fill,
                Visible = false
            };
            _todoContainer.MouseDown += HandleBorderResizeMouseDown;
            _todoContainer.MouseMove += HandleBorderResizeMouseMove;
            _todoContainer.DoubleClick += delegate(object s, EventArgs e)
            {
                if (!NoteData.isLocked) StartAddingNewTodoRow();
            };

            // Todo Item Vertical Stack Panel
            _todoListScrollPanel = new Panel
            {
                Dock = DockStyle.Fill,
                AutoScroll = true,
                Padding = new Padding(0, 2, 0, 0)
            };
            _todoListScrollPanel.MouseDown += HandleBorderResizeMouseDown;
            _todoListScrollPanel.MouseMove += HandleBorderResizeMouseMove;
            _todoListScrollPanel.DoubleClick += delegate(object s, EventArgs e)
            {
                if (!NoteData.isLocked) StartAddingNewTodoRow();
            };
            _todoContainer.Controls.Add(_todoListScrollPanel);

            _contentPanel.Controls.Add(_todoContainer);

            // Bottom-Right Resize Grip Handle (Custom GDI+ Painted Diagonal Grip Dots)
            _resizeGrip = new ResizeGripControl(this);
            _resizeGrip.Size = new Size(16, 16);
            _resizeGrip.Anchor = AnchorStyles.Bottom | AnchorStyles.Right;
            _resizeGrip.Location = new Point(Width - 17, Height - 17);
            _resizeGrip.Cursor = Cursors.SizeNWSE;
            _resizeGrip.MouseDown += delegate(object s, MouseEventArgs e)
            {
                if (!NoteData.isLocked && e.Button == MouseButtons.Left)
                {
                    ReleaseCapture();
                    SendMessage(Handle, WM_NCLBUTTONDOWN, HTBOTTOMRIGHT, 0);
                }
            };
            Controls.Add(_resizeGrip);
            _resizeGrip.BringToFront();

            // Assemble Form
            Controls.Add(_contentPanel);
            Controls.Add(_headerPanel);
            _headerPanel.SendToBack();
            _contentPanel.BringToFront();
            _resizeGrip.BringToFront();

            UpdateFormRegion();
            RefreshContentMode();
        }

        private void HandleBorderResizeMouseDown(object sender, MouseEventArgs e)
        {
            if (NoteData.isLocked || e.Button != MouseButtons.Left) return;

            Point pt = PointToClient(Cursor.Position);
            int border = RESIZE_BORDER_WIDTH;
            bool left = pt.X <= border;
            bool right = pt.X >= ClientSize.Width - border;
            bool bottom = pt.Y >= ClientSize.Height - border;

            if (left && bottom)
            {
                ReleaseCapture();
                SendMessage(Handle, WM_NCLBUTTONDOWN, HTBOTTOMLEFT, 0);
            }
            else if (right && bottom)
            {
                ReleaseCapture();
                SendMessage(Handle, WM_NCLBUTTONDOWN, HTBOTTOMRIGHT, 0);
            }
            else if (left)
            {
                ReleaseCapture();
                SendMessage(Handle, WM_NCLBUTTONDOWN, HTLEFT, 0);
            }
            else if (right)
            {
                ReleaseCapture();
                SendMessage(Handle, WM_NCLBUTTONDOWN, HTRIGHT, 0);
            }
            else if (bottom)
            {
                ReleaseCapture();
                SendMessage(Handle, WM_NCLBUTTONDOWN, HTBOTTOM, 0);
            }
        }

        private void HandleBorderResizeMouseMove(object sender, MouseEventArgs e)
        {
            if (NoteData.isLocked) return;

            Point pt = PointToClient(Cursor.Position);
            int border = RESIZE_BORDER_WIDTH;
            bool left = pt.X <= border;
            bool right = pt.X >= ClientSize.Width - border;
            bool bottom = pt.Y >= ClientSize.Height - border;

            if (left && bottom)
            {
                Cursor = Cursors.SizeNESW;
            }
            else if (right && bottom)
            {
                Cursor = Cursors.SizeNWSE;
            }
            else if (left || right)
            {
                Cursor = Cursors.SizeWE;
            }
            else if (bottom)
            {
                Cursor = Cursors.SizeNS;
            }
            else
            {
                Cursor = Cursors.Default;
            }
        }

        private Point _dragStartCursor;
        private Point _dragStartFormLocation;
        private bool _isDragging = false;

        private void AttachHeaderDragSurface(Control control)
        {
            control.MouseDown += OnHeaderMouseDown;
            control.MouseMove += OnHeaderMouseMove;
            control.MouseUp += OnHeaderMouseUp;
        }

        private void OnHeaderMouseDown(object sender, MouseEventArgs e)
        {
            if (e.Button == MouseButtons.Left)
            {
                // The native move loop below swallows the mouse-up, so Control.DoubleClick
                // never fires on drag surfaces; detect the double-click here instead.
                if (e.Clicks == 2)
                {
                    ToggleCollapse();
                    return;
                }

                if (NoteData.isLocked)
                {
                    _isDragging = false;
                    return;
                }

                _isDragging = true;
                _dragStartCursor = Cursor.Position;
                _dragStartFormLocation = Location;

                // Native Win32 hardware accelerated drag
                try
                {
                    ReleaseCapture();
                    Point pt = Cursor.Position;
                    int lParam = (pt.Y << 16) | (pt.X & 0xFFFF);
                    SendMessage(Handle, WM_NCLBUTTONDOWN, HTCAPTION, lParam);
                }
                catch { }
                finally
                {
                    // The native move loop consumes the mouse-up message, so clear
                    // the fallback drag state explicitly when it returns.
                    _isDragging = false;
                }
            }
        }

        private void OnHeaderMouseMove(object sender, MouseEventArgs e)
        {
            if (NoteData.isLocked)
            {
                _isDragging = false;
                return;
            }

            if (_isDragging && e.Button == MouseButtons.Left)
            {
                Point cur = Cursor.Position;
                int dx = cur.X - _dragStartCursor.X;
                int dy = cur.Y - _dragStartCursor.Y;
                Location = new Point(_dragStartFormLocation.X + dx, _dragStartFormLocation.Y + dy);
            }
        }

        private void OnHeaderMouseUp(object sender, MouseEventArgs e)
        {
            _isDragging = false;
        }

        public void StartEditTitle()
        {
            _titleLabel.Visible = false;
            _titleEditBox.Text = NoteData.title;
            _titleEditBox.Visible = true;
            _titleEditBox.BringToFront();
            _titleEditBox.Focus();
            _titleEditBox.SelectAll();
        }

        private void FinishEditTitle()
        {
            if (_titleEditBox.Visible)
            {
                string newTitle = _titleEditBox.Text.Trim();
                NoteData.title = string.IsNullOrEmpty(newTitle) ? "便签" : newTitle;
                _titleLabel.Text = NoteData.title;
                _titleEditBox.Visible = false;
                _titleLabel.Visible = true;
                NotifyDataChanged();
            }
        }

        private void CancelEditTitle()
        {
            _titleEditBox.Visible = false;
            _titleLabel.Visible = true;
        }

        public void StartAddingNewTodoRow()
        {
            if (NoteData.isLocked || _isAddingTodoInline) return;
            _isAddingTodoInline = true;

            var theme = ThemeManager.GetTheme(NoteData.color);

            var editRow = new Panel
            {
                Dock = DockStyle.Top,
                Height = 28,
                Margin = new Padding(0)
            };

            var iconChk = new CheckBox
            {
                Checked = false,
                Enabled = false,
                Location = new Point(2, 4),
                Size = new Size(18, 18),
                Margin = new Padding(0)
            };
            editRow.Controls.Add(iconChk);

            var input = new TextBox
            {
                Location = new Point(24, 4),
                Width = Math.Max(120, _todoListScrollPanel.ClientSize.Width - 30),
                Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right,
                BorderStyle = BorderStyle.None,
                Font = _todoInputFont,
                BackColor = theme.BackgroundColor,
                ForeColor = theme.TextColor
            };

            Action commitAndAddNext = delegate()
            {
                string val = input.Text.Trim();
                _isAddingTodoInline = false;
                if (!string.IsNullOrEmpty(val))
                {
                    if (NoteData.todos == null) NoteData.todos = new List<TodoItem>();
                    NoteData.todos.Add(new TodoItem(val, false));
                    NotifyDataChanged();
                }
                RefreshTodoListUI();
                if (!string.IsNullOrEmpty(val))
                {
                    StartAddingNewTodoRow();
                }
            };

            Action cancelOrCommitOnBlur = delegate()
            {
                if (!_isAddingTodoInline) return;
                string val = input.Text.Trim();
                _isAddingTodoInline = false;
                if (!string.IsNullOrEmpty(val))
                {
                    if (NoteData.todos == null) NoteData.todos = new List<TodoItem>();
                    NoteData.todos.Add(new TodoItem(val, false));
                    NotifyDataChanged();
                }
                if (IsHandleCreated)
                {
                    BeginInvoke(new Action(delegate()
                    {
                        RefreshTodoListUI();
                    }));
                }
                else
                {
                    RefreshTodoListUI();
                }
            };

            input.KeyDown += delegate(object s, KeyEventArgs e)
            {
                if (e.KeyCode == Keys.Enter)
                {
                    commitAndAddNext();
                    e.SuppressKeyPress = true;
                }
                else if (e.KeyCode == Keys.Escape)
                {
                    _isAddingTodoInline = false;
                    RefreshTodoListUI();
                    e.SuppressKeyPress = true;
                }
            };

            input.Leave += delegate(object s, EventArgs e)
            {
                cancelOrCommitOnBlur();
            };

            editRow.Controls.Add(input);

            _todoListScrollPanel.Controls.Add(editRow);
            editRow.BringToFront();

            try
            {
                SendMessage(input.Handle, EM_SETCUEBANNER, 1, "输入待办内容，按 Enter 保存...");
            }
            catch { }

            input.Focus();
        }

        private Button CreateHeaderButton(string text, string toolTip)
        {
            var btn = new Button
            {
                Text = text,
                AutoSize = true,
                Height = 26,
                FlatStyle = FlatStyle.Flat,
                Cursor = Cursors.Hand,
                Font = _headerButtonFont,
                Margin = new Padding(2, 0, 2, 0),
                Padding = new Padding(4, 0, 4, 0)
            };
            btn.FlatAppearance.BorderSize = 0;
            _toolTip.SetToolTip(btn, toolTip);
            return btn;
        }

        protected override void WndProc(ref Message m)
        {
            if (m.Msg == WM_NCHITTEST && !NoteData.isLocked)
            {
                base.WndProc(ref m);
                int x = unchecked((short)(long)m.LParam);
                int y = unchecked((short)((long)m.LParam >> 16));
                Point pos = PointToClient(new Point(x, y));

                // Left, Right, Bottom border resize (Header is strictly for Move)
                bool left = pos.X <= RESIZE_BORDER_WIDTH;
                bool right = pos.X >= ClientSize.Width - RESIZE_BORDER_WIDTH;
                bool bottom = pos.Y >= ClientSize.Height - RESIZE_BORDER_WIDTH;

                if (left && bottom) { m.Result = (IntPtr)HTBOTTOMLEFT; return; }
                if (right && bottom) { m.Result = (IntPtr)HTBOTTOMRIGHT; return; }
                if (left && pos.Y > 36) { m.Result = (IntPtr)HTLEFT; return; }
                if (right && pos.Y > 36) { m.Result = (IntPtr)HTRIGHT; return; }
                if (bottom) { m.Result = (IntPtr)HTBOTTOM; return; }
                return;
            }
            base.WndProc(ref m);
        }

        public void ApplyTheme()
        {
            var theme = ThemeManager.GetTheme(NoteData.color);

            BackColor = theme.BackgroundColor;
            _headerPanel.BackColor = theme.HeaderColor;
            _contentPanel.BackColor = theme.BackgroundColor;

            _titleLabel.ForeColor = theme.TextColor;
            _titleEditBox.BackColor = theme.HeaderColor;
            _titleEditBox.ForeColor = theme.TextColor;

            _moreBtn.ForeColor = theme.TextColor;
            _pinBtn.ForeColor = theme.TextColor;
            _variantBtn.ForeColor = theme.TextColor;
            _addTodoHeaderBtn.ForeColor = theme.TextColor;

            // RichTextBox.ForeColor recolors every character, so capture the formatted
            // content first and restore it with the old theme colors mapped to the new ones.
            string contentRtf = NoteData.rtf;
            if (_appliedThemeKey != null)
            {
                contentRtf = RemapThemeColors(_contentTextBox.Rtf, ThemeManager.GetTheme(_appliedThemeKey), theme);
            }
            _contentTextBox.BackColor = theme.BackgroundColor;
            _contentTextBox.ForeColor = theme.TextColor;
            LoadContent(contentRtf);
            if (_appliedThemeKey != null && _appliedThemeKey != theme.Key)
            {
                SaveContent();
            }
            _appliedThemeKey = theme.Key;

            _todoStatsLabel.ForeColor = theme.SubTextColor;

            NoteData.opacity = DataManager.NormalizeOpacity(NoteData.opacity);
            Opacity = NoteData.opacity;

            RefreshTodoListUI();
            Invalidate(true);
        }

        // =========================================================================
        // Rich text: font color & fluorescent highlighter
        // =========================================================================
        private void LoadContent(string rtf)
        {
            _isUpdatingUi = true;
            try
            {
                bool loaded = false;
                if (!string.IsNullOrEmpty(rtf))
                {
                    try
                    {
                        _contentTextBox.Rtf = rtf;
                        loaded = true;
                    }
                    catch (ArgumentException) { }
                }
                if (!loaded)
                {
                    _contentTextBox.Text = NoteData.content ?? "";
                }
            }
            finally
            {
                _isUpdatingUi = false;
            }
        }

        private void SaveContent()
        {
            NoteData.content = _contentTextBox.Text;
            NoteData.rtf = _contentTextBox.Rtf;
        }

        // Text left in the theme's default text/background color follows the theme;
        // explicitly chosen colors are kept as-is.
        private static string RemapThemeColors(string rtf, NoteTheme from, NoteTheme to)
        {
            if (string.IsNullOrEmpty(rtf)) return rtf;
            int start = rtf.IndexOf("{\\colortbl", StringComparison.Ordinal);
            if (start < 0) return rtf;
            int end = rtf.IndexOf('}', start);
            if (end < 0) return rtf;

            string table = Regex.Replace(rtf.Substring(start, end - start), @"\\red(\d+)\\green(\d+)\\blue(\d+)", delegate(Match m)
            {
                int argb = Color.FromArgb(int.Parse(m.Groups[1].Value), int.Parse(m.Groups[2].Value), int.Parse(m.Groups[3].Value)).ToArgb();
                Color mapped;
                if (argb == from.TextColor.ToArgb()) mapped = to.TextColor;
                else if (argb == from.BackgroundColor.ToArgb()) mapped = to.BackgroundColor;
                else return m.Value;
                return string.Format("\\red{0}\\green{1}\\blue{2}", mapped.R, mapped.G, mapped.B);
            });
            return rtf.Substring(0, start) + table + rtf.Substring(end);
        }

        private void OnContentKeyDown(object sender, KeyEventArgs e)
        {
            if ((e.Control && !e.Alt && e.KeyCode == Keys.V) || (e.Shift && !e.Control && e.KeyCode == Keys.Insert))
            {
                // Paste as plain text so foreign fonts/colors/images don't leak into the note.
                e.Handled = true;
                e.SuppressKeyPress = true;
                PastePlainText();
            }
            else if (e.Control && e.Shift && e.KeyCode == Keys.H)
            {
                e.Handled = true;
                e.SuppressKeyPress = true;
                ToggleHighlight();
            }
        }

        private void PastePlainText()
        {
            if (_contentTextBox.ReadOnly) return;
            try
            {
                if (Clipboard.ContainsText())
                {
                    _contentTextBox.SelectedText = Clipboard.GetText();
                }
            }
            catch (ExternalException) { }
        }

        private bool CanFormatContent
        {
            get { return !NoteData.isLocked && NoteData.type == "text"; }
        }

        private void FormatSelection(Action apply)
        {
            if (!CanFormatContent) return;
            apply();
            SaveContent();
            NotifyDataChanged();
        }

        // Maps the text color of each selected character; returning Color.Empty keeps it.
        private void RecolorSelection(Func<Color, Color> map)
        {
            Color uniform = _contentTextBox.SelectionColor;
            if (!uniform.IsEmpty || _contentTextBox.SelectionLength == 0)
            {
                Color mapped = map(uniform);
                if (!mapped.IsEmpty) _contentTextBox.SelectionColor = mapped;
                return;
            }

            int selStart = _contentTextBox.SelectionStart;
            int selLength = _contentTextBox.SelectionLength;
            SendMessage(_contentTextBox.Handle, WM_SETREDRAW, 0, 0);
            try
            {
                for (int i = selStart; i < selStart + selLength; i++)
                {
                    _contentTextBox.Select(i, 1);
                    Color mapped = map(_contentTextBox.SelectionColor);
                    if (!mapped.IsEmpty) _contentTextBox.SelectionColor = mapped;
                }
                _contentTextBox.Select(selStart, selLength);
            }
            finally
            {
                SendMessage(_contentTextBox.Handle, WM_SETREDRAW, 1, 0);
                _contentTextBox.Invalidate();
            }
        }

        private static bool IsLightColor(Color c)
        {
            return c.R * 0.299 + c.G * 0.587 + c.B * 0.114 > 150;
        }

        private void ApplyFontColor(Color color)
        {
            FormatSelection(delegate() { _contentTextBox.SelectionColor = color; });
        }

        private void ApplyHighlight(Color color)
        {
            _lastHighlightColor = color;
            var theme = ThemeManager.GetTheme(NoteData.color);
            FormatSelection(delegate()
            {
                if (!IsLightColor(theme.BackgroundColor))
                {
                    RecolorSelection(delegate(Color c) { return IsLightColor(c) ? HighlightInkColor : Color.Empty; });
                }
                _contentTextBox.SelectionBackColor = color;
            });
        }

        private void ClearHighlight()
        {
            var theme = ThemeManager.GetTheme(NoteData.color);
            FormatSelection(delegate()
            {
                _contentTextBox.SelectionBackColor = theme.BackgroundColor;
                RecolorSelection(delegate(Color c) { return c.ToArgb() == HighlightInkColor.ToArgb() ? theme.TextColor : Color.Empty; });
            });
        }

        private void ClearSelectionFormat()
        {
            var theme = ThemeManager.GetTheme(NoteData.color);
            FormatSelection(delegate()
            {
                _contentTextBox.SelectionColor = theme.TextColor;
                _contentTextBox.SelectionBackColor = theme.BackgroundColor;
            });
        }

        public void ToggleHighlight()
        {
            int back = _contentTextBox.SelectionBackColor.ToArgb();
            if (HighlightColors.Any(delegate(KeyValuePair<string, Color> h) { return h.Value.ToArgb() == back; }))
            {
                ClearHighlight();
            }
            else
            {
                ApplyHighlight(_lastHighlightColor);
            }
        }

        private static Bitmap GetSwatch(Color color)
        {
            Bitmap bmp;
            if (!SwatchCache.TryGetValue(color.ToArgb(), out bmp))
            {
                bmp = new Bitmap(14, 14);
                using (var g = Graphics.FromImage(bmp))
                using (var brush = new SolidBrush(color))
                using (var pen = new Pen(Color.FromArgb(128, 128, 128)))
                {
                    g.FillRectangle(brush, 0, 0, 13, 13);
                    g.DrawRectangle(pen, 0, 0, 13, 13);
                }
                SwatchCache[color.ToArgb()] = bmp;
            }
            return bmp;
        }

        private void AddContentMenuItems(ToolStripItemCollection items, bool includeEditCommands)
        {
            bool canFormat = CanFormatContent;
            bool hasSelection = _contentTextBox.SelectionLength > 0;
            var theme = ThemeManager.GetTheme(NoteData.color);

            var highlightMenu = new ToolStripMenuItem("🖍️ 荧光笔标记") { Enabled = canFormat, ShortcutKeyDisplayString = "Ctrl+Shift+H" };
            foreach (var kvp in HighlightColors)
            {
                Color c = kvp.Value;
                highlightMenu.DropDownItems.Add(new ToolStripMenuItem(kvp.Key, GetSwatch(c), delegate(object s, EventArgs e) { ApplyHighlight(c); }));
            }
            highlightMenu.DropDownItems.Add(new ToolStripSeparator());
            highlightMenu.DropDownItems.Add(new ToolStripMenuItem("清除荧光", null, delegate(object s, EventArgs e) { ClearHighlight(); }));
            items.Add(highlightMenu);

            var fontColorMenu = new ToolStripMenuItem("🖋️ 文字颜色") { Enabled = canFormat };
            fontColorMenu.DropDownItems.Add(new ToolStripMenuItem("默认（跟随主题）", GetSwatch(theme.TextColor), delegate(object s, EventArgs e) { ApplyFontColor(theme.TextColor); }));
            fontColorMenu.DropDownItems.Add(new ToolStripSeparator());
            foreach (var kvp in FontColors)
            {
                Color c = kvp.Value;
                fontColorMenu.DropDownItems.Add(new ToolStripMenuItem(kvp.Key, GetSwatch(c), delegate(object s, EventArgs e) { ApplyFontColor(c); }));
            }
            fontColorMenu.DropDownItems.Add(new ToolStripSeparator());
            fontColorMenu.DropDownItems.Add(new ToolStripMenuItem("自定义颜色...", null, delegate(object s, EventArgs e)
            {
                using (var dlg = new ColorDialog { FullOpen = true })
                {
                    Color current = _contentTextBox.SelectionColor;
                    dlg.Color = current.IsEmpty ? theme.TextColor : current;
                    if (dlg.ShowDialog(this) == DialogResult.OK)
                    {
                        ApplyFontColor(dlg.Color);
                    }
                }
            }));
            items.Add(fontColorMenu);

            items.Add(new ToolStripMenuItem("🧹 清除选中文字格式", null, delegate(object s, EventArgs e) { ClearSelectionFormat(); }) { Enabled = canFormat && hasSelection });

            if (!includeEditCommands) return;

            items.Add(new ToolStripSeparator());
            items.Add(new ToolStripMenuItem("剪切", null, delegate(object s, EventArgs e) { _contentTextBox.Cut(); }) { Enabled = !_contentTextBox.ReadOnly && hasSelection, ShortcutKeyDisplayString = "Ctrl+X" });
            items.Add(new ToolStripMenuItem("复制", null, delegate(object s, EventArgs e) { _contentTextBox.Copy(); }) { Enabled = hasSelection, ShortcutKeyDisplayString = "Ctrl+C" });
            items.Add(new ToolStripMenuItem("粘贴", null, delegate(object s, EventArgs e) { PastePlainText(); }) { Enabled = !_contentTextBox.ReadOnly, ShortcutKeyDisplayString = "Ctrl+V" });
            items.Add(new ToolStripMenuItem("全选", null, delegate(object s, EventArgs e) { _contentTextBox.SelectAll(); }) { ShortcutKeyDisplayString = "Ctrl+A" });
        }

        public void ApplyLockState()
        {
            bool locked = NoteData.isLocked;
            var theme = ThemeManager.GetTheme(NoteData.color);

            if (locked)
            {
                _isDragging = false;
                Cursor = Cursors.Default;
            }

            // Header Lock State
            _lockBtn.Text = locked ? "🔒" : "🔓";
            _lockBtn.BackColor = Color.Transparent;
            _lockBtn.ForeColor = theme.TextColor;

            _variantBtn.Enabled = !locked;
            _moreBtn.Enabled = !locked;
            _addTodoHeaderBtn.Visible = NoteData.type == "todo" && !locked;
            _titleLabel.Cursor = locked ? Cursors.Arrow : Cursors.SizeAll;
            _headerPanel.Cursor = locked ? Cursors.Arrow : Cursors.SizeAll;
            _headerLeftPanel.Cursor = locked ? Cursors.Arrow : Cursors.SizeAll;
            _headerRightPanel.Cursor = locked ? Cursors.Arrow : Cursors.SizeAll;
            _todoStatsLabel.Cursor = locked ? Cursors.Arrow : Cursors.SizeAll;

            // Content Lock State
            _contentTextBox.ReadOnly = locked;
            _resizeGrip.Visible = !locked;

            // Synchronize All Todo Rows
            RefreshTodoListUI();
        }

        public void ToggleLock()
        {
            NoteData.isLocked = !NoteData.isLocked;
            ApplyLockState();
            NotifyDataChanged();
        }

        public void TogglePin()
        {
            NoteData.isPinned = !NoteData.isPinned;
            TopMost = NoteData.isPinned;
            _pinBtn.Text = NoteData.isPinned ? "📌" : "📍";
            NotifyDataChanged();
        }

        private void ApplyCollapseState()
        {
            _isUpdatingUi = true;
            try
            {
                _contentPanel.Visible = !NoteData.isCollapsed;
                _resizeGrip.Visible = !NoteData.isCollapsed && !NoteData.isLocked;
                _variantBtn.Enabled = !NoteData.isLocked && !NoteData.isCollapsed;

                if (NoteData.isCollapsed)
                {
                    Height = 38;
                }
                else
                {
                    Height = Math.Max(160, NoteData.height);
                }

                UpdateFormRegion();
            }
            finally
            {
                _isUpdatingUi = false;
            }
        }

        public void ToggleCollapse()
        {
            NoteData.isCollapsed = !NoteData.isCollapsed;
            ApplyCollapseState();
            NotifyDataChanged();
        }

        public void ToggleVariant()
        {
            if (NoteData.isLocked || NoteData.isCollapsed) return;

            if (NoteData.variant == "strip")
            {
                NoteData.variant = "card";
                Size = new Size(Math.Min(340, Width), Math.Max(260, Height));
            }
            else
            {
                NoteData.variant = "strip";
                Size = new Size(Math.Max(480, Width), Math.Min(185, Height));
            }

            _variantBtn.Text = NoteData.variant == "strip" ? "长条" : "卡片";
            NoteData.width = Width;
            NoteData.height = Height;
            UpdateFormRegion();
            NotifyDataChanged();
        }

        public void RefreshContentMode()
        {
            bool isTodo = NoteData.type == "todo";
            _contentTextBox.Visible = !isTodo;
            _todoContainer.Visible = isTodo;
            _todoStatsLabel.Visible = isTodo;
            _addTodoHeaderBtn.Visible = isTodo && !NoteData.isLocked;

            if (isTodo)
            {
                RefreshTodoListUI();
            }
        }

        private void RefreshTodoListUI()
        {
            if (_todoListScrollPanel == null || NoteData.todos == null) return;

            _todoListScrollPanel.SuspendLayout();
            DisposeChildControls(_todoListScrollPanel);
            var theme = ThemeManager.GetTheme(NoteData.color);

            int total = NoteData.todos.Count;
            int completed = NoteData.todos.Count(delegate(TodoItem t) { return t.completed; });
            int percent = total > 0 ? (int)Math.Round((double)completed / total * 100) : 0;
            _todoStatsLabel.Text = total > 0 ? string.Format("{0}/{1} ({2}%)", completed, total, percent) : "";

                // If empty, show centered guidance label
                if (total == 0 && !_isAddingTodoInline)
            {
                var emptyHint = new Label
                {
                    Text = "✨ 双击此处或点击右上角 ➕ 添加待办任务",
                    Font = _todoHintFont,
                    ForeColor = theme.SubTextColor,
                    Dock = DockStyle.Fill,
                    TextAlign = ContentAlignment.MiddleCenter,
                    Cursor = Cursors.Hand
                };
                emptyHint.DoubleClick += delegate(object s, EventArgs e) { if (!NoteData.isLocked) StartAddingNewTodoRow(); };
                emptyHint.Click += delegate(object s, EventArgs e) { if (!NoteData.isLocked) StartAddingNewTodoRow(); };
                _todoListScrollPanel.Controls.Add(emptyHint);
            }
                else if (!NoteData.isLocked && !_isAddingTodoInline)
            {
                // Single unified "+  添加新待办事项..." placeholder action row
                var addPlaceholderRow = new Panel
                {
                    Dock = DockStyle.Top,
                    Height = 26,
                    Margin = new Padding(0),
                    Cursor = Cursors.Hand
                };

                var addLabel = new Label
                {
                    Text = "+  添加新待办事项...",
                    Font = _todoRowFont,
                    ForeColor = Color.FromArgb(175, theme.SubTextColor),
                    Dock = DockStyle.Fill,
                    TextAlign = ContentAlignment.MiddleLeft,
                    Padding = new Padding(4, 0, 0, 0),
                    Cursor = Cursors.Hand
                };
                addPlaceholderRow.Controls.Add(addLabel);

                addPlaceholderRow.Click += delegate(object s, EventArgs e) { StartAddingNewTodoRow(); };
                addLabel.Click += delegate(object s, EventArgs e) { StartAddingNewTodoRow(); };

                _todoListScrollPanel.Controls.Add(addPlaceholderRow);
            }

                for (int i = NoteData.todos.Count - 1; i >= 0; i--)
                {
                var todoItem = NoteData.todos[i];
                var rowPanel = new Panel
                {
                    Dock = DockStyle.Top,
                    Height = 28,
                    Padding = new Padding(2, 2, 2, 2),
                    Margin = new Padding(0)
                };

                var chk = new CheckBox
                {
                    Checked = todoItem.completed,
                    Text = todoItem.text,
                    Font = todoItem.completed ? _todoCompletedFont : _todoRowFont,
                    Tag = todoItem,
                    ContextMenuStrip = _todoMenu,
                    Dock = DockStyle.Fill,
                    AutoEllipsis = true,
                    // Disabled WinForms checkboxes force the system gray text color,
                    // which is unreadable on dark themes. Keep it enabled for drawing
                    // and disable only its automatic checked-state interaction.
                    Enabled = true,
                    AutoCheck = !NoteData.isLocked,
                    TabStop = !NoteData.isLocked,
                    Cursor = NoteData.isLocked ? Cursors.Arrow : Cursors.Hand
                };
                ApplyTodoRowColors(chk, todoItem, theme);

                chk.Click += delegate(object s, EventArgs e)
                {
                    if (NoteData.isLocked)
                    {
                        return;
                    }
                    todoItem.completed = chk.Checked;
                    chk.Font = chk.Checked ? _todoCompletedFont : _todoRowFont;
                    ApplyTodoRowColors(chk, todoItem, theme);

                    int curTotal = NoteData.todos.Count;
                    int curComp = NoteData.todos.Count(delegate(TodoItem t) { return t.completed; });
                    int curPct = curTotal > 0 ? (int)Math.Round((double)curComp / curTotal * 100) : 0;
                    _todoStatsLabel.Text = curTotal > 0 ? string.Format("{0}/{1} ({2}%)", curComp, curTotal, curPct) : "";

                    NotifyDataChanged();
                };
                rowPanel.Controls.Add(chk);

                if (!NoteData.isLocked)
                {
                    var delBtn = new Button
                    {
                        Text = "✕",
                        Font = _todoDeleteFont,
                        ForeColor = Color.Crimson,
                        Dock = DockStyle.Right,
                        Width = 24,
                        FlatStyle = FlatStyle.Flat,
                        Cursor = Cursors.Hand,
                        Margin = new Padding(0)
                    };
                    delBtn.FlatAppearance.BorderSize = 0;
                    delBtn.Click += delegate(object s, EventArgs e)
                    {
                        NoteData.todos.Remove(todoItem);
                        NotifyDataChanged();
                        if (IsHandleCreated)
                        {
                            BeginInvoke(new Action(delegate()
                            {
                                RefreshTodoListUI();
                            }));
                        }
                        else
                        {
                            RefreshTodoListUI();
                        }
                    };
                    rowPanel.Controls.Add(delBtn);
                }

                _todoListScrollPanel.Controls.Add(rowPanel);
                }
            _todoListScrollPanel.ResumeLayout();
        }

        private static Color? ParseHexColor(string hex)
        {
            if (string.IsNullOrEmpty(hex)) return null;
            try { return ColorTranslator.FromHtml(hex); }
            catch (Exception) { return null; }
        }

        private static string ToHexColor(Color c)
        {
            return string.Format("#{0:X2}{1:X2}{2:X2}", c.R, c.G, c.B);
        }

        private static void ApplyTodoRowColors(CheckBox chk, TodoItem item, NoteTheme theme)
        {
            Color? custom = ParseHexColor(item.color);
            Color? highlight = ParseHexColor(item.highlight);
            Color fore = custom ?? theme.TextColor;
            if (item.completed)
            {
                // Completed items fade toward the background but keep their chosen hue.
                fore = custom.HasValue ? Blend(fore, theme.BackgroundColor, 0.45) : theme.SubTextColor;
            }
            if (highlight.HasValue && IsLightColor(highlight.Value) && IsLightColor(fore))
            {
                // Same rule as the text editor: light ink on a fluorescent marker is unreadable.
                fore = HighlightInkColor;
            }
            chk.ForeColor = fore;
            chk.BackColor = highlight ?? Color.Transparent;
        }

        private static Color Blend(Color a, Color b, double amount)
        {
            return Color.FromArgb(
                (int)(a.R + (b.R - a.R) * amount),
                (int)(a.G + (b.G - a.G) * amount),
                (int)(a.B + (b.B - a.B) * amount));
        }

        private void SetTodoFormat(TodoItem item, Action apply)
        {
            if (NoteData.isLocked) return;
            apply();
            NotifyDataChanged();
            RefreshTodoListUI();
        }

        private void AddTodoMenuItems(ToolStripItemCollection items, TodoItem item)
        {
            bool canFormat = !NoteData.isLocked;
            var theme = ThemeManager.GetTheme(NoteData.color);

            var fontColorMenu = new ToolStripMenuItem("🖋️ 文字颜色") { Enabled = canFormat };
            fontColorMenu.DropDownItems.Add(new ToolStripMenuItem("默认（跟随主题）", GetSwatch(theme.TextColor), delegate(object s, EventArgs e)
            {
                SetTodoFormat(item, delegate() { item.color = null; });
            }) { Checked = item.color == null });
            fontColorMenu.DropDownItems.Add(new ToolStripSeparator());
            foreach (var kvp in FontColors)
            {
                string hex = ToHexColor(kvp.Value);
                fontColorMenu.DropDownItems.Add(new ToolStripMenuItem(kvp.Key, GetSwatch(kvp.Value), delegate(object s, EventArgs e)
                {
                    SetTodoFormat(item, delegate() { item.color = hex; });
                }) { Checked = item.color == hex });
            }
            fontColorMenu.DropDownItems.Add(new ToolStripSeparator());
            fontColorMenu.DropDownItems.Add(new ToolStripMenuItem("自定义颜色...", null, delegate(object s, EventArgs e)
            {
                using (var dlg = new ColorDialog { FullOpen = true, Color = ParseHexColor(item.color) ?? theme.TextColor })
                {
                    if (dlg.ShowDialog(this) == DialogResult.OK)
                    {
                        string hex = ToHexColor(dlg.Color);
                        SetTodoFormat(item, delegate() { item.color = hex; });
                    }
                }
            }));
            items.Add(fontColorMenu);

            var highlightMenu = new ToolStripMenuItem("🖍️ 荧光笔标记") { Enabled = canFormat };
            foreach (var kvp in HighlightColors)
            {
                string hex = ToHexColor(kvp.Value);
                highlightMenu.DropDownItems.Add(new ToolStripMenuItem(kvp.Key, GetSwatch(kvp.Value), delegate(object s, EventArgs e)
                {
                    SetTodoFormat(item, delegate() { item.highlight = hex; });
                }) { Checked = item.highlight == hex });
            }
            highlightMenu.DropDownItems.Add(new ToolStripSeparator());
            highlightMenu.DropDownItems.Add(new ToolStripMenuItem("清除荧光", null, delegate(object s, EventArgs e)
            {
                SetTodoFormat(item, delegate() { item.highlight = null; });
            }) { Enabled = item.highlight != null });
            items.Add(highlightMenu);

            items.Add(new ToolStripMenuItem("🧹 清除此项格式", null, delegate(object s, EventArgs e)
            {
                SetTodoFormat(item, delegate() { item.color = null; item.highlight = null; });
            }) { Enabled = canFormat && (item.color != null || item.highlight != null) });
        }

        private static void DisposeChildControls(Control parent)
        {
            Control[] children = parent.Controls.Cast<Control>().ToArray();
            parent.Controls.Clear();
            foreach (var child in children)
            {
                child.Dispose();
            }
        }

        private void ShowMoreMenu()
        {
            if (_moreMenu != null)
            {
                _moreMenu.Dispose();
                _moreMenu = null;
            }

            var menu = new ContextMenuStrip();
            _moreMenu = menu;

            var renameItem = new ToolStripMenuItem("✏️ 修改便签标题", null, delegate(object s, EventArgs e)
            {
                StartEditTitle();
            });
            menu.Items.Add(renameItem);

            if (NoteData.type == "todo")
            {
                var addTodoItem = new ToolStripMenuItem("➕ 添加新待办事项", null, delegate(object s, EventArgs e)
                {
                    StartAddingNewTodoRow();
                });
                menu.Items.Add(addTodoItem);
            }

            menu.Items.Add(new ToolStripSeparator());

            var textModeItem = new ToolStripMenuItem("📝 纯文本记事模式", null, delegate(object s, EventArgs e)
            {
                NoteData.type = "text";
                RefreshContentMode();
                NotifyDataChanged();
            });
            textModeItem.Checked = NoteData.type == "text";
            menu.Items.Add(textModeItem);

            var todoModeItem = new ToolStripMenuItem("☑️ 待办任务清单模式", null, delegate(object s, EventArgs e)
            {
                NoteData.type = "todo";
                if (NoteData.todos == null) NoteData.todos = new List<TodoItem> { new TodoItem("第一项任务", false) };
                RefreshContentMode();
                NotifyDataChanged();
            });
            todoModeItem.Checked = NoteData.type == "todo";
            menu.Items.Add(todoModeItem);

            if (NoteData.type == "text")
            {
                menu.Items.Add(new ToolStripSeparator());
                AddContentMenuItems(menu.Items, false);
            }

            menu.Items.Add(new ToolStripSeparator());

            var colorMenu = new ToolStripMenuItem("🎨 选择便签色彩主题");
            foreach (var kvp in ThemeManager.Themes)
            {
                string key = kvp.Key;
                var item = new ToolStripMenuItem(kvp.Value.Name, null, delegate(object s, EventArgs e)
                {
                    NoteData.color = key;
                    ApplyTheme();
                    NotifyDataChanged();
                });
                item.Checked = NoteData.color == key;
                colorMenu.DropDownItems.Add(item);
            }
            menu.Items.Add(colorMenu);

            var opacityMenu = new ToolStripMenuItem("👁️ 调整便签透明度");
            double[] opacityLevels = new double[] { 1.0, 0.9, 0.8, 0.65, 0.5 };
            foreach (var op in opacityLevels)
            {
                double opVal = op;
                var item = new ToolStripMenuItem(string.Format("{0}% 透明度", (int)(op * 100)), null, delegate(object s, EventArgs e)
                {
                    NoteData.opacity = opVal;
                    Opacity = opVal;
                    NotifyDataChanged();
                });
                item.Checked = Math.Abs(NoteData.opacity - op) < 0.05;
                opacityMenu.DropDownItems.Add(item);
            }
            menu.Items.Add(opacityMenu);

            menu.Items.Add(new ToolStripSeparator());

            var delItem = new ToolStripMenuItem("🗑️ 删除此便签", null, delegate(object s, EventArgs e)
            {
                var res = MessageBox.Show(string.Format("确定删除便签「{0}」吗？", NoteData.title), "删除便签", MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                if (res == DialogResult.Yes)
                {
                    _isDeleting = true;
                    if (NoteDeleted != null) NoteDeleted(this);
                    if (IsHandleCreated)
                    {
                        BeginInvoke(new Action(delegate()
                        {
                            Close();
                        }));
                    }
                    else
                    {
                        Close();
                    }
                }
            });
            delItem.ForeColor = Color.Crimson;
            menu.Items.Add(delItem);

            menu.Show(_moreBtn, new Point(0, _moreBtn.Height));
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing && !_resourcesDisposed)
            {
                _resourcesDisposed = true;
                if (_moreMenu != null)
                {
                    _moreMenu.Dispose();
                    _moreMenu = null;
                }
                _contentMenu.Dispose();
                _todoMenu.Dispose();
                _toolTip.Dispose();
                _formFont.Dispose();
                _headerButtonFont.Dispose();
                _statsFont.Dispose();
                _titleFont.Dispose();
                _titleEditFont.Dispose();
                _contentFont.Dispose();
                _todoHintFont.Dispose();
                _todoRowFont.Dispose();
                _todoCompletedFont.Dispose();
                _todoDeleteFont.Dispose();
                _todoInputFont.Dispose();
            }
            base.Dispose(disposing);
        }

        private class ResizeGripControl : Control
        {
            private readonly StickyForm _parent;

            public ResizeGripControl(StickyForm parent)
            {
                _parent = parent;
                SetStyle(ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
                BackColor = Color.Transparent;
            }

            protected override void OnPaint(PaintEventArgs e)
            {
                base.OnPaint(e);
                var g = e.Graphics;
                g.SmoothingMode = SmoothingMode.AntiAlias;

                var theme = ThemeManager.GetTheme(_parent.NoteData.color);
                using (var brush = new SolidBrush(Color.FromArgb(160, theme.SubTextColor)))
                {
                    int w = Width;
                    int h = Height;
                    // Draw 6 clean diagonal grip dots
                    g.FillEllipse(brush, w - 5, h - 5, 2.5f, 2.5f);
                    g.FillEllipse(brush, w - 9, h - 5, 2.5f, 2.5f);
                    g.FillEllipse(brush, w - 5, h - 9, 2.5f, 2.5f);
                    g.FillEllipse(brush, w - 13, h - 5, 2.5f, 2.5f);
                    g.FillEllipse(brush, w - 9, h - 9, 2.5f, 2.5f);
                    g.FillEllipse(brush, w - 5, h - 13, 2.5f, 2.5f);
                }
            }
        }
    }
}
